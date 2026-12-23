# Medición — EIG H3: 27 herramientas en selección (holdout n=108) — 2026-12-19

**Categoría:** 15 — Inferencia activa / selección epistémica (80→83).
**Reglas:** 10, 12, 15, 17, 18, 22, 24.
**Pre-registro:** `DOCS/PREREGISTRO_EIG_H3_27TOOLS_2026-12-19.md`.
**Alcance:** `tool_rag.rs` (`TOOL_LABELS`, `tool_keywords`, `select_tools` EIG)
+ nueva batería `lai_rust/tests/active_inference_h3.rs`; determinista, sin
modelo ni cloud.

## Cambio realizado

1. `tool_rag::TOOL_LABELS` pasó de **16 a 27** herramientas (todas las del
   registro). El bucle EIG de `select_tools` (`relevancia + 0,25·EIG`, top-5 +
   esenciales) ahora puntúa las 27; antes las otras 11 nunca recibían EIG ni
   `probabilities`.
2. `tool_keywords` añadió diccionarios ES/EN para las 11 herramientas que
   caían en `_ => &[]`: `git_status`, `git_diff`, `git_rollback`, `git_undo`,
   `git_worktree_add`, `git_worktree_list`, `git_worktree_remove`,
   `git_blame`, `session_fork`, `web_search`, `web_fetch`.
3. El clasificador DeBERTa (`tool_classifier::TOOL_LABELS`, 16 etiquetas) no se
   modificó; es independiente. Test nuevo en `tool_rag::tests`:
   `all_registry_tools_have_eig_labels_and_keywords` (27/27).

## Resultado real (2026-12-19, holdout nuevo n=27×4=108)

`cargo test --test active_inference_h3 -- --nocapture` → **1 passed**:

| Métrica | Baseline (top-5 léxico + esenciales) | Tratamiento EIG | Veredicto |
|---|---:|---:|---|
| Hit global n=108 | 107/108 = **0,991** IC95 [0,949–0,998] | 107/108 = **0,991** IC95 [0,949–0,998] | H3b CUMPLE (≥ baseline y ≥0,85) |
| Tamaño medio | 9,18 | **9,00** | H3c CUMPLE (≤ baseline+0,5) |
| Mecanismo activo | — | **108/108**, `eig_values.len()==27` finitos | H3a CUMPLE |
| Subset 11 nuevas (n=44) | 44/44 = **1,000** IC95 [0,920–1,000] | 44/44 = **1,000** IC95 [0,920–1,000] | H3d CUMPLE (≥ baseline y ≥0,80) |
| Cobertura labels/keywords | 16/27 → **27/27** | — | H3a CUMPLE |

- Único fallo compartido: 1 consulta de `apply_patch` ("Aplicar este diff de
  git al proyecto") donde `git_diff` (relevancia 0,9) desplaza a `apply_patch`;
  baseline y tratamiento fallan 1/108 cada uno.
- **No-regresión H2 (H3e)** `cargo test --test active_inference_h2
  -- --nocapture` → **1 passed**: baseline 72/80=0,900 vs tratamiento
  **74/80=0,925** IC95 [0,846–0,965], tamaño 8,56 vs 8,86, mecanismo 80/80.
- `cargo test --test active_inference_ab` → 1 passed, 1 ignored.
- `cargo test --lib tool_rag` → **5 passed**; `cargo clippy --all-targets --
  -D warnings` y `cargo fmt --check` OK.

## Predicciones pre-registradas vs observado

| # | Predicción | Observado | Veredicto |
|---|---|---|---|
| H3a | 27/27 labels+keywords, mecanismo 108/108 | 27/27, 108/108, eig 27 | CUMPLE |
| H3b | treat ≥ base y ≥0,85 (pred 0,88–0,96) | 0,991 ≥ 0,991 y ≥0,85 | CUMPLE (empate; por encima del rango predicho) |
| H3c | tamaño ≤ baseline+0,5 | 9,00 ≤ 9,18+0,5 | CUMPLE |
| H3d | nuevas ≥ base y ≥0,80 | 1,000 ≥ 1,000 y ≥0,80 | CUMPLE |
| H3e | H2 sigue pasando | 72 vs 74/80, tamaño 8,56 | CUMPLE |
| H3f | n=108, 0 errores | 108/108, 1 passed | CUMPLE |

## Hallazgo honesto: techo/saturación

Las consultas H3 son claras y el conjunto de esenciales garantiza 20/108; el
resultado queda en **techo (107/108 ambos brazos)** y el subset nuevo en
**100 % ambos**, por lo que este holdout **no demuestra superioridad de EIG
sobre el baseline** (empate). Lo que sí demuestra es que la ampliación a las 27
herramientas funciona sin degradar (`eig` 27/27, nuevas 44/44, H2 sube 72→74) y
que las 11 herramientas antes invisibles pasan a tener diccionario y rango.

## Límites honestos (por qué #15 sube 80→83, no más)

- **Consultas sintéticas** (autor, ES/EN), no consultas reales de usuario: no
  hay sesiones/telemetría con consultas reales en el repo (`sessions/` vacío,
  sin `telemetry.jsonl`); el límite «consultas reales» del tablero sigue
  abierto.
- Techo/saturación en este holdout; no hay evidencia de ganancia de EIG sobre
  baseline aquí; etiqueta única por consulta; sin modelo/LLM (tool calling
  nativo no medido).
- El clasificador DeBERTa sigue en 16 etiquetas (no cubre las 11 nuevas); el
  EIG es léxico-determinista y comparte señal con el baseline.
- Una corrida determinista, un holdout; sin validación externa.

## Decisión

**#15 80→83 (+3)**: cobertura completa de las 27 herramientas con keywords y
EIG activo 108/108, holdout nuevo n=108 + no-regresión H2; límites declarados
(techo y consultas sintéticas). No se revierte (H3a–H3f cumplen). Siguiente:
consultas reales (logs/sesiones o issues) y consultas ambiguas sin techo;
medir tool calling del LLM.

## Archivos

- `lai_rust/src/tool_rag.rs` (`TOOL_LABELS` 27, keywords 11 nuevas, test)
- `lai_rust/tests/active_inference_h3.rs` (holdout n=108)
- `DOCS/PREREGISTRO_EIG_H3_27TOOLS_2026-12-19.md`
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (#15 80→83 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 17)
- `DOCS/README.md` (índice)

## Nota de rigor estadístico (2026-12-23)

- H3b se pre-registró como criterio **marginal** (`≥ baseline` y `≥0,85`), y
  se cumple con empate `107/108` en ambos brazos; no se cambia el veredicto ni
  la nota 15 (80→83).
- El único fallo es compartido por baseline y tratamiento (la misma consulta
  de `apply_patch`). Si se construyera la tabla 2×2 emparejada, los pares
  discordantes serían `b=c=0`, con McNemar exacto bilateral `p=1,0`; el test
  actual no calcula ese estadístico.
- Este holdout saturado **no es un test de superioridad** y no aporta
  evidencia de ganancia de EIG sobre baseline; la subida se justifica por
  cobertura completa de las 27 herramientas y no-regresión, no por superioridad
  estadística.
- Fuente metodológica: McNemar (1947), *Psychometrika* 12(2):153–157,
  DOI:10.1007/BF02295996.
