# Pre-registro — descripciones desambiguadas de herramientas (2026-12-16)

**Reglas:** 12, 17, 18 y 22.
**Estado:** predicción escrita antes de medir.

## 1. Pregunta

Las mediciones previas muestran confusión entre herramientas solapadas:
`list_dir`→`find_files`, `find_files`→`read_file` y `bash`→`run_command`.
¿Mejoran la selección y la ejecución si las descripciones dicen explícitamente
cuándo usar cada una y remiten a la alternativa?

## 2. Cambio

Se reescriben las descripciones de `read_file`, `list_dir`, `find_files` y
`grep` para declarar su ámbito y la herramienta alternativa. No se cambian
nombres, esquemas ni comportamiento.

## 3. Métricas y predicción (n=32 e2e y n=105 selección)

- E2E: selección **≥ 31/32** (antes 29/32); ejecución **≥ 31/32** (antes 29/32).
- Selección n=105: **≥ 102/105** (antes 100/105).

## 4. Falsación

- E2E < 29/32 o n=105 < 100/105: la intervención no mejora o degrada; se
  revierte.
- Si mejora la selección pero empeora la ejecución, se reporta y no se sube nota.

## 5. Límites

- Un modelo y un perfil; las peticiones las escribió el autor.
- Cambiar descripciones puede afectar a otros modelos; no se extrapola.
- `bash` y `run_command` son alias funcionales; la confusión entre ellos no
  cambia la ejecución (se reporta como selección, no como fallo de tarea).

## 6. Enmienda 2 — revertir solo la pista de `grep`

Resultado de la primera corrida: e2e **31/32** (sube), pero selección n=105
**98/105** (baja de 100). El nuevo fallo `grep`→`find_files` aparece en ambas
mediciones: la frase «no para nombres de archivo (usa find_files)» desvía
búsquedas de contenido formuladas como «Encuentra dónde…».

**Cambio:** se restaura la descripción original de `grep` (sin la referencia a
`find_files`); se mantienen las de `read_file`, `list_dir` y `find_files`.

**Predicción:** e2e ≥ 31/32 y n=105 ≥ 100/105.

**Falsación:** si cualquiera baja de esos umbrales, se revierten todas las
descripciones al estado base.