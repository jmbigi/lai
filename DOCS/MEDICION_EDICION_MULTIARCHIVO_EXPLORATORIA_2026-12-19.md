# Medición exploratoria — Edición multiarchivo con modelo real (#6) — 2026-12-19

**Categoría:** 6 — Edición y aplicación de parches (**nota sin cambio: 80**).
**Reglas:** 12, 15, 17, 18, 22, 24, 26.
**Arnés:** `scripts/edit_multifile_real_campaign.py` (nuevo; piloto exploratorio, **no** gate H9 pre-registrado de subida).

## Por qué este piloto

La batería determinista multiarchivo previa (`DOCS/MEDICION_MULTIARCHIVO_ROLLBACK_2026-12-17.md`) midió 30/30 con rollback SHA-256 sin LLM real. El límite del tablero pide medir parches generados por modelo en 2–5 archivos. El A/B de memoria H6 (`DOCS/MEDICION_MEMORIA_MULTIFILE_H6_2026-12-19.md`) ya mostró 30/30 ON, pero esa tarea entregaba valores por memoria episódica; no es una medición limpia de edición auto-contenida. Este piloto separa ese factor: mismo workspace de 2 archivos y oráculo dinámico, pero con la especificación completa en el prompt, `LAI_MEMORY_INJECT=0` y sin memorias almacenadas.

## Protocolo

- Modelo local: `qwen2.5-coder:7b` (Ollama, `127.0.0.1:11434/v1`).
- 30 tareas independientes derivadas de `multifile_spec(i)`: `pkg/config.py` con `DEFAULT_VALUE=0` y `pkg/service.py` con `value()` devolviendo 0; prompt auto-contenido con `base=101+i`, `factor=2+(i%4)` y lectura dinámica desde `pkg.config`.
- `lai auto ... --profile atomic --max-iterations 4`; timeout 300 s; `LAI_CONTEXT_WINDOW=8192`, `LAI_AUTO_TEST_TIMEOUT=60`, `LAI_TOOL_CLASSIFIER=0`, `LAI_MEMORY_INJECT=0`.
- Oráculo oculto fuera del workspace: importa config/service, comprueba `DEFAULT_VALUE` y `value()`, muta `DEFAULT_VALUE=base+7`, recarga `service` y exige `(base+7)*factor`; `HIDDEN_OK`.

## Resultado

| Métrica | Valor |
|---|---:|
| n | 30 |
| exit_code=0 | 30/30 |
| timeouts | 0/30 |
| accepted + oráculo OK | **11/30 = 0,367** |
| `config.py` editado con el valor exacto | 30/30 |
| `service.py` dinámico correcto | 11/30 |
| Tiempo total | 554,6 s (~18,5 s/tarea) |

IDs exitosos: `edit_02, edit_03, edit_09, edit_12, edit_13, edit_16, edit_20, edit_22, edit_25, edit_28, edit_29`.

## Lectura honesta

- El modelo siempre editó `config.py`, pero en 19/30 no completó la edición coordinada de `service.py`; el oráculo falló con `assert service.value() == <producto>, 0`. No hubo timeouts ni errores de infraestructura: el proceso terminó rápido sin aplicar el segundo cambio.
- A diferencia del brazo ON de memoria H6 (30/30), aquí no había inyección episódica ni memoria almacenada; el resultado no debe interpretarse como regresión controlada de una sola variable, porque el prompt y el andamiaje difieren. Es un piloto exploratorio.
- **No hay subida de nota**: #6 permanece 80. La evidencia determinista de rollback sigue siendo fuerte, pero la generación autónoma de parches coordinados multiarchivo con modelo local y presupuesto corto es débil.
- Una campaña confirmatoria futura debe pre-registrar H9, decidir si `max-iterations=4` es un régimen justo para dos archivos o dar feedback de tests visible, y separar claramente el efecto de memoria/localizador del efecto de edición.

## Fuentes

- JSON/log scratchpad: `edit_multifile_2026-12-19.json` / `.log`; workspace `edit_multifile_ws/`.
- `scripts/edit_multifile_real_campaign.py`, `tests/test_edit_multifile_campaign.py`.
- Reglas 12/15/18/22/24/26; medición H6 de memoria y batería determinista multiarchivo previa.
