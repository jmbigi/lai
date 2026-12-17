# Cambio 2026-12-16 — Descripciones de herramientas: experimento falsado y revertido

**Reglas:** 10, 12, 17, 18 y 22.
**Pre-registro:** `DOCS/PREREGISTRO_DESCRIPCIONES_2026-12-16.md` (con enmienda 2).
**Estado:** **falsado y revertido**. No hay cambio funcional neto; queda la
evidencia y la lección.

---

## 1. Pregunta

Las mediciones previas mostraban confusión entre herramientas solapadas
(`list_dir`→`find_files`, `find_files`→`read_file`). ¿Ayudan descripciones
contrastivas que declaren el límite de cada herramienta?

## 2. Investigación (Regla 17)

- *When Tools Look Alike* (NeurIPS 2026): la similitud semántica entre
  herramientas aumenta el error de selección; documentación contrastiva que
  marca cuándo usar y cuándo no puede mitigarlo.
- *MetaTool* (arXiv:2310.03128): descripciones más detalladas mejoran la
  selección, con efecto dependiente del modelo.
- *DIAFORGE/DIABENCH* (ACL Findings 2026): la confusión entre herramientas casi
  duplicadas domina los fallos en catálogos grandes.
- *Hammer* (arXiv:2410.04587): los modelos se apoyan en nombres compactos; la
  descripción debe cargar el significado.

## 3. Metodología y resultados

Dos corridas con `qwen2.5-coder:7b`, temperatura 0, mismas 32 tareas e2e y 105
peticiones de selección.

| Medición | Base | Cambio (run 1) | Enmienda 2 (solo `grep` revertido) |
|---|---|---|---|
| E2E selección | 29/32 (90,6 %) | 31/32 (96,9 %) | **31/32 (96,9 %)** |
| E2E ejecución | 29/32 (90,6 %) | 31/32 (96,9 %) | **31/32 (96,9 %)** |
| Selección n=105 | 100/105 (95,2 %) | 98/105 (93,3 %) | **99/105 (94,3 %)** |
| Argumentos válidos | 104/105 (99,0 %) | 104/105 (99,0 %) | **105/105 (100 %)** |

La enmienda 2 predijo n=105 ≥ 100/105; se obtuvo 99/105. La regla de falsación
pre-registrada exige revertir todas las descripciones si cualquier métrica baja
del umbral. **Se revirtieron** `read_file`, `list_dir`, `find_files` y `grep` al
texto original; el código queda en el estado base.

## 4. Funcionalidad

No hay cambio neto de comportamiento. El experimento deja:

- `DOCS/PREREGISTRO_DESCRIPCIONES_2026-12-16.md` con predicción y enmienda.
- Este registro con el antes/después.
- Una lección: una intervención puede mejorar la ejecución (+2) y degradar la
  selección (−1); sin umbrales pre-registrados se habría racionalizado el
  resultado.

## 5. Evidencia

| Comando | Resultado |
|---|---|
| `cargo test --test tool_e2e_execution -- --ignored --nocapture` | 31/32 en la intervención; base 29/32 |
| `cargo test --test tool_call_accuracy -- --ignored --nocapture` | 98/105 y 99/105 en las intervenciones; base 100/105 |
| Reversión | descripciones restauradas al texto original |

## 6. Límites

- Un modelo y un perfil; la diferencia de 1–2 tareas puede incluir ruido del
  servidor (Ollama no garantiza determinismo perfecto a temperatura 0).
- No se probaron descripciones generadas por recuperación ni fine-tuning.
- El experimento no mide tareas multi-turno.

## 7. Siguiente paso (no implementado)

- Descripciones adaptadas por modelo y medidas con n≥100 **por métrica**, o
  selección de herramientas por recuperación (tool RAG) en lugar de edición
  manual. Cualquier propuesta debe pre-registrar umbrales para selección **y**
  ejecución.

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana