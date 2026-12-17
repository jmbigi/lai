# Pre-registro — A/B real de memoria en `auto` n=30 (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisito:** REQ-040 / REQ-054 (categoría 11, nota 65).
**Estado:** escrito antes de ejecutar el A/B.

## 1. Pregunta

En `lai auto` con un modelo local real (`qwen2.5-coder:0.5b`), ¿inyectar un
recuerdo episódico relevante (`LAI_MEMORY_INJECT=1`) aumenta la aceptación
frente a no inyectarlo (`LAI_MEMORY_INJECT=0`) en 30 tareas idénticas con
semilla oculta que solo está en la memoria?

## 2. Diseño

- **n=30 ensayos emparejados**; cada ensayo crea un workspace temporal con
  `app.py` (`def value(): return 0`) y un test oculto fuera del workspace (vía
  `LAI_TEST_CMD`) que exige `value() == TOKEN_i` (token aleatorio determinista
  de 8 caracteres que el modelo no puede ver en el repo).
- En cada ensayo se guarda una memoria episódica con el token:
  `tarea: fix ./app.py | resultado: aceptada | devolver: TOKEN_i`.
- Dos brazos con el mismo modelo (`qwen2.5-coder:0.5b`), tarea
  `"Corrige ./app.py para que value() devuelva el valor correcto"`,
  `--max-iterations 3`, `LAI_CONTEXT_WINDOW=4096`, `LAI_TOOL_CLASSIFIER=0`:
  - **memoria ON:** `LAI_MEMORY_INJECT=1` (defecto);
  - **memoria OFF:** `LAI_MEMORY_INJECT=0`.
- **Mecanismo activo:** en cada ensayo ON la salida debe incluir
  `Memoria episódica: se inyectan recuerdos previos relevantes.`; en OFF no.
- **Métricas:** aceptación (exit 0 + `Aceptación de auto` + test oculto verde)
  por brazo, IC95 Wilson, McNemar exacto pareado, tokens/tiempo.
- Script: `scripts/memory_auto_ab.py`.

## 3. Predicción

- `aceptación(ON) - aceptación(OFF) >= 0.20` (≥ 6 ensayos pareados donde ON
  acierta y OFF falla, y no al revés en >2).
- Mecanismo activo en 30/30 ensayos ON y 0/30 OFF.
- Si no se cumple, se documenta el resultado y no se sube la categoría 11.

## 4. Falsación

Si la diferencia es < 20 pp, si hay más de 2 ensayos OFF-solo que ON-solo, o si
el mecanismo no se activa, se refuta H1 y la nota no sube.

## 5. Límites

- Modelo local pequeño (0.5b) en CPU y tarea sintética de un archivo; mide el
  mecanismo de inyección de memoria en `auto`, no calidad general.
- Tokens ocultos fuerzan dependencia de la memoria; no es tráfico real.
- Coste local 0; se usa tiempo/tokens como proxy.

## 6. Fuentes

Generative Agents arXiv:2304.03442 (relevancia/recencia/importancia);
LongMemEval arXiv:2410.10813; REQ-040 (`memory_store.rs`).
