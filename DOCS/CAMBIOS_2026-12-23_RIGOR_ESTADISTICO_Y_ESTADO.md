# Cambio 2026-12-23 — Rigor estadístico, estado vivo y etiquetas del Roadmap

**Reglas:** 10, 12, 17, 18, 21, 22, 24, 30, 31.
**Alcance:** correcciones documentales acotadas en mediciones primarias, Roadmap,
tablero y documentación del servicio. **No** se modifican reglas, umbrales,
pre-registros, resultados ni notas del tablero de 20 categorías.

---

## 1. Antes

- H4 (`DOCS/MEDICION_ROUTING_REAL_2026-12-17.md`).
  **Antes:** se reportaba «H4 confirmada» con el criterio puntual
  `Δ≤0,05` y latencia `0,433×`, pero sin tabla pareada `b/c`, sin McNemar
  exacto y sin IC pareado; podía confundirse una estimación puntual con
  no-inferioridad formal.
- H2 (`DOCS/MEDICION_EIG_H2_2026-12-17.md`).
  **Antes:** 75/80 vs 73/80 y mecanismo 80/80; no se explicitaba que el test
  no reporta discordancias emparejadas y que el criterio pre-registrado era
  marginal.
- H3 (`DOCS/MEDICION_EIG_H3_27TOOLS_2026-12-19.md`).
  **Antes:** 107/108 en ambos brazos, fallo compartido y techo declarados;
  faltaba explicitar que `b=c=0` implica empate (`p=1,0`) y que no hay test de
  superioridad.
- H6 (`DOCS/MEDICION_MEMORIA_MULTIFILE_H6_2026-12-19.md`).
  **Antes:** `on_only=30/off_only=0`, McNemar `1,86e-9` sin fórmula; el brazo
  OFF fallaba por diseño y no se distinguía explícitamente de leakage oculto.
- Servicio (`DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md`,
  `ROADMAP_STATUS_TABLE.md`, `ROADMAP_DETAILED_TABLE.md`).
  **Antes:** p-valores `0,0129`/`0,0037` sin nota de multiplicidad; el estado
  del servicio figuraba como 2 aceptados/16 rechazados (snapshot del ciclo 24)
  y «activo», sin reflejar `state.json` en `phase="error"` del ciclo 30.
- RAPL (`ROADMAP_STATUS_TABLE.md`, `ROADMAP_DETAILED_TABLE.md`).
  **Antes:** Tema 4 decía «Pendiente… RAPL requiere root/namespace» y Tema 19
  «Resuelto 2026-12-07», sin aclarar que el test real está `#[ignore]` y
  depende de `powercap` legible (host/permisos).
- Etiquetas del Roadmap (`ROADMAP_STATUS_TABLE.md`,
  `ROADMAP_DETAILED_TABLE.md`).
  **Antes:** resumen por estado (12/10/4) y resumen por nota (6/16/4) podían
  leerse como la misma clasificación; las bandas usaban «Completado/Parcial/
  No iniciado» como si fueran estado de implementación.

## 2. Después

| Archivo | Corrección aditiva |
|---|---|
| `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` | H4: `b=1,c=0` (definición explícita; `b=0,c=1` con convención inversa), McNemar exacto bilateral `p=1,000`, Δ=`-3,33 pp`, IC95% pareado aproximado (Wald) `[-9,8;+3,1] pp`, y aclaración de que la no-inferioridad formal con margen 5 pp **no queda demostrada**. Nota 12 sin cambio (65→70). |
| `DOCS/MEDICION_EIG_H2_2026-12-17.md` | H2: no hay `b/c` reportados; no se pueden derivar de los marginales; `b=2,c=0 → p=0,5` es solo un ejemplo hipotético, no un dato. Criterio marginal pre-registrado sin cambio. |
| `DOCS/MEDICION_EIG_H3_27TOOLS_2026-12-19.md` | H3: el fallo compartido implica `b=c=0` y empate (`p=1,0` si se calculara); el test no calcula superioridad y el holdout saturado no demuestra ganancia de EIG. Nota 15 sin cambio. |
| `DOCS/MEDICION_MEMORIA_MULTIFILE_H6_2026-12-19.md` | H6: `p=2·C(30,30)·0,5^30 = 2·0,5^30 ≈ 1,8626e-9`; OFF falla por manipulación experimental de suelo (valores solo en memoria inyectada), no por leakage oculto. Nota 11 sin cambio. |
| `DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md` | Nueva sección 17: multiplicidad (`p=0,0129`/`0,0037` nominales; Bonferroni 18 ciclos `α≈0,00278` no superado; cualquier cambio prospectivo y v3 intacta) y snapshot vivo (ciclo 30, `phase="error"`, `mode="train"`, 2/19, best ciclo 9, error `'NoneType' object has no attribute 'get'`; `kpis.json` al ciclo 21 con 7 errores y 1603 filas; discrepancia documentada sin causalidad inventada). |
| `ROADMAP_STATUS_TABLE.md` | Tema 26 actualizado al estado vivo; Temas 4 y 19 alineados con RAPL `#[ignore]`/permisos; nota de lectura que separa estado de implementación (12/10/4) de banda de nota (6/16/4). |
| `ROADMAP_DETAILED_TABLE.md` | Temas 4 y 19 alineados con RAPL; Tema 26 actualizado; resumen renombrado a bandas de nota (mismas cifras y notas) con nota explícita de que no es estado de implementación. |
| `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` | Nota de lectura: las 20 notas son ordinales y su media aritmética no es KPI de capacidad; no se altera ninguna nota ni regla. |

## 3. Evidencia local verificada

- H4: `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` (29/30 vs 30/30; Δ 0,033;
  latencia `0,90/2,08=0,433×`) y `DOCS/PREREGISTRO_ROUTING_H4_2026-12-17.md`
  (criterio puntual `acc(1.5b) >= acc(3b) - 0.05`). Cálculo pareado derivado de
  los marginales de las mismas 30 tareas: un solo par discordante.
- H2: `DOCS/MEDICION_EIG_H2_2026-12-17.md` (75/80 vs 73/80; mecanismo 80/80) y
  `lai_rust/tests/active_inference_h2.rs` (imprime hits, tamaños y mecanismo;
  sin tabla `b/c` ni McNemar).
- H3: `DOCS/MEDICION_EIG_H3_27TOOLS_2026-12-19.md` (107/108 ambos; fallo
  compartido `apply_patch`/`git_diff`; mecanismo 108/108) y
  `lai_rust/tests/active_inference_h3.rs` (sin `b/c` ni test de superioridad).
- H6: `DOCS/MEDICION_MEMORIA_MULTIFILE_H6_2026-12-19.md` (ON 30/30, OFF 0/30,
  `on_only=30/off_only=0`) y `DOCS/PREREGISTRO_MEMORIA_MULTIFILE_2026-12-19.md`.
- Servicio: `experiments/especializacion/service/state.json` (ciclo 30,
  `phase="error"`, `mode="train"`, 2/19, `stagnant_cycles=3`, best ciclo 9,
  `last_error="'NoneType' object has no attribute 'get'"`),
  `registry.jsonl` (errores repetidos ciclos 27–30) y `kpis.json` (`cycles=21`,
  `accepted=2`, `rejected=19`, `errors=7`, `dataset_rows=1603`,
  `last_accepted_cycle=9`).
- RAPL: `lai_rust/src/benchmark/rapl.rs` (`#[ignore = "requiere RAPL legible
  (root o permisos en powercap); ejecutar con --ignored"]`), `Makefile`
  (`tests-rapl` ejecuta `cargo test -- --ignored real_rapl_energy`), y en este
  host `/sys/class/powercap/intel-rapl:0/energy_uj` es legible y existe
  `/etc/udev/rules.d/99-rapl-readable.rules`.
- Verificación documental ejecutada:
  `python3 scripts/check_metarules.py`,
  `python3 scripts/check_autonomy_scores.py`,
  `python3 scripts/check_docs_index.py`.

## 4. Metodología, fuentes y límites

- **Regla 17:** la referencia metodológica es primaria y verificada:
  McNemar, Q. (1947), *Note on the sampling error of the difference between
  correlated proportions or percentages*, Psychometrika 12(2):153–157,
  DOI:10.1007/BF02295996. No se añaden cifras externas como resultados de lai
  ni nuevas dependencias.
- **Regla 25:** el cambio es una auditoría documental local de resultados ya
  medidos; no introduce una afirmación empírica global nueva. Las fuentes de
  evidencia son los archivos locales citados y la referencia estadística
  primaria indicada. No se consultaron fuentes regionales adicionales porque
  no aportan al cálculo aritmético de McNemar.
- **Regla 24:** las cifras son trazables a los documentos y snapshots locales;
  la discrepancia `state.json` (ciclo 30) vs `kpis.json` (ciclo 21) se declara
  como tal, sin inventar su causa. Las aclaraciones no modifican conclusiones
  históricas ni notas.
- **Límites:** H4 tiene n=30 y un solo par discordante: el IC de Wald es
  aproximado y la no-inferioridad formal queda sin demostrar. H2 y H3 no
  reportan `b/c`, por lo que no admiten auditoría pareada completa. H6 mide
  dependencia de la memoria inyectada en un fixture sintético, no memoria
  abierta. El servicio está en `phase="error"` en el snapshot vivo.

## 5. Archivos no modificados deliberadamente

- `DOCUMENTACION_REGLAS.md`, reglas y umbrales: sin cambios.
- `DOCS/PREREGISTRO_*`: sin cambios (congelados).
- `DOCS/CAMBIOS_2026-12-23_REVISION_SERVICIO_ENTRENAMIENTO.md` y demás
  documentos históricos: sin reescritura retroactiva; su snapshot 2/16 del
  ciclo 24 se conserva.
- Código Rust/Python, tests y servicios: sin cambios en esta ronda.

## 6. Coste de reversión

Bajo: todos los cambios son notas y etiquetas documentales aditivas; revertir
consiste en retirar las secciones/notas nuevas y restaurar las etiquetas del
Roadmap, sin migraciones ni efectos en ejecución.

## 7. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente (operador)
