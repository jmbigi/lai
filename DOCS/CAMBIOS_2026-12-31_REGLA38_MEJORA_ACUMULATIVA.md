# Cambios 2026-12-31 — Regla 38: mejora acumulativa con verificación permanente (anti-regresión)

**Reglas:** 10 (registro antes/después), 16 (mejora real con propósito
medible), 17 (fuentes verificables), 22 (avance verificable), 25 (diversidad
geográfica de fuentes), 38 (nueva).

## Diagnóstico (antes)

- El proyecto tenía reglas para exigir que un cambio sea mejora (16/22) y
  una revisión periódica de progreso (32), pero **nada exigía que la mejora
  perdure**: una corrección podía cerrarse sin dejar ninguna verificación
  que impidiera la reintroducción del mismo fallo.
- Consecuencia observable: el backlog de mejora
  (`TOP10_IMPROVEMENTS.md`) y los documentos de cambios registraban
  defectos corregidos cuyo check permanente no siempre existía en la suite
  por defecto (`make check`/pre-commit), con riesgo de ciclos repetidos.
- Numeración de reglas vigente: 1–37.

## Cambio

1. **Nueva Regla 38** en `DOCUMENTACION_REGLAS.md` (sección final):
   mejora acumulativa con verificación permanente —toda corrección de un
   fallo reproducido añade/refuerza un check en la suite por defecto, con
   evidencia **falla-antes/pasa-después**; sin ella, es mantenimiento—.
   Numeración actualizada a **1–38**.
2. Integración en los artefactos que exige el verificador:
   `AGENTS.md` (ítem 33), `README.md` (resumen 18),
   `CHECKLIST_ENTREGA.md` (sección 16 con 4 casillas),
   `.docs/knowledge/reglas.md` (sección Regla 38), `CHANGELOG.md`
   (entrada Unreleased con numeración 1–38).
3. **`scripts/check_metarules.py`**: `Regla 38` añadida a las tuplas de
   AGENTS/DOCUMENTACION/knowledge/CHECKLIST/README/CHANGELOG.
4. Catálogo de fuentes `DOCS/FUENTES_GLOBALES_2026-12-17.md`: nuevas
   filas de la revisión 2026-12-31 (Regla 25).

## Después — evidencia

| Verificación | Resultado |
|---|---|
| `python scripts/check_metarules.py` | ver tabla de salida abajo |
| `python scripts/check_docs_index.py` | ver tabla de salida abajo |
| Anclaje de numeración (`numeración 1–38`) | pasa (regex exige ≥13) |

(Salida real de los checkers al pie de este documento, sección Evidencia.)

## Fuentes externas (Reglas 17/25)

| Región | Fuente | Tipo | Enlace |
|---|---|---|---|
| Europa (King's College London) | Yoo, S. & Harman, M. (2012). *Regression testing minimization, selection and prioritization: a survey*. STVR 22(2):67–120 | revisado por pares | DOI 10.1002/stvr.430 |
| EE. UU./China (UIUC; Fudan; Peking Univ.) | Lou, Y.; Benton, S.; Hao, D.; Zhang, L.; Zhang, L. (2021). *How Does Regression Test Selection Affect Program Repair? An Extensive Study on 2 Million Patches* | preprint | <https://arxiv.org/abs/2105.07311> |
| Latinoamérica (Brasil; UFPR/USI/ISTI-CNR) | Torquato, D.; Miranda, B.; Bertolino, A. (2026). *Exploring the Combination of Test Generation and Test Amplification for Regression Testing*. SBES 2026 | preprint/congreso | <https://arxiv.org/abs/2611.40445> |
| EE. UU. (Univ. Kentucky) | Wang, T. & Yu, T. (2017). *A Study of Regression Test Selection in Continuous Integration Environments* (7.018.512 commits, 918 proyectos) | informe técnico | <https://par.nsf.gov/servlets/purl/10089488> |

- **Cobertura:** Europa, Asia/EE. UU. (coautoría China), Latinoamérica,
  EE. UU. **Sin fuente primaria africana localizable** para prueba de
  regresión: limitación declarada, no inventada (Reglas 17/24/25).
- Estas cifras externas son contexto, **no resultados de LAI**
  (Regla 11/12): la regla se aplica localmente con los verificadores de
  `make check`.

## Coste de reversión

- Bajo: reversar = retirar la sección Regla 38, las menciones en los 6
  artefactos y la entrada del checker (ediciones de texto, sin datos ni
  binarios).

## Evidencia

Salida real (2026-12-31, Windows, `python scripts/…`):

```text
$ python scripts/check_metarules.py
[OK]   Checklist con 16 secciones
[OK]   AGENTS.md actualizado
[OK]   DOCUMENTACION_REGLAS.md actualizado
[OK]   .docs/knowledge/reglas.md actualizado
[OK]   CHECKLIST_ENTREGA.md actualizado
[OK]   README.md actualizado
[OK]   CHANGELOG.md actualizado
[OK]   DOCUMENTACION_REGLAS.md declara la numeración 1–38
RESULTADO: OK (130 comprobaciones)   # EXIT 0

$ python scripts/check_docs_index.py
[OK]   DOCS/README.md indexa los 553 documentos
RESULTADO: OK (4 comprobaciones)   # EXIT 0
```

**Evidencia falla-antes / pasa-después del propio check (Regla 38):**

- Antes: `CHECKLIST_ITEMS = 15` → al añadir la sección 16, el checker
  **falló** (`Se esperaban 15 secciones y hay 16`) — demostración de que la
  guarda detecta el cambio.
- Después: `CHECKLIST_ITEMS = 16` → `Checklist con 16 secciones [OK]`,
  `RESULTADO: OK (130 comprobaciones)`.

Assisted-by: mimo-v2.6-flash (token-plan-sgp)
