# CAMBIOS 2026-12-09 — R1: conjunto de control de olvido y control nulo

**Regla 10:** antes/después. **Regla 18:** se mide el control nulo antes de
atribuir nada. **Alcance:** dos módulos/comandos nuevos y una corrección del
umbral de REQ-048 descubierta midiendo.

---

## 1. Antes

- `forgetting_audit` tenía mecanismo pero **ningún dato**: sin conjunto de
  control, `lai forgetting-audit` no podía ejecutarse sobre nada real.
- El umbral de rechazo era fijo (1 pp) sin descontar el ruido del arnés.
- No existía forma de generar, validar ni congelar un conjunto.

## 2. Después

| Archivo | Cambio |
|---|---|
| `lai_rust/src/forgetting_control.rs` | **Nuevo.** `parse_and_validate`, `content_hash`, `load`, `prompt_for`, `extract_answer`, `ControlSet`, `ControlError`. 9 tests. |
| `lai_rust/src/commands.rs` | `cmd_forgetting_baseline`, `cmd_forgetting_run`; `cmd_forgetting_audit` acepta `--null-control`. |
| `lai_rust/src/main.rs` | `Commands::{ForgettingBaseline, ForgettingRun}`; `--null-control` en `ForgettingAudit`. |
| `lai_rust/src/forgetting_audit.rs` | `audit_with_null`; campo `effective_threshold_pp`; nota explícita cuando no hay control nulo. |
| `scripts/make_control_set.py` | **Nuevo.** Genera el conjunto de forma reproducible desde una semilla. |
| `experiments/forgetting/control.jsonl` + `.manifest.json` | 400 ítems, SHA-256 `bbf69e7d…`, MDE 7,0 pp. |
| `experiments/forgetting/null-run-{1,2}.jsonl` | Dos corridas del mismo modelo: evidencia del ruido. |
| `DOCS/MEDICION_OLVIDO_2026-12-09.md` | Acta de la medición y sus límites. |

### Flujo completo

```bash
python3 scripts/make_control_set.py --n 400
lai forgetting-baseline experiments/forgetting/control.jsonl --write-manifest
lai forgetting-run control.jsonl --base A --adapted B --out outcomes.jsonl
lai forgetting-audit outcomes.jsonl --null-control null.jsonl
```

## 3. Hallazgo medido (lo importante)

Dos corridas del **mismo** `qwen2.5:1.5b` con `temperature=0`:

| Corrida | Delta medido |
|---|---:|
| `null-run-1` | **−5,00 pp** |
| `null-run-2` | 0,00 pp |

**4 de 40 ítems (10 %)** cambiaron de respuesta. Un umbral fijo de 1 pp habría
rechazado un adaptador correcto por ruido del propio arnés. Por eso se añadió
`--null-control`: el umbral efectivo pasa a `max(1 pp, |ruido|)` y el informe
expone `effective_threshold_pp`.

Causa del no-determinismo: **no determinada** (kernels, batching de Ollama u
orden de reducción). Se declara como no verificada.

## 4. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `cargo test --lib forgetting_control` | **9 passed** |
| `cargo test --lib forgetting_audit` | **17 passed** |
| `cargo test --lib` | 677 passed, 0 failed, 14 ignored |
| `cargo fmt --check` / `clippy -D warnings` | OK |
| `lai forgetting-baseline control.jsonl --write-manifest` | 400 ítems válidos, MDE 7,0 pp, manifiesto escrito |
| `lai forgetting-run … --limit 40` ×2 | −5,00 pp y 0,00 pp con el mismo modelo |
| `lai forgetting-audit … --null-control …` | Umbral 5,0 pp; falso rechazo eliminado |
| `check_metarules` / `check_docs_index` / `check_docs_stats` | OK (110) / OK (4) / 41 subcomandos |

## 5. Lo que NO se puede afirmar

- **No** hay adaptador evaluado: nada sobre QLoRA (REQ-053).
- El conjunto de 400 ítems mide capacidades básicas, **no** conocimiento del
  mundo; MDE 7,0 pp. Para 2,5 pp hacen falta ≈3.136 ítems de conocimiento real.
- El 10 % de ruido es de este modelo y este runtime; no se generaliza.

## 6. Decisión pendiente del operador

Para llegar a 2,5 pp hay dos caminos y ninguno es técnico:

1. Ampliar el conjunto sintético a ≈3.200 ítems (barato; sigue sin medir
   conocimiento).
2. Incorporar C-Eval/CMMLU desde copia local (requiere descarga: Regla 0).

## 7. Declaración de IA

```text
Assisted-by: DeepSeek V4.1 Flash Fast (refuseless) vía OpenCode
Revisado-por: pendiente (operador de lai)
```
