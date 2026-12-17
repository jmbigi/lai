# Pre-registro — ejecución end-to-end de herramientas n=32 (2026-12-16)

**Reglas:** 12, 17, 18.
**Requisito:** REQ-051.
**Estado:** predicción escrita antes de ejecutar la medición.

## 1. Pregunta

¿La llamada que produce el modelo, ejecutada por `ToolRegistry`, resuelve la
tarea sobre un proyecto de prueba? Es el paso que BFCL llama *executable
evaluation* (`exec(A) = exec(GT)`) y que ToolBench/SEAL llaman *pass rate*.

## 2. Diseño

- Modelo: `qwen2.5-coder:7b` (Ollama, `127.0.0.1:11434`), temperatura 0.
- 32 tareas (8 por herramienta) sobre un proyecto fixture con archivos
  conocidos: `src/alpha.py`, `src/beta.py`, `docs/guide.md`,
  `data/items.txt`, `README.md`.
- Herramientas de solo lectura: `read_file`, `list_dir`, `grep`, `find_files`.
- Flujo por tarea:
  1. el modelo recibe los 21 esquemas del perfil `full` y la petición;
  2. se extrae la llamada efectiva (nativa o parser de texto de lai);
  3. si la herramienta elegida no es de solo lectura, **no se ejecuta** y
     cuenta como fallo (seguridad);
  4. si lo es, se ejecuta con `ToolRegistry::call_tool` en el fixture y se
     busca un marcador esperado en la salida.
- Métricas:
  - **selección**: nombre elegido == esperado;
  - **ejecución**: selección correcta **y** el resultado contiene el marcador.

## 3. Predicción

- Selección correcta ≥ 28/32 (87,5 %).
- Ejecución end-to-end correcta ≥ 26/32 (81,3 %).
- Sin llamada parseable: 0/32.

## 4. Falsación

- Selección < 24/32 (75 %) o ejecución < 20/32 (62,5 %): se refuta que el
  modelo resuelva tareas de solo lectura con el arnés actual.
- Cualquier fallo de infraestructura (endpoint caído, fixture no creado)
  invalida la corrida y no se reporta como medición.

## 5. Límites

- Solo herramientas de solo lectura; no mide escritura, shell ni git.
- Un modelo, un perfil y un fixture pequeño.
- El marcador verifica que la salida contiene el dato; no valida formato ni
  razonamiento multi-paso.
- Las peticiones las escribió el autor (posible sesgo de vocabulario).
- No es BFCL ni ToolBench: se toman sus métricas como marco, no sus cifras.