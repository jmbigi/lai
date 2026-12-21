# Piloto SWE con el 7B local y comparación de tamaños (2026-12-21)

**Pre-registro:** `DOCS/PREREGISTRO_SWE_PILOTO_7B_2026-12-21.md`.
**Reglas:** 0, 12, 13, 18, 22, 24. **Categoría 14.**
**Registro:** `swebench/data/registry.jsonl` fila `piloto-7b-20261221`.
**Crudos:** `swebench/data/predictions/qwen2.5-coder_7b_pilot5.jsonl`,
`swebench/data/evaluation/piloto-7b-20261221/report.json`.

---

## 1. Resultado 7B

Mismas 5 instancias (django, pytest, scikit-learn, sphinx, sympy), `lai auto`
perfil atómico, 8 iteraciones, 1.200 s, red host, **sin** `--edit-hint`.

- **0/5 parches**, 0 errores de infraestructura.
- Wilson 95 % **0 % [0,0–43,4 %]**, PRELIMINAR (n=5).
- Modos de fallo (`meta.json`): 3 `finished_without_edit`, 1
  `tool_edit_not_found`, 1 `unclassified`.

## 2. Comparación de tamaños (mismo arnés, mismas 5 instancias)

| Modelo | Parches | Modo de fallo dominante |
|---|---:|---|
| 0,5B (v10) | 0/5 | analiza en prosa, no emite ediciones |
| 3B (QLoRA) | 0/5 | sí emite tool calls; `edit_not_found` / `repeat_identical` |
| **7B local** | **0/5** | explora y termina sin editar (`finished_without_edit`) |

Y con andamiaje v2 (`--edit-hint` + 15 iteraciones) el 3B tampoco produjo
parche (`tool_edit_not_found`, 73,6 s; `DOCS/MEDICION_SWE_PILOTO_3B_2026-12-21.md`).

## 3. Conclusión

- **El tamaño no es el cuello** en este arnés: 0,5B, 3B y 7B dan 0/5, con fallos
  distintos. El 7B explora más pero no aplica el cambio; el 3B emite acciones
  pero falla al editar; el 0,5B ni siquiera edita.
- El siguiente paso no es “otro modelo”: es **soporte determinista de edición**
  (inyectar archivos candidatos y su contenido, resolver rutas, forzar
  `write_file` completo cuando el archivo es pequeño, o un oráculo de
  localización) o un modelo mayor medido con presupuesto de contexto y tiempo.
- **La nota 14 sigue en 45.** No se declara capacidad SWE; 0/5 es PRELIMINAR y
  la regla 12 exige n≥30 para afirmar.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).