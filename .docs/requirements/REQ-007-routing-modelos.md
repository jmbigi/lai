---
id: REQ-007
titulo: Routing de modelos por capacidad y sostenibilidad
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-007 — Routing de modelos por capacidad y sostenibilidad

## Contexto

lai usaba un único `llm_base_url`/`llm_model` para generar SPEC y PLAN. Esa
decisión no distinguía entre tareas acotadas (por ejemplo, descomposición con
esquema JSON) y tareas abiertas (por ejemplo, planificación), no registraba la
capacidad de cada modelo y no permitía contabilizar coste o energía por nodo.

La evidencia externa revisada en
[`../../DOCS/ARQUITECTURA_SLM_JERARQUICA.md`](../../DOCS/ARQUITECTURA_SLM_JERARQUICA.md)
indica que un modelo compacto adaptado puede ser suficiente —y preferible— en
tareas acotadas, mientras que las tareas abiertas o de riesgo alto pueden
requerir un modelo mayor. La sostenibilidad debe entrar en la decisión, no
quedar como una nota.

## Requisito

lai debe disponer de un registro declarativo de perfiles de modelo y de una
política de routing determinista que seleccione un perfil por clase de tarea,
restricción, riesgo, capacidad de contexto y presupuesto, con fallback
explícito y sin dependencia cloud por defecto.

## Criterios de aceptación

- [x] Existe `ModelRegistry` con validación de IDs únicos, endpoint/modelo no
      vacíos, contexto mínimo, salida válida y valores no negativos.
- [x] El registro se carga desde `LAI_MODEL_REGISTRY`, `lai_models.json` o un
      perfil sintético único marcado `measured: false`.
- [x] El routing filtra endpoints no locales salvo `allow_remote` explícito.
- [x] El routing selecciona el menor perfil capaz para tareas acotadas y el
      mayor para tareas abiertas, de razonamiento o riesgo alto/crítico.
- [x] El routing devuelve error explícito si no hay candidatos; no hay fallback
      silencioso.
- [x] `CostEstimate` calcula USD solo si el perfil declara tarifas de entrada y
      salida; energía solo si declara coeficiente; en otro caso es `None`.
- [x] `BudgetStatus` distingue `Within`, `Exceeded` y `Unverifiable`.
- [x] La decisión incluye `Escalation` explícita cuando hay fallback.
- [x] Hay tests de selección, filtro local, error sin candidatos, presupuesto,
      coste incompleto, round-trip JSON y validación del registro.
- [x] `cargo test` pasa.

## Trazabilidad

- `lai_rust/src/routing.rs` (`REQ-007`).
- `lai_rust/src/planner.rs` — routing de SPEC y PLAN.
- `lai_rust/src/commands.rs` — `plan generate`.
- `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` — diseño y evidencia.
- `DOCS/decisions/ADR-0003-routing-jerarquico.md` — decisión.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-04 | `cargo test routing::` | 27 tests pasaron (selección, filtro local, error sin candidatos, presupuesto, coste, escalado). |

## Notas

El routing no crea una flota de modelos. Solo Qwen3-8B tiene una medición SWE
registrada en `DOCS/MODELOS_LOCALES.md`; el resto de perfiles debe declararse
como no medido hasta que exista evidencia.
