# Pre-registro — DAG plano vs jerárquico n=30 (WP7b, 2026-12-17)

**Reglas:** 12, 15, 16, 17, 18. **Requisito:** REQ-008 / REQ-054 (categoría 3, nota 70).
**Estado:** escrito antes de implementar/medir.

## 1. Pregunta

Con presupuesto fijo (`--max-iterations 8`) y el mismo modelo guionizado, ¿la
ruta jerárquica (`--structured-planning --planner deterministic`) resuelve las
mismas 30 tareas que el recorrido DAG plano, y a qué coste en peticiones/tiempo?

## 2. Diseño

- **n=30 tareas** de un archivo (`app.py` + test Python) con valores objetivo
  distintos (100+i), ejecutadas en dos brazos:
  - **plano:** `lai auto` sin `--structured-planning`;
  - **jerárquico:** `lai auto --structured-planning --planner deterministic`
    con `LAI_MODEL_REGISTRY` temporal apuntando al mock.
- Mock HTTP dinámico: responde `write_file` con el arreglo o prosa "Listo."
  tras el resultado de herramienta; en hojas de extracción devuelve prosa.
- Presupuesto fijo: `--max-iterations 8` en ambos brazos.
- Métricas: éxito (exit 0 + tests verdes), peticiones LLM/brazo, tiempo total,
  ausencia de fallback silencioso en jerárquico.
- **Mecanismo activo:** el jerárquico debe mostrar `Ejecutando el árbol
  jerárquico` y `Plan estructurado completado`; el plano no debe generarlo.
- Fuentes: ReCAP arXiv:2510.23822; LLMCompiler arXiv:2312.04511; ROMA
  arXiv:2602.01848; SWE-bench arXiv:2310.06770.

## 3. Predicción

- Éxito: **30/30** en plano y **30/30** en jerárquico.
- El jerárquico consume **más peticiones LLM** que el plano (hojas de análisis
  y verificación) con el mismo resultado; no se espera ventaja de calidad en
  tareas de un archivo.
- 0 fallos de tests y 0 falsos éxitos.

## 4. Falsación

Si algún brazo falla una tarea, si el jerárquico cae a fallback o si el plano
declara éxito con tests rojos, se documenta el fallo; se corrige si es producto
y se repite. Si persiste, no se sube la nota.

## 5. Límites

- Modelo guionizado y tareas de un archivo: mide el arnés de planificación, no
  descomposición semántica con LLM real. Techo honesto: la nota no cruza a ≥80
  sin campaña real; objetivo 70→75.
