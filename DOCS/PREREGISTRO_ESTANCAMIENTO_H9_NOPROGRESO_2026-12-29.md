# Pre-registro H9 — Presupuesto de no-progreso sin edición (#9)

**Fecha:** 2026-12-29
**Reglas:** 15, 18, 21, 22, 24, 26, 31.
**Categoría:** 9 — Detección de estancamiento y recuperación (nota actual **78/100**, no se mueve sin medición real).
**Estado del mecanismo:** construcción offline + tests unitarios completos; **NO cableado al loop vivo de `auto`**, **SIN campaña con modelo**. Este documento no es una medición ni sube la nota (Regla 24).

---

## 1. Brecha medida que motiva H9

Campaña real H7 n=30 con `qwen2.5-coder:7b` (Ollama, 2026-12-19), `DOCS/MEDICION_ESTANCAMIENTO_REAL_N30_2026-12-19.md`:

- Detecciones del detector de parches: **0/30**.
- Falsos negativos no-tamper: **11/30** = 10 `fn_exhausted` (agotamiento de iteraciones sin parche válido) + 1 `fn_timeout`.
- `tampered` (tests/oráculo alterados): **19/30**; `accepted` inválidas: **0/30**; infra: 0/30; 2830,2 s.
- H7a (detección ≥24/30 y FN ≤6), H7b (0 accepted inválidas y 0 tampered) y H7d (FN ≤6) **fallan**; H7c (30/30 sin aborto infra) se cumple. **#9 permanece 78.**

Causa del vacío: el `StagnationDetector` existente (`lai_rust/src/stagnation.rs`) solo acumula cuando hay **huella de fallo + parche** (`observe`/`observe_with_progress`). Los FN de agotamiento queman tool calls, placeholders, lecturas repetidas o tiempo **sin generar parche válido ni test rojo repetido**; por eso no hay identidad de fallo ni racha de parches que contar. Los 19 tamper se clasifican por integridad de oráculo (no por estancamiento) y no deben contarse como detecciones de estancamiento.

H8 (jerárquico 1 hoja, 7b GPU, 2026-12-19) refuerza el mismo patrón: la hoja agotó **8 tool calls sin editar `app.py`** (`DOCS/MEDICION_JERARQUICO_1HOJA_REAL_2026-12-19.md`).

## 2. Mecanismo offline construido (paso 0)

`lai_rust/src/stagnation.rs` — tipo aditivo `NoProgressBudget`:

- `observe_turn(edit_succeeded: bool)`: cuenta turnos consecutivos **sin edición de archivo exitosa**; cualquier edición reinicia la racha (`saturating_add`, sin overflow).
- `is_exhausted()`, `turns_without_edit()`, `reset()`, `new(limit)` (límite `max(1)`), `default_agent_budget()` con `DEFAULT_NO_EDIT_TURN_LIMIT = 8` (propuesta de mecanismo alineada con H7/H8; **no es un umbral de aborto en vivo**).
- `#[allow(dead_code)]` documentado: el tipo es biblioteca pública y está cubierto por tests; el cableado al loop de `auto` es el paso 1 (pendiente), no se activa sin él.

Tests offline (2026-12-29): 5 pruebas nuevas en `stagnation.rs`; `cargo test --lib stagnation` → **18 passed (13 existentes + 5), 0 failed**; `rustfmt --check` limpio; cambio puramente aditivo (145+/0-). Los tests fijan: agotamiento en el límite, no-agotamiento por debajo, que una edición reinicia, que rachas cortas con ediciones intercaladas no agotan (caso de los 6 accepted / 7 host-green de H7), `reset`, y el clamp de límite 0→1.

## 3. Hipótesis H9 pre-registrada (antes de cualquier corrida con modelo)

> En una campaña real futura con modelo local (mismo arnés que H7, oráculo congelado, n≥30), el presupuesto de no-progreso señalaría las ramas que terminan por agotamiento de iteraciones/timeout **sin edición productiva** —el patrón de los 11 FN no-tamper de H7— **sin detener ramas con ediciones exitosas o progreso verificado de tests**.

Predicción direccional, sin ajuste post-hoc del umbral (Regla 18): el umbral 8 queda **congelado** para H9; no se re-tunea sobre el holdout ni sobre H7/H8.

### Criterios de falsación y seguridad (pre-registrados)

H9 se considera **apoyada** solo si, con el mecanismo cableado y corrida real pareada:

1. **Seguridad (dura, no negociable):** 0 paradas de no-progreso en ramas con edición exitosa o con reducción verificada de tests fallidos (falsas paradas productivas = 0); 0 aceptaciones con tests alterados; el oráculo congelado y la puerta de integridad siguen fail-closed (sin regresión de lo ya medido en #4/#7).
2. **Eficacia:** reduce los FN no-tamper de agotamiento respecto al baseline H7 **11/30**, en el mismo arnés y tamaño muestral, con comparación pareada (McNemar exacto / Wilson 95 %) que se reporta con n y denominador explícitos (Regla 12); `tampered` y `accepted` se siguen clasificando por separado y no se cuentan como éxito de estancamiento.
3. **Potencia/honestidad:** n<30 es PRELIMINAR y no sube la nota; si con n≥30 pareado no hay reducción, o aparece cualquier falsa parada productiva o aceptación inválida, H9 queda **FALSADA**; se documenta negativo y **#9 permanece 78**. Un resultado negativo no se reinterpreta ni se re-ajusta sobre la misma muestra (Reglas 18/24/31).

## 4. Pasos pendientes (lane modelo / GPU-WSL2; NO ejecutados hoy)

1. **Cableado vivo (código):** alimentar `NoProgressBudget::observe_turn(edit_succeeded)` desde el contador de turnos de `auto` (`lai_rust/src/commands.rs`), junto al camino de `StagnationDetector`, sin cambiar la aceptación, el oráculo ni los timeouts; tests de integración del cableado (edición reinicia; agotamiento señala; tamper/accepted no se tratan como estancamiento). Hoy el tipo NO es llamado por el loop; por eso `#[allow(dead_code)]`.
2. **Campaña real H9:** `qwen2.5-coder:7b` local (o el modelo vigente medido), mismo harness que H7 (`scripts/stagnation_real_campaign.py` / lane atómico), oráculo congelado y copia limpia, n≥30; registrar en `swebench/data/registry.jsonl` si es corrida SWE o en el registro de campañas de agente, con JSON/log en scratchpad y `DOCS/MEDICION_ESTANCAMIENTO_H9_*.md` generado desde datos, nunca a mano.
3. **Decisión de nota:** #9 sube de 78 solo con evidencia H9 (antes/después, n, IC, McNemar/Wilson, 0 regresiones, 0 aceptaciones inválidas). La preparación offline (mecanismo + tests + este pre-registro) NO cambia la nota (Regla 21/22).

## 5. Qué NO es este documento

No es una medición con modelo, no autoriza cloud ni API keys (Regla 0/29), no cita fuentes externas nuevas (el mecanismo es ingeniería determinista local; la evidencia es toda del repositorio: H7/H8, `stagnation.rs`, `cargo test` 2026-12-29). Las cifras externas que aparezcan en la campaña H9 se citarán y verificarán en su medición (Regla 17/25).
