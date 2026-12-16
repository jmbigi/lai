# Cambio 2026-12-15 — Regla 21: tablero de 20 categorías de programación autónoma

**Regla 10:** registro antes/después.
**Regla 17:** investigación externa citada.
**Requisito:** REQ-054.
**Estado:** implementado; validación determinista ejecutada el 2026-12-15.

---

## 1. Problema

El estado de programación autónoma se describía en documentos de cambio y
tablas parciales, pero no había una vista única que cubriera exactamente 20
dimensiones, con nota 0–100, evidencia local y justificación explícita de las
notas bajas. Esa ausencia permitía dos errores:

1. Presentar una capacidad como madura solo porque existía código, aunque no
   hubiera extremo a extremo ni medición.
2. Mejorar la media eliminando categorías incómodas o subiendo notas sin
   evidencia nueva.

## 2. Antes

- No existía `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`.
- Las notas estaban dispersas en `DOCS/CAMBIOS_2026-12-15_*` y
  `DOCS/ESTADO_2026-12-14.md`, con criterios y fechas distintas.
- `scripts/check_metarules.py` verificaba gobernanza, pero no un tablero de
  autonomía.
- `make check` y pre-commit no fallaban si una tabla de capacidades envejecía.

## 3. Decisión

Crear la **Regla 21** y un tablero canónico con exactamente 20 categorías:

- Nota entera 0–100 y escala explícita.
- Evidencia local verificable por fila.
- Causa de la nota y siguiente mejora.
- Notas <80 con causa raíz y condición de subida.
- Notas <60 con bloqueo declarado y experimento falsable.
- Revisión máxima de 30 días.
- Verificador determinista y hook en `make check` y pre-commit.

Se descartaron dos alternativas:

- **Una nota global única:** oculta qué dimensión falla y permite compensar
  debilidades con fortalezas.
- **Solo benchmarks externos:** no miden la implementación local, el coste, la
  seguridad ni la operación; además cambian de versión y se contaminan.

## 4. Investigación externa (Regla 17)

El marco completo está en
`DOCS/INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md`. Fuentes principales:

- SWE-bench y SWE-Bench Pro: resolución de issues y tareas largas
  (<https://arxiv.org/abs/2310.06770>, <https://arxiv.org/abs/2509.16941>).
- OpenAI (2026): SWE-bench Verified ya no mide la frontera por contaminación
  (<https://openai.com/index/why-we-no-longer-evaluate-swe-bench-verified/>).
- AgentBench, OSWorld, TheAgentCompany, τ-bench, Terminal-Bench y SWE-Lancer:
  evaluación multi-entorno, interacción, terminal y valor económico.
- *AI Agents That Matter*: evaluación controlada por coste y reproducibilidad
  (<https://arxiv.org/abs/2407.01502>).
- METR: horizonte temporal y productividad medida con ensayo aleatorizado
  (<https://arxiv.org/abs/2503.14499>, <https://arxiv.org/abs/2507.09089>).
- Niveles de autonomía: la autonomía es una decisión de diseño
  (<https://arxiv.org/abs/2506.12469>).
- NIST AI RMF, ISO/IEC 42001, OWASP GenAI y OpenTelemetry GenAI: medición,
  gestión, seguridad y observabilidad.

Ninguna cifra externa se copió como resultado de lai.

## 5. Después

Archivos nuevos:

- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`: 20 categorías, notas, evidencia,
  causas, bloqueos y mejora siguiente.
- `DOCS/INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md`: dossier de fuentes.
- `scripts/check_autonomy_scores.py`: verificador de 20 filas, rango, evidencia,
  justificación, bloqueo y vigencia.
- `.docs/requirements/REQ-054-tablero-autonomia.md`: requisito y trazabilidad.

Archivos modificados:

- `DOCUMENTACION_REGLAS.md`: Regla 21, estado y control de numeración.
- `Makefile`: target `autonomy-scores` incluido en `check`.
- `.pre-commit-config.yaml`: hook `check-autonomy-scores`.
- `CHECKLIST_ENTREGA.md`: obligación de actualizar el tablero.
- `README.md`, `AGENTS.md`, `DOCS/README.md`, `CHANGELOG.md`: resumen e índice.
- `scripts/check_metarules.py`: artefactos, enlaces y hooks de la Regla 21.

El tablero usa una escala conservadora: una capacidad solo documentada no
supera 40; una implementada sin extremo a extremo fiable no supera 70. Las notas
bajas declaran su causa y la condición concreta para subir.

## 6. Verificación

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-15 | `python3 scripts/check_autonomy_scores.py` | OK: 20 categorías, notas 0–100, justificaciones y fecha vigentes |
| 2026-12-15 | `python3 -m py_compile scripts/check_autonomy_scores.py` | OK |
| 2026-12-15 | `python3 scripts/check_metarules.py` | OK: 122 comprobaciones |
| 2026-12-15 | `python3 scripts/check_docs_index.py` | OK: 196 documentos indexados |
| 2026-12-15 | `python3 scripts/check_docs_stats.py` | OK: 41 subcomandos, 27 herramientas |
| 2026-12-15 | `cargo fmt --check` | OK |
| 2026-12-15 | `cargo clippy --all-targets -- -D warnings` | OK |
| 2026-12-15 | `cargo test --quiet` | 756 lib + integración, 0 failed, 14 ignored |
| 2026-12-15 | `python3 -m pytest tests/ -q` | 160 passed, 9 skipped |
| 2026-12-15 | `pre-commit run check-autonomy-scores --all-files` | Passed |
| 2026-12-15 | `pwsh -NoProfile -File scripts/dev-check.ps1 -SkipRust -SkipGo -SkipPython` | Metarules y autonomy-scores OK |
| 2026-12-15 | `bash -n scripts/ci_local.sh scripts/dev-check.sh` | Sintaxis OK |

La validación negativa del verificador (documento con 19 filas, nota fuera de
rango, nota <80 sin causa y fecha vencida) se ejecuta con copias temporales en
`/tmp`; no modifica el tablero real.

**Deuda preexistente declarada:** `make lint` (`ruff check .`) falla con 320
errores en `experiments/`, `test-project/` y otros archivos que este cambio no
toca. Por eso no se declara `make check` completamente verde: los gates
restantes se ejecutaron por separado y pasan. El script nuevo vive en
`scripts/`, excluido del lint global del repositorio; su comprobación propia es
`check_autonomy_scores.py` y el hook de pre-commit.

## 7. Riesgos y límites

- La nota sigue siendo una estimación humana informada; el verificador comprueba
  forma y vigencia, no la verdad de cada afirmación.
- Las categorías son estables; cambiarlas exige actualizar la Regla 21 y el
  verificador, no borrar filas para mejorar la media.
- La fecha de 30 días puede fallar en un periodo sin cambios; es intencional:
  obliga a revisar la evidencia, no a copiar la fecha.
- El tablero no sustituye SWE-bench, los tests ni las campañas pre-registradas.

## 8. Coste de reversión

Bajo: eliminar la regla 21, el documento, el verificador y los enlaces; no toca
código de producción ni datos. El coste real es perder la vista única y el
guardarraíl contra notas infladas.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana

---

## 10. Addendum 2026-12-15 — deuda ruff reparada

La deuda de lint declarada en la sección 6 se resolvió el mismo día, después de
cerrar este registro. El detalle before/after está en
`DOCS/CAMBIOS_2026-12-15_LINT_PRODUCCION.md`.

Resultado final:

- `ruff check .`: **All checks passed** (antes: 320 errores).
- `make check`: **EXIT 0**, incluidos ruff, pytest, Rust, docs, metarreglas,
  autonomy-scores y vuln-check.
- La fila 20 del tablero subió de 78 a 80 con evidencia de `make check` verde.

Este addendum no reescribe la sección 6: conserva el estado histórico y añade
la reparación posterior.
