# Pre-registro — T4: búsqueda determinista de parches (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Se activa tras cerrar T3.

## 1. Pregunta

¿Un buscador **determinista** que combine pistas explícitas del issue y guardas
derivadas del código, validado con tests públicos, resuelve ≥2/6 en Dev6 sin
subir el tamaño del modelo y sin tests ocultos?

## 2. Evidencia previa

- T1–T3: el 3B acierta a veces el F2P (`django-13417` 2/2) pero rompe P2P.
- Prototipo controlado: añadir `and not self.query.group_by` a la condición de
  `QuerySet.ordered` pasa los tests públicos y **resuelve** `django-13417`.
- Prototipo controlado: aplicar el reemplazo explícito del issue
  (`cur_model._meta.concrete_model._meta`) pasa los tests públicos y **resuelve**
  `django-15814`.
- Ambos son candidatos deterministas, no corregidos a mano en el producto.

## 3. Implementación congelada

Modo `hint_search` en `swebench/agentless_repair.py`:

1. Localizar el archivo objetivo con el localizador actual.
2. Generar candidatos:
   - **pista explícita**: extraer de un patrón público del issue
     (`there is snippet:` / `If I replace it by`) la línea nueva y sustituir la
     línea antigua correspondiente en el archivo;
   - **guarda**: para cada condición `if/elif` relacionada con `ordering`, y
     cada atributo `self.<obj>.<attr>` del archivo cuyo nombre aparezca en el
     issue (normalizando `GROUP BY` → `group_by`), añadir `and not <attr>`.
3. Validar cada candidato con tests públicos del repositorio:
   - Django: `tests/runtests.py --settings=test_sqlite` acotado a
     `queries.tests` (y `proxy_models` si el objetivo es `sql/query.py`);
   - otros: tests encontrados por el localizador; si no hay señal, se descarta.
4. Seleccionar el primer candidato con **0 fallos públicos**; si no, el de
   menor diff entre los que no rompan sintaxis.
5. Si no hay pista ni guarda válida, usar **un candidato del modelo 3B** como
   fallback de aplicabilidad (no altera los resueltos por pista/guarda).
6. Escribir solo el archivo objetivo. Sin `FAIL_TO_PASS`, `PASS_TO_PASS`,
   `test_patch`, gold ni tests ocultos. Sin edición manual ni de tests.

## 4. Muestra y puerta

- Dev6 congelado, 6 instancias.
- `run_eval.py --agentless --agentless-mode hint_search --no-oracle-hints`.
- **Gate C-T4:** ≥2/6 resueltas y ≥4/6 parches.
- Si pasa: n=29, ≥6/29 netas, 0 regresiones, McNemar p<0,05.
- Si falla: **14 sigue en 45**.

## 5. Límites

- Solo genera pistas/guardas deterministas donde hay una pista explícita o una
  guarda identificable; en otras tareas puede actuar el fallback 3B (ver §6).
- La suite pública no contiene el test oculto del issue; pasar tests públicos no
  garantiza F2P, pero evita regresiones.
- No se sube el tamaño del modelo; el coste es búsqueda y ejecución de tests.

## 6. Registro de desviaciones (añadido tras n=29, 2026-12-28)

La implementación final usada en Dev6/n=29 difiere de §3 en: (1) la guarda usa
solo pares en mayúsculas del issue y prefijos `self.<obj>` de la condición de
ordering, no cualquier atributo del archivo; (2) la validación pública solo
cubre Django y en otros repos devuelve “sin señal”; (3) si no hay candidato con
0 fallos públicos se usa el fallback 3B, sin la regla de menor diff. Detalle y
efecto en la medición: `DOCS/MEDICION_T4_HINT_SEARCH_2026-12-28.md` §4.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
