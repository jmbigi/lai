//! Tests que mutan el directorio de trabajo del proceso.
//!
//! `std::env::set_current_dir` es estado global: si estos tests conviven con la
//! suite de la librería, otros tests observan un cwd temporal (o ya borrado) y
//! fallan con ENOENT de forma intermitente. Viven en su propio binario de
//! integración (proceso separado) y se serializan entre sí con [`CWD_LOCK`].
//!
//! Regla 15: siguen siendo tests reales con aserciones observables (dry-run no
//! escribe archivos; el plan no pasa a `Executing`).

use lai::commands::{cmd_auto, cmd_plan, AutoOptions};
use lai::planner::{Plan, PlanCommands, PlanStatus, PlanStep, VerificationScope};

/// `set_current_dir` es global al proceso: serializa los tests de este binario.
/// Se usa el mutex asíncrono porque el guard se mantiene a través de `.await`.
static CWD_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Restaura el cwd incluso si el test paniquea (TempDir se borra al soltar).
struct CwdRestore(std::path::PathBuf);

impl Drop for CwdRestore {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
}

fn enter_temp_cwd(dir: &std::path::Path) -> CwdRestore {
    let previous = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir).unwrap();
    CwdRestore(previous)
}

fn write_plan(dir: &std::path::Path, id: &str) {
    let plan = Plan {
        id: id.to_string(),
        task_description: "tarea de prueba".to_string(),
        created_at: "2026-12-07T00:00:00Z".to_string(),
        updated_at: "2026-12-07T00:00:00Z".to_string(),
        steps: vec![PlanStep {
            id: "s1".to_string(),
            name: "paso uno".to_string(),
            description: "paso uno".to_string(),
            // Si el paso se ejecutara, escribiría este archivo: así el dry-run
            // se comprueba por su efecto observable, no por texto.
            tool: Some("write_file".to_string()),
            arguments: serde_json::json!({
                "path": "SHOULD_NOT_EXIST.txt",
                "content": "ejecutado"
            }),
            depends_on: vec![],
            verification_scope: VerificationScope::default(),
            estimated_tokens: 10,
            risk_level: "low".to_string(),
            contract: vec![],
        }],
        verification_scope: VerificationScope::default(),
        total_estimated_tokens: 10,
        status: PlanStatus::Draft,
    };
    std::fs::write(
        dir.join("PLAN.json"),
        serde_json::to_string_pretty(&plan).unwrap(),
    )
    .unwrap();
}

/// P0 #2: `--dry-run` no debe crear ni modificar archivos. Se ejecuta el
/// comando real contra un directorio temporal vacío y se comprueba que sigue
/// vacío (no basta con confiar en el early return).
#[tokio::test]
async fn dry_run_writes_nothing() {
    let _guard = CWD_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let _cwd = enter_temp_cwd(dir.path());

    cmd_auto(AutoOptions {
        task: "Crea un archivo hola.txt con la palabra hola",
        max_iterations: 2,
        output: None,
        model: "modelo-inexistente",
        // Un endpoint no local abortaría por Regla 4 antes de llegar al
        // dry-run si se usara de verdad; aquí no se contacta porque
        // `--dry-run` sale antes de cualquier petición.
        base_url: "http://127.0.0.1:11434/v1",
        allow_remote: false,
        profile: "bash",
        verify: false,
        streaming: false,
        session_id: None,
        event_tx: None,
        structured_planning: false,
        dry_run: true,
        max_tokens: None,
        max_seconds: None,
        planner: "hybrid".to_string(),
        draft_model: None,
        kv_cache_type: None,
        lora_adapter: None,
        grammar: None,
        json_schema: None,
        no_native_tools: false,
        tool_rag: false,
    })
    .await;

    let entries: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert!(entries.is_empty(), "dry-run creó archivos: {entries:?}");
}

/// `plan execute --dry-run` debe listar los pasos y NO ejecutar nada.
/// Antes el flag se aceptaba y se ignoraba (no-op silencioso, P1.19).
#[tokio::test]
async fn plan_execute_dry_run_lists_without_executing() {
    let _guard = CWD_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let _cwd = enter_temp_cwd(dir.path());
    write_plan(dir.path(), "plan-test");

    cmd_plan(
        PlanCommands::Execute {
            id: "plan-test".to_string(),
            max_iterations: 5,
            verify: false,
            decompose: false,
            dry_run: true,
            max_tokens: None,
            max_seconds: None,
            planner: "hybrid".to_string(),
            plan_budget: None,
            repair_budget: None,
        },
        "modelo",
        "http://127.0.0.1:11434/v1",
        false,
    )
    .await;

    // `execute_plan_steps` reescribe PLAN.json con estado `Executing` en cuanto
    // empieza. Que siga en `Draft` prueba que NO se ejecutó.
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("PLAN.json")).unwrap())
            .unwrap();
    let leaked = dir.path().join("SHOULD_NOT_EXIST.txt").exists();
    assert!(!leaked, "dry-run ejecutó el paso y escribió el archivo");
    assert_eq!(
        saved["status"], "Draft",
        "dry-run no debe iniciar la ejecución (status cambió a {})",
        saved["status"]
    );
}

/// `--planner deterministic --decompose` es incoherente y debe rechazarse.
#[tokio::test]
async fn plan_execute_rejects_deterministic_with_decompose() {
    let _guard = CWD_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let _cwd = enter_temp_cwd(dir.path());
    write_plan(dir.path(), "plan-x");

    cmd_plan(
        PlanCommands::Execute {
            id: "plan-x".to_string(),
            max_iterations: 1,
            verify: false,
            decompose: true,
            dry_run: false,
            max_tokens: None,
            max_seconds: None,
            planner: "deterministic".to_string(),
            plan_budget: None,
            repair_budget: None,
        },
        "modelo",
        "http://127.0.0.1:11434/v1",
        false,
    )
    .await;

    // Se rechaza antes de ejecutar: no aparece el estado de ejecución.
    assert!(!dir.path().join("PLAN.json.lock").exists());
}
