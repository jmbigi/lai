# Piloto SWE-bench con el 3B adaptado (2026-12-21)

**Reglas:** 0, 12, 13, 15, 24. **Categoría 14.** **Registro:**
`swebench/data/registry.jsonl` fila `piloto-v10-3b-20261221`.
**Crudos:** `swebench/data/predictions/lai-v10-3b_latest.jsonl`,
`swebench/data/evaluation/piloto-v10-3b-20261221/report.json`.

---

## 1. Qué se hizo

Mismo piloto de 5 instancias (django, pytest, scikit-learn, sphinx, sympy) que
con el 0,5B, ahora con el **3B adaptado** (`lai-v10-3b`, QLoRA 4-bit), servido en
Ollama GPU, `lai auto` 8 iteraciones, red host, 1.200 s por instancia.

## 2. Resultado

| Instancia | Estado | Parche | Motivo |
|---|---|---|---|
| django__django-12209 | no_patch | 0 B | `tool_repeat_identical` |
| pytest-dev__pytest-5809 | no_patch | 0 B | `tool_edit_not_found` |
| scikit-learn__scikit-learn-14141 | no_patch | 0 B | `tool_repeat_identical` |
| sphinx-doc__sphinx-8595 | no_patch | 0 B | `explored_without_edit` |
| sympy__sympy-20916 | no_patch | 0 B | `tool_edit_not_found` |

**0/5 parches**, 0 errores de infraestructura. Wilson 95 % **0 % [0,0–43,4 %]**,
PRELIMINAR (n=5). **No se declara capacidad SWE.**

## 3. Diferencia mecanística con el 0,5B (lo importante)

- **0,5B**: escribe análisis en prosa y **no emite ediciones** (`truncated_output`).
- **3B**: **sí emite tool calls**, pero falla al editar:
  - 2× `tool_repeat_identical` (repite la misma edición y el guard la detiene),
  - 2× `tool_edit_not_found` (la ruta/contenido del edit no coincide),
  - 1× `explored_without_edit` (explora sin editar).
- **El cuello no es el tamaño ni el tool calling, sino la edición/contenido**
  (localizar el archivo y aplicar el cambio correcto) y el bucle de reparación.

## 4. Qué significa

- Refuerza que la categoría 14 (SWE) sigue en 45: ni 0,5B ni 3B resuelven.
- Es un avance **de mecanismo**: el 3B emite acciones; el fallo es accionable
  (scaffold de edición) y no requiere otro modelo mayor.
- Próximos pasos: (a) mejorar el scaffold para `edit_not_found`
  (resolver ruta/alias y preferir `write_file` con contenido completo);
  (b) `--max-iterations` mayor y feedback del test; (c) solo si aparece algún
  parche, repetir n≥30 y registrar.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).

## 5. Andamiaje v2: `--edit-hint` + 15 iteraciones (etapa 1, 2026-12-21)

Pre-registro: `DOCS/PREREGISTRO_SWE_SCAFFOLD_V2_2026-12-21.md`.

- 1 instancia (django), `--edit-hint`, 15 iteraciones, 1.800 s.
- Resultado: **no_patch**, `tool_edit_not_found`, 73,6 s.
- **Falsación:** la guía de recuperación (leer y usar `replace_lines`/`write_file`)
  **no basta**; el modelo sigue fallando en editar. No se ejecuta la etapa 2
  (5 instancias) porque la etapa 1 no produjo parche.
- Conclusión: el cuello no se arregla solo con prompt/iteraciones; hace falta
  soporte determinista (inyectar archivos candidatos/contenido, resolver rutas)
  o un modelo mayor. Se publica el negativo; no se sube la nota 14.
