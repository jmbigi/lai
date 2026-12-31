---
id: REQ-056
titulo: LLM como proponente de modelos del mundo con refutación
estado: Borrador
prioridad: P1
version: 0.1
fecha_creacion: 2026-12-23
responsable: Operador de lai
---

# REQ-056 — LLM como proponente de modelos del mundo con refutación

## Contexto

`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2 y `DOCS/PENDIENTES_2026-12-09.md`
R12 definen este requisito como el bucle en el que un LLM **local** propone un
modelo generativo (A, B, C) y el núcleo de inferencia activa lo instancia como
POMDP, planifica con EFE/EIG y lo refuta con la evidencia observada antes de
reconsultar al LLM. La motivación metodológica está en el ADR
`DOCS/ADR-0015-active-inference-elara.md` y en las referencias primarias Wen
(2025, arXiv:2512.21129) y Chouhan (2026, Zenodo, preprint).

Hoy `lai_rust/src/active_inference.rs` **sí** contiene el núcleo numérico
(matrices A/B/C/D, `vfe_step`, `efe_plan`, `information_gain`, `one_step_efe`,
`learn_parameters`), pero **no existe ningún llamador** que tome un modelo
propuesto por un LLM, lo valide y cierre el ciclo hipótesis→refutación. El
llamador es lo que falta; el núcleo no se debe reimplementar.

## Requisito

lai debe poder recibir un modelo generativo A/B/C propuesto por un LLM local,
validarlo (`GenerativeMatrices::validate`), instanciarlo como `ActiveInferenceEngine`,
planificar con `efe_plan`/`one_step_efe` y marcar el modelo como **refutado**
cuando la verificación observada contradiga la predicción, reconsultando al LLM
con la evidencia acumulada — todo sin dependencia cloud (Regla 0) y con el LLM
local como proponente, nunca como oráculo.

## Criterios de aceptación

- [ ] Existe una ruta de código (no un test sintético) que:
      texto de tarea → LLM local → A/B/C propuestos → `GenerativeMatrices::new`
      → `ActiveInferenceEngine` → `efe_plan(1)` no vacío.
- [ ] Un modelo propuesto que no pase `GenerativeMatrices::validate` se rechaza
      con error explícito y **no** se registra como hipótesis aceptada
      (sin fallback silencioso, P1.19/P1.26).
- [ ] La refutación es medible: un modelo cuyas predicciones contradicen la
      evidencia observada (`vfe_step` sobre la observación real) queda marcado
      como refutado y dispara una reconsulta con la evidencia acumulada.
- [ ] Test que puede fallar: un proponente falso que devuelve matrices inválidas
      o un modelo que predice lo contrario de la observación debe producir
      veredicto `refutado`, no `aceptado`.
- [ ] El LLM proponente usa exclusivamente un endpoint local (guardia
      `is_local_url` de `llm.rs`, Regla 4/Regla 0).
- [ ] Se documenta explícitamente en la evidencia que el bucle **no** está
      integrado aún en `auto`/`plan execute`; sólo tras completarse podrá
      reclamarse integración (Regla 22/24).

## Trazabilidad

- `lai_rust/src/active_inference.rs` — `ActiveInferenceEngine`,
  `vfe_step`, `efe_plan`, `learn_parameters`, `information_gain`,
  `one_step_efe`; `GenerativeMatrices::validate` (núcleo ya existente,
  `REQ-056` como consumidor).
- `lai_rust/src/llm.rs` — `is_local_url` / `LlmClient::check_endpoint`
  (Regla 4: proponente local obligatorio).
- `lai_rust/src/planner.rs` — punto de integración previsto para nodos
  `Required` (aún sin llamada desde aquí).
- `DOCS/ADR-0015-active-inference-elara.md` — decisión del núcleo VFE/EFE/EIG.
- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2, `DOCS/PENDIENTES_2026-12-09.md`
  R12 — definición de alcance.
- Referencias: Wen (2025, arXiv:2512.21129); Chouhan (2026, Zenodo, preprint).

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-23 | Lectura de `lai_rust/src/active_inference.rs` (`vfe_step`, `efe_plan`, `learn_parameters`, `information_gain`, `one_step_efe`) | Núcleo numérico presente; sin llamador que reciba un modelo propuesto por LLM. |

## Notas

- **Depende** del núcleo (`REQ-054` en el roadmap original; ver la colisión de
  IDs documentada en `DOCS/CAMBIOS_2026-12-23_REQ_EIG_TRAZABILIDAD.md`).
- **Estado honesto:** implementado = núcleo numérico; falta = bucle de
  propuesta/refutación con LLM local y su integración real en `planner.rs`.
- Regla 18: el criterio de falsación (modelo refutado → reconsulta) debe
  pre-registrarse antes de medir efecto agéntico.
- El candidato LLM proponente debe ser un modelo local ≤3B cuando sea posible
  (Regla 19/Regla 26); un modelo local mayor es escalado explícito y medido.
