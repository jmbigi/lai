//! Presupuesto de sesión durable y transaccional (P0.19, Fase 2 del plan).
//!
//! `session_budget::SessionBudget` protege una sola ejecución en memoria. Este
//! módulo añade la frontera que falta cuando hay varios procesos, reinicios o
//! rollbacks: el estado vive en SQLite y la reserva se hace en una transacción
//! `BEGIN IMMEDIATE`, de modo que dos workers no pueden leer el mismo saldo y
//! superar el límite.
//!
//! Reglas de diseño:
//! - El presupuesto **nunca retrocede**: `checkpoint rollback` no lo toca.
//! - Una reserva pendiente de un proceso que murió se reconcilia al abrir la
//!   sesión, sin devolver tokens ya consumidos.
//! - El deadline se guarda como marca de tiempo absoluta (epoch ms) para poder
//!   reconstruirlo tras un reinicio; dentro del proceso se usa el reloj.
//! - Si SQLite falla, se devuelve error y el llamador debe fallar cerrado.

use anyhow::{anyhow, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Resultado de intentar reservar presupuesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReserveOutcome {
    /// Reserva concedida por `tokens` y `cost_cents`.
    Granted {
        tokens_used: u64,
        tokens_reserved: u64,
        max_tokens: u64,
    },
    /// El peor caso no cabe en lo que queda.
    Denied {
        reason: String,
        tokens_used: u64,
        tokens_reserved: u64,
        max_tokens: u64,
    },
    /// El deadline absoluto ya pasó.
    Expired { deadline_ms: i64, now_ms: i64 },
}

/// Estado agregado de una sesión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetSnapshot {
    pub session_id: String,
    pub tokens_used: u64,
    pub tokens_reserved: u64,
    pub cost_cents_used: u64,
    pub cost_cents_reserved: u64,
    pub max_tokens: u64,
    pub max_cost_cents: u64,
    pub deadline_ms: i64,
    pub status: String,
}

/// Presupuesto durable respaldado por SQLite.
pub struct BudgetStore {
    conn: Connection,
}

/// CPU consumida por el proceso en milisegundos (D5).
///
/// Se mide con `getrusage` (user+system), no se estima. En plataformas sin
/// `getrusage` devuelve `None` para no inventar una cifra.
pub fn cpu_time_ms() -> Option<u64> {
    #[cfg(unix)]
    {
        // Se suman el proceso y sus hijos: en lai el trabajo pesado ocurre en
        // subprocesos (cargo, pytest, llama.cpp), así que medir solo
        // RUSAGE_SELF subestimaría el consumo hasta hacerlo inútil.
        let mut total = 0u64;
        let mut any = false;
        for who in [libc::RUSAGE_SELF, libc::RUSAGE_CHILDREN] {
            let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
            let rc = unsafe { libc::getrusage(who, &mut usage) };
            if rc != 0 {
                continue;
            }
            any = true;
            let user = usage.ru_utime.tv_sec as u64 * 1000 + usage.ru_utime.tv_usec as u64 / 1000;
            let sys = usage.ru_stime.tv_sec as u64 * 1000 + usage.ru_stime.tv_usec as u64 / 1000;
            total = total.saturating_add(user).saturating_add(sys);
        }
        if any {
            Some(total)
        } else {
            None
        }
    }
    #[cfg(not(unix))]
    {
        None
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn to_u64(v: i64) -> u64 {
    if v < 0 {
        0
    } else {
        v as u64
    }
}

impl BudgetStore {
    /// Abre (o crea) la base de datos en `path`.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creando {}", parent.display()))?;
            }
        }
        let conn = Connection::open(path)
            .with_context(|| format!("abriendo presupuesto en {}", path.display()))?;
        // WAL permite lecturas concurrentes con un escritor; busy_timeout evita
        // fallar de inmediato si otro worker tiene el lock.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    /// Ruta por defecto: `.lai/session_budget.db` bajo el workspace.
    pub fn default_path(workspace: &Path) -> PathBuf {
        workspace.join(".lai").join("session_budget.db")
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS session_budget (
                session_id TEXT PRIMARY KEY,
                tokens_used INTEGER NOT NULL DEFAULT 0,
                tokens_reserved INTEGER NOT NULL DEFAULT 0,
                cost_cents_used INTEGER NOT NULL DEFAULT 0,
                cost_cents_reserved INTEGER NOT NULL DEFAULT 0,
                max_tokens INTEGER NOT NULL,
                max_cost_cents INTEGER NOT NULL,
                deadline_ms INTEGER NOT NULL,
                status TEXT NOT NULL DEFAULT 'Running'
            );
            CREATE TABLE IF NOT EXISTS budget_events (
                event_id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id TEXT NOT NULL,
                event_type TEXT NOT NULL,
                reserved_tokens INTEGER NOT NULL DEFAULT 0,
                actual_tokens INTEGER NOT NULL DEFAULT 0,
                reserved_cost_cents INTEGER NOT NULL DEFAULT 0,
                actual_cost_cents INTEGER NOT NULL DEFAULT 0,
                timestamp_ms INTEGER NOT NULL
            );
            "#,
        )?;
        Ok(())
    }

    /// Crea la sesión si no existe. No reinicia una sesión existente: los
    /// límites y el consumo previos se conservan (un rollback no devuelve
    /// presupuesto).
    pub fn ensure_session(
        &mut self,
        session_id: &str,
        max_tokens: u64,
        max_cost_cents: u64,
        deadline_ms: i64,
    ) -> Result<BudgetSnapshot> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO session_budget
             (session_id, max_tokens, max_cost_cents, deadline_ms)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                session_id,
                max_tokens as i64,
                max_cost_cents as i64,
                deadline_ms
            ],
        )?;
        let snap = read_snapshot(&tx, session_id)?
            .ok_or_else(|| anyhow!("sesión {session_id} no encontrada tras crearla"))?;
        tx.commit()?;
        Ok(snap)
    }

    /// Reserva atómica del peor caso. Todo ocurre dentro de `BEGIN IMMEDIATE`:
    /// dos procesos no pueden ver el mismo saldo y ambos pasar.
    pub fn reserve(
        &mut self,
        session_id: &str,
        tokens: u64,
        cost_cents: u64,
    ) -> Result<ReserveOutcome> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let snap = read_snapshot(&tx, session_id)?
            .ok_or_else(|| anyhow!("sesión {session_id} inexistente; llama a ensure_session"))?;

        let now = now_ms();
        if snap.deadline_ms > 0 && now >= snap.deadline_ms {
            set_status(&tx, session_id, "Expired")?;
            record_event(&tx, session_id, "expired", 0, 0, 0, 0)?;
            tx.commit()?;
            return Ok(ReserveOutcome::Expired {
                deadline_ms: snap.deadline_ms,
                now_ms: now,
            });
        }

        let projected_tokens = snap
            .tokens_used
            .saturating_add(snap.tokens_reserved)
            .saturating_add(tokens);
        let projected_cost = snap
            .cost_cents_used
            .saturating_add(snap.cost_cents_reserved)
            .saturating_add(cost_cents);

        if projected_tokens > snap.max_tokens {
            set_status(&tx, session_id, "Blocked")?;
            record_event(&tx, session_id, "denied", tokens, 0, cost_cents, 0)?;
            tx.commit()?;
            return Ok(ReserveOutcome::Denied {
                reason: format!(
                    "tokens: {} usados + {} reservados + {} nuevos > {}",
                    snap.tokens_used, snap.tokens_reserved, tokens, snap.max_tokens
                ),
                tokens_used: snap.tokens_used,
                tokens_reserved: snap.tokens_reserved,
                max_tokens: snap.max_tokens,
            });
        }
        if projected_cost > snap.max_cost_cents {
            set_status(&tx, session_id, "Blocked")?;
            record_event(&tx, session_id, "denied", tokens, 0, cost_cents, 0)?;
            tx.commit()?;
            return Ok(ReserveOutcome::Denied {
                reason: format!(
                    "coste: {}c usados + {}c reservados + {}c nuevos > {}c",
                    snap.cost_cents_used, snap.cost_cents_reserved, cost_cents, snap.max_cost_cents
                ),
                tokens_used: snap.tokens_used,
                tokens_reserved: snap.tokens_reserved,
                max_tokens: snap.max_tokens,
            });
        }

        tx.execute(
            "UPDATE session_budget
             SET tokens_reserved = tokens_reserved + ?2,
                 cost_cents_reserved = cost_cents_reserved + ?3,
                 status = ?4
             WHERE session_id = ?1",
            params![
                session_id,
                tokens as i64,
                cost_cents as i64,
                warn_status(projected_tokens, snap.max_tokens)
            ],
        )?;
        record_event(&tx, session_id, "reserve", tokens, 0, cost_cents, 0)?;
        tx.commit()?;

        Ok(ReserveOutcome::Granted {
            tokens_used: snap.tokens_used,
            tokens_reserved: snap.tokens_reserved.saturating_add(tokens),
            max_tokens: snap.max_tokens,
        })
    }

    /// Reconcilia una reserva con el consumo real.
    pub fn settle(
        &mut self,
        session_id: &str,
        reserved_tokens: u64,
        reserved_cost_cents: u64,
        actual_tokens: u64,
        actual_cost_cents: u64,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE session_budget SET
                tokens_reserved = MAX(0, tokens_reserved - ?2),
                cost_cents_reserved = MAX(0, cost_cents_reserved - ?3),
                tokens_used = tokens_used + ?4,
                cost_cents_used = cost_cents_used + ?5
             WHERE session_id = ?1",
            params![
                session_id,
                reserved_tokens as i64,
                reserved_cost_cents as i64,
                actual_tokens as i64,
                actual_cost_cents as i64
            ],
        )?;
        record_event(
            &tx,
            session_id,
            "settle",
            reserved_tokens,
            actual_tokens,
            reserved_cost_cents,
            actual_cost_cents,
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Libera una reserva sin contabilizar consumo (llamada fallida).
    pub fn release(
        &mut self,
        session_id: &str,
        reserved_tokens: u64,
        reserved_cost_cents: u64,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE session_budget SET
                tokens_reserved = MAX(0, tokens_reserved - ?2),
                cost_cents_reserved = MAX(0, cost_cents_reserved - ?3)
             WHERE session_id = ?1",
            params![
                session_id,
                reserved_tokens as i64,
                reserved_cost_cents as i64
            ],
        )?;
        record_event(
            &tx,
            session_id,
            "release",
            reserved_tokens,
            0,
            reserved_cost_cents,
            0,
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Reconcilia reservas huérfanas de un proceso anterior. No devuelve
    /// tokens ya consumidos: solo limpia `*_reserved`.
    pub fn reconcile_stale_reservations(&mut self, session_id: &str) -> Result<u64> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let reserved: i64 = tx
            .query_row(
                "SELECT tokens_reserved FROM session_budget WHERE session_id = ?1",
                params![session_id],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);
        if reserved > 0 {
            tx.execute(
                "UPDATE session_budget SET tokens_reserved = 0, cost_cents_reserved = 0
                 WHERE session_id = ?1",
                params![session_id],
            )?;
            record_event(&tx, session_id, "reconcile_stale", reserved as u64, 0, 0, 0)?;
        }
        tx.commit()?;
        Ok(to_u64(reserved))
    }

    /// Consumo agregado de **todas** las sesiones del almacén (D4).
    ///
    /// Permite imponer un límite por workspace, no solo por sesión. Devuelve
    /// (tokens_usados, coste_centavos_usado).
    pub fn workspace_total(&self) -> Result<(u64, u64)> {
        let row: (i64, i64) = self.conn.query_row(
            "SELECT COALESCE(SUM(tokens_used),0), COALESCE(SUM(cost_cents_used),0)
             FROM session_budget",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok((to_u64(row.0), to_u64(row.1)))
    }

    /// Comprueba un tope de workspace antes de reservar (D4).
    pub fn check_workspace_cap(&self, max_tokens: u64, reserve_tokens: u64) -> Result<()> {
        if max_tokens == 0 {
            return Ok(());
        }
        let (used, _) = self.workspace_total()?;
        if used.saturating_add(reserve_tokens) > max_tokens {
            anyhow::bail!(
                "tope de workspace excedido: {} usados + {} reservados > {}",
                used,
                reserve_tokens,
                max_tokens
            );
        }
        Ok(())
    }

    pub fn snapshot(&self, session_id: &str) -> Result<Option<BudgetSnapshot>> {
        let mut stmt = self.conn.prepare(
            "SELECT session_id, tokens_used, tokens_reserved, cost_cents_used,
                    cost_cents_reserved, max_tokens, max_cost_cents, deadline_ms, status
             FROM session_budget WHERE session_id = ?1",
        )?;
        let snap = stmt
            .query_row(params![session_id], row_to_snapshot)
            .optional()?;
        Ok(snap)
    }

    /// Eventos registrados, para auditoría.
    pub fn events(&self, session_id: &str) -> Result<Vec<(String, u64, u64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT event_type, reserved_tokens, actual_tokens
             FROM budget_events WHERE session_id = ?1 ORDER BY event_id",
        )?;
        let rows = stmt
            .query_map(params![session_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    to_u64(row.get::<_, i64>(1)?),
                    to_u64(row.get::<_, i64>(2)?),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
}

fn row_to_snapshot(row: &rusqlite::Row<'_>) -> rusqlite::Result<BudgetSnapshot> {
    Ok(BudgetSnapshot {
        session_id: row.get(0)?,
        tokens_used: to_u64(row.get(1)?),
        tokens_reserved: to_u64(row.get(2)?),
        cost_cents_used: to_u64(row.get(3)?),
        cost_cents_reserved: to_u64(row.get(4)?),
        max_tokens: to_u64(row.get(5)?),
        max_cost_cents: to_u64(row.get(6)?),
        deadline_ms: row.get(7)?,
        status: row.get(8)?,
    })
}

fn read_snapshot(conn: &Connection, session_id: &str) -> Result<Option<BudgetSnapshot>> {
    let mut stmt = conn.prepare(
        "SELECT session_id, tokens_used, tokens_reserved, cost_cents_used,
                cost_cents_reserved, max_tokens, max_cost_cents, deadline_ms, status
         FROM session_budget WHERE session_id = ?1",
    )?;
    let snap = stmt
        .query_row(params![session_id], row_to_snapshot)
        .optional()?;
    Ok(snap)
}

fn set_status(conn: &Connection, session_id: &str, status: &str) -> Result<()> {
    conn.execute(
        "UPDATE session_budget SET status = ?2 WHERE session_id = ?1",
        params![session_id, status],
    )?;
    Ok(())
}

fn warn_status(projected: u64, max: u64) -> &'static str {
    if max == 0 {
        return "Running";
    }
    if projected.saturating_mul(100) >= max.saturating_mul(80) {
        "Warning80"
    } else {
        "Running"
    }
}

fn record_event(
    conn: &Connection,
    session_id: &str,
    event_type: &str,
    reserved_tokens: u64,
    actual_tokens: u64,
    reserved_cost_cents: u64,
    actual_cost_cents: u64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO budget_events
         (session_id, event_type, reserved_tokens, actual_tokens,
          reserved_cost_cents, actual_cost_cents, timestamp_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            session_id,
            event_type,
            reserved_tokens as i64,
            actual_tokens as i64,
            reserved_cost_cents as i64,
            actual_cost_cents as i64,
            now_ms()
        ],
    )?;
    Ok(())
}

/// Espejo opcional del presupuesto durable para el bucle `auto`.
///
/// Se activa con `LAI_DURABLE_BUDGET=1`. Si el almacén falla, el error se
/// propaga al llamador, que debe decidir; nunca se ignora en silencio.
pub struct DurableBudget {
    store: BudgetStore,
    session_id: String,
}

impl DurableBudget {
    /// Abre el almacén en `<workspace>/.lai/session_budget.db`.
    pub fn open(workspace: &Path, session_id: &str) -> Result<Self> {
        let mut store = BudgetStore::open(&BudgetStore::default_path(workspace))?;
        let deadline = now_ms().saturating_add(30 * 60 * 1000);
        store.ensure_session(session_id, 1_000_000, 500, deadline)?;
        // Una reserva huérfana de un proceso anterior no debe bloquear.
        store.reconcile_stale_reservations(session_id)?;
        Ok(Self {
            store,
            session_id: session_id.to_string(),
        })
    }

    /// El presupuesto durable está **activo por defecto** (D3): un límite que
    /// hay que recordar activar no protege. Se desactiva explícitamente con
    /// `LAI_DURABLE_BUDGET=0` (p. ej. en tests o entornos efímeros).
    pub fn enabled() -> bool {
        !matches!(
            std::env::var("LAI_DURABLE_BUDGET")
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "0" | "false" | "no" | "off"
        )
    }

    pub fn reserve(&mut self, tokens: u64, cost_cents: u64) -> Result<ReserveOutcome> {
        // D4: tope agregado por workspace, si el operador lo define.
        let cap = std::env::var("LAI_WORKSPACE_MAX_TOKENS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(0);
        self.store.check_workspace_cap(cap, tokens)?;
        self.store.reserve(&self.session_id, tokens, cost_cents)
    }

    /// CPU consumida por el proceso (D5), si el SO la expone.
    pub fn cpu_ms(&self) -> Option<u64> {
        cpu_time_ms()
    }

    pub fn settle(
        &mut self,
        reserved_tokens: u64,
        reserved_cost_cents: u64,
        actual_tokens: u64,
        actual_cost_cents: u64,
    ) -> Result<()> {
        self.store.settle(
            &self.session_id,
            reserved_tokens,
            reserved_cost_cents,
            actual_tokens,
            actual_cost_cents,
        )
    }

    pub fn release(&mut self, reserved_tokens: u64, reserved_cost_cents: u64) -> Result<()> {
        self.store
            .release(&self.session_id, reserved_tokens, reserved_cost_cents)
    }

    pub fn snapshot(&self) -> Result<Option<BudgetSnapshot>> {
        self.store.snapshot(&self.session_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store() -> (BudgetStore, tempfile::TempDir) {
        let dir = tempfile::TempDir::new().unwrap();
        let store = BudgetStore::open(&dir.path().join("budget.db")).unwrap();
        (store, dir)
    }

    #[test]
    fn reserve_accumulates_and_denies_over_limit() {
        let (mut s, _d) = store();
        s.ensure_session("s1", 1000, 100, 0).unwrap();
        assert!(matches!(
            s.reserve("s1", 600, 0).unwrap(),
            ReserveOutcome::Granted { .. }
        ));
        match s.reserve("s1", 600, 0).unwrap() {
            ReserveOutcome::Denied { reason, .. } => assert!(reason.contains("tokens")),
            other => panic!("esperaba Denied, llegó {other:?}"),
        }
    }

    #[test]
    fn settle_and_release_reconcile_the_reservation() {
        let (mut s, _d) = store();
        s.ensure_session("s1", 1000, 100, 0).unwrap();
        s.reserve("s1", 700, 10).unwrap();
        s.settle("s1", 700, 10, 500, 4).unwrap();
        let snap = s.snapshot("s1").unwrap().unwrap();
        assert_eq!(snap.tokens_used, 500);
        assert_eq!(snap.tokens_reserved, 0);
        assert_eq!(snap.cost_cents_used, 4);

        s.reserve("s1", 400, 0).unwrap();
        s.release("s1", 400, 0).unwrap();
        let snap = s.snapshot("s1").unwrap().unwrap();
        assert_eq!(snap.tokens_reserved, 0);
        assert_eq!(snap.tokens_used, 500);
    }

    #[test]
    fn ensure_session_does_not_reset_consumption() {
        let (mut s, _d) = store();
        s.ensure_session("s1", 1000, 100, 0).unwrap();
        s.reserve("s1", 500, 0).unwrap();
        s.settle("s1", 500, 0, 500, 0).unwrap();
        // Un "reinicio" de la sesión no devuelve presupuesto.
        s.ensure_session("s1", 1000, 100, 0).unwrap();
        let snap = s.snapshot("s1").unwrap().unwrap();
        assert_eq!(snap.tokens_used, 500);
    }

    #[test]
    fn stale_reservations_are_reconciled_without_refunding_usage() {
        let (mut s, _d) = store();
        s.ensure_session("s1", 1000, 0, 0).unwrap();
        s.reserve("s1", 800, 0).unwrap();
        // Simula un crash: la reserva queda pendiente.
        let freed = s.reconcile_stale_reservations("s1").unwrap();
        assert_eq!(freed, 800);
        let snap = s.snapshot("s1").unwrap().unwrap();
        assert_eq!(snap.tokens_reserved, 0);
        assert_eq!(snap.tokens_used, 0);
        // La sesión vuelve a admitir el peor caso.
        assert!(matches!(
            s.reserve("s1", 900, 0).unwrap(),
            ReserveOutcome::Granted { .. }
        ));
    }

    #[test]
    fn expired_deadline_blocks_new_work() {
        let (mut s, _d) = store();
        s.ensure_session("s1", 1000, 0, now_ms() - 1).unwrap();
        assert!(matches!(
            s.reserve("s1", 1, 0).unwrap(),
            ReserveOutcome::Expired { .. }
        ));
        assert_eq!(s.snapshot("s1").unwrap().unwrap().status, "Expired");
    }

    #[test]
    fn two_connections_cannot_oversubscribe() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("budget.db");
        let mut a = BudgetStore::open(&path).unwrap();
        a.ensure_session("shared", 1000, 0, 0).unwrap();
        let mut b = BudgetStore::open(&path).unwrap();

        assert!(matches!(
            a.reserve("shared", 600, 0).unwrap(),
            ReserveOutcome::Granted { .. }
        ));
        // El segundo proceso ve la reserva del primero y no puede repetirla.
        match b.reserve("shared", 600, 0).unwrap() {
            ReserveOutcome::Denied { .. } => {}
            other => panic!("esperaba Denied entre procesos, llegó {other:?}"),
        }
        let snap = a.snapshot("shared").unwrap().unwrap();
        assert_eq!(snap.tokens_reserved, 600);
    }

    /// Concurrencia **entre procesos**: dos binarios `lai` distintos intentan
    /// reservar el mismo saldo a la vez. Solo uno debe conseguirlo.
    ///
    /// Se usa el propio test como hijo: con `LAI_BUDGET_CHILD=<db>#<sesión>`
    /// el proceso reserva y sale. Es la prueba que el criterio C.4 del plan
    /// exige y que dos conexiones secuenciales no demuestran.
    #[test]
    fn concurrent_processes_cannot_oversubscribe() {
        let dir = tempfile::TempDir::new().unwrap();
        let db = dir.path().join("budget.db");
        {
            let mut s = BudgetStore::open(&db).unwrap();
            s.ensure_session("shared", 1000, 0, 0).unwrap();
        }

        let exe = std::env::current_exe().unwrap();
        let mut children = Vec::new();
        for _ in 0..4 {
            let child = std::process::Command::new(&exe)
                .args([
                    "--exact",
                    "--ignored",
                    "budget_store::tests::budget_child_reserve",
                    "--nocapture",
                ])
                .env("LAI_BUDGET_CHILD", format!("{}#shared", db.display()))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            children.push(child);
        }
        let granted = children
            .into_iter()
            .filter(|_| true)
            .map(|mut c| c.wait().unwrap().success())
            .filter(|ok| *ok)
            .count();

        // Cada hijo reserva 600 de 1000: exactamente uno debe conseguirlo.
        // `<= 1` solo pasaría trivialmente si ningún hijo llegara a reservar;
        // exigir 1 demuestra que el mecanismo funciona *y* que no sobreconcede.
        assert_eq!(
            granted, 1,
            "de 4 procesos pidiendo 600/1000 debe concederse exactamente 1, no {granted}"
        );
        let snap = BudgetStore::open(&db)
            .unwrap()
            .snapshot("shared")
            .unwrap()
            .unwrap();
        assert!(
            snap.tokens_reserved <= 600,
            "reservado={}",
            snap.tokens_reserved
        );
    }

    /// Cuerpo del proceso hijo del test de concurrencia.
    ///
    /// No es un test en sí: es el programa que ejecuta el hijo. Se marca
    /// `#[ignore]` para que la suite normal lo reporte como *ignored* en lugar
    /// de *ok* sin haber comprobado nada, y el padre lo invoca con `--ignored`.
    #[test]
    #[ignore = "cuerpo del proceso hijo; lo lanza concurrent_processes_cannot_oversubscribe con --ignored"]
    fn budget_child_reserve() {
        let spec = std::env::var("LAI_BUDGET_CHILD")
            .expect("LAI_BUDGET_CHILD debe estar definido al invocar este hijo");
        let (db, session) = spec.rsplit_once('#').expect("formato db#sesion");
        let mut store = BudgetStore::open(Path::new(db)).unwrap();
        let ok = matches!(
            store.reserve(session, 600, 0).unwrap(),
            ReserveOutcome::Granted { .. }
        );
        // El éxito se comunica por el código de salida del proceso.
        if ok {
            std::process::exit(0);
        }
        std::process::exit(3);
    }

    #[cfg(unix)]
    #[test]
    fn cpu_time_is_measured_not_estimated() {
        // Debe devolver un valor y no decrecer tras trabajo real.
        let before = cpu_time_ms().expect("getrusage disponible en Unix");
        let mut acc = 0u64;
        for i in 0..200_000u64 {
            acc = acc.wrapping_add(i.wrapping_mul(3));
        }
        std::hint::black_box(acc);
        let after = cpu_time_ms().unwrap();
        assert!(after >= before, "el tiempo de CPU no debe retroceder");
    }

    #[test]
    fn workspace_total_sums_every_session() {
        let (mut s, _d) = store();
        s.ensure_session("a", 1000, 0, 0).unwrap();
        s.ensure_session("b", 1000, 0, 0).unwrap();
        s.reserve("a", 100, 0).unwrap();
        s.settle("a", 100, 0, 100, 0).unwrap();
        s.reserve("b", 50, 0).unwrap();
        s.settle("b", 50, 0, 50, 0).unwrap();
        let (used, _) = s.workspace_total().unwrap();
        assert_eq!(used, 150, "debe sumar ambas sesiones");
    }

    #[test]
    fn workspace_cap_blocks_over_the_aggregate() {
        let (mut s, _d) = store();
        s.ensure_session("a", 1000, 0, 0).unwrap();
        s.reserve("a", 100, 0).unwrap();
        s.settle("a", 100, 0, 100, 0).unwrap();
        assert!(s.check_workspace_cap(150, 40).is_ok());
        assert!(s.check_workspace_cap(150, 60).is_err());
        // 0 = sin tope.
        assert!(s.check_workspace_cap(0, 10_000).is_ok());
    }

    #[test]
    fn events_are_recorded_for_audit() {
        let (mut s, _d) = store();
        s.ensure_session("s1", 1000, 0, 0).unwrap();
        s.reserve("s1", 100, 0).unwrap();
        s.settle("s1", 100, 0, 90, 0).unwrap();
        let events = s.events("s1").unwrap();
        let kinds: Vec<&str> = events.iter().map(|(k, _, _)| k.as_str()).collect();
        assert_eq!(kinds, vec!["reserve", "settle"]);
    }
}
