# Cambios 2026-11-29 — Regla 13: registro histórico del SWE

Registro según **Regla 10**. Continúa `DOCS/AVANCES_2026-11-28.md`.

## 0. Punto de partida

| Comprobación | Resultado inicial |
|---|---|
| Cifras SWE guardadas | dispersas en `report.json`, `BENCHMARKS.md` y mensajes |
| Historial de progreso | ❌ inexistente: no se podía ver si un cambio mejoró |
| Inventario de modelos locales | ❌ no había documento que dijera qué está medido |
| Corridas registradas | 0 |

El objetivo estratégico pedido: **registrar el SWE de los modelos locales, sus
avances, su progreso y toda la información**.

## 1. Regla 13 (nueva)

Añadida a `DOCUMENTACION_REGLAS.md` con fila en la tabla de cumplimiento:

- **Fuente única de verdad:** `swebench/data/registry.jsonl`.
- **`DOCS/REGISTRO_SWE.md` se genera**, no se edita a mano.
- **Una fila inmutable por `run_id`**; reemplazar exige `--force` y deja copia
  en `swebench/data/archive/`.
- **Contexto obligatorio por fila:** modelo, cuantización, contexto, `-ngl`,
  hardware, build de llama.cpp, perfil, `max-iterations`, red, `timeout`,
  muestra y fecha.
- **Lo desconocido es `null`**, nunca 0 ni una suposición.
- **Progreso calculado** con deltas en puntos porcentuales, solo interpretables
  si las corridas son comparables (Regla 12).
- **Inventario de modelos** en `DOCS/MODELOS_LOCALES.md`, con estado
  `medido` / `no medido`.

## 2. `swebench/registry.py`

**ANTES:** no existía.

**DESPUÉS:** herramienta con cinco modos:

| Modo | Uso |
|---|---|
| `--register <run_id>` | inscribe una corrida con su configuración |
| `--table` | tabla histórica |
| `--progress <modelo>` | evolución cronológica con delta en pp |
| `--doc` | documento completo para `DOCS/REGISTRO_SWE.md` |
| `--json` | volcado del registro |

Detalles de implementación:

- Escritura atómica (`.tmp` + `replace`).
- `--force` archiva el registro anterior antes de reemplazar.
- `network` y `timeout_s` se toman del propio `report.json` si no se pasan.
- 14 tests: unicidad, backup, `null` para desconocidos, orden, tabla,
  progreso, documento y CLI.

## 3. Registro inicial (3 corridas)

| Fecha | Modelo | Config | n | Resueltas | Tasa | Estado |
|---|---|---|---:|---:|---:|---|
| 2026-11-27 | `qwen3-8b` | ctx 18432, ngl 50 | 10 | 2 | 20.0 % [5.7 – 51.0] | ⚠ preliminar |
| 2026-11-28 | `qwen3-8b` | ctx 16384, ngl 99 | 10 | 1 | 10.0 % [1.8 – 40.4] | ⚠ preliminar |
| 2026-11-28 | `qwen3-8b` | ctx 16384, ngl 99 | 62 | 8 | 12.9 % [6.7 – 23.4] | ✔ reportable |

Progreso registrado: `−10.0 pp` y `+2.9 pp`, con la advertencia de que las
muestras no son las mismas y por tanto los deltas **no** son comparables.

## 4. Inventario de modelos (`DOCS/MODELOS_LOCALES.md`)

Documenta los 6 `.gguf` presentes: **1 medido** (Qwen3-8B) y **4 no medidos**
(variantes NCM-Instruct 725M), más un archivo de **0 bytes** que es una descarga
incompleta y que el lanzador ignora. Incluye el procedimiento exacto para medir
un modelo nuevo con la misma muestra de 62 instancias.

## 5. Automatización

- `make swe-register RUN_ID=… CTX=… NGL=… HW=…` inscribe y regenera el documento.
- `make swe-registry` muestra tabla y progreso.
- `swebench/run_pilot.sh` registra la corrida al terminar.

**Decisión de diseño:** el registro tiene **un solo escritor** (Python). El CLI
Rust no duplica la escritura para evitar divergencias; consume los informes con
`lai swe-estimate`.

## 6. Verificación

| Comprobación | Resultado |
|---|---|
| `pytest swebench/test_registry.py` | ✅ 14 tests |
| `pytest swebench` | ✅ 187 tests |
| `cargo test` | ✅ 255 tests |
| `cargo fmt` / `clippy -D warnings` / `ruff` / `check_docs` | ✅ |
| `make swe-registry` | ✅ tabla + progreso |
| Registro con 3 corridas reales | ✅ |

## 7. Lo que NO se ha probado (Regla 6)

- **Segundo modelo.** El registro tiene una sola fila de modelo medido; no hay
  tabla comparativa porque no hay segundo modelo con la misma muestra.
- **Bloqueo entre procesos.** La escritura es atómica frente a fallos, pero no
  usa un lock de fichero: dos registros simultáneos podrían perder una fila. En
  este proyecto el registro lo ejecuta una persona a la vez.
- **Migraciones de esquema.** La fila lleva `schema: 1`; no hay migrador porque
  solo existe una versión.
