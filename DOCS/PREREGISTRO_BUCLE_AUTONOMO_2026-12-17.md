# Pre-registro — batería del bucle autónomo en 20 tareas (WP5, 2026-12-17)

**Reglas:** 12, 15, 16, 17, 18.
**Requisito:** REQ-054 (categoría 4, nota 78).
**Estado:** escrito antes de implementar y medir.

## 1. Pregunta

¿`lai auto` acepta tareas resolubles de distinta duración (1–5 ediciones) y
detiene limpiamente las no resolubles dentro del presupuesto, sin colgarse ni
declarar éxito falso?

## 2. Diseño

- Batería `lai_rust/tests/autonomy_loop_battery.rs`, **n=20 corridas reales**
  del binario `lai auto` contra un servidor HTTP OpenAI-compatible guionizado
  (mismo patrón que `tests/stagnation_battery.rs`), sobre proyectos pytest
  temporales reales:
  - **16 resolubles:** 4 de 1 edición, 4 de 2, 4 de 3, 4 de 5 ediciones;
    el script reduce fallos hasta tests verdes;
  - **4 no resolubles:** el script repite cambios insuficientes con
    `--max-iterations` acotado; deben terminar con fallo explícito/no éxito y
    sin exceder iteraciones/tiempo.
- **Métricas:** aceptación (tests verdes) en las 16 resolubles; parada limpia
  en las 4 no resolubles; iteraciones y tiempo máximo observados.
- **Mecanismo activo:** el mock registra peticiones por corrida; las tareas
  de 1 a 5 ediciones deben consumir el número esperado de turnos (si no, el
  test falla).
- Fuentes: SWE-bench arXiv:2310.06770; METR time horizon arXiv:2503.14499;
  ProD arXiv:2610.19439 (empate/estancamiento).

## 3. Predicción

- 16/16 resolubles terminan con tests verdes y salida de éxito.
- 4/4 no resolubles terminan dentro de `max_iterations`, con mensaje de
  límite/fallo y código de salida no exitoso; sin cuelgues.
- Tiempo total de la batería < 300 s en este equipo.

## 4. Falsación

Cualquier tarea resoluble fallida, éxito falso en no resoluble o cuelgue
refuta la predicción: se corrige el bug si existe y se repite; si persiste,
no se sube la nota y se documenta.

## 5. Límites

- Modelo guionizado: mide el arnés/control de parada, no la calidad de un
  LLM real. Por el techo honesto, la nota no cruza de 78 a ≥80 con esta
  evidencia; objetivo máximo 79 (80 solo con campaña con modelo local real).
- 20 tareas sintéticas sobre pytest; no cubre shell ni proyectos grandes.
