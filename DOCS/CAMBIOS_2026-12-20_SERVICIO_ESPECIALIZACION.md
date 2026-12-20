# Cambio: servicio de especialización y anti-excusas (Reglas 30 y 31)

**Fecha:** 2026-12-20. **Reglas:** 0, 10, 15, 17, 18, 19, 22, 24, 25, 30, 31.

## Antes

- El entrenamiento de especialistas era **manual**: cada experimento se lanzaba a
  mano, sin un bucle persistente, sin criterio de aceptación automatizado y sin
  KPIs por hora.
- No existía un mecanismo que impidiera a un agente de desarrollo declarar «no
  se puede» sin probar alternativas ni minar conocimiento previo.
- Los candidatos no se comparaban contra el mejor actual en un guardián
  congelado; el riesgo de regresión dependía de la revisión humana.

## Después

- **Regla 30**: servicio local persistente (`scripts/training_service.py`) que
  acumula datos verificados, entrena en GPU, evalúa contra el mejor en
  `guard_id` + `guard_style` (32 + 32, congelados) y solo promueve sin
  regresión. Promoción atómica con SHA-256; rechazados archivados; informes por
  ciclo y heartbeat por hora; KPIs en `kpis.json`.
- **Regla 31**: desbloqueador anti-excusas (`scripts/unblocker.py`) que clasifica
  el bloqueo, exige al menos dos intentos locales y una ruta de minería de
  conocimiento/innovación (lecciones, mediciones, fuente primaria, hipótesis
  pre-registrada y variante nueva), y solo entonces permite escalar.
- Guardián congelado (`scripts/build_service_guard.py`) validado 32/32
  referencia pasa y 32/32 roto falla por set, con familias disjuntas de L1/L2.
- Objetivos `make training-service-*` y `make unblocker-check`.
- Pre-registro y documentación: `DOCS/PREREGISTRO_SERVICIO_ESPECIALIZACION_2026-12-20.md`,
  `DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md`.

## Evidencia ejecutada

| Comprobación | Resultado |
|---|---|
| `pytest tests/test_training_service.py tests/test_unblocker.py` | 12 pasan |
| `python3 scripts/build_service_guard.py` | 32/32 y 32/32, familias disjuntas |
| `python3 scripts/training_service.py --dry-run` | dataset 910 filas únicas, GPU/estado visibles |
| `make unblocker-check` | excusa sin evidencia rechazada |

## Fuentes (Reglas 17 y 25)

- Hu et al., *LoRA*, arXiv:2106.09685.
- Singh et al., rechazo con verificador, arXiv:2305.02301.
- Kirkpatrick et al., *Overcoming catastrophic forgetting*, PNAS 2017.
- Qwen2.5 Technical Report, arXiv:2412.15115 (Asia).
- Hoffmann et al., arXiv:2203.15556.

Limitación: no se encontró literatura primaria específica de África o
Latinoamérica sobre servicios de especialización incremental; se declara.

## Limitaciones y reversión

- El dataset del servicio deduplica a 910 filas (v10 usó 996 en crudo).
- La GPU es compartida; el servicio espera y lo reporta.
- Reversión: `make training-service-stop`; los adaptadores anteriores quedan en
  `service/history/` y `service/best/`. No se borra nada.
- Sin arranque al reiniciar sin permiso del operador (P0.5).

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.

Revisado-por: operador (2026-12-20).
