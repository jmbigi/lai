# Cambio 2026-12-23 — Cierre de etiquetas de estado sobreafirmadas

**Reglas:** 10, 12, 17, 18, 21, 22, 24, 30, 31.
**Alcance:** corrección documental acotada en el tablero de 20 categorías, el
Roadmap, el índice de `DOCS/`, los planes de estado y la síntesis de
estrategias. **No** se modifican reglas, umbrales, pre-registros, resultados ni
notas del tablero.

---

## 1. Problema

Tras la primera pasada de rigor documental
(`DOCS/CAMBIOS_2026-12-23_RIGOR_ESTADISTICO_Y_ESTADO.md`) quedaron etiquetas
sobreafirmadas en documentos de estado y de navegación:

- **H4** seguía figurando como «confirmada» en filas del tablero, su historial
  y el Roadmap, sin la lectura del test puntual ni la aclaración de que la
  no-inferioridad formal no queda demostrada.
- **H2** seguía figurando como «confirmada» en Roadmap, planes y tablero, sin
  indicar que el criterio pre-registrado era marginal y que no hay `b/c`
  reportados para auditar McNemar.
- **Pilotos SWE 0/5** (0,5B v10, 3B y 7B) seguían presentándose como evidencia
  de bloqueo o de cuello de capacidad, pese a estar **invalidados como medición
  del modelo** por el binario obsoleto de `swebench/bin/lai` y el bug de
  `working_dir` en `write_file`/`edit`/`replace_lines`
  (`DOCS/MEDICION_SWE_SCAFFOLDS_2026-12-21.md`).
- **Ciclo 9 del servicio** seguía rotulado como «confirmado en L3b» sin
  distinguir que L1 primario falla (`p=0,18`), que L3b solo supera su test
  pre-registrado de forma nominal (`p=0,0129`) y que la multiplicidad de 18
  ciclos (Bonferroni `α≈0,00278`) no se supera.
- El índice de `DOCS/` describía el ciclo 2 como «confirmado en L2» sin
  recoger que luego **no** se confirmó en L1 ni en L3b.

## 2. Después

| Archivo | Corrección |
|---|---|
| `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` | H4: criterio puntual pre-registrado cumplido, `b=1,c=0`, McNemar exacto `p=1,000`, IC95% pareado `[-9,8;+3,1] pp`, no-inferioridad formal no demostrada. H2: criterio marginal pre-registrado, sin `b/c` reportados. Ciclo 9: L3b nominal, L1 falla y Bonferroni de 18 ciclos no superado. SWE 0/5: pilotos invalidados como medición del modelo. **Notas sin cambio.** |
| `ROADMAP_STATUS_TABLE.md` | Temas 5, 9, 26 y bloqueo SWE n≥30 alineados con las mismas lecturas; se conserva la multiplicidad y el estado vivo en error del ciclo 30. |
| `ROADMAP_DETAILED_TABLE.md` | Temas 5, 9, 26 y bloqueo SWE n≥30 con las mismas precisiones. |
| `ROADMAP.md` | H4 con criterio puntual y límites; SWE con pilotos invalidados. |
| `DOCS/README.md` | Entradas de índice de H2, H4, ciclo 2, ciclo 9, pilotos SWE y andamiajes cualificadas; nueva entrada para este cambio. |
| `DOCS/PLAN_MAESTRO_ESTADO.md` | H2/H3 con criterio marginal/techo y SWE 0/5 invalidado como medición. |
| `DOCS/PLAN_INTELIGENCIA_POR_COMPUTO_2026-12-22.md` | Filas de evidencia SWE y Active Inference alineadas. |
| `DOCS/ESTRATEGIAS_ESPECIALIZACION_2026-12-23.md` | Ciclo 9: test pre-registrado de L3b superado nominalmente, con nota de multiplicidad. |

## 3. Evidencia local verificada

- **H4:** `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` (29/30 vs 30/30;
  `b=1,c=0`; McNemar exacto `p=1,000`; IC95% pareado `[-9,8;+3,1] pp`;
  no-inferioridad formal con margen de 5 pp no demostrada).
- **H2:** `DOCS/MEDICION_EIG_H2_2026-12-17.md` (75/80 vs 73/80; mecanismo
  80/80; sin `b/c` reportados; criterio pre-registrado marginal).
- **H3:** `DOCS/MEDICION_EIG_H3_27TOOLS_2026-12-19.md` (107/108 en ambos brazos;
  fallo compartido; `b=c=0` implica empate; techo/saturación y sin superioridad
  demostrada).
- **SWE 0/5:** `DOCS/MEDICION_SWE_SCAFFOLDS_2026-12-21.md` (los pilotos quedan
  invalidados como medición del modelo; la nota 14 sigue en 45 hasta repetir la
  campaña con el arreglo de `working_dir`).
- **Ciclo 9:** `DOCS/MEDICION_SERVICIO_CICLO9_2026-12-21.md` (L1 primario
  `p=0,18`; L3b `p=0,0129`; combinado exploratorio `p=0,0037`) y
  `DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md` §17 (p-valores nominales;
  Bonferroni de 18 ciclos `α≈0,00278` no superado).
- **Ciclo 2:** `ROADMAP_STATUS_TABLE.md` y `ROADMAP_DETAILED_TABLE.md` (Tema 26:
  no confirmado en L1 ni L3b, `+2,1 pp`, `p=0,754` cada uno; el `+13,5` de L2
  era selección del guardián CANARY2).

## 4. Metodología, fuentes y límites

- **Regla 17:** la referencia estadística primaria es McNemar, Q. (1947),
  *Note on the sampling error of the difference between correlated proportions
  or percentages*, Psychometrika 12(2):153–157,
  DOI:10.1007/BF02295996. La corrección de multiplicidad y las cifras locales
  se documentan en `DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md` §17.
- **Regla 25:** se trata de una auditoría documental local de resultados ya
  medidos; no introduce una afirmación empírica global nueva.
- **Regla 24:** cada etiqueta corregida es trazable a los documentos locales
  citados. No se reescriben resultados ni se inventan cálculos.
- **Límites:** H4 tiene n=30 y un solo par discordante; el IC de Wald es
  aproximado. H2 y H3 no reportan `b/c`. Los pilotos SWE 0/5 no son medición
  válida del modelo. Las notas del tablero permanecen intactas.

## 5. Archivos no modificados deliberadamente

- `DOCUMENTACION_REGLAS.md`, reglas, umbrales y pre-registros: sin cambios.
- Mediciones primarias, documentos históricos de cambio y filas históricas de
  `DOCS/AVANCES.md`, `.docs/lessons/2026.yaml` y `LECCIONES_APRENDIDAS.md`:
  sin reescritura retroactiva; se añade una entrada nueva de trazabilidad.
- Código Rust/Python, tests y servicios: sin cambios.

## 6. Coste de reversión

Bajo: todas las modificaciones son etiquetas y notas documentales aditivas;
revertir consiste en restaurar los textos anteriores de las filas citadas, sin
migraciones ni efectos en ejecución.

## 7. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente (operador)
