# Investigación avanzada para la automejora de lai

**Vigente desde:** 2026-12-23
**Reglas:** Primera, 0, 17, 18, 21, 22, 24, 25, 27, 28, 31, 32.
**Herramienta:** `scripts/research_program.py`
**Registro:** `experiments/research/registry.jsonl`

---

## 1. Qué es

Un **programa de investigación local y determinista** para que lai mejore sus
propias capacidades. No es un chat ni un generador de ideas: cada frente nace de
una brecha medida (tablero, lecciones, mediciones), se pre-registra antes de
medir, se ejecuta con evidencia y solo entonces puede cambiar una nota o un
artefacto.

Principio: **una idea sin pre-registro y sin medición es una propuesta, no un
avance** (Regla 22). Un negativo se publica y no se reutiliza el mismo test para
confirmar (Regla 18/24).

## 2. Fuentes locales

| Fuente | Uso |
|---|---|
| `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` | Brechas <80, causa, condición de subida |
| `.docs/lessons/2026.yaml` | Fallos y recomendaciones ya aprendidas |
| `DOCS/MEDICION_*.md` | Evidencia y resultados negativos |
| `DOCS/CAMBIOS_*.md` | Antes/después y decisiones |
| `experiments/research/registry.jsonl` | Registro inmutable de hipótesis y resultados |
| `experiments/especializacion/service/knowledge.jsonl` | Ledger del servicio de especialización |

## 3. Bucle de investigación

1. **Diagnóstico:** `--next` prioriza las brechas del tablero y las lecciones.
2. **Pre-registro:** se escribe un `DOCS/PREREGISTRO_<tema>_<fecha>.md` con
   pregunta, mecanismo, baseline, n, métrica, predicción numérica, falsación y
   límites.
3. **Registro:** `--register` crea `RP-YYYY-NNN` y exige que existan el
   pre-registro y el directorio del experimento.
4. **Ejecución:** entrenamiento/medición local con el arnés versionado.
5. **Resultado:** `--result` exige evidencia local existente y un estado
   `confirmed|refuted|inconclusive`.
6. **Decisión humana:** solo con el resultado se actualiza el tablero,
   `AVANCES.md`, las lecciones y el Roadmap; el programa no cambia notas solo.
7. **Cierre:** `--check` valida el registro y `--report` genera el informe del
   día.

## 4. Priorización

`build_fronts` ordena por:

- **brecha** = `100 - nota` de cada categoría <80;
- **+5** si la fila declara un bloqueo;
- las lecciones de metodología/estrategia/transferencia entran como frentes de
  prioridad 35;
- se eliminan duplicados y se limita el informe a los primeros 12.

No se usan medias aritméticas del tablero como KPI (Regla 21).

## 5. Registro append-only

Cada línea de `experiments/research/registry.jsonl` es un evento:

```json
{"type":"registered","id":"RP-2026-001","category":13,"title":"...","question":"...","hypothesis":"...","prediction":"...","falsation":"...","metric":"pass@1","n":96,"experiment":"experiments/ai_advanced","preregistration":"DOCS/PREREGISTRO_....md","status":"running"}
{"type":"result","id":"RP-2026-001","status":"confirmed","result":"...","evidence":["DOCS/MEDICION_....md"],"score_change":null}
```

Reglas de validación:

- no hay resultado sin registro previo;
- no hay resultado final sin texto y sin evidencia existente;
- `score_change` solo se admite con estado `confirmed`;
- `n` debe ser entero ≥1;
- el pre-registro y el experimento deben existir;
- IDs únicos y estados permitidos.

## 6. Comandos

```bash
python3 scripts/research_program.py --status
python3 scripts/research_program.py --next 8
python3 scripts/research_program.py --check
python3 scripts/research_program.py --report
```

`make research-check`, `make research-status` y `make research-report` envuelven
estos comandos. `research-check` forma parte de `make check`.

## 7. Frentes actuales (2026-12-23)

| Prioridad | Categoría | Nota | Frente |
|---:|---:|---:|---|
| 60 | 14 | 45 | Medición SWE válida (oráculo auditado / escalada local) |
| 45 | 13 | 60 | Cierre en tareas retenidas de IA avanzada (RP-2026-001) |
| 30 | 3 | 75 | Descomposición semántica con modelo real multiarchivo |
| 26 | 4 | 79 | Bucle autónomo n≥30 con oráculo congelado |
| 27 | 9 | 78 | Estancamiento con modelos locales reales |
| 30 | 12 | 70 | Routing en clases reales/multilingües |
| 30 | 16 | 75 | Árbol jerárquico sin fallback en tarea real |

La tabla se regenera con `--next`; no se edita a mano.

## 8. Garantías y límites

- **Local-only:** sin cloud obligatorio, API keys ni cuentas externas (Regla 0).
- **Evidencia:** cifras externas se citan como contexto, nunca como resultados
  de lai (Reglas 12/17/25).
- **Honestidad:** un resultado negativo se publica; no se sube una nota por una
  idea, un mock o un test saturado (Reglas 21/24).
- **Alcance:** el programa prioriza y valida; no sustituye la revisión humana de
  cambios irreversibles ni la decisión final sobre el tablero.
- **Límite actual:** un modelo/seed por experimento salvo pre-registro de
  réplicas; los tests sintéticos no son SWE (categoría 14).

## 9. Relación con otras herramientas

| Herramienta | Alcance |
|---|---|
| `scripts/research_miner.py` | Hipótesis del servicio de especialización (knobs de entrenamiento) |
| `scripts/progress_review.py` | Auditoría del tablero/Roadmap y evidencia ≤7 días |
| `scripts/research_program.py` | Programa transversal: brechas, registro, validación y informe |
| `scripts/unblocker.py` | Diagnóstico de bloqueos y alternativas locales (Regla 31) |

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
