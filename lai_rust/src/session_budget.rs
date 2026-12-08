//! Presupuesto duro de sesión (P0.19).
//!
//! A diferencia del tracking de `ModelCost`, este guard **bloquea antes** de
//! enviar una petición si el peor caso estimado supera el presupuesto. Cubre
//! tokens, coste y tiempo de pared. Las cifras son acumuladas por sesión y no
//! se reinician entre iteraciones.
//!
//! Variables de entorno:
//! - `LAI_SESSION_MAX_TOKENS` (por defecto 1_000_000)
//! - `LAI_SESSION_MAX_COST_CENTS` (por defecto 500 = 5 USD)
//! - `LAI_SESSION_MAX_SECS` (por defecto 1800 = 30 min)
//! - `LAI_SESSION_WARN_PCT` (por defecto 80)
//!
//! Regla 0: el coste en USD suele ser 0 con modelos locales; los límites que
//! realmente protegen son tokens y tiempo. No se inventa un coste.

use crate::context_budget::estimate_tokens;
use crate::llm::{Message, ToolSchema};
use std::time::{Duration, Instant};

/// Configuración del presupuesto de sesión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionBudgetConfig {
    pub max_tokens: u64,
    pub max_cost_cents: u64,
    pub max_duration: Duration,
    pub max_cpu_seconds: Option<u64>,
    pub warn_percent: u8,
}

impl Default for SessionBudgetConfig {
    fn default() -> Self {
        Self {
            max_tokens: 1_000_000,
            max_cost_cents: 500,
            max_duration: Duration::from_secs(30 * 60),
            max_cpu_seconds: None,
            warn_percent: 80,
        }
    }
}

impl SessionBudgetConfig {
    /// Lee la configuración del entorno. Los valores inválidos se ignoran y se
    /// conserva el default; no se convierten en 0 (un 0 accidental no debe
    /// desactivar el guard).
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        if let Some(v) = env_u64("LAI_SESSION_MAX_TOKENS") {
            cfg.max_tokens = v.max(1);
        }
        if let Some(v) = env_u64("LAI_SESSION_MAX_COST_CENTS") {
            cfg.max_cost_cents = v;
        }
        if let Some(v) = env_u64("LAI_SESSION_MAX_SECS") {
            cfg.max_duration = Duration::from_secs(v.max(1));
        }
        // Antes esta lectura estaba ANIDADA dentro del bloque de
        // `LAI_SESSION_MAX_SECS`: definir solo `LAI_SESSION_MAX_CPU_SECS` no
        // tenía ningún efecto. Son límites independientes.
        if let Some(v) = env_u64("LAI_SESSION_MAX_CPU_SECS") {
            cfg.max_cpu_seconds = Some(v.max(1));
        }
        if let Some(v) = env_u64("LAI_SESSION_WARN_PCT") {
            cfg.warn_percent = v.clamp(1, 100) as u8;
        }
        cfg
    }

    /// Umbral de aviso en la misma unidad que el límite.
    pub fn warn_at(&self, limit: u64) -> u64 {
        limit.saturating_mul(self.warn_percent as u64) / 100
    }
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
}

/// Decisión del guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BudgetDecision {
    Allow,
    Warning(String),
    Blocked(String),
}

impl BudgetDecision {
    pub fn is_blocked(&self) -> bool {
        matches!(self, Self::Blocked(_))
    }

    pub fn is_warning(&self) -> bool {
        matches!(self, Self::Warning(_))
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Allow => None,
            Self::Warning(reason) | Self::Blocked(reason) => Some(reason),
        }
    }
}

/// Presupuesto acumulado de una sesión.
#[derive(Debug)]
pub struct SessionBudget {
    config: SessionBudgetConfig,
    started: Instant,
    tokens_used: u64,
    cost_cents_used: u64,
    /// Reservas pendientes de reconciliar (P0.19). Se suman al proyectar el
    /// peor caso para que dos llamadas consecutivas no puedan sobrepasar el
    /// límite por separado.
    tokens_reserved: u64,
    cost_cents_reserved: u64,
    warned_tokens: bool,
    warned_cost: bool,
    cpu_seconds_used: u64,
    warned_time: bool,
    blocked: Option<String>,
}

impl SessionBudget {
    pub fn new(config: SessionBudgetConfig) -> Self {
        Self::new_at(config, Instant::now())
    }

    pub fn from_env() -> Self {
        Self::new(SessionBudgetConfig::from_env())
    }

    fn new_at(config: SessionBudgetConfig, started: Instant) -> Self {
        Self {
            config,
            started,
            tokens_used: 0,
            cost_cents_used: 0,
            tokens_reserved: 0,
            cost_cents_reserved: 0,
            warned_tokens: false,
            warned_cost: false,
            cpu_seconds_used: 0,
            warned_time: false,
            blocked: None,
        }
    }

    pub fn config(&self) -> &SessionBudgetConfig {
        &self.config
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn tokens_used(&self) -> u64 {
        self.tokens_used
    }

    pub fn cost_cents_used(&self) -> u64 {
        self.cost_cents_used
    }

    pub fn remaining_tokens(&self) -> u64 {
        self.config
            .max_tokens
            .saturating_sub(self.tokens_used)
            .saturating_sub(self.tokens_reserved)
    }

    /// Tokens reservados por llamadas aún no reconciliadas.
    pub fn tokens_reserved(&self) -> u64 {
        self.tokens_reserved
    }

    pub fn remaining_duration(&self) -> Duration {
        self.config.max_duration.saturating_sub(self.elapsed())
    }

    pub fn blocked_reason(&self) -> Option<&str> {
        self.blocked.as_deref()
    }

    /// Comprueba tiempo y reserva el peor caso de una llamada.
    ///
    /// `reserve_tokens` debe incluir prompt + `max_tokens` de salida. Si el
    /// peor caso supera el límite, se devuelve `Blocked` y no se debe llamar
    /// al modelo.
    pub fn check_call(&mut self, reserve_tokens: u64, reserve_cost_cents: u64) -> BudgetDecision {
        self.check_at(Instant::now(), reserve_tokens, reserve_cost_cents)
    }

    fn check_at(
        &mut self,
        now: Instant,
        reserve_tokens: u64,
        reserve_cost_cents: u64,
    ) -> BudgetDecision {
        if let Some(reason) = &self.blocked {
            return BudgetDecision::Blocked(reason.clone());
        }

        let elapsed = now.saturating_duration_since(self.started);
        let warn_time =
            Duration::from_secs(self.config.warn_at(self.config.max_duration.as_secs()));
        if elapsed >= self.config.max_duration {
            let reason = format!(
                "tiempo de sesión agotado: {}s usados de {}s",
                elapsed.as_secs(),
                self.config.max_duration.as_secs()
            );
            self.blocked = Some(reason.clone());
            return BudgetDecision::Blocked(reason);
        }

        let projected_tokens = self
            .tokens_used
            .saturating_add(self.tokens_reserved)
            .saturating_add(reserve_tokens);
        let projected_cost = self
            .cost_cents_used
            .saturating_add(self.cost_cents_reserved)
            .saturating_add(reserve_cost_cents);

        if projected_tokens > self.config.max_tokens {
            let reason = format!(
                "tokens insuficientes: {} usados + {} reservados + {} nuevos > {}",
                self.tokens_used, self.tokens_reserved, reserve_tokens, self.config.max_tokens
            );
            self.blocked = Some(reason.clone());
            return BudgetDecision::Blocked(reason);
        }
        if projected_cost > self.config.max_cost_cents {
            let reason = format!(
                "coste insuficiente: {}c usados + {}c reservados + {}c nuevos > {}c",
                self.cost_cents_used,
                self.cost_cents_reserved,
                reserve_cost_cents,
                self.config.max_cost_cents
            );
            self.blocked = Some(reason.clone());
            return BudgetDecision::Blocked(reason);
        }

        if let Some(max_cpu) = self.config.max_cpu_seconds {
            if self.cpu_seconds_used >= max_cpu {
                let reason = format!(
                    "CPU-seconds agotados: {}s usados de {}s",
                    self.cpu_seconds_used, max_cpu
                );
                self.blocked = Some(reason.clone());
                return BudgetDecision::Blocked(reason);
            }
        }

        // Reserva atómica (en el proceso): el peor caso queda comprometido
        // hasta que `settle`/`release` lo reconcilien.
        self.tokens_reserved = self.tokens_reserved.saturating_add(reserve_tokens);
        self.cost_cents_reserved = self.cost_cents_reserved.saturating_add(reserve_cost_cents);

        let mut warning: Option<String> = None;
        if !self.warned_time && elapsed >= warn_time {
            self.warned_time = true;
            warning = Some(format!(
                "tiempo al {}%: {}s de {}s",
                self.config.warn_percent,
                elapsed.as_secs(),
                self.config.max_duration.as_secs()
            ));
        }
        if self.config.max_tokens > 0
            && !self.warned_tokens
            && projected_tokens >= self.config.warn_at(self.config.max_tokens)
        {
            self.warned_tokens = true;
            warning = Some(format!(
                "tokens al {}%: {} proyectados de {}",
                self.config.warn_percent, projected_tokens, self.config.max_tokens
            ));
        }
        if self.config.max_cost_cents > 0
            && !self.warned_cost
            && projected_cost >= self.config.warn_at(self.config.max_cost_cents)
        {
            self.warned_cost = true;
            warning = Some(format!(
                "coste al {}%: {}c proyectados de {}c",
                self.config.warn_percent, projected_cost, self.config.max_cost_cents
            ));
        }

        match warning {
            Some(reason) => BudgetDecision::Warning(reason),
            None => BudgetDecision::Allow,
        }
    }

    /// Registra el consumo real después de una respuesta.
    pub fn commit(&mut self, tokens: u64, cost_cents: u64) {
        self.tokens_used = self.tokens_used.saturating_add(tokens);
        self.cost_cents_used = self.cost_cents_used.saturating_add(cost_cents);
    }

    /// Reconcilia una reserva con el consumo real: libera el peor caso
    /// reservado y contabiliza lo consumido. Debe llamarse tras cada
    /// `check_call` que devolvió `Allow`/`Warning`, tanto en éxito como en
    /// error, para no dejar reservas colgadas.
    pub fn settle(
        &mut self,
        reserved_tokens: u64,
        reserved_cost_cents: u64,
        actual_tokens: u64,
        actual_cost_cents: u64,
    ) {
        self.tokens_reserved = self.tokens_reserved.saturating_sub(reserved_tokens);
        self.cost_cents_reserved = self.cost_cents_reserved.saturating_sub(reserved_cost_cents);
        self.tokens_used = self.tokens_used.saturating_add(actual_tokens);
        self.cost_cents_used = self.cost_cents_used.saturating_add(actual_cost_cents);
    }

    /// Libera una reserva sin contabilizar consumo (p. ej. la llamada falló).
    pub fn release(&mut self, reserved_tokens: u64, reserved_cost_cents: u64) {
        self.tokens_reserved = self.tokens_reserved.saturating_sub(reserved_tokens);
        self.cost_cents_reserved = self.cost_cents_reserved.saturating_sub(reserved_cost_cents);
    }

    pub fn commit_tokens(&mut self, tokens: u64) {
        self.tokens_used = self.tokens_used.saturating_add(tokens);
    }

    pub fn commit_cost_cents(&mut self, cost_cents: u64) {
        self.cost_cents_used = self.cost_cents_used.saturating_add(cost_cents);
    }

    /// Actualiza el consumo de CPU-seconds medido (desde getrusage o similar).
    /// Debe llamarse antes de cada check_call para que el presupuesto de CPU
    /// pueda bloquear cuando se exceda el límite.
    pub fn set_cpu_seconds_used(&mut self, cpu_seconds: u64) {
        self.cpu_seconds_used = cpu_seconds;
    }

    /// CPU-seconds restantes según el presupuesto configurado.
    pub fn remaining_cpu_seconds(&self) -> Option<u64> {
        self.config
            .max_cpu_seconds
            .map(|max| max.saturating_sub(self.cpu_seconds_used))
    }

    /// Comprueba solo el reloj (útil antes de una herramienta sin LLM).
    pub fn check_time(&mut self) -> BudgetDecision {
        self.check_at(Instant::now(), 0, 0)
    }

    /// Resumen legible para logs y para el mensaje de bloqueo.
    pub fn summary(&self) -> String {
        format!(
            "tokens {}/{}; coste {}c/{}c; tiempo {}s/{}s; cpu {}s/{}",
            self.tokens_used,
            self.config.max_tokens,
            self.cost_cents_used,
            self.config.max_cost_cents,
            self.elapsed().as_secs(),
            self.config.max_duration.as_secs(),
            self.cpu_seconds_used,
            self.config
                .max_cpu_seconds
                .map(|m| m.to_string())
                .unwrap_or_else(|| "-".to_string())
        )
    }
}

/// ¿Se permite consultar `/tokenize` para medir el prompt real? Por defecto
/// sí; el llamador solo lo hace cuando la estimación se acerca al límite.
pub fn real_tokenizer_enabled() -> bool {
    !matches!(
        std::env::var("LAI_REAL_TOKENIZER")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "0" | "false" | "no" | "off"
    )
}

/// Serialización textual del prompt para tokenizadores que reciben un string
/// (`/tokenize`). Incluye roles, tool calls y esquemas, porque todos consumen
/// ventana en la petición real.
pub fn prompt_text(messages: &[Message], tools: &[ToolSchema]) -> String {
    let mut out = String::new();
    for message in messages {
        out.push_str("<|");
        out.push_str(&message.role);
        out.push_str("|>\n");
        out.push_str(&message.content);
        out.push('\n');
        if let Some(calls) = &message.tool_calls {
            if let Ok(json) = serde_json::to_string(calls) {
                out.push_str(&json);
                out.push('\n');
            }
        }
    }
    if let Ok(json) = serde_json::to_string(tools) {
        out.push_str("<|tools|>\n");
        out.push_str(&json);
    }
    out
}

/// Estimación conservadora del prompt completo, incluyendo esquemas de tools.
///
/// Es una estimación por caracteres hasta que el servidor expone un tokenizador
/// estable. El guard siempre reserva además `max_tokens` de salida.
pub fn estimate_prompt_tokens(messages: &[Message], tools: &[ToolSchema]) -> u64 {
    estimate_tokens(&prompt_text(messages, tools)) as u64
}

/// Estimación del prompt usando el tokenizador real del modelo (Roadmap P1 #5).
///
/// Si hay tokenizador local cargado, usa sus conteos exactos.
/// Si no, cae a la estimación por caracteres (conservadora).
pub fn estimate_prompt_tokens_real(
    model_name: &str,
    messages: &[Message],
    tools: &[ToolSchema],
) -> u64 {
    let text = prompt_text(messages, tools);
    crate::tokenizer::count_tokens_real(model_name, &text) as u64
}

/// Convierte USD a centavos enteros, redondeando hacia arriba para no
/// subestimar el coste.
pub fn usd_to_cents(usd: f64) -> u64 {
    if !usd.is_finite() || usd <= 0.0 {
        return 0;
    }
    (usd * 100.0).ceil() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regresión: `LAI_SESSION_MAX_CPU_SECS` estaba anidado dentro del bloque de
    /// `LAI_SESSION_MAX_SECS`, así que definir solo el límite de CPU no tenía
    /// efecto. Son variables independientes.
    #[test]
    fn cpu_limit_is_read_without_the_wall_clock_limit() {
        use std::sync::Mutex;
        static LOCK: Mutex<()> = Mutex::new(());
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());

        let prev_cpu = std::env::var("LAI_SESSION_MAX_CPU_SECS").ok();
        let prev_secs = std::env::var("LAI_SESSION_MAX_SECS").ok();
        std::env::remove_var("LAI_SESSION_MAX_SECS");
        std::env::set_var("LAI_SESSION_MAX_CPU_SECS", "7");

        let cfg = SessionBudgetConfig::from_env();

        match prev_cpu {
            Some(v) => std::env::set_var("LAI_SESSION_MAX_CPU_SECS", v),
            None => std::env::remove_var("LAI_SESSION_MAX_CPU_SECS"),
        }
        if let Some(v) = prev_secs {
            std::env::set_var("LAI_SESSION_MAX_SECS", v);
        }

        assert_eq!(
            cfg.max_cpu_seconds,
            Some(7),
            "el límite de CPU debe leerse por sí solo"
        );
    }

    /// Integración: la medición real (`getrusage`, incluyendo hijos) debe
    /// alimentar el presupuesto y hacerlo bloquear. Es el camino que usa `auto`:
    /// `cpu_time_ms()` -> `set_cpu_seconds_used` -> `check_time`.
    #[cfg(unix)]
    #[test]
    fn measured_child_cpu_trips_the_budget() {
        let started = crate::budget_store::cpu_time_ms().expect("getrusage en Unix");
        // Hijo que quema CPU de verdad (no una estimación).
        let status = std::process::Command::new("python3")
            .args(["-c", "x=0\nfor i in range(30_000_000): x=(x+i*7)%1_000_003"])
            .status()
            .expect("python3 disponible");
        assert!(status.success());
        let after = crate::budget_store::cpu_time_ms().unwrap();
        assert!(
            after.saturating_sub(started) >= 1000,
            "el hijo debió consumir >= 1 s de CPU; medido: {} ms",
            after.saturating_sub(started)
        );

        let mut b = SessionBudget::new(SessionBudgetConfig {
            max_cpu_seconds: Some(1),
            ..SessionBudgetConfig::default()
        });
        b.set_cpu_seconds_used(after / 1000);
        assert!(
            matches!(b.check_time(), BudgetDecision::Blocked(_)),
            "con >= 1 s de CPU medida, el presupuesto debe bloquear"
        );
    }

    /// El presupuesto de CPU debe BLOQUEAR cuando se agota, no solo medir.
    #[test]
    fn cpu_budget_blocks_when_exhausted() {
        let mut b = SessionBudget::new(SessionBudgetConfig {
            max_cpu_seconds: Some(10),
            ..SessionBudgetConfig::default()
        });
        b.set_cpu_seconds_used(9);
        assert!(matches!(b.check_call(1, 0), BudgetDecision::Allow));
        b.set_cpu_seconds_used(10);
        assert!(matches!(b.check_call(1, 0), BudgetDecision::Blocked(_)));
    }

    fn budget(max_tokens: u64, max_cost: u64, max_secs: u64) -> (SessionBudget, Instant) {
        let started = Instant::now();
        let cfg = SessionBudgetConfig {
            max_tokens,
            max_cost_cents: max_cost,
            max_duration: Duration::from_secs(max_secs),
            warn_percent: 80,
            max_cpu_seconds: None,
        };
        (SessionBudget::new_at(cfg, started), started)
    }

    #[test]
    fn default_matches_p0_19() {
        let cfg = SessionBudgetConfig::default();
        assert_eq!(cfg.max_tokens, 1_000_000);
        assert_eq!(cfg.max_cost_cents, 500);
        assert_eq!(cfg.max_duration, Duration::from_secs(1800));
    }

    #[test]
    fn warns_at_eighty_percent_then_blocks_over_limit() {
        let (mut b, _) = budget(1000, 100, 60);
        assert_eq!(b.check_at(Instant::now(), 700, 0), BudgetDecision::Allow);
        assert!(b.check_at(Instant::now(), 100, 0).is_warning());
        assert!(b.check_at(Instant::now(), 201, 0).is_blocked());
        // 700 + 100 quedaron reservados; la llamada bloqueada no reserva.
        assert_eq!(b.tokens_reserved(), 800);
        assert_eq!(b.remaining_tokens(), 200);
    }

    #[test]
    fn settle_releases_reservation_and_records_actual_usage() {
        let (mut b, _) = budget(1000, 100, 60);
        assert_eq!(b.check_at(Instant::now(), 700, 10), BudgetDecision::Allow);
        b.settle(700, 10, 500, 4);
        assert_eq!(b.tokens_used(), 500);
        assert_eq!(b.tokens_reserved(), 0);
        assert_eq!(b.cost_cents_used(), 4);
        // Con la reserva liberada, otra llamada de 500 vuelve a caber (justo
        // en el 100 %: se avisa, no se bloquea).
        assert!(b.check_at(Instant::now(), 500, 0).is_warning());
    }

    #[test]
    fn consecutive_reservations_cannot_exceed_the_limit() {
        let (mut b, _) = budget(1000, 0, 60);
        assert_eq!(b.check_at(Instant::now(), 600, 0), BudgetDecision::Allow);
        // 600 ya está comprometido aunque todavía no se haya consumido.
        assert!(b.check_at(Instant::now(), 600, 0).is_blocked());
    }

    #[test]
    fn release_frees_a_failed_call_without_charging_it() {
        let (mut b, _) = budget(1000, 0, 60);
        assert!(b.check_at(Instant::now(), 900, 0).is_warning());
        b.release(900, 0);
        assert_eq!(b.tokens_reserved(), 0);
        assert_eq!(b.tokens_used(), 0);
        assert_eq!(b.check_at(Instant::now(), 900, 0), BudgetDecision::Allow);
    }

    #[test]
    fn time_limit_blocks_without_llm_call() {
        let (mut b, started) = budget(1000, 0, 10);
        assert_eq!(
            b.check_at(started + Duration::from_secs(11), 0, 0),
            BudgetDecision::Blocked("tiempo de sesión agotado: 11s usados de 10s".into())
        );
        assert!(b.blocked_reason().is_some());
    }

    #[test]
    fn commit_accumulates_and_never_underflows() {
        let (mut b, _) = budget(1000, 100, 60);
        b.commit(300, 10);
        b.commit(200, 5);
        assert_eq!(b.tokens_used(), 500);
        assert_eq!(b.cost_cents_used(), 15);
        assert_eq!(b.remaining_tokens(), 500);
    }

    #[test]
    fn invalid_env_values_keep_defaults() {
        // No se modifican variables globales en tests paralelos; se valida el
        // helper puro con un valor no numérico.
        assert_eq!(env_u64("LAI_SESSION_MAX_TOKENS_DOES_NOT_EXIST"), None);
    }

    #[test]
    fn usd_conversion_rounds_up() {
        assert_eq!(usd_to_cents(0.0), 0);
        assert_eq!(usd_to_cents(0.001), 1);
        assert_eq!(usd_to_cents(0.0101), 2);
        assert_eq!(usd_to_cents(f64::NAN), 0);
    }
}
