# Cambio 2026-12-23 — Trazabilidad REQ-056..059 (EIG) y corrección de rutas ADR-0015 (Regla 10)

**Fecha:** 2026-12-23
**Alcance:** gobernanza/trazabilidad de requisitos. **Sin** cambios de código Rust,
GPU ni servicio de entrenamiento. Sin commit/push.
**Reglas aplicables:** 10 (registro de cambio), 17 (fuentes), 22 (avance
verificable), 24 (fidelidad al alcance).

---

## 1. Antes / después

| Antes | Después |
|---|---|
| `ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2 y `PENDIENTES_2026-12-09.md` R12–R14 definían REQ-056..059, pero **no existían** sus ficheros en `.docs/requirements/`. | Existen `.docs/requirements/REQ-056..059-*.md` como **Borrador/P1** con frontmatter, criterios verificables y trazabilidad a símbolos reales, y 4 filas nuevas en `.docs/requirements/README.md`. |
| Varios documentos citaban la ruta inexistente `DOCS/decisions/ADR-0015-active-inference-elara.md`. | La referencia en `AGENTS.md` apunta a `DOCS/ADR-0015-active-inference-elara.md` (ruta real). El ADR **no** se movió. |
| La colisión de IDs REQ-054/055 no estaba documentada en un cambio. | Se documenta aquí, sin renombrar ni tocar REQ-054/REQ-055. |
| REQ-051 y el futuro REQ-058 podían confundirse. | REQ-058 declara explícitamente su relación con REQ-051 (ortogonal, complementario). |

---

## 2. La colisión REQ-054 / REQ-055 (evidencia)

El roadmap y los pendientes asignaban **REQ-054** al *núcleo EIG* y **REQ-055**
al *gate T-maze*. Esos IDs fueron ocupados después por otros requisitos ya
implementados:

- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2 (tabla «Nuevos REQs derivados»):
  - REQ-054 → «Núcleo Mínimo de Inferencia Activa (VFE/EFE/EIG en NumPy/Rust)».
  - REQ-055 → «Criterio de Causalidad Epistémica (test laberinto en T automatizado)».
- Realidad actual:
  - `.docs/requirements/REQ-054-tablero-autonomia.md` → **Tablero de 20 categorías
    para programación autónoma** (estado Implementado).
  - `.docs/requirements/REQ-055-localizacion-offline.md` → **Localización
    determinista evaluable offline con prior de ruta** (estado Implementado).
- `DOCS/PENDIENTES_2026-12-09.md` R10/R11 siguen citando «(REQ-054)» y
  «(REQ-055)» para núcleo/gate, lo que ya no coincide con el ID real.

> **No se renombran ni se tocan** REQ-054 ni REQ-055. La contradicción se
> documenta; la resolución requiere decisión humana (§7).

---

## 3. Estado real de REQ-056..059 (sin inflar estado)

Todos se crean como **Borrador / P1 / 0.1**. Se distingue lo implementado (núcleo
numérico) de lo que falta (llamadores reales):

| REQ | Implementado (existe en código) | Falta (no existe llamador real) |
|---|---|---|
| REQ-056 LLM proponente | `active_inference.rs`: `vfe_step`, `efe_plan`, `learn_parameters`, `information_gain`, `one_step_efe`; `GenerativeMatrices::validate`. | Bucle LLM local → A/B/C → engine → refutación; integración en `planner.rs`. |
| REQ-057 reducción bayesiana | `active_inference.rs`: `learn_parameters` (Dirichlet), `vfe_step`. | Función de comparación de hipótesis anidadas y descarte por evidencia. |
| REQ-058 router por EIG | `repair_router.rs`: `rank_diagnostic_actions` (orden por EIG exacto, con tests); `active_inference.rs`: `information_gain`. | Llamada desde el bucle de reparación (`repair_engine`/`diagnostic_engine`) y recalibración ligada al adaptador. |
| REQ-059 métricas VFE/EIG | `telemetry.rs`: `record_free_energy_step`, `append_free_energy_trace` (con tests). | Llamada desde `auto`/`plan execute` y agregación SWE con/sin FEP ($n\ge30$). |

Evidencia de lectura (2026-12-23):

- `lai_rust/src/active_inference.rs` — `pub fn vfe_step` (l.70), `pub fn efe_plan`
  (l.91), `pub fn learn_parameters` (l.136), `pub fn information_gain` (l.232),
  `pub fn one_step_efe` (l.264).
- `lai_rust/src/repair_router.rs` — `pub fn rank_diagnostic_actions` (l.373),
  usado en tests (l.511, l.531).
- `lai_rust/src/telemetry.rs` — `pub fn record_free_energy_step` (l.594),
  `pub fn append_free_energy_trace` (l.626), tests en l.727/796/804.

`ROADMAP_STATUS_TABLE.md` fila 9 ya declara «Núcleo implementado;
integración/medición parcial» y lista REQ-056..059 como pendientes del loop real,
lo que coincide con lo anterior.

---

## 4. Relación REQ-051 ↔ REQ-058 (no duplicar)

- `REQ-051` (`.docs/requirements/REQ-051-router-reparabilidad.md`): decide **si
  escalar o abstenerse** según reparabilidad observada (rescate menos daño) y
  recalibra tras cada adaptador. Es política de **enrutado de modelo**.
- `REQ-058`: decide **qué acción de diagnóstico ejecutar primero** maximizando
  $I(\text{Causa};\text{Evidencia}\mid\pi)$ vía `rank_diagnostic_actions`. Es
  política de **ordenación de diagnóstico**.
- Son **ortogonales y complementarios**; REQ-058 referencia a REQ-051 y viceversa
  sin fusionarse. Comparten la recalibración tras adaptador (Fase 4).

---

## 5. Ruta errónea del ADR-0015

- Ruta real: `DOCS/ADR-0015-active-inference-elara.md` (existe).
- Ruta citada erróneamente: `DOCS/decisions/ADR-0015-active-inference-elara.md`
  (no existe; `DOCS/decisions/` contiene ADR-0002..0014 y otros).
- `grep -rn "decisions/ADR-0015"` sólo encontró `AGENTS.md:179`, ya corregido.
  El ADR **no** se movió a `DOCS/decisions/`.

---

## 6. Fuentes (Regla 17)

Verificadas antes del cambio:

- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.1, §11.2, §11.3 (definición de
  REQ-054..059 y criterios de validación).
- `DOCS/PENDIENTES_2026-12-09.md` R12, R13, R14 (alcance exacto del pendiente).
- `ROADMAP_STATUS_TABLE.md` fila 9 (estado real del tema de inferencia activa).
- `DOCS/ADR-0015-active-inference-elara.md` (decisión y criterios 4 y 5).
- Código: `lai_rust/src/active_inference.rs`, `repair_router.rs`, `telemetry.rs`
  (símbolos citados en §3).
- `.docs/requirements/PLANTILLA.md`, `REQ-051`, `REQ-054`, `REQ-055`.

Referencias primarias del marco (ya citadas en el ADR, no mediciones de lai):
Friston et al. (2017) DOI 10.1162/NECO_a_00912; Da Costa et al. (2020)
DOI 10.1016/j.jmp.2020.102447; Parr, Pezzulo, Friston (2022, MIT Press);
Wen (2025, arXiv:2512.21129); Chouhan (2026, Zenodo, preprint).

---

## 7. Decisión humana pendiente (no resuelta aquí)

La colisión REQ-054/055 requiere una decisión explícita del operador:

- **Opción A:** asignar IDs propios al núcleo EIG y al gate T-maze
  (p. ej. **REQ-062** y **REQ-063**), actualizar `ROADMAP_GAMA_BAJA` §11.2,
  `PENDIENTES` R10/R11 y crear sus ficheros `.docs/requirements/`.
- **Opción B:** corregir el roadmap/pendientes para que REQ-054/055 dejen de
  referirse al núcleo/gate y apunten a los requisitos que realmente los cubren.

**No se decide en este cambio.** Hasta que el operador resuelva, se mantiene el
statu quo: REQ-054/055 intactos y REQ-056..059 creados como borrador. Esta
ambigüedad **no** debe propagarse a código nuevo.

---

## 8. Evidencia de verificación

| Comando | Resultado |
|---|---|
| `python3 scripts/check_metarules.py` | `RESULTADO: OK (126 comprobaciones)`; 46 requisitos con frontmatter válido; sin duplicados; sin placeholders. |
| `python3 scripts/check_docs_index.py` | `RESULTADO: OK (4 comprobaciones)`; 401 documentos indexados; 72 módulos; 455 sin enlaces rotos. |
| `python3 scripts/check_autonomy_scores.py` | `RESULTADO: OK`; 20 categorías, notas 0–100, justificaciones y fecha vigentes. |
| `python3 scripts/progress_review.py --check` | `VEREDICTO: CUMPLE`. |

Ejecutados el 2026-12-23 en `/home/kubuntu/lai` con exit code 0 en los cuatro.

---

## 9. Riesgos y costo de reversión

- **Riesgo bajo:** sólo se añaden documentos y una fila de índice; no hay código
  ejecutable ni migraciones. Reversión = borrar los 4 REQ y el documento de
  cambio, y revertir 2 líneas (README de requisitos, AGENTS.md).
- **Riesgo de deriva:** si la colisión REQ-054/055 no se resuelve, otros docs
  pueden seguir citando IDs equivocados; mitigado por §7 y la nota en cada REQ.
- **Riesgo de sobreafirmación:** los REQ declaran explícitamente lo que falta
  (llamadores reales) para no inflar el estado (Regla 22/24).
- No se tocó `active_inference.rs`, `repair_router.rs`, `telemetry.rs`,
  `ROADMAP*.md`, `experiments/especializacion/` ni el servicio.

---

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
