//! Tasa de `parse_failure` del parser de texto de LAI sobre lo que emiten
//! modelos reales en forma greenfield (Regla 24: medido, no supuesto).
//!
//! Hipótesis a falsar (H4 de `DOCS/MEDICION_TOOLCALL_ATRIBUCION_2026-12-21.md`):
//! «el fallback de texto no es el cuello porque el parser acepta lo que el
//! modelo emite». El 95,2 %/99,0 % de H9 se midió sobre un formato concreto;
//! esto mide el parser directamente sobre salidas reales, sin agente.
//!
//! `n` pequeño: PRELIMINAR. No se extrapola a categorías del tablero.

use lai::commands::parse_tool_calls_from_text;

/// Formas observadas en salidas reales de `qwen2.5-coder:7b` / `qwen2.5:1.5b`
/// (capturadas el 2026-12-21 en Ollama 0.32.14) más variantes greenfield
/// plausibles que un agente puede producir.
fn corpus() -> Vec<(&'static str, &'static str, bool)> {
    vec![
        // (descripcion, salida real, debe_parsear)
        (
            "coder: JSON desnudo compacto (lo que emite hoy)",
            r#"{"name": "read_file", "arguments": {"path": "config.py"}}"#,
            true,
        ),
        (
            "clave `tool` en vez de `name`",
            r#"{"tool": "read_file", "arguments": {"path": "config.py"}}"#,
            true,
        ),
        (
            "arguments como string JSON anidado",
            r#"{"name": "read_file", "arguments": "{\"path\": \"config.py\"}"}"#,
            true,
        ),
        (
            "etiquetas <tool_call> de Qwen",
            "<tool_call>\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"config.py\"}}\n</tool_call>",
            true,
        ),
        (
            "JSON multilinea con pretty-print",
            "{\n  \"name\": \"read_file\",\n  \"arguments\": {\n    \"path\": \"config.py\"\n  }\n}",
            true,
        ),
        (
            "arguments anidados greenfield: files {path: content}",
            r#"{"name": "write_file", "arguments": {"files": {"a.py": "x=1\n", "b.py": "y=2\n"}}}"#,
            true,
        ),
        (
            "nombre de herramienta inventado (debe parsear y fallar en dispatch)",
            r#"{"name": "apply_patch_v2", "arguments": {"patch": "..."}}"#,
            true,
        ),
        (
            "prosa alrededor del JSON (greenfield tipico)",
            "Voy a leer el fichero.\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"config.py\"}}\nEso es todo.",
            true,
        ),
        (
            "tipos incorrectos: arguments como lista",
            r#"{"name": "read_file", "arguments": ["config.py"]}"#,
            false,
        ),
        (
            "JSON truncado (finish_reason=length)",
            r#"{"name": "read_file", "arguments": {"path": "conf"#,
            false,
        ),
        (
            "prosa sin ninguna llamada",
            "No puedo ayudarte con eso.",
            false,
        ),
    ]
}

#[test]
fn measure_text_parser_on_real_shapes() {
    let mut ok_expected = 0;
    let mut ok_parsed = 0;
    let mut failures: Vec<String> = Vec::new();
    let mut false_positives: Vec<String> = Vec::new();

    for (desc, output, should_parse) in corpus() {
        let calls = parse_tool_calls_from_text(output);
        let parsed = !calls.is_empty();

        if should_parse {
            ok_expected += 1;
            if parsed {
                ok_parsed += 1;
            } else {
                failures.push(format!("{desc}: NO parseado (se esperaba llamada)"));
            }
        } else if parsed {
            false_positives.push(format!(
                "{desc}: parseado {calls:?} (no debía producirse llamada)"
            ));
        }
    }

    let rate = ok_parsed as f64 / ok_expected as f64 * 100.0;
    println!(
        "parse_failure del parser de texto: {ok_parsed}/{ok_expected} = {rate:.1}% \
         | falsos positivos: {}",
        false_positives.len()
    );
    for f in &failures {
        println!("  FALLO ESPERADO: {f}");
    }
    for f in &false_positives {
        println!("  FALSO POSITIVO: {f}");
    }

    // Regla 15: el test debe poder fallar. Exigimos parseo de las formas que
    // deben parsear y ausencia de llamada cuando no la hay.
    assert!(
        failures.is_empty(),
        "el parser no acepta formas que el modelo emite: {failures:?}"
    );
    assert!(
        false_positives.is_empty(),
        "el parser inventa llamadas donde no las hay: {false_positives:?}"
    );
}

/// Modos de fallo documentados en el parser de Ollama (#19426, #18467, #19854):
/// nombre no registrado, múltiples llamadas, y llamada con forma válida pero
/// herramienta desconocida. El parser de LAI debe devolver **todas** las
/// llamadas, no cero, y no debe descartar el texto.
#[test]
fn parser_survives_unknown_tool_and_multiple_calls() {
    // #19426: nombre no registrado no debe hacer que las llamadas siguientes
    // se pierdan (el bug de Ollama las colapsa a cero).
    let multi = "{\"name\": \"unknown_tool\", \"arguments\": {\"a\": 1}}\n\
                 {\"name\": \"read_file\", \"arguments\": {\"path\": \"x.py\"}}\n\
                 {\"name\": \"bash\", \"arguments\": {\"command\": \"ls\"}}";
    let calls = parse_tool_calls_from_text(multi);
    assert_eq!(
        calls.len(),
        3,
        "deben sobrevivir las 3 llamadas aunque la primera sea desconocida: {calls:?}"
    );

    // #18467: llamada con nombre desconocido no debe devolver vacío.
    let one = "{\"name\": \"totally_invented\", \"arguments\": {\"x\": 1}}";
    let calls = parse_tool_calls_from_text(one);
    assert_eq!(
        calls.len(),
        1,
        "una llamada desconocida debe parsearse: {calls:?}"
    );

    // #19854: texto con forma de llamada no debe perderse en silencio.
    let tagged =
        "<tool_call>\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.py\"}}\n</tool_call>";
    assert_eq!(parse_tool_calls_from_text(tagged).len(), 1);
}

/// Superficie de fallos del parser documentada más allá de los tres escenarios
/// anteriores: marcador dentro de un argumento JSON válido, y llamadas
/// paralelas con índice. El marcador dentro de un string NO debe romper el
/// parseo del JSON (es contenido, no sintaxis).
#[test]
fn parser_handles_marker_inside_json_argument() {
    // El texto `</tool_call>` es parte del argumento (contenido de un fichero).
    let with_marker =
        r#"{"name": "write_file", "arguments": {"path": "a.html", "content": "</tool_call>"}}"#;
    let calls = parse_tool_calls_from_text(with_marker);
    assert_eq!(
        calls.len(),
        1,
        "un marcador dentro del argumento no debe romper el parseo: {calls:?}"
    );
    let args = calls[0].get("arguments").cloned().unwrap_or_default();
    assert_eq!(
        args.get("content").and_then(|v| v.as_str()),
        Some("</tool_call>"),
        "el argumento debe conservarse íntegro"
    );

    // También con la etiqueta de apertura y un JSON anidado.
    let nested = r#"{"name": "write_file", "arguments": {"path": "b.md", "content": "usa <tool_call> así"}}"#;
    assert_eq!(parse_tool_calls_from_text(nested).len(), 1);
}

/// Modo de fallo de #18659: el marcador **termina** la llamada antes de tiempo y
/// el resto del argumento se filtra a `content`. En LAI el marcador dentro de
/// un string es contenido, así que el argumento NO debe truncarse.
#[test]
fn marker_does_not_truncate_argument() {
    // Argumento con `</tool_call>` EN MEDIO; si el parser lo tratase como
    // terminador, `parte_b` se perdería.
    let payload = "{\"name\": \"write_file\", \"arguments\": {\"path\": \"a.py\", \"content\": \"parte_a </tool_call> parte_b\"}}";
    let calls = parse_tool_calls_from_text(payload);
    assert_eq!(calls.len(), 1, "debe haber una llamada: {calls:?}");
    let content = calls[0]["arguments"]["content"].as_str().unwrap();
    assert!(
        content.contains("parte_a") && content.contains("parte_b"),
        "el marcador no debe truncar el argumento: {content:?}"
    );

    // Caso con etiquetas reales alrededor y marcador dentro del argumento:
    // el bloque exterior sí delimita, pero el interno es contenido.
    let tagged = "<tool_call>\n{\"name\": \"write_file\", \"arguments\": {\"path\": \"b.py\", \"content\": \"x</tool_call>y\"}}\n</tool_call>";
    let calls = parse_tool_calls_from_text(tagged);
    assert!(
        !calls.is_empty(),
        "debe parsear la llamada exterior: {calls:?}"
    );
    let c = calls[0]["arguments"]["content"].as_str().unwrap_or("");
    assert!(
        c.contains("x") && c.contains("y"),
        "el marcador interno no debe cortar el contenido: {c:?}"
    );
}

/// Múltiples llamadas en paralelo en el mismo texto: no debe concatenarse ni
/// perderse ninguna (modo de fallo documentado: índices reutilizados hacen que
/// los nombres se concatenen y el dispatch falle con "Unknown tool").
#[test]
fn parallel_calls_are_not_concatenated_or_merged() {
    let two = "{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.py\"}}\n\
               {\"name\": \"bash\", \"arguments\": {\"command\": \"ls\"}}";
    let calls = parse_tool_calls_from_text(two);
    assert_eq!(
        calls.len(),
        2,
        "dos llamadas deben seguir siendo dos: {calls:?}"
    );
    assert_eq!(calls[0]["tool"], "read_file");
    assert_eq!(calls[1]["tool"], "bash");
    assert_eq!(calls[0]["arguments"]["path"], "a.py");
    assert_eq!(calls[1]["arguments"]["command"], "ls");

    // Cuatro llamadas: ninguna debe fusionarse.
    let four = (0..4)
        .map(|i| format!("{{\"name\": \"t{}\", \"arguments\": {{\"i\": {i}}}}}", i))
        .collect::<Vec<_>>()
        .join("\n");
    let calls = parse_tool_calls_from_text(&four);
    assert_eq!(calls.len(), 4, "cuatro llamadas: {calls:?}");
    for (i, call) in calls.iter().enumerate() {
        assert_eq!(call["tool"], format!("t{i}"), "nombre no debe concatenarse");
        assert_eq!(call["arguments"]["i"], i);
    }
}
