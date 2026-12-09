//! Auditoría de tokens (Regla 14).
//!
//! La regla exige **medir antes de optimizar**. Este módulo descompone el
//! prompt real de una llamada y señala el desperdicio:
//!
//! ```text
//! ventana
//!  ├── esquemas de herramientas   (coste fijo por turno)
//!  ├── prompt de sistema          (coste fijo por turno)
//!  ├── respuesta reservada
//!  ├── margen
//!  └── disponible para historial
//! ```
//!
//! Dos consecuencias que se pueden comprobar sin modelo:
//!
//! 1. Si el coste fijo supera la ventana, la llamada **no cabe** y hay que
//!    reducir el perfil de herramientas.
//! 2. Si el perfil `full` ocupa casi toda la ventana, el modelo no tiene sitio
//!    para razonar: el perfil debe elegirse según la ventana, no por costumbre.
//!
//! Con el tokenizador real (Roadmap P1 #5) se usan tokens exactos.
//! Sin tokenizador, las cifras son **estimaciones por caracteres** (≈3 caracteres/token)
//! y se declaran como tales; nunca se presentan como medición exacta.

use crate::context_budget::estimate_tokens;
use crate::tokenizer::{count_tokens_real, has_real_tokenizer};
use crate::tools::{ToolProfile, ToolRegistry};

/// Desglose del coste de una llamada.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenAudit {
    pub context_window: usize,
    pub profile: String,
    pub tool_count: usize,
    pub tool_tokens: usize,
    pub system_tokens: usize,
    pub response_reserve: usize,
    pub safety_reserve: usize,
    /// Tokens libres para historial y contexto recuperado.
    pub available: usize,
    /// Fracción de la ventana consumida por el coste fijo (esquemas + sistema).
    pub fixed_ratio: f64,
    /// La llamada no cabe aunque el historial esté vacío.
    pub overflows: bool,
}

impl TokenAudit {
    pub fn render(&self) -> String {
        let pct = |n: usize| {
            if self.context_window == 0 {
                0.0
            } else {
                100.0 * n as f64 / self.context_window as f64
            }
        };
        let mut out = String::new();
        out.push_str(&format!(
            "Ventana: {}\nPerfil:  {} ({} herramientas)\n\n",
            self.context_window, self.profile, self.tool_count
        ));
        out.push_str(&format!(
            "  esquemas de herramientas {:6} tok  {:5.1}%\n",
            self.tool_tokens,
            pct(self.tool_tokens)
        ));
        out.push_str(&format!(
            "  prompt de sistema        {:6} tok  {:5.1}%\n",
            self.system_tokens,
            pct(self.system_tokens)
        ));
        out.push_str(&format!(
            "  respuesta reservada      {:6} tok  {:5.1}%\n",
            self.response_reserve,
            pct(self.response_reserve)
        ));
        out.push_str(&format!(
            "  margen de seguridad      {:6} tok  {:5.1}%\n",
            self.safety_reserve,
            pct(self.safety_reserve)
        ));
        out.push_str(&format!(
            "  ─────────────────────────────────\n  disponible para historial {:5} tok  {:5.1}%\n",
            self.available,
            pct(self.available)
        ));
        out.push_str(&format!(
            "\nCoste fijo: {:.1}% de la ventana\n",
            self.fixed_ratio * 100.0
        ));
        if self.overflows {
            out.push_str(
                "\n❌ El coste fijo no cabe en la ventana: reduce el perfil \
                 (bash < lazy < full) o usa un contexto mayor.\n",
            );
        } else if self.fixed_ratio > 0.5 {
            out.push_str(&format!(
                "\n⚠ Más de la mitad de la ventana es coste fijo. \
                 Sugerencia: perfil '{}'.\n",
                suggest_profile(self.context_window).as_str()
            ));
        }
        out.push_str("\n(Estimación ≈3 caracteres/token; no es el tokenizador exacto.)\n");
        out
    }

    /// JSON estable para comparar perfiles entre versiones.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "context_window": self.context_window,
            "profile": self.profile,
            "tool_count": self.tool_count,
            "tool_tokens": self.tool_tokens,
            "system_tokens": self.system_tokens,
            "response_reserve": self.response_reserve,
            "safety_reserve": self.safety_reserve,
            "available": self.available,
            "fixed_ratio": self.fixed_ratio,
            "overflows": self.overflows,
            "estimated": true,
        })
    }
}

impl ToolProfile {
    /// Nombre estable para informes.
    pub fn as_str(&self) -> &'static str {
        match self {
            ToolProfile::Full => "full",
            ToolProfile::Lazy => "lazy",
            ToolProfile::BashOnly => "bash",
            ToolProfile::Atomic => "atomic",
            ToolProfile::Minimal => "minimal",
        }
    }

    /// Perfil mínimo que cabe en la ventana.
    ///
    /// El orden es deliberado: se prefiere el perfil más capaz que **quepa**,
    /// no el más pequeño. Reducir el perfil solo es una optimización si el
    /// perfil grande no cabe o consume más de la mitad de la ventana.
    pub fn for_window(context_window: usize) -> ToolProfile {
        let registry = ToolRegistry::new();
        let fits = |profile: ToolProfile| -> bool {
            let tools = registry.get_tools_schema_for(profile);
            let json = serde_json::to_string(&tools).unwrap_or_default();
            // Se exige que el coste fijo deje al menos el 40 % de la ventana
            // para historial y respuesta.
            estimate_tokens(&json) <= context_window.saturating_mul(60) / 100
        };
        if fits(ToolProfile::Full) {
            ToolProfile::Full
        } else if fits(ToolProfile::Lazy) {
            ToolProfile::Lazy
        } else {
            // `atomic` y `minimal` existen y son seleccionables con
            // `--profile`, pero NO se auto-eligen por encima de `bash`: la
            // ablación pareada (DOCS/ABLACIONES_PERFIL.md, qwen3:8b) dio el
            // mismo éxito (2/5 vs 2/5, McNemar p=1.0) y `atomic` gastó +48 %
            // de tokens de entrada. Sin mejora y con más coste, `bash` sigue
            // siendo el default para ventanas pequeñas (Reglas 16 y 17).
            ToolProfile::BashOnly
        }
    }
}

/// Perfil sugerido para una ventana dada.
pub fn suggest_profile(context_window: usize) -> ToolProfile {
    ToolProfile::for_window(context_window)
}

/// Clase de tarea inferida del texto, para elegir el perfil mínimo (C3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    /// Solo ejecutar comandos/inspeccionar: el perfil `bash` basta.
    Shell,
    /// Leer y editar código: `lazy` es suficiente.
    CodeEdit,
    /// Ejecutar y depurar tests.
    TestRun,
    /// Sin señal clara: se usa el perfil que quepa.
    Unknown,
}

impl TaskKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskKind::Shell => "shell",
            TaskKind::CodeEdit => "code-edit",
            TaskKind::TestRun => "test-run",
            TaskKind::Unknown => "unknown",
        }
    }
}

/// Clasifica la tarea por palabras clave. Es deliberadamente simple y
/// explicable: no pretende entender el lenguaje natural, solo evitar enviar 27
/// esquemas cuando la tarea solo necesita uno.
pub fn classify_task(task: &str) -> TaskKind {
    let t = task.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if has(&["test", "pytest", "cargo test", "failing test"]) {
        return TaskKind::TestRun;
    }
    if has(&[
        "edit",
        "refactor",
        "rename",
        "implement",
        "add function",
        "fix bug",
    ]) {
        return TaskKind::CodeEdit;
    }
    if has(&["run ", "execute", "list files", "show", "grep", "search"]) {
        return TaskKind::Shell;
    }
    TaskKind::Unknown
}

/// Perfil sugerido combinando la tarea y la ventana (C3).
///
/// Nunca devuelve un perfil que no quepa; y si la tarea es puramente de shell,
/// prefiere `bash` aunque la ventana permita más.
pub fn suggest_profile_for_task(task: &str, context_window: usize) -> ToolProfile {
    let by_window = ToolProfile::for_window(context_window);
    match classify_task(task) {
        TaskKind::Shell => ToolProfile::BashOnly,
        // Para edición/tests el perfil de ventana es el correcto.
        _ => by_window,
    }
}

/// Audita un perfil concreto (estimación por caracteres).
pub fn audit(
    context_window: usize,
    profile: ToolProfile,
    system_prompt: &str,
    response_reserve: usize,
) -> TokenAudit {
    let registry = ToolRegistry::new();
    let tools = registry.get_tools_schema_for(profile);
    let tools_json = serde_json::to_string(&tools).unwrap_or_default();
    let tool_tokens = estimate_tokens(&tools_json);
    let system_tokens = estimate_tokens(system_prompt);
    let safety_reserve = context_window.saturating_mul(5) / 100;

    let fixed = tool_tokens + system_tokens;
    let available = context_window
        .saturating_sub(fixed)
        .saturating_sub(response_reserve)
        .saturating_sub(safety_reserve);

    TokenAudit {
        context_window,
        profile: profile.as_str().to_string(),
        tool_count: tools.len(),
        tool_tokens,
        system_tokens,
        response_reserve,
        safety_reserve,
        available,
        fixed_ratio: if context_window == 0 {
            0.0
        } else {
            fixed as f64 / context_window as f64
        },
        overflows: fixed + response_reserve + safety_reserve > context_window,
    }
}

/// Audita un perfil concreto usando el tokenizador real del modelo (Roadmap P1 #5).
///
/// Si hay tokenizador local cargado, usa sus conteos exactos.
/// Si no, cae a la estimación por caracteres (conservadora).
pub fn audit_with_tokenizer(
    context_window: usize,
    model_name: &str,
    profile: ToolProfile,
    system_prompt: &str,
    response_reserve: usize,
) -> TokenAudit {
    let registry = ToolRegistry::new();
    let tools = registry.get_tools_schema_for(profile);
    let tools_json = serde_json::to_string(&tools).unwrap_or_default();

    let (tool_tokens, system_tokens) = if has_real_tokenizer(model_name) {
        (
            count_tokens_real(model_name, &tools_json),
            count_tokens_real(model_name, system_prompt),
        )
    } else {
        (estimate_tokens(&tools_json), estimate_tokens(system_prompt))
    };

    let safety_reserve = context_window.saturating_mul(5) / 100;

    let fixed = tool_tokens + system_tokens;
    let available = context_window
        .saturating_sub(fixed)
        .saturating_sub(response_reserve)
        .saturating_sub(safety_reserve);

    TokenAudit {
        context_window,
        profile: profile.as_str().to_string(),
        tool_count: tools.len(),
        tool_tokens,
        system_tokens,
        response_reserve,
        safety_reserve,
        available,
        fixed_ratio: if context_window == 0 {
            0.0
        } else {
            fixed as f64 / context_window as f64
        },
        overflows: fixed + response_reserve + safety_reserve > context_window,
    }
}

/// Audita los cuatro perfiles para una ventana (para comparar) - estimación por caracteres.
pub fn audit_all(
    context_window: usize,
    system_prompt: &str,
    response_reserve: usize,
) -> Vec<TokenAudit> {
    [
        ToolProfile::Full,
        ToolProfile::Lazy,
        ToolProfile::BashOnly,
        ToolProfile::Minimal,
    ]
    .into_iter()
    .map(|p| audit(context_window, p, system_prompt, response_reserve))
    .collect()
}

/// Audita los cuatro perfiles usando el tokenizador real del modelo (Roadmap P1 #5).
pub fn audit_all_with_tokenizer(
    context_window: usize,
    model_name: &str,
    system_prompt: &str,
    response_reserve: usize,
) -> Vec<TokenAudit> {
    [
        ToolProfile::Full,
        ToolProfile::Lazy,
        ToolProfile::BashOnly,
        ToolProfile::Minimal,
    ]
    .into_iter()
    .map(|p| {
        audit_with_tokenizer(
            context_window,
            model_name,
            p,
            system_prompt,
            response_reserve,
        )
    })
    .collect()
}

/// Ratio de reutilización de caché (C2): `cached / prompt`.
///
/// Se mide sobre las cifras del runtime, no se supone. Devuelve `None` si el
/// prompt es 0 (no hay base para un ratio).
pub fn cache_reuse_ratio(cached_tokens: u64, prompt_tokens: u64) -> Option<f64> {
    if prompt_tokens == 0 {
        return None;
    }
    Some((cached_tokens as f64 / prompt_tokens as f64).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_profile_is_larger_than_lazy_which_is_larger_than_bash() {
        let full = audit(32768, ToolProfile::Full, "", 4096);
        let lazy = audit(32768, ToolProfile::Lazy, "", 4096);
        let bash = audit(32768, ToolProfile::BashOnly, "", 4096);
        assert!(full.tool_tokens > lazy.tool_tokens);
        assert!(lazy.tool_tokens > bash.tool_tokens);
        assert!(full.tool_count > lazy.tool_count);
        assert!(lazy.tool_count > bash.tool_count);
    }

    #[test]
    fn a_4096_window_cannot_hold_the_full_profile() {
        // Regresión del hallazgo: 27 esquemas ≈ 4.2k tokens > ventana 4096.
        let audit = audit(4096, ToolProfile::Full, "", 1024);
        assert!(
            audit.overflows,
            "el perfil full no debe caber en 4096: {} tok fijos",
            audit.tool_tokens
        );
    }

    #[test]
    fn bash_profile_fits_a_small_window() {
        let audit = audit(4096, ToolProfile::BashOnly, "", 1024);
        assert!(!audit.overflows);
        assert!(audit.available > 0);
    }

    #[test]
    fn profile_selection_prefers_the_most_capable_that_fits() {
        assert_eq!(
            ToolProfile::for_window(131_072).as_str(),
            "full",
            "con ventana grande debe usarse full"
        );
        // Medido: full ≈ 4 195 tok (no cabe en 4096), lazy ≈ 2 226 tok (sí
        // cabe), bash ≈ 258 tok. Se elige el más capaz que quepa.
        assert_eq!(
            ToolProfile::for_window(4096).as_str(),
            "lazy",
            "full no cabe en 4096, pero lazy sí"
        );
        // Una ventana realmente diminuta no admite ni lazy.
        assert_eq!(
            ToolProfile::for_window(2048).as_str(),
            "bash",
            "en 2048 solo cabe el perfil de una herramienta"
        );
    }

    #[test]
    fn profile_selection_never_returns_a_profile_that_does_not_fit() {
        for window in [2048, 4096, 8192, 16384, 32768, 65536] {
            let profile = ToolProfile::for_window(window);
            let a = audit(window, profile, "", window / 4);
            assert!(
                !a.overflows,
                "ventana {window}: el perfil elegido ({}) no cabe",
                profile.as_str()
            );
        }
    }

    #[test]
    fn available_is_never_negative_and_overflow_is_explicit() {
        let a = audit(1024, ToolProfile::Full, &"s".repeat(50_000), 1024);
        assert_eq!(a.available, 0);
        assert!(a.overflows);
    }

    #[test]
    fn system_prompt_count_is_included_in_fixed_cost() {
        let without = audit(32768, ToolProfile::Lazy, "", 4096);
        let with = audit(32768, ToolProfile::Lazy, &"x".repeat(3000), 4096);
        assert!(with.fixed_ratio > without.fixed_ratio);
        assert!(with.available < without.available);
    }

    #[test]
    fn render_reports_overflow_clearly() {
        let a = audit(4096, ToolProfile::Full, "", 1024);
        let text = a.render();
        assert!(text.contains("no cabe"), "{text}");
    }

    #[test]
    fn shell_tasks_use_the_minimal_profile_even_with_a_large_window() {
        let p = suggest_profile_for_task("run the build and show the output", 131_072);
        assert_eq!(
            p.as_str(),
            "bash",
            "una tarea de shell no necesita 27 esquemas"
        );
    }

    #[test]
    fn code_edit_tasks_keep_the_window_profile() {
        let p = suggest_profile_for_task("refactor the parser and add a function", 32_768);
        assert_eq!(p.as_str(), "full");
        let small = suggest_profile_for_task("implement a function", 2048);
        assert_eq!(small.as_str(), "bash", "en 2048 no cabe más");
    }

    #[test]
    fn task_profile_never_overflows() {
        for window in [1024, 2048, 4096, 8192, 32768] {
            for task in ["run tests", "edit code", "list files", "something else"] {
                let p = suggest_profile_for_task(task, window);
                let a = audit(window, p, "", window / 4);
                assert!(
                    !a.overflows,
                    "window={window} task={task} perfil={:?}",
                    p.as_str()
                );
            }
        }
    }

    #[test]
    fn classify_task_is_explainable() {
        assert_eq!(
            classify_task("run pytest on the project"),
            TaskKind::TestRun
        );
        assert_eq!(classify_task("refactor the module"), TaskKind::CodeEdit);
        assert_eq!(classify_task("list files in src"), TaskKind::Shell);
        assert_eq!(classify_task("xyz"), TaskKind::Unknown);
    }

    #[test]
    fn cache_ratio_is_measured_from_runtime_numbers() {
        assert_eq!(cache_reuse_ratio(0, 0), None);
        assert_eq!(cache_reuse_ratio(500, 1000), Some(0.5));
        // No puede superar 1 aunque el runtime informe de más.
        assert_eq!(cache_reuse_ratio(2000, 1000), Some(1.0));
    }

    #[test]
    fn json_marks_values_as_estimated() {
        let a = audit(8192, ToolProfile::Lazy, "", 2048);
        let json = a.to_json();
        assert_eq!(json["estimated"], true);
        assert_eq!(json["profile"], "lazy");
    }
}

#[cfg(test)]
mod atomic_profile_tests {
    use super::*;

    /// El perfil `atomic` debe exponer exactamente 5 herramientas y **ninguna
    /// con shell**: su objetivo es que modelos de ventana muy pequeña no tengan
    /// que generar comandos `bash`.
    #[test]
    fn atomic_profile_has_five_tools_and_no_shell() {
        let registry = ToolRegistry::new();
        let tools = registry.get_tools_schema_for(ToolProfile::Atomic);
        assert_eq!(tools.len(), 5, "debe exponer 5 herramientas atómicas");
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
        assert!(names.contains(&"read_file"));
        assert!(names.contains(&"edit"));
        assert!(
            !names.contains(&"bash") && !names.contains(&"run_command"),
            "atomic no debe incluir shell: {names:?}"
        );
    }

    /// `atomic` debe costar menos que `lazy` y más que `bash` (1 herramienta).
    #[test]
    fn atomic_costs_between_bash_and_lazy() {
        let bash = audit(4096, ToolProfile::BashOnly, "", 1024);
        let atomic = audit(4096, ToolProfile::Atomic, "", 1024);
        let lazy = audit(4096, ToolProfile::Lazy, "", 1024);
        assert!(bash.tool_tokens < atomic.tool_tokens);
        assert!(atomic.tool_tokens < lazy.tool_tokens);
    }

    /// `atomic` es seleccionable explícitamente, pero `for_window` NO lo
    /// auto-elige por encima de `bash`: no hay medición que demuestre que un
    /// modelo pequeño resuelva más con 5 herramientas que con 1 shell. Si
    /// alguien lo auto-selecciona sin evidencia, este test lo detecta.
    #[test]
    fn for_window_does_not_auto_select_atomic_without_evidence() {
        assert_eq!(
            ToolProfile::for_window(2048).as_str(),
            "bash",
            "sin evidencia, la ventana diminuta sigue usando bash"
        );
        // Y sigue siendo seleccionable a mano.
        assert_eq!(ToolProfile::from_str("atomic"), Some(ToolProfile::Atomic));
    }
}
