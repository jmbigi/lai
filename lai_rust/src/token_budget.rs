//! Presupuesto de contexto basado en **tokens** (Fase 4 del plan).
//!
//! El plan pide sustituir los límites rígidos en caracteres por:
//!
//! ```text
//! T_disponible = C_efectivo - T_sistema - T_herramientas - T_respuesta - T_reserva
//! ```
//!
//! Con el tokenizador real (Roadmap P1 #5) se usan los tokens exactos del modelo.
//! Sin tokenizador local, se usa una estimación **conservadora** y se
//! declara como tal: `estimate_tokens` (≈3 caracteres por token) subestima el
//! número de tokens, así que el presupuesto resultante es más pequeño que el
//! real. Nunca se presenta como una medición exacta.

use crate::context_budget::estimate_tokens;
use crate::tokenizer::{count_tokens_real, has_real_tokenizer};
use std::sync::OnceLock;

/// Presupuesto de la ventana repartido por responsabilidades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenBudget {
    /// Ventana efectiva del runtime, en tokens.
    pub context_window: usize,
    /// Prompt de sistema e instrucciones.
    pub system_tokens: usize,
    /// Esquemas de herramientas.
    pub tool_tokens: usize,
    /// Reserva para la respuesta del modelo.
    pub response_reserve: usize,
    /// Margen de seguridad (evita rozar el límite).
    pub safety_reserve: usize,
}

impl TokenBudget {
    /// Reparto por defecto: 10 % sistema, 20 % herramientas, 25 % respuesta,
    /// 5 % margen. El resto queda para el historial y el contexto recuperado.
    pub fn for_window(context_window: usize) -> Self {
        let pct = |p: usize| context_window.saturating_mul(p) / 100;
        Self {
            context_window,
            system_tokens: pct(10),
            tool_tokens: pct(20),
            response_reserve: pct(25),
            safety_reserve: pct(5),
        }
    }

    /// Reparto real a partir del texto de sistema y de los esquemas (estimación por caracteres).
    pub fn measured(
        context_window: usize,
        system_text: &str,
        tools_json: &str,
        response_tokens: usize,
    ) -> Self {
        let base = Self::for_window(context_window);
        Self {
            context_window,
            system_tokens: estimate_tokens(system_text).min(base.system_tokens.max(256)),
            tool_tokens: estimate_tokens(tools_json).min(base.tool_tokens.max(256)),
            response_reserve: response_tokens.max(base.response_reserve),
            safety_reserve: base.safety_reserve,
        }
    }

    /// Reparto real usando el tokenizador exacto del modelo (Roadmap P1 #5).
    ///
    /// Si hay tokenizador local cargado, usa sus conteos exactos.
    /// Si no, cae a la estimación por caracteres (conservadora).
    pub fn measured_with_tokenizer(
        context_window: usize,
        model_name: &str,
        system_text: &str,
        tools_json: &str,
        response_tokens: usize,
    ) -> Self {
        let base = Self::for_window(context_window);
        let (system_tokens, tool_tokens) = if has_real_tokenizer(model_name) {
            (
                count_tokens_real(model_name, system_text).min(base.system_tokens.max(256)),
                count_tokens_real(model_name, tools_json).min(base.tool_tokens.max(256)),
            )
        } else {
            (
                estimate_tokens(system_text).min(base.system_tokens.max(256)),
                estimate_tokens(tools_json).min(base.tool_tokens.max(256)),
            )
        };
        Self {
            context_window,
            system_tokens,
            tool_tokens,
            response_reserve: response_tokens.max(base.response_reserve),
            safety_reserve: base.safety_reserve,
        }
    }

    /// Tokens disponibles para historial y contexto recuperado.
    pub fn available_tokens(&self) -> usize {
        self.context_window
            .saturating_sub(self.system_tokens)
            .saturating_sub(self.tool_tokens)
            .saturating_sub(self.response_reserve)
            .saturating_sub(self.safety_reserve)
    }

    /// Caracteres equivalentes (estimación conservadora).
    pub fn available_chars(&self) -> usize {
        self.available_tokens().saturating_mul(3)
    }

    /// Tokens reservados para una salida de herramienta, con topes.
    ///
    /// Se acota a [512, 8192] tokens para que una ventana grande no inunde el
    /// prompt con una sola salida y una pequeña no la deje sin información.
    pub fn tool_output_tokens(&self) -> usize {
        let quarter = self.available_tokens() / 4;
        quarter.clamp(512, 8_192)
    }

    /// Tokens reservados para el contexto de proyecto inyectado.
    pub fn project_context_tokens(&self) -> usize {
        let eighth = self.available_tokens() / 8;
        eighth.clamp(256, 4_096)
    }

    /// Caracteres para una salida de herramienta.
    pub fn tool_output_chars(&self) -> usize {
        self.tool_output_tokens().saturating_mul(3)
    }

    /// Caracteres para el contexto de proyecto.
    pub fn project_context_chars(&self) -> usize {
        self.project_context_tokens().saturating_mul(3)
    }
}

static ACTIVE: OnceLock<TokenBudget> = OnceLock::new();

/// Instala el presupuesto activo del proceso. La primera llamada gana: el
/// presupuesto no cambia a mitad de sesión.
pub fn install(budget: TokenBudget) {
    let _ = ACTIVE.set(budget);
}

/// Presupuesto activo, derivado de `LAI_CONTEXT_WINDOW` si no se instaló otro.
pub fn active() -> TokenBudget {
    *ACTIVE
        .get_or_init(|| TokenBudget::for_window(crate::context_budget::context_window_from_env()))
}

/// Permite fijar el presupuesto desde una ventana concreta (tests y `auto`).
pub fn install_for_window(context_window: usize) -> TokenBudget {
    let budget = TokenBudget::for_window(context_window);
    let _ = ACTIVE.set(budget);
    budget
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_never_exceed_the_window() {
        for window in [1024, 4096, 8192, 16384, 32768, 131072] {
            let b = TokenBudget::for_window(window);
            let sum = b.system_tokens + b.tool_tokens + b.response_reserve + b.safety_reserve;
            assert!(sum <= window, "window={window} sum={sum}");
            assert!(b.available_tokens() > 0);
        }
    }

    #[test]
    fn available_tokens_follows_the_formula() {
        let b = TokenBudget {
            context_window: 10_000,
            system_tokens: 1_000,
            tool_tokens: 2_000,
            response_reserve: 2_500,
            safety_reserve: 500,
        };
        assert_eq!(b.available_tokens(), 4_000);
        assert_eq!(b.available_chars(), 12_000);
    }

    #[test]
    fn small_windows_still_leave_room() {
        let b = TokenBudget::for_window(1024);
        assert!(b.available_tokens() >= 400);
        // Los topes evitan que una salida consuma todo el presupuesto.
        assert!(b.tool_output_tokens() <= 8_192);
        assert!(b.project_context_tokens() <= 4_096);
    }

    #[test]
    fn measured_never_exceeds_the_window() {
        let system = "s".repeat(100_000);
        let tools = "t".repeat(100_000);
        let b = TokenBudget::measured(8192, &system, &tools, 4096);
        let sum = b.system_tokens + b.tool_tokens + b.response_reserve + b.safety_reserve;
        assert!(sum <= 8192, "sum={sum}");
    }

    #[test]
    fn tool_output_scales_with_the_window() {
        let small = TokenBudget::for_window(4096).tool_output_chars();
        let large = TokenBudget::for_window(65536).tool_output_chars();
        assert!(large > small);
        // Ambos dentro de los topes declarados.
        assert!(TokenBudget::for_window(65536).tool_output_tokens() <= 8_192);
    }
}
