//! CLI de SWE-bench: orquesta los scripts Python de `swebench/` y lee el
//! registro append-only `swebench/data/registry.jsonl` (Regla 13).
//!
//! REQ-044. No simula resultados: cada acción ejecuta el script real y
//! propaga su código de salida. El registro se muestra tal cual está en disco.
//!
//! Scripts:
//! - `swebench/run_eval.py`  → genera predicciones con el agente local.
//! - `swebench/evaluate.py`  → evalúa predicciones en Docker.
//! - `swebench/registry.py`  → inscribe/consulta corridas (Regla 13).

use std::path::{Path, PathBuf};
use std::process::Command;

/// Opciones del subcomando `lai bench-swe`.
#[derive(Debug, Clone, Default)]
pub struct SweBenchOptions {
    pub model: String,
    pub base_url: String,
    pub quick: bool,
    pub compare: Option<String>,
    pub predict: bool,
    pub evaluate: bool,
    pub register: bool,
    pub table: bool,
    pub limit: Option<usize>,
    pub instance: Vec<String>,
    pub profile: String,
    pub context_window: Option<u32>,
    pub max_iterations: u32,
    pub dry_run: bool,
    pub python: Option<String>,
    pub run_id: Option<String>,
    pub predictions: Option<String>,
    // Andamiaje del agente (Sugerencia 1)
    pub scaffolding_version: Option<String>,
    /// Ejecutar piloto SWE con n≥30 (repitiendo el piloto varias veces)
    pub pilot_n30: bool,
    /// Número de repeticiones del piloto para alcanzar n≥30 (default: 6)
    pub pilot_reps: u32,
    /// Hardware tier para configuración automática (tier0, tier1, tier2)
    pub hardware_tier: Option<String>,
    /// Timeout por instancia en segundos
    pub timeout_secs: Option<u64>,
}

/// Localiza la raíz del repositorio (donde vive `swebench/`).
fn repo_root() -> Result<PathBuf, String> {
    if let Ok(dir) = std::env::var("LAI_REPO_ROOT") {
        let p = PathBuf::from(dir);
        if p.join("swebench").is_dir() {
            return Ok(p);
        }
    }
    let mut dir = std::env::current_dir().map_err(|e| e.to_string())?;
    loop {
        if dir.join("swebench").join("run_eval.py").is_file() {
            return Ok(dir);
        }
        if !dir.pop() {
            return Err(
                "No se encontró el directorio 'swebench/' (define LAI_REPO_ROOT)".to_string(),
            );
        }
    }
}

fn python_bin(opts: &SweBenchOptions) -> String {
    opts.python
        .clone()
        .or_else(|| std::env::var("LAI_PYTHON").ok())
        .unwrap_or_else(|| "python3".to_string())
}

fn run_python(
    root: &Path,
    script: &str,
    args: &[String],
    opts: &SweBenchOptions,
) -> Result<(), String> {
    let path = root.join("swebench").join(script);
    if !path.is_file() {
        return Err(format!("No existe el script: {}", path.display()));
    }
    let py = python_bin(opts);
    println!("▶ {} {} {}", py, path.display(), args.join(" "));
    let status = Command::new(&py)
        .arg(&path)
        .args(args)
        .current_dir(root)
        .status()
        .map_err(|e| format!("No se pudo ejecutar '{}': {}", py, e))?;
    if !status.success() {
        return Err(format!(
            "'{}' terminó con código {:?}",
            script,
            status.code()
        ));
    }
    Ok(())
}

/// Resuelve el archivo de predicciones: explícito, o derivado del modelo.
fn resolve_predictions(root: &Path, opts: &SweBenchOptions) -> Option<String> {
    if let Some(p) = &opts.predictions {
        return Some(p.clone());
    }
    let sanitized = opts.model.replace([':', '/'], "_");
    let candidate = root
        .join("swebench")
        .join("data")
        .join("predictions")
        .join(format!("{}.jsonl", sanitized));
    if candidate.is_file() {
        return Some(candidate.to_string_lossy().to_string());
    }
    None
}

fn push_flag(args: &mut Vec<String>, flag: &str, value: Option<&str>) {
    if let Some(v) = value {
        args.push(flag.to_string());
        args.push(v.to_string());
    }
}

/// Ejecuta el flujo solicitado. Devuelve `Ok(())` o un error explícito.
pub fn run(opts: SweBenchOptions) -> Result<(), String> {
    let root = repo_root()?;

    let mut did_something = false;

    // 0) Piloto SWE con n≥30 (Roadmap P1/P2 #13)
    if opts.pilot_n30 {
        did_something = true;
        run_pilot_n30(&root, &opts)?;
    }

    // 1) Predicciones (run_eval.py)
    if opts.predict {
        did_something = true;
        let mut args: Vec<String> = vec![
            "--model".into(),
            opts.model.clone(),
            "--base-url".into(),
            opts.base_url.clone(),
            "--profile".into(),
            opts.profile.clone(),
            "--max-iterations".into(),
            opts.max_iterations.to_string(),
        ];
        if let Some(cw) = opts.context_window {
            push_flag(&mut args, "--context-window", Some(&cw.to_string()));
        }
        let limit = if opts.quick { Some(10) } else { opts.limit };
        if let Some(l) = limit {
            push_flag(&mut args, "--limit", Some(&l.to_string()));
        }
        for inst in &opts.instance {
            push_flag(&mut args, "--instance", Some(inst));
        }
        run_python(&root, "run_eval.py", &args, &opts)?;
    }

    // 2) Evaluación (evaluate.py)
    if opts.evaluate {
        did_something = true;
        let mut args: Vec<String> = Vec::new();
        let predictions = resolve_predictions(&root, &opts);
        if let Some(pred) = predictions {
            push_flag(&mut args, "--predictions", Some(&pred));
        }
        if let Some(rid) = &opts.run_id {
            push_flag(&mut args, "--run-id", Some(rid));
        }
        if let Some(l) = opts.limit {
            push_flag(&mut args, "--limit", Some(&l.to_string()));
        }
        for inst in &opts.instance {
            push_flag(&mut args, "--instance", Some(inst));
        }
        if opts.dry_run {
            args.push("--dry-run".into());
        }
        run_python(&root, "evaluate.py", &args, &opts)?;
    }

    // 3) Registro (registry.py --register)
    if opts.register {
        did_something = true;
        let run_id = opts
            .run_id
            .clone()
            .ok_or_else(|| "--register requiere --run-id".to_string())?;
        let mut args: Vec<String> = vec!["--register".into(), run_id];
        push_flag(
            &mut args,
            "--context",
            opts.context_window.map(|c| c.to_string()).as_deref(),
        );
        args.push("--max-iterations".into());
        args.push(opts.max_iterations.to_string());
        push_flag(&mut args, "--profile", Some(&opts.profile));
        push_flag(
            &mut args,
            "--scaffolding-version",
            opts.scaffolding_version.as_deref(),
        );
        run_python(&root, "registry.py", &args, &opts)?;
    }

    // 4) Tabla histórica (registry.py --table) — por defecto si no hay acción.
    if opts.table || !did_something {
        let args = vec!["--table".to_string()];
        run_python(&root, "registry.py", &args, &opts)?;
    }

    // 5) Comparación contra un reporte previo (opcional).
    if let Some(compare_file) = &opts.compare {
        print_comparison(&root, compare_file, &opts.model)?;
    }

    Ok(())
}

/// Compara el último `report.json` registrado con un archivo de referencia.
fn print_comparison(root: &Path, reference: &str, model: &str) -> Result<(), String> {
    let ref_path = Path::new(reference);
    if !ref_path.is_file() {
        return Err(format!(
            "Archivo de referencia no encontrado: {}",
            ref_path.display()
        ));
    }
    println!("📊 Comparación con referencia: {}", ref_path.display());

    // Localizar el reporte más reciente del modelo bajo
    // swebench/data/evaluation/*/report.json. Se prefiere un run_id que
    // contenga el modelo; si no hay, se usa el más reciente.
    let eval_dir = root.join("swebench").join("data").join("evaluation");
    let latest = latest_report_for(&eval_dir, model).or_else(|| latest_report(&eval_dir));
    match latest {
        Some(report) => {
            println!("   Reporte actual: {}", report.display());
            let current = read_report_summary(&report)?;
            let base = read_report_summary(ref_path)?;
            print_delta(&base, &current);
        }
        None => {
            println!("   No hay reportes en {}", eval_dir.display());
            println!("   Ejecuta primero `lai bench-swe --evaluate --run-id <id>`.");
        }
    }
    Ok(())
}

fn latest_report(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path().join("report.json");
        if let Ok(meta) = std::fs::metadata(&path) {
            if let Ok(modified) = meta.modified() {
                if best.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
                    best = Some((modified, path));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Reporte más reciente cuyo nombre de directorio contiene `model`.
fn latest_report_for(dir: &Path, model: &str) -> Option<PathBuf> {
    let needle = model.replace([':', '/'], "_");
    let needle_alt = model.replace([':', '/'], "-");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.contains(&needle) && !name.contains(&needle_alt) && !name.contains(model) {
            continue;
        }
        let path = entry.path().join("report.json");
        if let Ok(meta) = std::fs::metadata(&path) {
            if let Ok(modified) = meta.modified() {
                if best.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
                    best = Some((modified, path));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Ejecuta el piloto SWE n≥30 veces (Roadmap P1/P2 #13).
///
/// Repite el piloto `opts.pilot_reps` veces (default 6) para alcanzar n≥30.
/// Configura automáticamente según el hardware tier (tier0, tier1, tier2).
fn run_pilot_n30(root: &Path, opts: &SweBenchOptions) -> Result<(), String> {
    let reps = if opts.pilot_reps == 0 {
        6
    } else {
        opts.pilot_reps
    };
    let tier = opts.hardware_tier.as_deref().unwrap_or("tier1");
    let timeout = opts.timeout_secs.unwrap_or(match tier {
        "tier0" => 1200, // 20 min para tier0 (4-6 GB RAM)
        "tier1" => 1800, // 30 min para tier1 (8-12 GB RAM)
        "tier2" => 2700, // 45 min para tier2 (16+ GB RAM)
        _ => 1800,
    });
    let max_iter = opts.max_iterations;

    // Configuración por tier
    let (model_for_tier, max_iter_for_tier) = match tier {
        "tier0" => (opts.model.clone(), max_iter.min(6)), // modelo más pequeño, menos iteraciones
        "tier1" => (opts.model.clone(), max_iter),
        "tier2" => (opts.model.clone(), max_iter),
        _ => (opts.model.clone(), max_iter),
    };

    println!("🚀 Iniciando piloto SWE n≥30 (Roadmap P1/P2 #13)");
    println!("   Repeticiones: {}", reps);
    println!(
        "   Hardware tier: {} (timeout: {}s, max_iter: {})",
        tier, timeout, max_iter_for_tier
    );
    println!("   Modelo: {}", model_for_tier);

    // Verificar binario
    let bin_path = root.join("swebench").join("bin").join("lai");
    if !bin_path.is_file() {
        return Err(
            "Binario SWE no encontrado: ejecuta ./swebench/build_lai_for_swebench.sh".to_string(),
        );
    }

    let _python = python_bin(opts);
    let mut all_run_ids = Vec::new();

    for rep in 1..=reps {
        let run_id = format!(
            "pilot-n30-{}-{}-rep{}",
            tier,
            chrono::Utc::now().format("%Y%m%d-%H%M%S"),
            rep
        );
        println!("\n=== Repetición {}/{} (run_id: {}) ===", rep, reps, run_id);

        // 1) Predicciones
        let mut args = vec![
            "--model".to_string(),
            model_for_tier.clone(),
            "--base-url".to_string(),
            opts.base_url.clone(),
            "--profile".to_string(),
            opts.profile.clone(),
            "--max-iterations".to_string(),
            max_iter_for_tier.to_string(),
            "--timeout".to_string(),
            timeout.to_string(),
            "--keep-going".to_string(),
            "--force".to_string(),
        ];
        if let Some(cw) = opts.context_window {
            args.push("--context-window".to_string());
            args.push(cw.to_string());
        }
        run_python(root, "run_eval.py", &args, opts)?;

        // 2) Evaluación
        let sanitized = model_for_tier.replace([':', '/'], "_");
        let predictions = root
            .join("swebench")
            .join("data")
            .join("predictions")
            .join(format!("{}.jsonl", sanitized));
        let mut eval_args = vec![
            "--predictions".to_string(),
            predictions.to_string_lossy().to_string(),
        ];
        eval_args.push("--run-id".to_string());
        eval_args.push(run_id.clone());
        eval_args.push("--force".to_string());
        run_python(root, "evaluate.py", &eval_args, opts)?;

        // 3) Registro
        let mut reg_args = vec!["--register".to_string(), run_id.clone()];
        reg_args.push("--max-iterations".to_string());
        reg_args.push(max_iter_for_tier.to_string());
        reg_args.push("--profile".to_string());
        reg_args.push(opts.profile.clone());
        run_python(root, "registry.py", &reg_args, opts)?;

        all_run_ids.push(run_id);
    }

    // Resumen final
    println!("\n=== Resumen Piloto n≥30 ===");
    println!("Total run_ids registrados: {}", all_run_ids.len());
    for id in &all_run_ids {
        println!("  - {}", id);
    }
    println!("\nPara ver el registro histórico:");
    println!("  $ lai bench-swe --table");
    println!("Para estimación SWE (Regla 12):");
    println!("  $ python swebench/estimate.py --run-id <run_id> --extrapolate");

    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct ReportSummary {
    attempted: u64,
    resolved: u64,
}

fn read_report_summary(path: &Path) -> Result<ReportSummary, String> {
    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    // Formato del harness: {"summary": {"instances", "resolved", ...}, "run": ...}
    let summary = v.get("summary").unwrap_or(&v);
    let attempted = summary
        .get("instances")
        .or_else(|| summary.get("attempted"))
        .or_else(|| summary.get("total"))
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let resolved = summary
        .get("resolved")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    Ok(ReportSummary {
        attempted,
        resolved,
    })
}

fn print_delta(base: &ReportSummary, current: &ReportSummary) {
    let rate = |s: &ReportSummary| {
        if s.attempted == 0 {
            0.0
        } else {
            s.resolved as f64 / s.attempted as f64 * 100.0
        }
    };
    println!(
        "   Referencia: {}/{} ({:.1}%)",
        base.resolved,
        base.attempted,
        rate(base)
    );
    println!(
        "   Actual:     {}/{} ({:.1}%)",
        current.resolved,
        current.attempted,
        rate(current)
    );
    println!(
        "   Delta:      {:+.1} puntos porcentuales",
        rate(current) - rate(base)
    );
    if current.attempted < 30 {
        println!("   ⚠ PRELIMINAR: n = {} < 30 (Regla 12)", current.attempted);
    } else {
        println!(
            "   n = {} (reportable); comparar con IC, no solo con el punto",
            current.attempted
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_flag_skips_none() {
        let mut args = Vec::new();
        push_flag(&mut args, "--limit", None);
        assert!(args.is_empty());
        push_flag(&mut args, "--limit", Some("5"));
        assert_eq!(args, vec!["--limit", "5"]);
    }

    #[test]
    fn read_report_summary_reads_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("report.json");
        std::fs::write(
            &path,
            r#"{"summary":{"instances":10,"resolved":2},"run":{}}"#,
        )
        .unwrap();
        let s = read_report_summary(&path).unwrap();
        assert_eq!(s.attempted, 10);
        assert_eq!(s.resolved, 2);
    }

    #[test]
    fn read_report_summary_flat_format() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("report.json");
        std::fs::write(&path, r#"{"attempted":5,"resolved":1}"#).unwrap();
        let s = read_report_summary(&path).unwrap();
        assert_eq!(s.attempted, 5);
        assert_eq!(s.resolved, 1);
    }

    #[test]
    fn latest_report_picks_most_recent() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("run-a");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::write(a.join("report.json"), "{}").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let b = dir.path().join("run-b");
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("report.json"), "{}").unwrap();
        let latest = latest_report(dir.path()).unwrap();
        assert!(latest.starts_with(&b));
    }
}
