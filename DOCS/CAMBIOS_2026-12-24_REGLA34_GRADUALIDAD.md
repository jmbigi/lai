# Cambio — Regla 34: gradualidad opcional y control humano (2026-12-24)

**Reglas:** 0, 3, 10, 18, 21, 22, 23, 24, 27.
**Estado:** implementada.
**Motivo:** el operador pidió que entrenamientos y evaluaciones sean graduales,
pero **sin obligación** de ejecutarlos de esa forma ni de decidir un camino.

## Antes

- Los entrenamientos/evaluaciones largos no tenían una regla explícita de
  checkpoints/validación parcial y parada/reanudación.
- `train_lora.py` solo evaluaba al final de época y no permitía elegir un
  subconjunto de validación ni pasos de checkpoint.
- No estaba escrito que la gradualidad fuera **opcional** y que el operador
  pudiera pedir una corrida completa sin presión.

## Después

- `DOCUMENTACION_REGLAS.md` incorpora la **Regla 34**:
  - diseño, entrenamiento y evaluación pueden ejecutarse por etapas
    verificables/reversibles;
  - la ejecución gradual es **opcional**, no una obligación;
  - el operador puede continuar, pausar, detener, pedir una corrida completa o
    no decidir; la IA no puede imponer etapas, exigir un camino ni negar una
    ejecución no gradual por ese motivo;
  - `eval_loss` parcial/checkpoint no son evidencia de capacidad.
- `AGENTS.md`, `README.md`, `CHECKLIST_ENTREGA.md`,
  `.docs/knowledge/reglas.md` y `CHANGELOG.md` resumen/exigen la regla.
- `scripts/check_metarules.py` exige el texto de la Regla 34 en los artefactos.
- `train_lora.py` incorpora `--eval-steps`, `--save-steps`,
  `--eval-max-samples` y `--early-stopping-patience` para validación/checkpoint
  graduales (la ejecución sigue siendo opcional).

## Evidencia

- `python3 scripts/check_metarules.py` (debe pasar; incluye Regla 34).
- `python3 experiments/especializacion/train_lora.py --help` muestra las
  opciones graduales.
- Pruebas de entrenamiento: `python3 -m pytest experiments/especializacion -q`
  (18 passed en la verificación de la sesión).
- Esta regla no cambia la nota 14 ni ninguna calificación por sí sola.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
