# Cambio 2026-12-23 — Matriz de evidencia, estado vivo y multiplicidad

**Reglas:** 10, 12, 15, 17, 18, 21, 22, 24, 30. **Requisito:** REQ-054.
**Alcance:** tres mejoras documentales y de verificación. **No** se modifican
notas del tablero, reglas, umbrales ni pre-registros existentes.

---

## 1. Antes

- Las etiquetas de estado («confirmada», «criterio puntual», «nominal»,
  «resuelto») se repetían en varios documentos sin una fuente única
  verificable. El debate sobre H4/H2/ciclo 9 mostró que la misma evidencia
  podía leerse con distinto estatus.
- El estado del servicio se publicaba como snapshots manuales. `state.json`
  cambió de `error` a `stopped` y `kpis.json` quedó en el ciclo 21 frente al
  ciclo 30, sin un control que detectara la deriva.
- La corrección de multiplicidad del ciclo 9 era post-hoc (Bonferroni sobre 18
  ciclos), sin una regla fijada antes del siguiente bloque.

## 2. Después

| Archivo | Cambio |
|---|---|
| `DOCS/EVIDENCIA_ESTADOS.json` | Matriz canónica de 12 afirmaciones con fuente, alcance, `n`, estimación, IC, `p`, criterio, pre-registro y estado cerrado. |
| `DOCS/EVIDENCIA_ESTADOS.md` | Guía de la matriz, estados permitidos y reglas de edición. |
| `scripts/check_claims.py` | Valida esquema, estados, ids únicos, fuentes/pre-registros existentes y campos exigidos por estado. |
| `scripts/check_evidence_bridge.py` | Puente opcional entre la matriz y `experiments/research/registry.jsonl`: valida `research_id`, estados finales, evidencia y `score_change` sin fusionar formatos. |
| `DOCS/ESTADO_VIVO_SERVICIO.md` | Bloque generado desde `state.json`/`kpis.json`, con marcadores `AUTO: service-status`. |
| `scripts/render_live_status.py` | Genera (`--write`) o verifica (`--check`) el bloque de estado vivo; falla si hay deriva. |
| `DOCS/PREREGISTRO_MULTIPLICIDAD_SERVICIO_2026-12-23.md` | Propuesta de regla para el bloque 31–42: 12 pruebas como máximo, Bonferroni fijo `α≈0,00417`, Holm con `m=12` fijo y sin parada opcional por significación. No activa hasta aprobación. |
| `Makefile` | `docs-check` ejecuta `check_claims.py`, `check_evidence_bridge.py` y `render_live_status.py --check`. |
| `tests/test_check_claims.py` | Tests que pueden fallar: ledger válido, id duplicado, estado con campos faltantes y fuente inexistente. |
| `tests/test_check_evidence_bridge.py` | Tests del puente: id desconocido, estado final, evidencia y `score_change`. |
| `tests/test_render_live_status.py` | Tests de render, reemplazo, extracción y detección de deriva. |

## 3. Evidencia y verificación

Comandos ejecutados:

```bash
python3 scripts/check_claims.py
python3 scripts/check_evidence_bridge.py
python3 scripts/render_live_status.py --check
python3 -m pytest tests/test_check_claims.py tests/test_check_evidence_bridge.py tests/test_render_live_status.py -q
python3 scripts/check_docs_index.py
python3 scripts/check_metarules.py
```

Resultado esperado: todos en OK. Si `state.json` o `kpis.json` cambian, el
estado vivo debe regenerarse y revisarse; el checker falla a propósito.

## 4. Metodología, fuentes y límites

- **Regla 17:** McNemar (1947), DOI:10.1007/BF02295996; Brown, Cai y DasGupta
  (2001), DOI:10.1214/ss/1009213286; Lan y DeMets (1983) para el principio de
  gasto alfa secuencial. Son fuentes metodológicas, no resultados de lai.
- **Regla 18:** el pre-registro de multiplicidad fija la regla antes de medir y
  declara falsación; no se aplica hacia atrás.
- **Regla 22:** esta entrega incluye artefacto, tests y verificación; no se
  declara mejora de capacidad ni se cambia ninguna nota.
- **Límites:** la campaña SWE n≥30 no se ejecuta aquí (horas de cómputo; Regla
  13 prohíbe registrar parciales). El fallo del servicio no se repara en esta
  ronda porque no se reprodujo con seguridad; el estado vivo lo muestra y no se
  inventa su causa. El pre-registro de multiplicidad queda pendiente de
  aprobación del operador.

## 5. Archivos no modificados deliberadamente

- `DOCUMENTACION_REGLAS.md`, reglas, umbrales, notas y pre-registros: sin
  cambios.
- Código Rust/Python del servicio y del agente: sin cambios.
- Cambios y mediciones históricas: no se reescriben; el estado vivo es un
  documento nuevo.

## 6. Coste de reversión

Bajo: retirar los archivos nuevos, el target de `docs-check` y los tests. No
hay migraciones ni efectos en ejecución.

## 7. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente (operador)
