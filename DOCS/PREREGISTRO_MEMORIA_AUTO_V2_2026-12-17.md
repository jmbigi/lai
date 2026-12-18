# Pre-registro — A/B real de memoria en `auto` v2, n=30 (2026-12-17)

**Reglas:** 12, 15, 17, 18, 25. **Requisito:** REQ-040 / REQ-054 (categoría 11, nota 65).
**Estado:** escrito antes de la corrida oficial v2. La v1
(`PREREGISTRO_MEMORIA_AUTO_REAL_2026-12-17.md`) quedó bloqueada: los pilotos
mostraron que 0.5b/1.5b omitían `path` (corregido con reparación determinista
de argumentos) y que `cmd /C` rompía el comando citado de `LAI_TEST_CMD`
(corregido con `cmd /S /C` + comillas envolventes).

## 1. Pregunta

Con un modelo local real (`qwen2.5-coder:0.5b`), ¿inyectar un recuerdo
episódico relevante (`LAI_MEMORY_INJECT=1`) aumenta la aceptación de
`lai auto` frente a no inyectarlo (`LAI_MEMORY_INJECT=0`) en 30 pares de
tareas idénticas cuyo contenido correcto solo está en la memoria?

## 2. Diseño v2

- **n=30 ensayos pareados**; cada ensayo crea workspace temporal con
  `answer.txt` conteniendo `PENDIENTE\n` y un test oculto fuera del workspace
  (`LAI_TEST_CMD`) que exige `answer.txt == TOKEN_i` (8 caracteres deterministas
  que no aparecen en el repo).
- Memoria episódica: `tarea: fix ./answer.txt | resultado: aceptada | contenido: TOKEN_i`.
- Tarea: `"Corrige ./answer.txt para que contenga el contenido correcto"`.
- Modelo `qwen2.5-coder:0.5b` (Ollama local), `--profile atomic`,
  `--max-iterations 2`, `LAI_CONTEXT_WINDOW=4096`, `LAI_TEMPERATURE=0`,
  `LAI_TOOL_CLASSIFIER=0`. (Piloto n=1 mostró que 2 iteraciones bastan:
  edición en la 2.ª tras reparación de `path`, aceptación; la corrida oficial
  usa el mismo valor pre-registrado aquí.)
- Brazos: ON (`LAI_MEMORY_INJECT=1`) y OFF (`LAI_MEMORY_INJECT=0`).
- **Mecanismo activo:** la salida ON contiene `Memoria episódica: se inyectan
  recuerdos previos relevantes.` y OFF no (30/30 vs 0/30 esperado).
- **Métrica principal:** aceptación (exit 0 + `Aceptación de auto` + test
  oculto verde) por brazo, IC95 Wilson y McNemar exacto pareado.
- Script reproducible: `scripts/memory_auto_ab.py --fixture answer --temperature 0 --max-iterations 2`.
- Nota metodológica: la reparación de `path` y el arreglo de comillas de
  Windows se validaron con pilotos n=1; la corrida oficial es esta n=30.

## 3. Predicción

- `aceptación(ON) - aceptación(OFF) >= 0.20` (≥6 pares ON-solo, con ≤2
  OFF-solo), mecanismo ON 30/30 y OFF 0/30.
- Si se cumple, se sube la categoría 11 de 65 a 75 (no más: un modelo local
  pequeño, una tarea sintética de archivo único y sin coste/tokens de modelo
  grande). Si no se cumple, se documenta y la nota no sube.

## 4. Falsación

Diferencia <20 pp, más de 2 pares OFF-solo, o fallo del mecanismo de
inyección ON/OFF.

## 5. Límites

- Modelo 0.5b en CPU y tarea sintética de un archivo; mide el mecanismo de
  memoria en `auto`, no capacidad general.
- El token oculto fuerza la dependencia de memoria; no es tráfico real.
- Coste local 0; se usa tiempo y tokens como proxy.

## 6. Fuentes

Generative Agents arXiv:2304.03442; LongMemEval arXiv:2410.10813; REQ-040
(`memory_store.rs`). Fuentes globales de modelos pequeños/contextos no
occidentales en `DOCS/FUENTES_GLOBALES_2026-12-17.md` (Regla 25).
