# Cambio 2027-01-01 — Memoria 4-tier: invalidación por archivo editado + hit-rate por tier (Tema 15 / REQ-040)

- **Reglas**: 10 (antes/después), 14 (tokens/contexto), 17 (fuentes primarias),
  18/22 (avance verificable), 24 (fidelidad al alcance), 32 (revisión de
  progreso), 38 (anti-regresión: tests permanentes).
- **Fecha**: 2027-01-01
- **Rama**: `windows`

## Problema

El Tema 15 del roadmap (`ROADMAP_DETAILED_TABLE.md` y `ROADMAP_STATUS_TABLE.md`)
decía: «Falta: integración completa en loop `auto`/`plan execute`; invalidación
automática tras ediciones; métricas hit-rate por tier». Al verificar contra el
código real:

- **Integración en `auto` ya existía**: `commands.rs::cmd_auto` inyecta
  recuerdos episódicos vía `search_episodic_merged` (bloque `<memoria_previa>`)
  y escribe memoria episódica en la closure `record_episodic_memory`.
- Huecos reales confirmados:
  1. **Invalidación automática**: REQ-040 exige «Invalidación: TTL, manual, por
     obsolescencia (cambio de archivo referenciado)». Existía invalidación por
     manual/TTL/tool-hash, pero no por edición de archivo.
  2. **Métricas hit-rate por tier**: no había contador ni salida de visitas por
     tier (episódica/semántica/procedural/trabajo).
  3. **`plan execute`**: sigue sin integración (fuera de este cambio, queda
     anotado como pendiente en roadmap).

## Antes

- `MemoryStore` sin método para invalidar recuerdos referentes a un archivo
  editado (`invalidate_by_file_change` inexistente).
- `telemetry.rs` sin evento `MemoryLookup` ni estadísticas hit-rate por tier.
- `lai auto` y `lai metrics` sin resumen de hit-rate de memoria.

## Después

1. `lai_rust/src/memory_store.rs`
   - `MemoryStore::invalidate_by_file_change(&self, changed_path: &str) -> Result<u64, String>`:
     marca `invalidated_by = "file-changed:<ruta normalizada>"` + `invalidated_at`
     para memorias activas que referencian el archivo:
     - tag `file:<ruta>` (con normalización `\`→`/`, quita prefijo `./`),
     - `metadata["file"]` (string),
     - `metadata["files"]` (array de strings).
   - Helpers libres `normalize_memory_path` y `references_file`.
   - Tests permanentes `memory_store::file_invalidation_tests` (2).
2. `lai_rust/src/telemetry.rs`
   - Nueva variante `TelemetryEventKind::MemoryLookup { hits, hit, hits_by_tier }`.
   - `MemoryHitRateStats` (`lookups`, `lookups_with_hits`, `hit_rate`,
     `total_hits`, `hits_by_tier`), función pura `aggregate_memory_hit_rate`,
     `get_memory_hit_rate_stats`, `record_memory_lookup(task_id, &hits_by_tier)`.
   - Test permanente `telemetry::tests::memory_hit_rate_aggregates_overall_and_by_tier`.
3. `lai_rust/src/commands.rs`
   - `cmd_auto` registra `record_memory_lookup(&task_id, &hits_by_tier)` en cada
     consulta episódica; helper `memory_hits_by_tier(&[SearchResult])`.
   - `record_episodic_memory` invalida recuerdos por cada archivo de
     `session_edited` (aviso `🧠 Memoria: N recuerdo(s) invalidado(s) por archivos editados.`).
   - `cmd_auto` y `cmd_metrics` muestran bloque `Memoria (REQ-040)` con hit
     rate global y desglose por tier cuando hubo consultas. En `cmd_metrics`
     las estadísticas se leen **antes** del lock de `TELEMETRY` (evita
     deadlock por doble lock, mismo patrón documentado en `telemetry.rs`).
   - Test permanente `commands::memory_tier_tests::memory_hits_are_counted_per_tier`.
4. Roadmap actualizado con la evidencia real (solo texto de evidencia; notas y
   % sin tocar — Regla 21): `ROADMAP_DETAILED_TABLE.md` (Tema 15),
   `ROADMAP_STATUS_TABLE.md` (Tema 15), `TOP10_IMPROVEMENTS.md` (§8 estado
   parcial 2027-01-01).

## Fuentes (Regla 17)

- Primarias (contrato del proyecto):
  - `.docs/requirements/REQ-040-memory.md` — tiers, procedencia, invalidación
    «TTL, manual, por obsolescencia (cambio de archivo referenciado)».
  - `lai_rust/src/memory_store.rs` (API existente `invalidate_by_tool_hash`,
    `SearchResult`, tags/metadata) y `lai_rust/src/telemetry.rs` (patrón de
    eventos y agregación `CacheHitRate`).
  - `TOP10_IMPROVEMENTS.md` §8 (pasos 8.2/8.3) como plan de referencia.
- No se usaron cifras externas; toda la evidencia es ejecución local del host
  Windows (fecha 2027-01-01).

## Evidencia (2027-01-01, host Windows)

| Comprobación | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --lib -- -D warnings` | OK (2m33s, 0 avisos) |
| `cargo test --lib file_invalidation_tests` | **2 passed / 0 failed** |
| `cargo test --lib memory_hit_rate` | **1 passed / 0 failed** |
| `cargo test --lib memory_tier_tests` | **1 passed / 0 failed** |

## Reversibilidad

Cambio aditivo y local (3 archivos Rust + texto de roadmap/docs). Rollback =
revert del commit. No altera presupuestos, rutas protegidas ni ejecución de
herramientas; la telemetría nueva es aditiva (evento JSON con `serde` tag).

## Relación con Regla 38

Se añaden tests permanentes para cada comportamiento nuevo (invalidación por
archivo, agregación hit-rate, conteo por tier) en `cargo test --lib`, de modo
que una regresión queda detectada. No se corrigió un fallo reproducido
existente: es un avance funcional, no un fix, por lo que no aplica la
demostración falla-antes/pasa-después.

---

Assisted-by: mimo-v2.6-flash (token-plan-sgp)
