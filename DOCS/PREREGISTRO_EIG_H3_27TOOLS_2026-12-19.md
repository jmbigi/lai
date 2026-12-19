# Pre-registro — EIG H3: cobertura de las 27 herramientas en selección — 2026-12-19

**Categoría:** 15 — Inferencia activa / selección epistémica (80).
**Reglas:** 10, 12, 15, 17, 18, 22, 24.
**Antecedentes:** `DOCS/PREREGISTRO_EIG_H2_2026-12-17.md` y
`DOCS/MEDICION_EIG_H2_2026-12-17.md` (holdout n=80 sobre 16 herramientas:
top-5 EIG 75/80=0,938 vs baseline 73/80=0,912). El tablero marca como límite
«selección sobre 16 herramientas; validar con consultas reales».

## Hueco observado

`tool_rag::TOOL_LABELS` tiene **16** nombres y `ToolRAGService::select_tools`
itera solo ese array para EIG; `tool_keywords` devuelve `&[]` para las otras
**11** herramientas del registro (27 en total): `git_status`, `git_diff`,
`git_rollback`, `git_undo`, `git_worktree_add`, `git_worktree_list`,
`git_worktree_remove`, `git_blame`, `session_fork`, `web_search`, `web_fetch`.
El clasificador DeBERTa (`tool_classifier::TOOL_LABELS`) es independiente y
sigue con 16 etiquetas; esta intervención no lo toca.

## Intervención H3 (única variable)

1. Ampliar `tool_rag::TOOL_LABELS` de 16 a **27** (todas las herramientas del
   registro) para que el rango EIG y `probabilities` cubran las 27.
2. Añadir `tool_keywords` (ES/EN) para las 11 herramientas sin diccionario:
   - git_status: git, status, estado, cambios, working, tree, modificados
   - git_diff: git, diff, diferencias, comparar, cambios
   - git_rollback: git, rollback, revertir, restaurar, volver
   - git_undo: git, undo, deshacer, ultimo, commit, reset
   - git_worktree_add: git, worktree, add, añadir, crear, rama
   - git_worktree_list: git, worktree, list, listar, ramas, arboles
   - git_worktree_remove: git, worktree, remove, eliminar, borrar, quitar
   - git_blame: git, blame, autor, linea, quien, historia
   - session_fork: sesion, session, fork, bifurcar, clonar, rama
   - web_search: web, search, buscar, internet, online, busqueda
   - web_fetch: web, fetch, url, http, descargar, pagina, enlace
3. No se cambia el modelo EIG ni λ=0.25 ni la fórmula (`relevancia + 0.25·EIG`,
   top-5 + esenciales), ni el clasificador.

## Holdout nuevo H3 (no usado en H2)

- **27 herramientas × 4 consultas nuevas = n=108** (se excluyen las 80
  consultas de H2; las 44 de las 11 herramientas nuevas son primeras
  consultas). Autor escritas, sintéticas ES/EN; cada consulta tiene una
  herramienta esperada única.
- Baseline: `static_keyword_baseline(query, &tools, 5)` + esenciales
  (`read_file`, `write_file`, `edit`, `replace_lines`, `grep`).
- Tratamiento: `ToolRAGService::select_tools` (EIG exacto, top-5 + esenciales,
  `max_tools=10`, `enable_active_inference=true`, `enable_classifier=false`).
- Métrica primaria: hit si la herramienta esperada está en el conjunto
  seleccionado; también tamaño medio y activación del mecanismo.

## Predicciones pre-registradas

| # | Hipótesis / métrica | Umbral de éxito | Predicción |
|---|---|---|---|
| H3a | Cobertura de etiquetas/keywords y mecanismo | `TOOL_LABELS`=27, 27/27 keywords no vacíos, `eig_values.len()==27` y activo en 108/108 | cumple |
| H3b | Hit global tratamiento vs baseline | `treat_rate >= base_rate` y `treat_rate >= 0,85` | 0,88–0,96 vs 0,86–0,94 |
| H3c | Tamaño medio tratamiento | ≤ baseline + 0,5 herramientas | −0,5…+0,1 |
| H3d | Subset 11 herramientas nuevas (n=44) | `treat_new >= base_new` y `treat_new >= 0,80` | 0,84–0,96 |
| H3e | No-regresión H2 | `active_inference_h2` existente sigue pasando (`treat >= base`, tamaño ≤+0,5) | cumple |
| H3f | Integridad | n=108, 0 errores, determinista | cumple |

Regla de decisión (Regla 18): si H3a, H3b, H3c, H3d **o** H3e falla, se
revierte la ampliación en `tool_rag.rs` (volver a 16 labels/keywords) y se
publica el negativo sin subir la nota; no se re-ajustan keywords sobre el
mismo holdout. Si todas pasan, se conserva, se añade test de regresión y se
actualiza #15 con evidencia.

## Límites previstos

- Las consultas H3 siguen siendo **sintéticas** (autor), no logs reales de
  usuario; no hay sesiones/telemetría con consultas reales en este repo
  (`sessions/` vacío, sin `telemetry.jsonl`). Por eso el límite «consultas
  reales» no se cierra aquí; H3 cierra la cobertura de 27 herramientas.
- Autor etiqueta cada consulta con una única herramienta esperada; una
  consulta real puede requerir varias herramientas.
- Un holdout único, determinista, sin modelo/LLM (selección léxica + EIG);
  baseline y tratamiento comparten la señal léxica; no mide tool calling.

## Fuentes

- `REQ-054`/`REQ-055` no implicadas; Reglas 12/15/18/22/24; H2 en
  `DOCS/MEDICION_EIG_H2_2026-12-17.md` (EIG exacto informacional,
  `active_inference::information_gain`).
