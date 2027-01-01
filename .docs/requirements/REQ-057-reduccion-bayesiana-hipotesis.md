---
id: REQ-057
titulo: Reducción de modelos bayesiana sobre hipótesis del LLM
estado: Borrador
prioridad: P1
version: 0.1
fecha_creacion: 2026-12-23
responsable: Operador de lai
---

# REQ-057 — Reducción de modelos bayesiana sobre hipótesis del LLM

## Contexto

`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2 define REQ-057 (dependiente de
REQ-056): una vez que el LLM local propone varias hipótesis de modelo del mundo,
lai debe **podar** las que no aportan —reducción de modelos bayesiana (BMR)— en
lugar de mantenerlas todas y multiplicar coste de planificación. La base
metodológica es el POMDP discreto con actualización Dirichlet conjugada descrita
en `DOCS/ADR-0015-active-inference-elara.md` y Da Costa et al. (2020,
DOI 10.1016/j.jmp.2020.102447).

Hoy `lai_rust/src/active_inference.rs` ofrece la actualización Dirichlet
(`learn_parameters`) y la energía libre variacional (`vfe_step`), pero **no hay**
una función que compare modelos anidados y descarte hipótesis por evidencia. La
reducción bayesiana es el trabajo pendiente; no se debe afirmar que existe.

## Requisito

lai debe comparar hipótesis de modelo anidadas mediante evidencia (energía libre
variacional acumulada) y descartar de forma determinista las que no se justifican
frente a una reducción, registrando qué hipótesis sobrevive y con qué evidencia,
sin introducir dependencia cloud.

## Criterios de aceptación

- [x] Existe una función determinista que, dadas dos o más hipótesis
      (`GenerativeMatrices`) y una secuencia de observaciones, calcula la
      evidencia aproximada (VFE acumulada vía `vfe_step`/`learn_parameters`) y
      devuelve un orden o descarte explícito.
- [x] La reducción es determinista: misma entrada + mismas observaciones ⇒ misma
      hipótesis superviviente (test que puede fallar con un orden no fijado).
- [x] Un caso construido donde una hipótesis predice peor la observación debe
      ser descartado; una hipótesis que la predice igual no se descarta sin
      evidencia (sin descarte arbitrario).
- [x] El resultado declara la evidencia usada (nº de observaciones, VFE) y no
      inventa valores cuando falta modelo u observaciones.
- [x] Test en `lai_rust/src/active_inference.rs` (o submódulo) que falla de
      verdad si la reducción se sustituye por «quedarse con la primera».
- [x] Se documenta que la reducción **no** está integrada aún en el bucle real
      de `auto`/`plan` (falta el llamador de REQ-056).

## Trazabilidad

- `lai_rust/src/active_inference.rs` — `vfe_step`, `learn_parameters`,
  `information_gain`, `one_step_efe` (base numérica para la evidencia;
  `REQ-057` como consumidor) y **`reduce_hypotheses` + `HypothesisReduction`**
  (implementado 2026-12-31, feature `active-inference`).
- `DOCS/ADR-0015-active-inference-elara.md` — actualización Dirichlet y modelo
  generativo auditable.
- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2, `DOCS/PENDIENTES_2026-12-09.md`
  (dependencia R12→R13/R14).
- Referencia: Da Costa et al. (2020) DOI 10.1016/j.jmp.2020.102447; Parr,
  Pezzulo, Friston (2022, MIT Press).

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-23 | Lectura de `lai_rust/src/active_inference.rs` (`vfe_step`, `learn_parameters`) | Actualización Dirichlet y VFE presentes; no existe función de reducción de modelos bayesiana. |
| 2026-12-31 | `cargo test --lib --features active-inference reduction_` | 4 tests OK: `reduction_discards_worse_hypothesis_not_first` (falla si «quedarse con la primera»), `reduction_is_deterministic`, `reduction_keeps_equivalent_hypotheses`, `reduction_rejects_invalid_input`. |

## Notas

- **Depende** de REQ-056 (hipótesis propuestas por el LLM local).
- **Estado honesto (2026-12-31):** implementado = VFE + Dirichlet +
  `reduce_hypotheses` (orden/descarte determinista con tests); **no integrada**
  en el bucle real `auto`/`plan` (falta el llamador de REQ-056 que alimente
  hipótesis desde el LLM). Umbral de descarte pre-registrado: 10 % peor que la
  mejor VFE (o +1.0 absoluto cerca de cero); hipótesis equivalentes no se
  descartan.
- Regla 18: pre-registrar la métrica de evidencia y el criterio de descarte antes
  de medir; la reducción no debe convertirse en un juicio subjetivo del LLM.
