# Cambios 2026-12-31 — Servicio Regla 30 (diagnóstico + KPIs) y alineación de tablas

**Reglas**: 10 (antes/después), 17 (fuentes), 24 (límites declarados), 30 (servicio), 32 (revisión de progreso).
**Autor**: agente lai (host Windows `C:\DESA\lai`), rama `master`.

## 1. Contexto

Revisión del Roadmap (`python scripts/progress_review.py` → **CUMPLE**) detectó:

- Servicio de especialización (Regla 30): sección «Sin KPIs del servicio todavía».
- Estado vivo del servicio (ciclo 30, `phase=error`, `last_error='NoneType' object has
  no attribute 'get'`) **no recuperable en este host**: `state.json`, `registry.jsonl`,
  `kpis.json` y `reports/` están en `.gitignore` (líneas 111–128) y no existen aquí;
  el servicio corrió en la máquina Linux (`/home/kubuntu/...`), no en WSL de este equipo.
- Tablas `ROADMAP_STATUS_TABLE.md` / `ROADMAP_DETAILED_TABLE.md` desalineadas con la
  evidencia de 2026-12-30/31 (64 runs SWE, LoRA v12, servicio caído).

## 2. Investigación (Regla 17)

| Fuente | Qué aporta |
|---|---|
| Documentación oficial Python — `dict.get` (docs.python.org/3/library/stdtypes.html#dict.get) | `d.get(k, {})` devuelve **el valor almacenado** si la clave existe, aunque sea `None`; por eso `summary.get("base", {})` con `"base": null` devuelve `None` y el `.get` siguiente revienta con `AttributeError: 'NoneType' object has no attribute 'get'`. |
| Documentación oficial Python — `traceback.format_exc` (docs.python.org/3/library/traceback.html) | Captura el traceback completo de la excepción en curso para registrarlo sin perder la causa raíz. |
| `DOCS/REGLAS_METAPROYECTOS.md` (P1 verificación/fail-fast), `DOCUMENTACION_REGLAS.md` Reglas 24/30/32 | Fail-closed ante datos ausentes; declarar el límite en vez de inventar la causa; KPIs trazables. |
| Evidencia local: `scripts/training_service.py`, `tests/test_training_service.py` | Ver §3. |

## 3. Diagnóstico del `AttributeError` del ciclo 30

Ruta: `main` → `run_cycle` (`mode="train"`) → excepción capturada en `main`
(`state["last_error"] = str(exc)`).

Revisado y descartado por lectura de código (los receptores están protegidos):
`capacity_knobs_of(None)` (guard `if not hypothesis`), `baseline_best` (`if best and ...`),
`evaluate_pair` (lanza `RuntimeError` en rc≠0, nunca devuelve `None`),
`agentic_ab.summarize` (siempre `dict`), líneas 901/1110 (`(best or {}).get`, guard de `state.get('best')`).

Receptores **sin protección** (coinciden exactamente con el mensaje del error):

1. `check_timeout_rate`: `summary.get(arm, {}).get("n")` → si `summary` es `None`
   o el brazo es `null` en el JSON, el primer `.get` devuelve `None` y el segundo revienta.
2. `baseline_trainable_params`: `json.loads(metrics.json)` con contenido `null` →
   `data.get(...)` → `AttributeError` **no cubierto** por el `except (OSError, ValueError, TypeError)`.
3. `run_cycle`: `train_metrics = json.loads(metrics.json)` sin comprobar que sea `dict`
   → `train_metrics.get(...)` posterior revienta igual.
4. `unblocker.kpi_snapshot`: `max(row["cycle"] ...)` → `KeyError` si una fila aceptada
   no lleva `cycle` (manifestación distinta, misma familia).

**Límite declarado (Regla 24):** el `state.json`/log del ciclo 30 no están en este host,
por lo que **no se puede probar cuál de los tres caminos fue el real**. Se endurecen los
cuatro (fail-closed) y se registra el traceback completo para que el próximo fallo sea
diagnóstico en una sola lectura. No se declara causa raíz, se declara la limitación.

## 4. Cambios (antes → después)

| Archivo | Antes | Después |
|---|---|---|
| `scripts/training_service.py` | `check_timeout_rate` revienta con `AttributeError` ante resumen/brazo no-dict | Rechazo fail-closed con mensaje (`resumen ausente o no-dict`, `<brazo>: resumen del brazo ausente o no-dict`); `evaluate_pair` lo propaga como `evaluación <tag> rechazada: …` |
| `scripts/training_service.py` | `metrics.json` = `null` → `AttributeError` en `baseline_trainable_params` y en `train_metrics` (2 sitios) | `isinstance(..., dict)`; si no es dict → `None`/`{}` |
| `scripts/training_service.py` | `state["last_error"] = str(exc)` (solo mensaje) | `"<Tipo>: <mensaje>"` + **traceback completo al log** del servicio |
| `scripts/unblocker.py` | `last_accepted_cycle` revienta con `KeyError: 'cycle'` | Solo cuenta filas con `cycle` entero (`isinstance`) |
| `scripts/progress_review.py` | KPIs solo si existía `kpis.json` (gitignored → casi nunca) | Nueva función `service_kpis(service_dir)`: recalcula desde `registry.jsonl` con `unblocker.kpi_snapshot`; sin `registry.jsonl` devuelve `{}` **y aviso explícito** (`servicio sin registry.jsonl ni kpis.json en este host …`, o `hay kpis.json pero no registry.jsonl … KPIs no verificables`) |
| `ROADMAP_STATUS_TABLE.md`, `ROADMAP_DETAILED_TABLE.md` | Evidencia de 2026-12-23 | Alineadas 2026-12-31 (64 runs SWE, 6/30 = 20,0 %, McNemar p=0,03125, cat 14=78; LoRA v12 58/62, cat 13=65; servicio sin estado recuperable) |
| `tests/test_training_service.py` | 20 tests | **22** (+`test_timeout_rate_guard_rejects_malformed_summary`, +`test_baseline_trainable_params_tolerates_null_metrics`) |
| `tests/test_progress_review.py` | 9 tests | **11** (+`test_service_without_registry_reports_missing_kpis`, +`test_kpis_are_recomputed_from_registry`) |
| `tests/test_progress_review.py` | — | Cubre además el guard de `last_accepted_cycle` (fila aceptada sin `cycle`) |

## 5. Verificación (antes/después)

| Comando | Antes | Después |
|---|---|---|
| `python -m pytest tests/test_training_service.py -q` | 20 passed | **22 passed** |
| `python -m pytest tests/test_progress_review.py -q` | 9 passed | **11 passed** |
| `python scripts/progress_review.py --check` | CUMPLE, «Sin KPIs del servicio todavía» | **CUMPLE** + aviso explícito `! servicio sin registry.jsonl ni kpis.json en este host (estado en la máquina Linux, Regla 30)` |
| `python scripts/check_autonomy_scores.py` | OK | **OK** |
| `python -m py_compile scripts/training_service.py` | — | OK |

Ningún test nuevo puede pasar sin el fix (reproducen el `AttributeError`/`KeyError` originales).

## 6. Pendiente (no hecho aquí)

- Re-arrancar el servicio en la máquina Linux (Estado+GPU+Ollama) y recuperar sus KPIs:
  sin `registry.jsonl` en este host no hay KPIs que publicar (Regla 24: no se inventan).
- Causa raíz exacta del ciclo 30: quedará resuelta con el traceback que ahora se registra.
