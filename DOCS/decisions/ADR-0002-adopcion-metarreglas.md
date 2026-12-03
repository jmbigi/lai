# ADR-0002 — Adopción operativa de thinker, better-ai y better-project

**Fecha:** 2026-12-03
**Estado:** Aceptado
**Decisores:** Operador de lai
**Requisitos relacionados:** REQ-003, REQ-004, REQ-005, REQ-006

## Contexto

`DOCUMENTACION_REGLAS.md` declara en las Reglas 1–3 que lai sigue las reglas de
[thinker](https://github.com/jmbigi/thinker/),
[better-ai](https://github.com/jmbigi/better-ai/) y
[better-project](https://github.com/jmbigi/better-project/). La auditoría del
2026-12-03 encontró que esa declaración era un enlace, no una adopción
operativa:

- `AGENTS.md` no contenía el ruleset P0/P1 ni el checklist pre-entrega.
- `CHECKLIST.md` era una checklist histórica de release, no la checklist
  obligatoria de better-ai.
- No existían `.docs/requirements/`, `.docs/knowledge/`, `.docs/lessons/` ni
  `DOCS/decisions/`.
- No existía `opencode.json` con guardarraíles deterministas ni agentes de
  revisión de solo lectura.
- No había un verificador reproducible de metarreglas en `make check` ni en
  pre-commit.
- El código de producción contenía un `TODO` en `tui.rs` que mostraba una
  duración falsa.

La conclusión de la auditoría fue **incumplimiento sustancial**: se citaban las
fuentes, pero no se aplicaban de forma verificable.

## Opciones consideradas

1. **No hacer nada.** Mantener los enlaces y declarar cumplimiento por
   intención. Se descartó porque viola P0.1 (evidencia) y P1.1 (verificación).
2. **Copiar el ruleset y el `opencode.json` de better-ai tal cual.** Se
   descartó: el `opencode.json` de better-ai usa el esquema V1 (`permission`,
   `provider`, `agent`), incompatible con el campo V2 `permissions` de
   OpenCode; copiarlo daría una falsa sensación de protección.
3. **Adaptar el ruleset y los guardarraíles a lai.** Se eligió esta opción:
   conserva la intención de los tres metaproyectos, respeta la Regla 0 de lai y
   produce artefactos verificables.

## Decisión

Se adopta una adaptación operativa de los tres metaproyectos:

- `DOCS/REGLAS_METAPROYECTOS.md` contiene las 20 reglas P0, 38 reglas P1 y las
  reglas P2, con atribución a better-ai (CC BY-SA 4.0).
- `CHECKLIST_ENTREGA.md` contiene el checklist pre-entrega obligatorio de 11
  puntos.
- `opencode.json` define guardarraíles V2: permisos de shell, deny de
  destrucción y secretos, y `ask` para acceso externo y red.
- `.opencode/agents/security-auditor.md` y `.opencode/agents/code-reviewer.md`
  son subagentes de solo lectura.
- `.docs/requirements/`, `.docs/knowledge/` y `.docs/lessons/` materializan la
  trazabilidad, el conocimiento versionado y las lecciones de better-project.
- `scripts/check_metarules.py` verifica los artefactos, el ruleset, los
  permisos, la trazabilidad, las lecciones, el ADR, los secretos y los
  placeholders; se ejecuta en `make check` y en pre-commit.

La adopción no copia el ruleset literal: lo adapta a la misión de soberanía
local de lai. Cualquier dependencia obligatoria de cloud, API keys, cuentas
externas o software propietario sigue rechazada por la Regla 0.

## Consecuencias

- **Positivas:** el cumplimiento pasa de una declaración de intención a una
  verificación ejecutable; los agentes tienen límites deterministas; los
  requisitos y las lecciones quedan versionados.
- **Coste:** hay que mantener los documentos y actualizar la evidencia de los
  REQ cuando cambie el código. `make check` es más lento.
- **Límites:** el ruleset de texto no es una frontera de seguridad por sí solo.
  Los guardarraíles de `opencode.json` cubren las herramientas de OpenCode, no
  todo proceso externo. El sandbox de lai sigue siendo opt-in salvo
  `LAI_REQUIRE_SANDBOX=1`.
- **Pendientes declarados:** SBOM y `cargo audit` no están integrados; no hay
  OpenTelemetry; el SRS completo y los 304 patrones de better-ai no se copian;
  la validación visual/GUI no aplica todavía a este CLI.

## Referencias

- `DOCUMENTACION_REGLAS.md` — Reglas 0–13.
- `DOCS/REGLAS_METAPROYECTOS.md` — ruleset adaptado.
- `CHECKLIST_ENTREGA.md` — checklist obligatorio.
- `.docs/requirements/REQ-003-trazabilidad-requisitos.md`
- `.docs/requirements/REQ-004-guardarrailes-deterministas.md`
- `.docs/requirements/REQ-005-revision-solo-lectura.md`
- `.docs/requirements/REQ-006-verificacion-metarreglas.md`
- `DOCS/CAMBIOS_2026-12-03_METARREGLAS.md` — registro antes/después (Regla 10).
