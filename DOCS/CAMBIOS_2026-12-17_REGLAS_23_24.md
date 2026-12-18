# CAMBIOS_2026-12-17_REGLAS_23_24

**Fecha:** 2026-12-17
**Reglas aplicables:** 0, 6, 10, 17, 21, 22
**Estado:** implementado y verificado

---

## Antes

`DOCUMENTACION_REGLAS.md` mantenía la numeración 1–22. No existían reglas
normativas específicas sobre contención emocional/autonomía responsable ni
sobre fidelidad al alcance, humildad estructural y verificación en la realidad
de la IA. El checklist y el verificador de metarreglas no exigían su presencia.

## Después

- **Regla 23 — Contención emocional y autonomía responsable** añadida a
  `DOCUMENTACION_REGLAS.md`: ningún estado emocional, apuro, temor, urgencia o
  situación personal autoriza operaciones irreversibles sobre código crítico o
  datos productivos; todo cambio irreversible o sensible exige evidencia,
  revisión/segunda llave, backup verificado con restauración probada, rollback,
  permisos mínimos y auditoría; los sistemas IA no se autoeximen ni amplían
  permisos y escalan ante duda, riesgo o excepción; toda excepción humana se
  registra y acota.
- **Regla 24 — Fidelidad al alcance, humildad estructural y verificación en la
  realidad de la IA** añadida con texto normativo completo, criterio operativo
  de cierre y anexo en incisos para auditoría.
- Actualizados: estado de cumplimiento y numeración 1–24 en
  `DOCUMENTACION_REGLAS.md`; resumen en `AGENTS.md` y `README.md`; checklist
  pre-entrega en `CHECKLIST_ENTREGA.md`; verificación obligatoria de ambas
  reglas en `scripts/check_metarules.py`.
- Las tareas programadas que iban a añadirlas más tarde fueron canceladas para
  evitar duplicados (`3caf20d3`, `596a94f6`).

## Verificación

- `python scripts/check_metarules.py` (125 comprobaciones) OK.
- `python scripts/check_docs_index.py`, `check_docs_stats.py`,
  `check_tests.py`, `check_autonomy_scores.py` OK.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` y `python -m pytest tests/ -q` OK.

## Referencias

Solicitud explícita y texto normativo aportados por el operador (contrato del
usuario, Regla 24); alineado con Reglas 0, 6, 10, 17, 21 y 22 y con la
jerarquía en caso de conflicto de `DOCUMENTACION_REGLAS.md` §3.

Assisted-by: Command Code — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
