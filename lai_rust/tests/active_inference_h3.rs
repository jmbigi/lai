//! Confirmación/validación H3: cobertura de las 27 herramientas en selección
//! EIG (holdout nuevo n=27×4=108, no usado en H2).
//!
//! Referencia: `DOCS/PREREGISTRO_EIG_H3_27TOOLS_2026-12-19.md` (Regla 18).
//! Las consultas son sintéticas ES/EN; el límite «consultas reales» sigue
//! abierto y se declara en la medición.

use lai::tool_rag::{static_keyword_baseline, ToolRAGConfig, ToolRAGService, TOOL_LABELS};
use lai::tools::{ToolProfile, ToolRegistry};

const ESSENTIALS: [&str; 5] = ["read_file", "write_file", "edit", "replace_lines", "grep"];
const NEW_TOOLS: [&str; 11] = [
    "git_status",
    "git_diff",
    "git_rollback",
    "git_undo",
    "git_worktree_add",
    "git_worktree_list",
    "git_worktree_remove",
    "git_blame",
    "session_fork",
    "web_search",
    "web_fetch",
];

fn holdout_dataset_h3() -> Vec<(&'static str, &'static str)> {
    vec![
        // read_file
        ("Revisa el contenido de config.yaml", "read_file"),
        ("Muestra las líneas del archivo README.md", "read_file"),
        ("Inspecciona el archivo src/app.py", "read_file"),
        ("Abre el fichero docs/notas.txt", "read_file"),
        // write_file
        ("Escribe el archivo informe.md con el resumen", "write_file"),
        ("Crea un nuevo archivo datos.csv", "write_file"),
        ("Genera el archivo utils.py con una función", "write_file"),
        (
            "Necesito escribir salida.txt con el resultado",
            "write_file",
        ),
        // edit
        ("Edita la función login en auth.py", "edit"),
        ("Cambia el mensaje de error en server.py", "edit"),
        ("Modifica el valor de TIMEOUT en config.py", "edit"),
        ("Corrige la errata en README.md", "edit"),
        // replace_lines
        ("Reemplaza las líneas 5 a 8 de main.rs", "replace_lines"),
        ("Cambia el rango de líneas 12-15 en app.py", "replace_lines"),
        ("Sustituye la línea 3 de notes.txt", "replace_lines"),
        (
            "Reemplaza el bloque de líneas 20-22 en datos.csv",
            "replace_lines",
        ),
        // grep
        ("Busca el patrón TODO en el repositorio", "grep"),
        ("Encuentra las coincidencias de parse_token", "grep"),
        ("Localiza el texto deprecated en los archivos", "grep"),
        ("¿Dónde aparece la variable retries?", "grep"),
        // find_files
        ("Encuentra los archivos con extensión .yaml", "find_files"),
        ("Localiza archivos llamados test_*.py", "find_files"),
        ("Busca por nombre los Dockerfiles", "find_files"),
        (
            "Encuentra ficheros cuyo nombre contenga config",
            "find_files",
        ),
        // list_dir
        ("Muestra el contenido del directorio docs", "list_dir"),
        ("Lista los elementos de la carpeta tests", "list_dir"),
        ("¿Qué hay en el directorio migrations?", "list_dir"),
        ("Muestra las carpetas del directorio src", "list_dir"),
        // repo_map
        ("Muéstrame el mapa de símbolos del repositorio", "repo_map"),
        ("Genera el mapa de símbolos del proyecto", "repo_map"),
        ("Dame la estructura de módulos y símbolos", "repo_map"),
        ("Lista los símbolos definidos en el repositorio", "repo_map"),
        // run_command
        (
            "Ejecutar el comando pytest tests/test_api.py",
            "run_command",
        ),
        ("Corre cargo test en la terminal", "run_command"),
        ("Lanzar npm build en el proyecto", "run_command"),
        ("Ejecutar el test de integración", "run_command"),
        // run_python
        ("Ejecutar python con el código print(2+2)", "run_python"),
        ("Correr un script de Python que sume números", "run_python"),
        ("Usar python para calcular el factorial", "run_python"),
        ("Lanzar código Python que imprima hola", "run_python"),
        // bash
        ("En bash ejecutar ls -la", "bash"),
        ("Usar la shell para borrar procesos", "bash"),
        ("En la terminal ejecutar un script de shell", "bash"),
        ("Usar bash para ejecutar el comando date", "bash"),
        // apply_patch
        ("Aplicar el parche unificado a server.py", "apply_patch"),
        ("Aplicar este diff de git al proyecto", "apply_patch"),
        ("Aplicar el parche con apply_patch", "apply_patch"),
        ("Aplicar el cambio como parche en README.md", "apply_patch"),
        // git_add
        ("Agregar main.rs al área de staging", "git_add"),
        ("Ejecutar git add de los cambios", "git_add"),
        ("Preparar el índice con git add", "git_add"),
        ("Agregar al stage el archivo nuevo", "git_add"),
        // git_commit
        ("Crear un commit con el mensaje fix", "git_commit"),
        (
            "Ejecutar git commit de lo que está en staging",
            "git_commit",
        ),
        ("Guardar los cambios en git con un commit", "git_commit"),
        ("Confirmar los cambios con git commit", "git_commit"),
        // todo
        ("Añadir una tarea pendiente a la lista", "todo"),
        ("Crear un checklist de pasos", "todo"),
        ("Marcar la tarea número dos como hecha", "todo"),
        ("Organizar el plan de tareas del sprint", "todo"),
        // load_tools
        ("Cargar las herramientas de búsqueda", "load_tools"),
        ("Habilitar más herramientas para el agente", "load_tools"),
        ("Necesitar cargar herramientas adicionales", "load_tools"),
        ("Descubrir las tools disponibles", "load_tools"),
        // git_status
        ("Mostrar el estado de git", "git_status"),
        ("Ejecutar git status para ver los cambios", "git_status"),
        ("¿Cuál es el git status actual?", "git_status"),
        (
            "Dime los archivos modificados según git status",
            "git_status",
        ),
        // git_diff
        ("Mostrar el git diff de los cambios", "git_diff"),
        ("Enseñar las diferencias del último diff", "git_diff"),
        ("Ejecutar el diff de git para comparar cambios", "git_diff"),
        ("Comparar los cambios con git diff", "git_diff"),
        // git_rollback
        ("Hacer git rollback de los cambios", "git_rollback"),
        (
            "Revertir los cambios locales con git rollback",
            "git_rollback",
        ),
        (
            "Restaurar el estado anterior con git rollback",
            "git_rollback",
        ),
        ("Volver atrás con git rollback", "git_rollback"),
        // git_undo
        ("Deshacer el último commit con git undo", "git_undo"),
        ("Revertir el último cambio con git undo", "git_undo"),
        ("Usar git undo para volver atrás", "git_undo"),
        (
            "Quiero deshacer el commit anterior con git undo",
            "git_undo",
        ),
        // git_worktree_add
        (
            "Añadir un git worktree para la rama feature",
            "git_worktree_add",
        ),
        ("Crear un worktree nuevo para la rama", "git_worktree_add"),
        ("Usar git worktree add para otra rama", "git_worktree_add"),
        (
            "Agregar un árbol de trabajo con git worktree",
            "git_worktree_add",
        ),
        // git_worktree_list
        (
            "git worktree list muestra los worktrees",
            "git_worktree_list",
        ),
        (
            "Listar worktrees con git worktree list",
            "git_worktree_list",
        ),
        (
            "¿Qué worktrees hay creados en git worktree?",
            "git_worktree_list",
        ),
        (
            "Muestra los árboles de trabajo con git worktree list",
            "git_worktree_list",
        ),
        // git_worktree_remove
        (
            "Eliminar el worktree antiguo con git",
            "git_worktree_remove",
        ),
        ("Borrar el worktree temporal", "git_worktree_remove"),
        (
            "Quitar el worktree feature con git worktree",
            "git_worktree_remove",
        ),
        (
            "Usar git worktree remove para limpiar",
            "git_worktree_remove",
        ),
        // git_blame
        ("Mostrar el git blame de la línea 42", "git_blame"),
        ("¿Quién escribió esta línea según git blame?", "git_blame"),
        ("Ejecutar git blame sobre parser.py", "git_blame"),
        ("Dime el autor del cambio con git blame", "git_blame"),
        // session_fork
        ("Crear un fork de la sesión actual", "session_fork"),
        ("Bifurcar la sesión para probar otra idea", "session_fork"),
        ("Clonar la sesión en una nueva rama", "session_fork"),
        ("Usar session fork para bifurcar la sesión", "session_fork"),
        // web_search
        ("Buscar en la web la documentación de pytest", "web_search"),
        ("Hacer una búsqueda web sobre Rust", "web_search"),
        ("Web search de las novedades de Python", "web_search"),
        (
            "Realizar una búsqueda online en web de OpenTelemetry",
            "web_search",
        ),
        // web_fetch
        ("Descargar la página web https://example.com", "web_fetch"),
        ("Obtener el contenido de la URL web indicada", "web_fetch"),
        ("Hacer fetch de ese enlace web", "web_fetch"),
        ("Recuperar la página web para leerla", "web_fetch"),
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
fn eig_h3_all_27_tools_holdout_n108() {
    let tools = ToolRegistry::new().get_tools_schema_for(ToolProfile::Full);
    assert_eq!(tools.len(), 27, "registro completo");
    assert_eq!(TOOL_LABELS.len(), 27, "H3a: 27 etiquetas EIG");
    let data = holdout_dataset_h3();
    assert_eq!(data.len(), 108, "H3f: holdout 27×4=108");
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (_, expected) in &data {
        *counts.entry(*expected).or_insert(0) += 1;
    }
    for tool in &tools {
        assert_eq!(
            counts.get(tool.name.as_str()).copied().unwrap_or(0),
            4,
            "H3a: {} debe tener 4 consultas",
            tool.name
        );
    }
    assert_eq!(counts.len(), 27);

    let mut service = ToolRAGService::new(ToolRAGConfig {
        enable_classifier: false,
        enable_active_inference: true,
        max_tools: 10,
        ..Default::default()
    });
    let mut base_hits = 0usize;
    let mut treat_hits = 0usize;
    let mut base_size = 0usize;
    let mut treat_size = 0usize;
    let mut mechanism_active = 0usize;
    let mut base_new = 0usize;
    let mut treat_new = 0usize;
    let mut new_prompts = 0usize;

    for (query, expected) in &data {
        let selection = service
            .select_tools(query, &tools)
            .expect("select_tools no debe fallar");
        if selection.used_active_inference
            && selection.eig_values.len() == 27
            && selection.eig_values.values().all(|v| v.is_finite())
        {
            mechanism_active += 1;
        }
        let mut baseline_set = static_keyword_baseline(query, &tools, 5);
        for essential in ESSENTIALS {
            if !baseline_set.iter().any(|t| t == essential) {
                baseline_set.push(essential.to_string());
            }
        }
        let base_hit = baseline_set.iter().any(|t| t == expected);
        let treat_hit = selection.selected_tools.iter().any(|t| t == expected);
        if base_hit {
            base_hits += 1;
        }
        if treat_hit {
            treat_hits += 1;
        }
        base_size += baseline_set.len();
        treat_size += selection.selected_tools.len();
        if NEW_TOOLS.contains(expected) {
            new_prompts += 1;
            if base_hit {
                base_new += 1;
            }
            if treat_hit {
                treat_new += 1;
            }
        }
        if !treat_hit {
            println!(
                "MISS treat {}: selected={:?}",
                expected, selection.selected_tools
            );
        }
    }

    let n = data.len();
    let base_rate = base_hits as f64 / n as f64;
    let treat_rate = treat_hits as f64 / n as f64;
    let (b_lo, b_hi) = wilson(base_hits, n);
    let (t_lo, t_hi) = wilson(treat_hits, n);
    let base_mean = base_size as f64 / n as f64;
    let treat_mean = treat_size as f64 / n as f64;
    let base_new_rate = base_new as f64 / new_prompts as f64;
    let treat_new_rate = treat_new as f64 / new_prompts as f64;
    let (bn_lo, bn_hi) = wilson(base_new, new_prompts);
    let (tn_lo, tn_hi) = wilson(treat_new, new_prompts);
    println!(
        "EIG H3 holdout n={n} (27 tools): baseline hit={base_hits}/{n} ({base_rate:.3}) IC95=[{b_lo:.3},{b_hi:.3}] mean_size={base_mean:.2}; \
         treatment hit={treat_hits}/{n} ({treat_rate:.3}) IC95=[{t_lo:.3},{t_hi:.3}] mean_size={treat_mean:.2}; \
         mechanism_active={mechanism_active}/{n}"
    );
    println!(
        "EIG H3 subset 11 new tools n={new_prompts}: baseline={base_new}/{new_prompts} ({base_new_rate:.3}) IC95=[{bn_lo:.3},{bn_hi:.3}]; \
         treatment={treat_new}/{new_prompts} ({treat_new_rate:.3}) IC95=[{tn_lo:.3},{tn_hi:.3}]"
    );

    assert_eq!(
        mechanism_active, n,
        "H3a: mecanismo EIG activo 27/27 en 108/108"
    );
    assert!(
        treat_rate >= base_rate,
        "H3b falsada: tratamiento {treat_rate:.3} < baseline {base_rate:.3}"
    );
    assert!(
        treat_rate >= 0.85,
        "H3b: tratamiento {treat_rate:.3} < 0,85"
    );
    assert!(
        treat_mean <= base_mean + 0.5,
        "H3c: tratamiento infla el conjunto ({treat_mean:.2} vs {base_mean:.2})"
    );
    assert!(
        treat_new_rate >= base_new_rate && treat_new_rate >= 0.80,
        "H3d falsada: subset nuevas baseline={base_new_rate:.3} treatment={treat_new_rate:.3}"
    );
    assert_eq!(new_prompts, 44, "H3f: 11 nuevas × 4 consultas");
}
