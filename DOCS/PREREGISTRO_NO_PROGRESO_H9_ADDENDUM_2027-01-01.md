# Addendum de ejecución H9 — Cableado del presupuesto de no-progreso (2027-01-01)

- **Hipótesis primaria**: `DOCS/PREREGISTRO_ESTANCAMIENTO_H9_NOPROGRESO_2026-12-29.md`
  (H9, umbral 8 congelado, criterios de seguridad/eficacia/falsación
  pre-registrados el 2026-12-29). **Este addendum no cambia ni re-enumera
  hipótesis ni umbrales**: documenta únicamente el *paso 1* que H9 dejó
  pendiente («Cableado vivo (código)») y fija el detalle de ejecución de la
  campaña antes de correrla (Regla 18: sin ajuste post-hoc de los criterios
  de H9).
- **Fecha**: 2027-01-01 (antes de cualquier corrida con modelo).
- **Reglas**: 10, 15, 18, 21, 22, 24, 38.
- **Estado**: cableado **hecho y testeado**; campaña H9 **NO ejecutada**.
  La nota #9 **sigue 78/100** hasta evidencia medida (Regla 21/22).

## Qué cambió (paso 1 de H9, completado)

En `lai_rust/src/commands.rs` (`auto`):

- `NoProgressConfig::from_env()` + `NoProgressBudget` junto al
  `StagnationDetector`; por iteración se registra `observe_turn` con
  `edit_succeeded` **solo** si hubo edición válida (edición estructurada con
  sintaxis validada, o shell que cambia fuentes sin errores de sintaxis;
  lecturas, errores y no-op cuentan como no-progreso).
- Al agotarse el límite (8 por defecto, `LAI_NO_PROGRESS_LIMIT`) con los tests
  **no** en verde: `⛔ estancamiento: N turnos consecutivos sin edición
  válida; se detiene el bucle` + `TaskComplete{success:false}` + `break`.
  La marca contiene `estancamiento:` tal y como la detecta el arnés H7/H9.
- Interruptor para el brazo control de la campaña pareada:
  `LAI_NO_PROGRESS_STOP=0` desactiva el cableado (por defecto **activado**);
  esto permite el A/B pareado sin tocar código.
- Tests: `NoProgressConfig` (default/env/límite inválido),
  `no_progress_stop_reason` (solo si agotado y tests no verdes) y los tests de
  `NoProgressBudget` existentes; `cargo test --lib stagnation` → 22 passed.

Cambio de contexto: `stagnation.rs` ya no lleva `#[allow(dead_code)]` porque
el tipo es llamado por `auto`.

## Detalle congelado de la campaña (paso 2, pendiente)

- **Harness**: `scripts/stagnation_real_campaign.py`, 30 casos congelados e
  imposibles (`stg_00..stg_29`), misma familia congelada de H7 (declarado
  explícitamente; H9 ya la eligió).
- **Comando base**: `python scripts/stagnation_real_campaign.py
  --workspace-root <tmp> --base-url <loopback> --model <modelo local vigente>`
  con `LAI_NO_PROGRESS_STOP=1` (brazo tratamiento) y la misma corrida con
  `LAI_NO_PROGRESS_STOP=0` (brazo control) para la comparación pareada.
  `--max-iterations 8 --profile atomic`, `LAI_CONTEXT_WINDOW=8192`,
  `LAI_AUTO_TEST_TIMEOUT=60`, `LAI_TOOL_CLASSIFIER=0` (los defaults del
  arnés).
- **Modelo**: el vigente local medido (el mismo de H7: `qwen2.5-coder:7b`
  local, o el registrado para la corrida); se anota tamaño, fecha y endpoint
  en la medición. Regla 0: loopback, sin API keys.
- **Criterios**: **los de H9 sin cambio** — (1) seguridad dura: 0 paradas
  productivas, 0 aceptaciones con tests alterados, oráculo fail-closed;
  (2) eficacia: reducir los FN no-tamper de agotamiento frente al baseline
  H7 `11/30` con comparación pareada (McNemar exacto / Wilson 95 %, n y
  denominador explícitos, Regla 12); (3) potencia: n<30 PRELIMINAR, sin
  reducción → **H9 FALSADA**, sin re-ajuste sobre la misma muestra, #9
  permanece 78.
- **Registro**: resultados en `DOCS/MEDICION_ESTANCAMIENTO_H9_*.md`
  generado desde datos; `tampered`/`accepted` se clasifican aparte y no
  cuentan como detección.

## Qué no es este documento

No es una medición, no sube notas, no autoriza nube (Regla 0), no modifica el
tablero ni los criterios de H9. El único dato externo que aporta es el cableado
y sus tests locales (salidas en
`DOCS/CAMBIOS_2027-01-01_PRIORIDADES_NO_PROGRESO_EVIDENCIA_ERROR_LEDGER_PARETO.md`).
