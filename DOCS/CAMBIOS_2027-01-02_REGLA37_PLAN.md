# Cambios 2027-01-02 — Plan de mejora de la Regla 37 y catálogo de fuentes

- **Reglas:** 0, 4, 10, 12, 14, 15, 16, 17, 18, 19, 21, 22, 23, 24, 25, 26,
  27, 28, 29, 30, 32, 33, 34, 35, 36, 37, 38 y 39.
- **Solicitante:** operador humano (2027-01-02), autorización explícita:
  aprobar el plan, convertirlo en documento, documentar todo, hacer commit y
  push, ejecutar todas las fases y hacer nuevo commit y push.
- **Alcance de este cambio inicial:** documentación del plan y de las fuentes
  verificadas. No modifica código de producto, dependencias, modelos ni notas
  del tablero oficial de 20 categorías (Regla 21). Las fases se ejecutan
  después de este primer commit/push y se registran en documentos posteriores.

## 1. Motivo

La Regla 37 exige que los modelos locales y entrenados de LAI se usen para
mejorar el desarrollo propio de LAI y que existan procesos verificables que lo
garanticen. La verificación existente se limita a exigir la presencia de la
frase «Regla 37» en documentos; no había un plan operativo con tareas reales
de desarrollo de LAI, evaluación pareada, ledger de uso, compuerta de
promoción y checker determinista. Además, las fuentes externas iniciales de
la regla no habían sido contrastadas con literatura primaria multi-región
(Reglas 17/25).

## 2. Propuesta

1. Documentar el plan completo en
   `DOCS/PLAN_MEJORA_REGLA37_2027-01-02.md`.
2. Añadir la adición 2027-01-02 en
   `DOCS/FUENTES_GLOBALES_2026-12-17.md` con las fuentes verificadas y sus
   límites.
3. Indexar ambos documentos en `DOCS/README.md`.
4. Ejecutar las fases F0–F6 del plan, registrar evidencia real (sin inventar
   resultados) y cerrar con un segundo commit/push.

## 3. Antes / después

| Artefacto | Antes | Después |
|---|---|---|
| `DOCS/PLAN_MEJORA_REGLA37_2027-01-02.md` | Inexistente | Plan completo: diagnóstico, evidencia externa, ciclo operativo, tareas reales, estadística, compuerta, fases, ledger, KPIs, seguridad, riesgos y límites |
| `DOCS/FUENTES_GLOBALES_2026-12-17.md` | Catálogo hasta adición Regla 39 (2027-01-01) | Adición 2027-01-02 con fuentes de Regla 37: Asia (China, Japón, India, Corea del Sur, Tailandia), Oriente Medio (EAU), África (Uganda), Latinoamérica (Brasil), Europa y EE. UU.; incluye preprints, revisados por pares y límites declarados |
| `DOCS/README.md` | Sin el plan ni este cambio | Índice actualizado en secciones de planes y registro de cambios |
| `DOCUMENTACION_REGLAS.md` | Regla 37 vigente | Sin cambios de texto; se aplica su numeral 2 y su criterio de cumplimiento |
| Código/dependencias | Sin cambios | Sin cambios en este commit documental; las fases posteriores añaden scripts y evidencia |

## 4. Investigación externa (Reglas 17/25)

Fuentes primarias verificadas en línea y catalogadas en la adición 2027-01-02
de `DOCS/FUENTES_GLOBALES_2026-12-17.md`. Se contrastan regiones y tipos:

- **Asia:** China (Absolute Zero, Gödel Agent, survey de auto-evolución), Japón
  (Darwin Gödel Machine de Sakana AI/UBC), India (Polaris, TCS Research),
  Corea del Sur (Memory Transfer Learning, KAIST), Tailandia (Kongsilp,
  Kasetsart University, dos preprints de 2026).
- **Oriente Medio:** EAU (Evolve Where It Matters / SkillPlumber, MBZUAI).
- **África:** Uganda (MANANA, Makerere University/Nsambya; aplicación clínica
  con memoria de prompt auditable, no auto-mejora de código).
- **Latinoamérica:** Brasil (UNICAMP, reflexión externa para agentes SLM,
  Springer CCIS 2026).
- **Europa/EE. UU./Canadá:** evidencia de verificación, sesgo de
  autopreferencia, colapso por datos recursivos, auto-mejora de agentes y
  evaluación estadística.

**Límites declarados:** la búsqueda fue dirigida; muchos trabajos son
preprints y la mayoría usa modelos frontera o mayores de 3B. No se localizó un
estudio primario africano de auto-mejora de código; se declara la brecha. Las
cifras externas no son resultados de LAI; todas las decisiones se tomarán con
mediciones locales.

## 5. Verificación

Comandos ejecutados tras crear los documentos (rellenar con salida real en
este mismo archivo antes del commit, o registrar la salida en un archivo de
evidencia):

```text
python scripts/check_docs_index.py
python scripts/check_metarules.py
python scripts/check_autonomy_scores.py
python scripts/check_docs_stats.py
python scripts/progress_review.py --check --no-state
```

Resultado real (2027-01-02, host Windows):

```text
check_docs_index.py    -> FALLÓ (1 problema): DOCS/README.md no indexa
                          PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md
                          (archivo no rastreado de otra tarea concurrente, no
                          incluido en este commit). Los 624 documentos
                          restantes, AGENTS.md/76 módulos y enlaces raíz OK.
check_metarules.py     -> OK (132 comprobaciones)
check_autonomy_scores.py -> OK (20 categorías, fecha 2027-01-02)
check_docs_stats.py    -> OK (44 subcomandos, 27 herramientas; stats en sync)
progress_review.py --check --no-state -> CUMPLE con aviso de KPIs del
                          servicio Regla 30 ausentes en este host (no se inventan)
```

Los dos documentos nuevos de este cambio sí están indexados en `DOCS/README.md`.
La falla de `check_docs_index.py` proviene únicamente de un archivo ajeno no
rastreado que apareció durante la tarea; no se modifica ni se incluye para no
interferir con trabajo concurrente (Regla 24).

## 6. Reversión

El cambio es documental y reversible con `git revert` del commit: elimina el
plan, la adición de fuentes y las filas del índice; no afecta código,
dependencias ni datos. No requiere migración.

## 7. Siguiente paso

Ejecutar F0–F6 según el plan, con evidencia cruda y declaración honesta de los
límites del entorno (sin GPU/`peft`/servicio Linux en este host Windows), y
cerrar con commit/push final.
