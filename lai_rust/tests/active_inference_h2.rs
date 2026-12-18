//! Confirmación holdout de H2: política EIG top-5 por utilidad (n=80 nuevos).
//!
//! Referencia: `DOCS/PREREGISTRO_EIG_H2_2026-12-17.md`.
//! Los 80 prompts son distintos de la muestra de desarrollo `active_inference_ab`.

use lai::tool_rag::{ToolRAGConfig, ToolRAGService};
use lai::tools::{ToolProfile, ToolRegistry};

const ESSENTIALS: [&str; 5] = ["read_file", "write_file", "edit", "replace_lines", "grep"];

fn holdout_dataset() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Muestra el contenido de src/config.py", "read_file"),
        ("Quiero ver las primeras líneas de main.rs", "read_file"),
        ("Abre package.json y enséñame lo que tiene", "read_file"),
        ("Lee el fichero docs/guia.md completo", "read_file"),
        ("Dame el texto de utils.ts entre líneas", "read_file"),
        (
            "Crea un archivo llamado saludo.txt que diga hola",
            "write_file",
        ),
        ("Genera scripts/run.sh con un script básico", "write_file"),
        (
            "Necesito un nuevo archivo data.json con una lista vacía",
            "write_file",
        ),
        ("Escribe notes.md con un resumen del proyecto", "write_file"),
        (
            "Crea styles.css con el cuerpo en color blanco",
            "write_file",
        ),
        ("En app.py, cambia el mensaje 'hola' por 'adiós'", "edit"),
        ("Modifica la variable MAX en settings.py de 5 a 10", "edit"),
        ("Reemplaza la palabra old por new en template.html", "edit"),
        ("Corrige la errata en README.md: teh por the", "edit"),
        (
            "Actualiza la función parse en parser.py para llamar a parse_v2",
            "edit",
        ),
        ("Sustituye las líneas 10-12 de server.py", "replace_lines"),
        (
            "Reemplaza el rango de líneas 4 a 7 en config.rs",
            "replace_lines",
        ),
        (
            "Cambia las líneas 2 a 3 del archivo notas.txt",
            "replace_lines",
        ),
        (
            "Sobrescribe exactamente las líneas 20-25 de datos.csv",
            "replace_lines",
        ),
        (
            "Edita el bloque de líneas 15 a 18 en main.go",
            "replace_lines",
        ),
        ("Muestra los archivos dentro de src/utils", "list_dir"),
        ("¿Qué hay en la carpeta migrations?", "list_dir"),
        ("Lista el contenido de tests", "list_dir"),
        ("Enumera los archivos del directorio raíz", "list_dir"),
        ("Qué archivos y carpetas están en docs", "list_dir"),
        ("Busca la función connect en todo el código", "grep"),
        ("Encuentra dónde aparece el texto deprecated", "grep"),
        (
            "Busca coincidencias de 'panic!' en los archivos Rust",
            "grep",
        ),
        ("¿Dónde se usa la variable API_KEY?", "grep"),
        ("Localiza las referencias a init_logger", "grep"),
        (
            "Encuentra todos los ficheros con extensión .json",
            "find_files",
        ),
        ("Localiza archivos llamados test_*.rs", "find_files"),
        ("Busca por nombre cualquier Dockerfile", "find_files"),
        ("Encuentra los archivos .yaml del repositorio", "find_files"),
        ("Dame la lista de ficheros llamados Makefile", "find_files"),
        ("Muéstrame el mapa de símbolos del proyecto", "repo_map"),
        ("Genera un repositorio de símbolos para src/", "repo_map"),
        ("Dime qué clases y funciones hay definidas", "repo_map"),
        ("Necesito el symbol map de este código", "repo_map"),
        ("Resume la estructura de funciones del proyecto", "repo_map"),
        ("Ejecuta el comando npm install", "run_command"),
        ("Corre cargo build en la terminal", "run_command"),
        ("Lanza pytest tests/test_api.py", "run_command"),
        ("Ejecuta git log -n 5", "run_command"),
        ("Ejecuta el comando echo hola", "run_command"),
        ("Ejecuta este script de Python que imprima 42", "run_python"),
        ("Corre código Python para sumar dos números", "run_python"),
        ("Usa python para crear una lista ordenada", "run_python"),
        ("Lanza un programa Python que cuente palabras", "run_python"),
        ("Ejecuta Python: print('hi')", "run_python"),
        ("En bash ejecuta ls -la", "bash"),
        ("Usa el shell para borrar el archivo temp.log", "bash"),
        ("Corre un comando bash que muestre la fecha", "bash"),
        ("En la terminal ejecuta grep foo bar.txt", "bash"),
        ("Usa bash para crear un directorio llamado out", "bash"),
        ("Aplica el parche unificado que te paso", "apply_patch"),
        ("Aplica este diff sobre server.py", "apply_patch"),
        ("Aplica el patch de git al proyecto", "apply_patch"),
        ("Usa el parche para modificar README.md", "apply_patch"),
        ("Aplica los cambios del diff adjunto", "apply_patch"),
        ("Agrega utils.py al área de staging", "git_add"),
        ("Haz git add de los archivos cambiados", "git_add"),
        ("Prepara el índice con todos los archivos", "git_add"),
        ("Añade al stage el nuevo archivo main.rs", "git_add"),
        (
            "Marca los cambios para el próximo commit con git add",
            "git_add",
        ),
        ("Crea un commit con el mensaje 'feat: tests'", "git_commit"),
        ("Haz un commit de lo que está en staging", "git_commit"),
        ("Guarda los cambios en git con un commit", "git_commit"),
        ("Realiza un commit con los cambios actuales", "git_commit"),
        (
            "Ejecuta git commit con el mensaje 'fix: error'",
            "git_commit",
        ),
        ("Añade una tarea a la lista de pendientes", "todo"),
        ("Crea una lista de tareas para el sprint", "todo"),
        ("Marca la tarea número 2 como hecha", "todo"),
        ("Apunta en el todo que hay que revisar docs", "todo"),
        ("Organiza el checklist de tareas del proyecto", "todo"),
        (
            "Carga las herramientas de edición adicionales",
            "load_tools",
        ),
        ("Necesito cargar más herramientas de git", "load_tools"),
        ("Habilita el conjunto completo de tools", "load_tools"),
        ("Carga nuevas herramientas para el agente", "load_tools"),
        ("Quiero cargar las tools de búsqueda", "load_tools"),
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
fn eig_h2_topk_utility_holdout_n80() {
    let tools = ToolRegistry::new().get_tools_schema_for(ToolProfile::Full);
    let data = holdout_dataset();
    assert_eq!(data.len(), 80, "holdout pre-registrado n=80");

    let mut service = ToolRAGService::new(ToolRAGConfig {
        enable_classifier: false,
        enable_active_inference: true,
        max_tools: 10,
        ..Default::default()
    });

    let mut baseline_hits = 0usize;
    let mut treatment_hits = 0usize;
    let mut baseline_size = 0usize;
    let mut treatment_size = 0usize;
    let mut mechanism_active = 0usize;

    for (query, expected) in &data {
        let selection = service
            .select_tools(query, &tools)
            .expect("select_tools no debe fallar");
        if selection.used_active_inference
            && selection.eig_values.len() >= 16
            && selection.eig_values.values().all(|v| v.is_finite())
        {
            mechanism_active += 1;
        }
        // Baseline estático: top-5 por relevancia léxica (probabilities) sobre
        // las mismas 16 herramientas, unido con las esenciales.
        let mut ranked: Vec<(String, f64)> = selection
            .probabilities
            .iter()
            .map(|(tool, rel)| (tool.clone(), *rel as f64))
            .collect();
        ranked.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });
        let mut baseline_set: Vec<String> =
            ranked.into_iter().take(5).map(|(tool, _)| tool).collect();
        for essential in ESSENTIALS {
            if !baseline_set.iter().any(|t| t == essential) {
                baseline_set.push(essential.to_string());
            }
        }
        if baseline_set.iter().any(|t| t == expected) {
            baseline_hits += 1;
        }
        baseline_size += baseline_set.len();

        if selection.selected_tools.iter().any(|t| t == expected) {
            treatment_hits += 1;
        }
        treatment_size += selection.selected_tools.len();
    }

    let n = data.len();
    let base_rate = baseline_hits as f64 / n as f64;
    let treat_rate = treatment_hits as f64 / n as f64;
    let (b_lo, b_hi) = wilson(baseline_hits, n);
    let (t_lo, t_hi) = wilson(treatment_hits, n);
    let base_mean = baseline_size as f64 / n as f64;
    let treat_mean = treatment_size as f64 / n as f64;
    println!(
        "EIG H2 holdout n={n}: baseline hit={baseline_hits}/{n} ({base_rate:.3}) IC95=[{b_lo:.3},{b_hi:.3}] mean_size={base_mean:.2}; \
         treatment hit={treatment_hits}/{n} ({treat_rate:.3}) IC95=[{t_lo:.3},{t_hi:.3}] mean_size={treat_mean:.2}; \
         mechanism_active={mechanism_active}/{n}"
    );

    assert_eq!(mechanism_active, n, "mecanismo EIG activo en 80/80");
    assert!(
        treat_rate >= base_rate,
        "H2 falsada: tratamiento {treat_rate:.3} < baseline {base_rate:.3}"
    );
    assert!(
        treat_mean <= base_mean + 0.5,
        "H2: el tratamiento infla el conjunto ({treat_mean:.2} vs {base_mean:.2})"
    );
}
