# CAMBIOS 2026-12-18 — A/B agéntico n=32 y refinador SWE n=32 (categorías 13 y 14)

**Fecha:** 2026-12-18
**Reglas:** 0, 10, 12, 13, 16, 17, 18, 19, 21, 22, 24, 25, 26
**Requisitos:** REQ-060 (categoría 13), REQ-061 (categoría 14), REQ-049
**Estado:** medido y documentado; **notas 13 y 14 sin cambio** (45)

---

## 1. Problema

Las categorías 13 y 14 llevaban semanas bloqueadas en 45 con una causa
declarada pero sin experimento reproducible: el A/B agéntico n=20 no estaba
versionado y el refinador de parches no se había medido en una campaña SWE. Sin
artefacto reproducible no se puede subir la nota (Regla 22) ni afirmar un
bloqueo definitivo (Regla 24).

## 2. Antes

- Batería agéntica n=20 **no versionada** (definiciones de tarea ausentes);
  McKnemar p=1,0 y 2 falsos positivos del gate en el brazo adaptado.
- `lai auto` con `qwen2.5-0.5b` fallaba al **crear** archivos: leía el archivo
  inexistente, después repetía `edit(old == new)` y, en varias tareas, usaba el
  **directorio del proyecto** como `path` (`Is a directory`). En un piloto de 6
  tareas: **0/12 ensayos** con éxito (suelo).
- `--profile full` + ventana 8192: **64/64** ensayos fallaban con
  `Context size has been exceeded` (27 esquemas de herramienta + 2 048 de
  respuesta no caben).
- Refinador determinista: existía con n=31 sintético, sin campaña SWE real.

## 3. Después

### Arnés (aplicado por igual a ambos brazos)

- `missing_path_hint` ahora distingue **crear** de **localizar** y ofrece
  `write_file` con ruta relativa, sin inventar contenido.
- Nueva pista `directory_as_file_hint`: si una herramienta recibe un directorio,
  lista las entradas reales y pide una ruta de archivo.
- El contexto de proyecto marca el directorio de trabajo como **DIRECTORIO** y
  pide rutas relativas (antes `Path: /tmp/...` se copiaba como `path`).
- Tests nuevos: `missing_path_hint_offers_write_file_for_creation`,
  `directory_as_file_hint_lists_real_entries` (10/10 en
  `project_verification_tests`).

### Batería y corrida (categoría 13)

- Batería congelada de **32 tareas** (crear texto, crear función, corregir
  función, editar texto, multilínea/JSON) con SHA-256, generador determinista
  (`scripts/build_agentic_ab_tasks.py`) y validador que exige que **cada test
  pueda fallar** (`scripts/validate_agentic_ab_tasks.py`: 32/32 pasan con la
  referencia y 32/32 fallan sin solución).
- Arnés pareado (`scripts/agentic_ab.py`): base :18080 vs adaptado :18081,
  mismo binario, misma configuración, directorio limpio por ensayo, verificador
  oculto fuera del workspace, Wilson/McNemar/MDE.
- Resultado: **base 3/32 [3,2–24,2] % vs v2 3/32 [3,2–24,2] %**, McNemar
  p=1,0, 0 falsos positivos en ambos, v2 ≈2× más rápido (19,3 s vs 38,4 s).
- **Inconcluso, no empate:** 4 discordancias ⇒ el test exacto no puede rechazar
  a α=0,05 (p mínimo 0,125) y el diseño no alcanza el margen −10 pp.
- Ablación declarada (arnés anterior vs actual, mismo modelo base) ejecutada
  como análisis secundario para separar «modelo» de «arnés» (Regla 26):
  **3/32 vs 2/32**, McNemar p=1,0 → indicio sin potencia; la corrección era
  necesaria para ejecutar, no suficiente para cerrar tareas.

### Refinador SWE (categoría 14)

- `scripts/swe_refine_predictions.py` aplica `lai patch refine` sobre
  predicciones congeladas y escribe JSONL + informe por instancia.
- Campaña n=32 con evaluación oficial: **baseline 5/32 vs refinado 5/32**
  (0 discordancias), rechaza 2/32 parches que tocan tests
  (`django__django-11740`, `django__django-14007`) y no sube resolución.
- **Fallo real corregido:** la primera versión aplicaba `render()` y reubicaba
  `\ No newline at end of file`; `django__django-11433` pasó a `apply_failed`.
  Ahora, sin acciones del refinador, se conserva el parche original byte a byte.
- Tres filas registradas en `swebench/data/registry.jsonl` y
  `DOCS/REGISTRO_SWE.md` regenerado (Regla 13).

## 4. Resultado en el tablero (Regla 21)

- **Categoría 13: 45 (sin cambio).** Evidencia nueva y reproducible; causa
  raíz precisada (techo conjunto modelo+arnés a 0,5B y falta de potencia), no
  mérito suficiente para subir.
- **Categoría 14: 45 (sin cambio).** El refinador es higiene, no resolución; el
  cuello es la generación del modelo local.
- `python3 scripts/check_autonomy_scores.py` → **OK**.

## 5. Investigación externa (Reglas 17/25/26)

Se usaron las referencias ya verificadas del catálogo
`DOCS/FUENTES_GLOBALES_2026-12-17.md` y de la Regla 26 (Toolformer
arXiv:2302.04761, Agentless arXiv:2407.01489, RAG arXiv:2005.11401, Reflexion
arXiv:2303.11366, FrugalGPT arXiv:2305.05176, RouteLLM arXiv:2406.18665,
MiniCPM arXiv:2404.06395, Qwen2.5 arXiv:2412.15115, Qwen3 arXiv:2505.09388) más
SWE-bench arXiv:2310.06770 y Multi-SWE-bench arXiv:2504.02605. La herramienta de
búsqueda alojada seguía en límite de cuota (429 hasta 2026-12-19); no se usó
como evidencia nueva. Las cifras externas son contexto, no resultados de lai.

## 6. Lecciones

- `L-2026-120`: sin potencia no hay empate (MDE antes de la corrida).
- `L-2026-121`: el directorio no es un archivo y el perfil debe caber en la
  ventana real.
- `L-2026-122`: normalizar el fin de archivo puede romper un parche.

## 7. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `python3 scripts/validate_agentic_ab_tasks.py` | OK: 32 tareas; referencia pasa y estado inicial falla en todas |
| `python3 scripts/agentic_ab.py --only-arm base` (ablación) | arnés nuevo 3/32 vs anterior 2/32; McNemar p=1,0 |
| `python3 scripts/paired_power.py --n 32 --pi 0.125` | 4 discordancias: sin MDE alcanzable; n*=51 para 10 pp; resolution ratio 0,63 |
| `python3 -m pytest tests/test_paired_power.py -q` | 5 passed |
| `python3 scripts/agentic_ab.py …` | 3/32 vs 3/32; McNemar p=1,0; ver `experiments/agentic_ab/runs/ab-n32.json` |
| `python3 swebench/evaluate.py … baseline` | 5/32 resueltas |
| `python3 swebench/evaluate.py … tratamiento2` | 5/32 resueltas |
| `python3 swebench/registry.py --register …` (×3) | 3 filas registradas; una se conserva como evidencia del `apply_failed` |
| `python3 swebench/registry.py --doc` | `DOCS/REGISTRO_SWE.md` regenerado |
| `cargo test --lib project_verification_tests` | 10 passed |
| `python3 scripts/check_autonomy_scores.py` | OK |
| `python3 scripts/check_docs_index.py` | OK (278 docs) |

## 8. Limitaciones y siguiente paso

- n=32 con efecto suelo y sin potencia: **inconcluso**. Próximo: brazo
  **base + andamiaje** (revelación progresiva de herramientas, GBNF con
  métricas separadas de validez sintáctica y corrección semántica), split
  dev/test y MDE ≤ 10 pp; suite de olvido agéntico.
- Categoría 14: localización + generación guiada por verificador con oráculo
  auditado (mutation testing) o escalada local mayor registrada.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente (operador). Inferencia y evaluación 100 % locales; sin cloud ni API
keys.
