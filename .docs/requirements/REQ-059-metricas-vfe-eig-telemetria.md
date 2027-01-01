---
id: REQ-059
titulo: Métricas de VFE/EIG en telemetría y registro SWE
estado: Borrador
prioridad: P1
version: 0.1
fecha_creacion: 2026-12-23
responsable: Operador de lai
---

# REQ-059 — Métricas de VFE/EIG en telemetría y registro SWE

## Contexto

`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2 y `DOCS/PENDIENTES_2026-12-09.md`
R14 piden registrar la traza de energía libre (`free_energy_trace.jsonl`) junto
a `registry.jsonl` y medir (tokens/tarea, resueltas/intentadas) con y sin bucle
FEP en la misma muestra ($n\ge30$, Regla 12) para poder afirmar —o refutar— que
la inferencia activa aporta.

Hoy `lai_rust/src/telemetry.rs` **sí** implementa `record_free_energy_step`
(evento de telemetría) y `append_free_energy_trace` (anexa a
`free_energy_trace.jsonl`), y hay tests que los ejercitan. **Lo que falta** es
el llamador real: que el bucle de `auto`/`plan` emita estos pasos y que las
métricas se agreguen al registro SWE con denominador e IC Wilson.

## Requisito

lai debe emitir por paso de inferencia activa un evento de telemetría y una
línea en `free_energy_trace.jsonl` (VFE, EFE por acción, EIG por acción, acción
elegida), y agregar esas trazas a las métricas de registro SWE (tokens/tarea,
resueltas/intentadas) con denominador y IC Wilson 95 %, comparando con y sin
bucle FEP en la misma muestra.

## Criterios de aceptación

- [x] El bucle real de agente (`auto` o `plan execute`) llama a
      `record_free_energy_step` y `append_free_energy_trace` en cada paso de
      inferencia activa (hoy sólo lo hacen tests).
- [x] `free_energy_trace.jsonl` se crea/anexa (nunca se trunca) cuando hay
      `log_dir`; sin `log_dir` devuelve `false` visible, no un éxito falso.
- [x] Cada línea contiene `step`, `free_energy`, `expected_free_energy`, `eig`,
      `action` y `timestamp` (esquema ya emitido por la función).
- [x] Existe un agregador que calcula tokens/tarea y resueltas/intentadas con
      denominador e IC Wilson 95 % (reutilizando `lai_rust/src/estimate.rs`),
      marcando `PRELIMINAR` si $n<30$ (Regla 12).
- [ ] Comparación con/sin bucle FEP sobre la misma muestra, registrada sin
      presentar cifras externas como propias (Regla 11/Regla 12).
      **Pendiente:** requiere corridas reales con/sin FEP; el agregador
      `FepComparison` está listo pero `n < 30` por brazo ⇒ PRELIMINAR.
- [x] Test que puede fallar: sin `log_dir`, `append_free_energy_trace` devuelve
      `false`; con `log_dir`, la línea existe y es JSON válido con los campos.
- [x] Se documenta que la agregación SWE con/sin FEP **no** está completa hasta
      tener $n\ge30$ (no inflar estado).

## Trazabilidad

- `lai_rust/src/telemetry.rs` — `record_free_energy_step`,
  `append_free_energy_trace` (implementados y con tests), **`current_log_dir`**
  (helper para el llamador); llamador real en `commands.rs::cmd_auto`
  (tras `select_tools` con Active Inference + por iteración del bucle).
- `lai_rust/src/estimate.rs` — IC Wilson / cota de regla de tres para el
  agregador SWE; **`FepRunSample`, `FreeEnergyAggregate`, `FepComparison`,
  `aggregate_free_energy_trace`** (REQ-059, 2026-12-31).
- `lai_rust/src/active_inference.rs` — `vfe_step`, `efe_plan`,
  `information_gain`, `one_step_efe` (productores de VFE/EFE/EIG por paso).
- `swebench/registry.py` / `swebench/data/registry.jsonl` — registro de corridas
  (Regla 13); `DOCS/REGISTRO_SWE.md` generado.
- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.1 (Fase 0) y §11.2;
  `DOCS/PENDIENTES_2026-12-09.md` R14.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-23 | Lectura de `lai_rust/src/telemetry.rs` (`record_free_energy_step`, `append_free_energy_trace` y tests) | Funciones implementadas y probadas; sin llamador en el bucle de agente real. |
| 2026-12-31 | `cargo test --lib fep_aggregate` / `fep_comparison` / `aggregate_free_energy_trace` / `free_energy_trace` | 6 tests OK: Wilson+PRELIMINAR n<30, completo n≥30, traza JSONL, no-op sin log_dir. Llamador real añadido en `cmd_auto`. |

## Notas

- **Estado honesto (2026-12-31):** implementado = emisión/append de traza +
  tests + **llamador real en `auto`** (Tool RAG con Active Inference) +
  **agregador `FepComparison`** con Wilson/PRELIMINAR; falta = corridas reales
  con/sin FEP hasta $n\ge30$ por brazo para afirmar o refutar mejora.
- Regla 12: cualquier cifra de mejora debe ser estimación con denominador, IC
  Wilson 95 % y contexto; $n<30$ es PRELIMINAR.
- Regla 14: la traza permite medir reducción de tokens; no se declara mejora sin
  la comparación pareada.
