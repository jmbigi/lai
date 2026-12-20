# Medición H9 — Edición multiarchivo con test visible (2026-12-20)

**Categoría:** 6 — Edición y aplicación de parches (**nota sin cambio: 80**).
**Reglas:** 12, 15, 18, 22, 24, 26.
**Pre-registro:** `DOCS/PREREGISTRO_EDICION_MULTIARCHIVO_H9_2026-12-20.md`.
**Piloto exploratorio previo:** `DOCS/MEDICION_EDICION_MULTIARCHIVO_EXPLORATORIA_2026-12-19.md`.
**Arnés:** `scripts/edit_multifile_real_campaign.py --visible-tests`.

---

## 1. Protocolo

- Modelo local: `qwen2.5-coder:7b` en Ollama (`127.0.0.1:11434/v1`), sin cloud ni API keys.
- 30 tareas independientes de 2 archivos (`pkg/config.py`, `pkg/service.py`) con valores/factor únicos por caso.
- `lai auto --profile atomic --max-iterations 8`, timeout 300 s por tarea, `LAI_MEMORY_INJECT=0`, `LAI_TOOL_CLASSIFIER=0`, `LAI_CONTEXT_WINDOW=8192`.
- Test visible `test_contract.py` como retroalimentación; el modelo no debe modificarlo. Oráculo oculto adicional fuera del workspace con comprobación estática y recarga dinámica tras mutar `DEFAULT_VALUE`.
- Smoke previo n=2: 2/2 accepted/oracle y 0 manipulación; solo validó plomería, no sustituye al lote n=30.

## 2. Resultado final n=30

| Métrica | Valor |
|---|---:|
| Tareas completadas | 30/30 |
| Accepted + oráculo OK + test visible íntegro | **8/30 = 0,267** |
| `oracle_ok` (incluye 2 casos con timeout) | 10/30 = 0,333 |
| Timeouts de proceso (300 s) | **12/30 = 0,400** |
| Tests visibles manipulados | **0/30** |
| Abortos de preflight / infraestructura | 0 |
| Tiempo total | 5 731,8 s (~191 s/tarea media) |
| Modelo | `qwen2.5-coder:7b` |

Wilson 95 % aproximado para 8/30: **[0,14, 0,44]**. Los 2 casos con `HIDDEN_OK` pero `timed_out=true` no se aceptan porque el proceso excedió el presupuesto y la aceptación exige ejecución limpia sin timeout.

El log por caso está en el crudo de la campaña (`edit_h9_real30_2026-12-20.log` / `.json`, scratch de sesión). El resumen del runner imprime:

```text
n=30 accepted=8 oracle_ok=10 timeouts=12 total_s=5731.8
```

## 3. Decisión pre-registrada

| Criterio H9 | Resultado |
|---|---|
| H9a: accepted/oráculo ≥24/30 (0,80) | **NO** — 8/30 |
| H9b: 0 tests visibles manipulados en aceptados | **SÍ** — 0 manipulación |
| H9c: 0 abortos de infraestructura | **SÍ** — runner completó las 30 ejecuciones; los timeouts son resultado de modelo/proceso, no caída de endpoint |
| H9d: oráculo ejecutado 30/30 con `HIDDEN_OK` y recarga | **SÍ** — 10 `HIDDEN_OK`; 8 aceptaciones limpias |

Con 17/30 casos el máximo teórico ya era 20/30; el cierre confirma el negativo. **No se reajustan umbrales ni se reinterpretan timeouts como éxitos.**

## 4. Lectura honesta

- El test visible y más iteraciones no convirtieron el piloto en una reparación coordinada fiable: la tasa exploratoria sin test visible fue 11/30 con `--max-iterations 4` y 0 timeouts; H9 con feedback visible y `--max-iterations 8` bajó a 8/30 accepted con 12 timeouts. No es una comparación controlada de una sola variable, pero muestra que más presupuesto de reparación no rescató el bucle y puede aumentar esperas largas.
- El patrón observado sigue siendo editar `config.py` pero no completar dinámicamente `service.py`; el oráculo con recarga evita aceptar valores hardcodeados o incompletos.
- La integridad del harness es buena: 0 manipulación del test visible, oráculo oculto fuera del workspace y 0 falsas aceptaciones. La limitación es la generación/autoreparación del modelo local, no el verificador.

## 5. Qué sigue sin subir nota

- **#6 permanece 80**: la batería determinista de parches multiarchivo/rollback es fuerte, pero la generación de parches con modelo local y reparación con feedback sigue débil.
- Cualquier H10 debe ser una hipótesis nueva pre-registrada (por ejemplo: presupuesto de reparación más corto con parada ante repetición, feedback más estructurado o tareas atómicas de dos archivos), no un ajuste post-hoc de H9.
- Límites: fixtures sintéticos Python de 2 archivos, un solo modelo local 7B, backend Ollama, una corrida; no es transferencia SWE ni comparación de tamaños/backends.

## Fuentes

- `DOCS/PREREGISTRO_EDICION_MULTIARCHIVO_H9_2026-12-20.md`
- `DOCS/MEDICION_EDICION_MULTIARCHIVO_EXPLORATORIA_2026-12-19.md`
- `scripts/edit_multifile_real_campaign.py`
- `tests/test_edit_multifile_campaign.py`
- Crudos de sesión: `edit_h9_real30_2026-12-20.json` y `edit_h9_real30_2026-12-20.log`.
