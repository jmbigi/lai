# Cambios 2026-12-03 — Routing de modelos y planificación jerárquica

**Estado:** completado con evidencia real (ver tabla de evidencia).
**Regla 10:** este documento registra el estado ANTES y el estado DESPUÉS. No se
considera cerrado hasta que la tabla de evidencia contenga salidas reales.

## Motivación

El operador pidió incorporar tres conceptos al proyecto lai, con investigación
externa verificable y sin afirmaciones no sustentadas:

1. Los modelos compactos especializados pueden superar a modelos generalistas
   en tareas acotadas cuando se adaptan y se evalúan en su dominio.
2. La sostenibilidad (energía, agua, hardware y coste total) debe ser una
   restricción de primer orden, no una nota al pie.
3. La planificación jerárquica debe adaptar su profundidad a la complejidad
   local y a la capacidad del ejecutor, en lugar de fijar un hiperparámetro.

La documentación completa, la evidencia verificada y los límites están en
[`ARQUITECTURA_SLM_JERARQUICA.md`](ARQUITECTURA_SLM_JERARQUICA.md). El plan de
ejecución está en [`PLAN_2026-12-03_SLM_JERARQUICO.md`](PLAN_2026-12-03_SLM_JERARQUICO.md).

## Estado ANTES

- `lai_rust/src/planner.rs` generaba SPEC y PLAN con un único `Planner`
  (`llm_base_url`, `llm_model`) sin registro de modelos, sin routing y sin
  contabilidad de coste por nodo.
- No existían los módulos `routing.rs` ni `hierarchy.rs`.
- `lai plan` era un mensaje informativo: `cmd_plan` imprimía el comando y
  remitía a `lai auto`; no generaba, mostraba ni ejecutaba planes.
- `PlanCommands::Execute` no aceptaba `max_iterations` ni `verify`.
- El plan guardado en `PLAN.json` no se actualizaba al terminar la ejecución.
- `ExecutionResult.success` era `true` si no había un paso fallido, incluso si
  la ejecución se había detenido por límite de iteraciones y quedaba
  incompleta.
- No había artefacto de árbol (`PLAN_TREE.json`) ni resumen de coste/energía
  por nodo.
- La documentación no distinguía entre los modelos locales medidos y los no
  medidos; no existía un registro declarativo de capacidades.

## Estado DESPUÉS (planificado)

### Código

- Nuevo `lai_rust/src/routing.rs`:
  - `ModelProfile`, `TaskClass`, `TaskConstraint`, `RiskLevel`, `RouteRequest`,
    `RoutingPolicy`, `CostEstimate`, `RoutingDecision`, `Escalation` y
    `ModelRegistry`.
  - Filtro local-only por defecto; un endpoint remoto solo se considera si la
    política lo autoriza explícitamente.
  - Selección determinista: modelo pequeño capaz por defecto; modelo mayor para
    tareas abiertas, de razonamiento o de riesgo alto/crítico; fallback
    explícito y escalado explícito.
  - Coste USD y energía solo si el perfil declara tarifas/coeficientes. Si no
    hay datos, el resultado es `None`, nunca `0.0` inventado.
  - Registro desde `LAI_MODEL_REGISTRY`, `lai_models.json` o un perfil sintético
    único marcado como no medido.
- Nuevo `lai_rust/src/hierarchy.rs`:
  - `HierarchyPolicy`, `DecompositionStatus`, `HierarchyNode`, `Hierarchy`,
    `CostSummary`.
  - Árbol determinista raíz → fases topológicas → pasos; sin hijos semánticos
    inventados.
  - Los nodos que exceden la capacidad del ejecutor se marcan
    `Required`/`DepthLimit`; los que no tienen modelo se marcan
    `RoutingUnavailable`.
  - `PLAN_TREE.json`, `render_tree()` y `cost_summary()`.
- `lai_rust/src/planner.rs`:
  - Routing real de la generación de SPEC (`Planning`/`OpenEnded`) y del PLAN
    (`Decomposition`/`SchemaBound`), con modelos posiblemente distintos.
  - `Planner` acepta `allow_remote` para que un endpoint remoto autorizado no
    sea rechazado por el cliente.
  - Guarda `PLAN_TREE.json` y devuelve la jerarquía.
- `lai_rust/src/commands.rs`:
  - `lai plan generate` genera SPEC/PLAN/árbol de verdad.
  - `lai plan show <id>` carga y muestra SPEC, PLAN y árbol; falla de forma
    explícita si no existe o el id no coincide.
  - `lai plan execute <id>` ejecuta un plan cargado, con `--max-iterations` y
    `--verify`.
  - `execute_plan_steps` se extrae para reutilizarlo; actualiza el estado del
    plan (`Executing`/`Completed`/`Failed`/`Blocked`) y guarda `PLAN.json`.
  - `success` exige que todos los pasos se hayan completado.
- `lai_rust/src/main.rs`: pasa `model`, `base_url` y `allow_remote` a
  `cmd_plan`.
- `lai_rust/src/lib.rs`: registra `routing` y `hierarchy`.

### Documentación y gobernanza

- `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` — conceptos, evidencia verificada,
  diseño, límites y hoja de ruta.
- `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` — fases, criterios de aceptación y
  riesgos.
- `.docs/requirements/REQ-007-routing-modelos.md` — routing por capacidad.
- `.docs/requirements/REQ-008-planificacion-jerarquica.md` — árbol jerárquico y
  contabilidad.
- `DOCS/decisions/ADR-0003-routing-jerarquico.md` — decisión y consecuencias.
- `.docs/lessons/2026.yaml` — lección sobre no publicar cifras no verificadas ni
  fingir una flota de modelos.
- `AGENTS.md`, `README.md`, `DOCS/README.md`, `CHANGELOG.md` — referencias y
  límites.

## Archivos afectados

| Archivo | Cambio |
|---|---|
| `lai_rust/src/routing.rs` | Nuevo módulo de registro y routing |
| `lai_rust/src/hierarchy.rs` | Nuevo módulo de árbol jerárquico |
| `lai_rust/src/lib.rs` | Registro de módulos |
| `lai_rust/src/planner.rs` | Routing, `PLAN_TREE.json`, helpers |
| `lai_rust/src/commands.rs` | `plan generate/show/execute`, refactor de ejecución |
| `lai_rust/src/main.rs` | Despacho de `plan` con opciones globales |
| `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` | Nuevo |
| `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` | Nuevo |
| `.docs/requirements/REQ-007-routing-modelos.md` | Nuevo |
| `.docs/requirements/REQ-008-planificacion-jerarquica.md` | Nuevo |
| `.docs/requirements/README.md` | Índice actualizado |
| `.docs/lessons/2026.yaml` | Lección L-2026-005 |
| `DOCS/decisions/ADR-0003-routing-jerarquico.md` | Nuevo |
| `DOCS/decisions/README.md` | Índice actualizado |
| `AGENTS.md` | Módulos, comandos y límites |
| `README.md` | Feature y ejemplo |
| `DOCS/README.md` | Índice |
| `CHANGELOG.md` | Entrada `[Unreleased]` |

## Decisiones y límites

- **No se añaden Reglas 14/15.** `DOCUMENTACION_REGLAS.md` y el verificador
  mantienen el invariante `1–13`; los conceptos se incorporan como arquitectura,
  requisitos y documentación. Añadir reglas numeradas habría exigido cambiar el
  contrato del verificador y no era necesario para esta entrega.
- **No se finge una flota de SLMs.** Hoy el inventario medido de lai es
  Qwen3-8B (8/62 = 12.9 % en SWE, PRELIMINAR según Regla 12). El registro
  acepta perfiles declarados por el operador y marca `measured: false` cuando
  no hay evidencia.
- **No hay descomposición semántica automática todavía.** El árbol marca los
  nodos que necesitan descomposición, pero no inventa subtareas hijas. Esa
  capacidad queda en la Fase 2 del plan.
- **Los pasos sin herramienta siguen sin ejecutarse con un LLM.** En esta fase
  se mantiene el aviso «No tool assigned»; la ejecución de subagentes por nodo
  queda en Fase 2.
- **La energía no se mide en tiempo real.** Solo se estima si el perfil declara
  `energy_wh_per_1k_tokens`. Sin ese dato, el resumen es `None`.
- **Las cifras externas no son resultados de lai.** Se citan como evidencia
  externa y con sus condiciones; las no verificadas se marcan como tales.

## Evidencia de verificación

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-03 | `cargo fmt --check` | OK (sin diffs) |
| 2026-12-03 | `cargo clippy --all-targets -- -D warnings` | OK (0 warnings, 0 errors) |
| 2026-12-03 | `cargo test` | OK (304 tests passed, 0 failed) |
| 2026-12-03 | `python scripts/check_metarules.py` | OK (85 comprobaciones) |

## Referencias

- `DOCUMENTACION_REGLAS.md` — Reglas 0–13.
- `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` — evidencia y diseño.
- `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` — fases.
- `DOCS/decisions/ADR-0003-routing-jerarquico.md` — decisión.
