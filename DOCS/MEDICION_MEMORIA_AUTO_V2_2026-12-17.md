# Medición: A/B real de memoria en `auto` v2, n=30 (2026-12-17)

**Reglas:** 6, 12, 15, 17, 18, 21, 24, 25. **Requisito:** REQ-040 / REQ-054.
**Pre-registro oficial:** `DOCS/PREREGISTRO_MEMORIA_AUTO_V2_2026-12-17.md`.
**Estado:** corrida oficial completada; categoría 11 **65 → 75**.

---

## 1. Por qué existe v2

La v1 (`DOCS/PREREGISTRO_MEMORIA_AUTO_REAL_2026-12-17.md`) quedó bloqueada por
mecánica, no por memoria:

1. Modelos pequeños (`qwen2.5-coder:0.5b/1.5b`) omitían `path` en
   `replace_lines`/`edit` y a veces usaban `new_string` en vez de
   `new_content`. Se añadieron descripciones explícitas de argumentos, guía en
   el prompt nativo, alias `new_string→new_content` y reparación
   determinista de `path` solo cuando el destino es inequívoco (archivo
   mencionado en la tarea o único archivo regular del workspace), con traza
   `↻ argumento 'path' ausente reparado: ...`.
2. En Windows, `LAI_TEST_CMD` con rutas citadas
   (`"C:\Python314\python.exe" "C:\...\check.py"`) fallaba por las reglas de
   comillas de `cmd.exe`. Se verificó con subprocess que `cmd /C "exe" "arg"`
   falla y que `cmd /S /C ""exe" "arg""` funciona; `tools::shell_command` usa
   ahora `/S /C` con comillas envolventes. Test de regresión:
   `scoped_test_command_handles_quoted_python_and_script_paths`.
3. El fixture `app.py` exigía editar líneas de Python; el modelo pequeño
   rompía la sintaxis aunque usara el token. La v2 usa `answer.txt` con
   marcador `PENDIENTE`: una edición de línea completa o `write_file` produce
   un resultado válido si el recuerdo se inyecta y se usa.

Pilotos n=1 (no oficiales) con `qwen2.5-coder:0.5b`, `LAI_TEMPERATURE=0`,
`--max-iterations 2`: brazo ON aceptado y test oculto verde; OFF no aceptado.
Con esa mecánica y el pre-registro v2 ya escrito, se lanzó la corrida n=30.

## 2. Diseño oficial

- Modelo local: `qwen2.5-coder:0.5b` vía Ollama (`127.0.0.1:11434`), CPU.
- `lai auto`, `--profile atomic`, `--max-iterations 2`,
  `LAI_CONTEXT_WINDOW=4096`, `LAI_TEMPERATURE=0`, `LAI_TOOL_CLASSIFIER=0`.
- 30 pares pareados; workspace temporal por ensayo; `answer.txt` con
  `PENDIENTE\n`; test oculto fuera del workspace vía `LAI_TEST_CMD` exige
  `answer.txt == TOKEN_i` (token determinista de 8 caracteres, no presente en
  el repo).
- Memoria episódica ON:
  `tarea: fix ./answer.txt | resultado: aceptada | contenido: TOKEN_i`;
  OFF: `LAI_MEMORY_INJECT=0`.
- Mecanismo verificado por salida de `auto`:
  `Memoria episódica: se inyectan recuerdos previos relevantes.`

Comando reproducible:

```bash
python scripts/memory_auto_ab.py \
  --model qwen2.5-coder:0.5b \
  --fixture answer \
  --temperature 0 \
  --max-iterations 2 \
  --n 30 \
  --json-out memory_ab_v2_n30.json
```

## 3. Resultados

| Brazo | Aceptadas / n | Exactitud | IC95 Wilson | Mecanismo memoria |
|---|---:|---:|---|---|
| ON (`LAI_MEMORY_INJECT=1`) | **30/30** | 1,000 | [0,886–1,000] | 30/30 activo |
| OFF (`LAI_MEMORY_INJECT=0`) | **0/30** | 0,000 | [0,000–0,114] | 0/30 activo |

- Pares ON-solo: **30**; OFF-solo: **0**.
- McNemar exacto pareado: **p = 1,86e-9**.
- Tiempo medio por ensayo: ON 23,04 s; OFF 22,08 s (CPU local, coste USD 0).
- En OFF el modelo no conoce el token oculto y el test falla por diseño; en ON
  el token se recupera de la memoria episódica inyectada y la edición pasa el
  test oculto. Esto mide el mecanismo de memoria en `auto`, no capacidad SWE
  general.

## 4. Decisión de tablero

Categoría 11 «Memoria episódica y aprendizaje»: **65 → 75**.

- Se cumple la condición pendiente: A/B real en `auto`, mismo modelo/tarea,
  n=30, con y sin memoria, mecanismo verificado, IC Wilson y McNemar.
- No se sube a 80: una sola tarea sintética de archivo único, un modelo 0.5b
  en CPU y tokens ocultos; falta validación multiarchivo, semántica compleja y
  con modelos mayores. El límite queda registrado en el tablero.

## 5. Fuentes y referencias

- Generative Agents: arXiv:2304.03442 (memoria/reflexión; contexto).
- LongMemEval: arXiv:2410.10813 (evaluación de memoria a largo plazo).
- REQ-040 / `memory_store.rs`; Reglas 12, 15, 18, 21, 24 y 25.
- Fuentes globales de modelos pequeños y contextos no occidentales:
  `DOCS/FUENTES_GLOBALES_2026-12-17.md` (Qwen, Sarvam-M/Mantra, Falcon-H1,
  InkubaLM, Swallow, SEA-LION, Latam-GPT, Multi-SWE-bench). Las cifras
  externas no son resultados de lai.

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
