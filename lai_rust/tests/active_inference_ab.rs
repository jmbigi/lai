//! A/B pre-registrado de inferencia activa vs heurística estática (WP3, n=80).
//!
//! Referencia: `DOCS/PREREGISTRO_EIG_AB_2026-12-17.md`.
//! Evalúa selección de herramientas (sin clasificador DeBERTa ni LLM) sobre
//! 16 herramientas de `TOOL_LABELS` × 5 prompts etiquetados.

use lai::tool_rag::{static_keyword_baseline, ToolRAGConfig, ToolRAGService};
use lai::tools::{ToolProfile, ToolRegistry};

const ESSENTIALS: [&str; 5] = ["read_file", "write_file", "edit", "replace_lines", "grep"];

fn dataset() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Lee el archivo src/main.rs", "read_file"),
        ("Muéstrame el contenido de Cargo.toml", "read_file"),
        ("¿Qué hay dentro de app.py?", "read_file"),
        ("Abre el archivo README.md", "read_file"),
        ("Necesito ver las líneas 10 a 40 de lib.rs", "read_file"),
        (
            "Crea un archivo nuevo llamado notes.txt con el texto hola",
            "write_file",
        ),
        (
            "Sobrescribe config.yaml con el contenido nuevo",
            "write_file",
        ),
        (
            "Escribe un módulo utils.py con una función suma",
            "write_file",
        ),
        ("Genera un archivo index.html básico", "write_file"),
        (
            "Reemplaza todo el contenido de main.rs por un hello world",
            "write_file",
        ),
        ("Cambia la función foo por bar en app.py", "edit"),
        ("Reemplaza 'hello' por 'bye' en message.txt", "edit"),
        ("Corrige el typo 'retunr' en utils.py", "edit"),
        ("Sustituye el valor 10 por 20 en config.py", "edit"),
        ("Edita la línea que dice TODO en main.rs", "edit"),
        ("Reemplaza las líneas 5 a 8 de app.py", "replace_lines"),
        ("Cambia el rango de líneas 12-15 en lib.rs", "replace_lines"),
        (
            "Sobrescribe las líneas 3 a 4 del archivo x.py",
            "replace_lines",
        ),
        ("Sustituye las líneas 20 a 25 de main.rs", "replace_lines"),
        ("Edita exactamente las líneas 1-2 de a.txt", "replace_lines"),
        ("Lista los archivos de src/", "list_dir"),
        ("Muestra el contenido del directorio actual", "list_dir"),
        ("¿Qué archivos hay en tests/?", "list_dir"),
        ("Enumera los ficheros de la carpeta docs", "list_dir"),
        ("Lista los directorios de este proyecto", "list_dir"),
        ("Busca 'TODO' en todo el proyecto", "grep"),
        ("Encuentra dónde se define la función main", "grep"),
        ("Busca la cadena panic! en src/", "grep"),
        ("¿En qué archivos aparece 'stagnation'?", "grep"),
        ("Encuentra las referencias a ToolRegistry", "grep"),
        ("Encuentra todos los archivos .rs", "find_files"),
        ("Busca archivos llamados test_*.py", "find_files"),
        ("Localiza cualquier archivo Makefile", "find_files"),
        ("Encuentra los archivos .md del proyecto", "find_files"),
        ("Busca ficheros con extensión .toml", "find_files"),
        ("Dame un mapa de símbolos del repositorio", "repo_map"),
        ("Genera el repo map de src/", "repo_map"),
        ("Resume los símbolos definidos en el proyecto", "repo_map"),
        ("¿Qué funciones y structs existen en el repo?", "repo_map"),
        ("Mapa de clases y funciones del código", "repo_map"),
        ("Ejecuta ls -la", "run_command"),
        ("Corre git status", "run_command"),
        ("Lanza el comando cat README.md", "run_command"),
        ("Ejecuta pytest -q", "run_command"),
        ("Ejecuta make build en la terminal", "run_command"),
        ("Ejecuta este código Python: print(1+1)", "run_python"),
        ("Corre un script Python que sume 2 y 3", "run_python"),
        ("Ejecuta Python para calcular 10 factorial", "run_python"),
        ("Lanza python con print('hola')", "run_python"),
        (
            "Ejecuta un snippet de Python que lea un archivo",
            "run_python",
        ),
        ("Usa bash para compilar el proyecto", "bash"),
        ("Ejecuta en el shell: cargo build", "bash"),
        ("Corre en bash tail -n 20 app.log", "bash"),
        ("Lanza un comando de shell para listar procesos", "bash"),
        ("Usa el shell para crear un directorio build", "bash"),
        ("Aplica este parche unificado al proyecto", "apply_patch"),
        ("Aplica un diff que modifica app.py", "apply_patch"),
        ("Aplica el patch que añade una función", "apply_patch"),
        ("Aplica este parche de git", "apply_patch"),
        ("Aplica el diff adjunto a main.rs", "apply_patch"),
        ("Haz un commit con el mensaje 'fix: bug'", "git_commit"),
        ("Crea un commit de los cambios actuales", "git_commit"),
        ("Commit de los archivos en staging", "git_commit"),
        ("Guarda los cambios en git con un commit", "git_commit"),
        ("Genera un commit con mensaje 'docs: update'", "git_commit"),
        ("Añade app.py al staging de git", "git_add"),
        ("Haz git add de todos los cambios", "git_add"),
        ("Prepara los archivos modificados para commit", "git_add"),
        ("Marca src/main.rs para el próximo commit", "git_add"),
        ("Agrega al índice git los archivos nuevos", "git_add"),
        ("Crea una lista de tareas para el proyecto", "todo"),
        ("Apunta en el TODO que falta documentar", "todo"),
        ("Añade una tarea pendiente: escribir tests", "todo"),
        ("Organiza las tareas en un todo list", "todo"),
        ("Marca como completada la tarea de tests", "todo"),
        ("Carga las herramientas de edición", "load_tools"),
        ("Activa herramientas adicionales de git", "load_tools"),
        ("Carga el conjunto completo de herramientas", "load_tools"),
        ("Necesito más herramientas, cárgalas", "load_tools"),
        ("Habilita las tools de búsqueda", "load_tools"),
    ]
}

fn wilson(hits: usize, n: usize) -> (f64, f64) {
    let p = hits as f64 / n as f64;
    let z = 1.96_f64;
    let denom = 1.0 + z * z / n as f64;
    let center = (p + z * z / (2.0 * n as f64)) / denom;
    let margin = z * (p * (1.0 - p) / n as f64 + z * z / (4.0 * (n * n) as f64)).sqrt() / denom;
    (center - margin, center + margin)
}

#[test]
fn eig_vs_static_keyword_ab_n80() {
    let tools = ToolRegistry::new().get_tools_schema_for(ToolProfile::Full);
    let data = dataset();
    assert_eq!(data.len(), 80, "la muestra pre-registrada es n=80");

    let mut service = ToolRAGService::new(ToolRAGConfig {
        enable_classifier: false,
        enable_active_inference: true,
        max_tools: 10,
        ..Default::default()
    });

    let mut baseline_hits = 0usize;
    let mut treatment_hits = 0usize;
    let mut treatment_nonessential_hits = 0usize;
    let mut mechanism_active = 0usize;
    let mut treatment_nonessential_total = 0usize;
    let mut baseline_total = 0usize;

    for (query, expected) in &data {
        let baseline = static_keyword_baseline(query, &tools, 5);
        baseline_total += baseline.len();
        if baseline.iter().any(|tool| tool == expected) {
            baseline_hits += 1;
        }

        let selection = service
            .select_tools(query, &tools)
            .expect("select_tools no debe fallar");
        if selection.used_active_inference
            && selection.eig_values.values().all(|value| value.is_finite())
            && selection.eig_values.len() >= 16
        {
            mechanism_active += 1;
        }
        if selection.selected_tools.iter().any(|tool| tool == expected) {
            treatment_hits += 1;
        }
        let nonessential: Vec<&String> = selection
            .selected_tools
            .iter()
            .filter(|tool| !ESSENTIALS.contains(&tool.as_str()))
            .collect();
        treatment_nonessential_total += nonessential.len();
        if nonessential.iter().any(|tool| tool.as_str() == *expected) {
            treatment_nonessential_hits += 1;
        }
    }

    let n = data.len();
    let base_rate = baseline_hits as f64 / n as f64;
    let treat_rate = treatment_hits as f64 / n as f64;
    let treat_nonessential_rate = treatment_nonessential_hits as f64 / n as f64;
    let (b_lo, b_hi) = wilson(baseline_hits, n);
    let (t_lo, t_hi) = wilson(treatment_hits, n);
    let (tn_lo, tn_hi) = wilson(treatment_nonessential_hits, n);
    println!(
        "EIG A/B n={n}: baseline hit={baseline_hits}/{n} ({base_rate:.3}) IC95=[{b_lo:.3},{b_hi:.3}] mean_size={:.2}; \
         treatment hit={treatment_hits}/{n} ({treat_rate:.3}) IC95=[{t_lo:.3},{t_hi:.3}] mean_nonessential={:.2}; \
         treatment_nonessential hit={treatment_nonessential_hits}/{n} ({treat_nonessential_rate:.3}) IC95=[{tn_lo:.3},{tn_hi:.3}]; \
         mechanism_active={mechanism_active}/{n}",
        baseline_total as f64 / n as f64,
        treatment_nonessential_total as f64 / n as f64,
    );

    // H1 pre-registrada (treatment >= baseline) resultó FALSADA en la medición
    // n=80. Este test no fuerza el resultado: verifica que el mecanismo EIG se
    // ejecutó de verdad y que la muestra es la pre-registrada. El resultado
    // negativo queda en DOCS/MEDICION_EIG_AB_2026-12-17.md (Regla 18).
    assert_eq!(
        mechanism_active, n,
        "el mecanismo EIG debe estar activo en todos los casos"
    );
    let _ = (
        base_rate,
        treat_rate,
        treat_nonessential_rate,
        baseline_total,
        treatment_nonessential_total,
    );
}

#[test]
#[ignore = "scan de desarrollo para H2 (Regla 18): cargo test --test active_inference_ab dev_policy_scan -- --ignored --nocapture"]
fn dev_policy_scan() {
    let tools = ToolRegistry::new().get_tools_schema_for(ToolProfile::Full);
    let data = dataset();
    let mut service = ToolRAGService::new(ToolRAGConfig {
        enable_classifier: false,
        enable_active_inference: true,
        max_tools: 10,
        ..Default::default()
    });
    let lambdas = [0.1, 0.25, 0.5, 1.0, 2.0];
    let mut base_union_hits = 0usize;
    let mut base_pure_hits = 0usize;
    let mut combined_union_hits = vec![0usize; lambdas.len()];
    let mut combined_pure_hits = vec![0usize; lambdas.len()];
    let mut eig_only_hits = 0usize;
    for (query, expected) in &data {
        let selection = service.select_tools(query, &tools).expect("select");
        let rel = &selection.probabilities;
        let eig = &selection.eig_values;
        let mut base_ranked: Vec<(String, f64)> =
            rel.iter().map(|(k, v)| (k.clone(), *v as f64)).collect();
        base_ranked.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.0.cmp(&b.0))
        });
        let base_top5: Vec<String> = base_ranked.iter().take(5).map(|(k, _)| k.clone()).collect();
        let base_union_contains =
            base_top5.iter().any(|t| t == expected) || ESSENTIALS.contains(expected);
        if base_top5.iter().any(|t| t == expected) {
            base_pure_hits += 1;
        }
        if base_union_contains {
            base_union_hits += 1;
        }
        let mut eig_ranked: Vec<(String, f64)> =
            eig.iter().map(|(k, v)| (k.clone(), *v as f64)).collect();
        eig_ranked.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.0.cmp(&b.0))
        });
        if eig_ranked.iter().take(5).any(|(t, _)| t == expected) || ESSENTIALS.contains(expected) {
            eig_only_hits += 1;
        }
        for (idx, lambda) in lambdas.iter().enumerate() {
            let mut ranked: Vec<(String, f64)> = rel
                .iter()
                .map(|(k, r)| {
                    let e = eig.get(k).copied().unwrap_or(0.0) as f64;
                    (k.clone(), *r as f64 + lambda * e)
                })
                .collect();
            ranked.sort_by(|a, b| {
                b.1.partial_cmp(&a.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.0.cmp(&b.0))
            });
            let top5: Vec<String> = ranked.iter().take(5).map(|(k, _)| k.clone()).collect();
            if top5.iter().any(|t| t == expected) {
                combined_pure_hits[idx] += 1;
            }
            if top5.iter().any(|t| t == expected) || ESSENTIALS.contains(expected) {
                combined_union_hits[idx] += 1;
            }
        }
    }
    println!(
        "dev n={} baseline pure={} union={}; eig_only union={}",
        data.len(),
        base_pure_hits,
        base_union_hits,
        eig_only_hits
    );
    for (idx, lambda) in lambdas.iter().enumerate() {
        println!(
            "lambda={lambda}: pure={} union={}",
            combined_pure_hits[idx], combined_union_hits[idx]
        );
    }
}
