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

- [ ] Existe una función determinista que, dadas dos o más hipótesis
      (`GenerativeMatrices`) y una secuencia de observaciones, calcula la
      evidencia aproximada (VFE acumulada vía `vfe_step`/`learn_parameters`) y
      devuelve un orden o descarte explícito.
- [ ] La reducción es determinista: misma entrada + mismas observaciones ⇒ misma
      hipótesis superviviente (test que puede fallar con un orden no fijado).
- [ ] Un caso construido donde una hipótesis predice peor la observación debe
      ser descartado; una hipótesis que la predice igual no se descarta sin
      evidencia (sin descarte arbitrario).
- [ ] El resultado declara la evidencia usada (nº de observaciones, VFE) y no
      inventa valores cuando falta modelo u observaciones.
- [ ] Test en `lai_rust/src/active_inference.rs` (o submódulo) que falla de
      verdad si la reducción se sustituye por «quedarse con la primera».
- [ ] Se documenta que la reducción **no** está integrada aún en el bucle real
      de `auto`/`plan` (falta el llamador de REQ-056).

## Trazabilidad

- `lai_rust/src/active_inference.rs` — `vfe_step`, `learn_parameters`,
  `information_gain`, `one_step_efe` (base numérica para la evidencia;
  `REQ-057` como consumidor).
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

## Notas

- **Depende** de REQ-056 (hipótesis propuestas por el LLM local).
- **Estado honesto:** implementado = VFE + Dirichlet; falta = comparación de
  hipótesis anidadas y descarte por evidencia.
- Regla 18: pre-registrar la métrica de evidencia y el criterio de descarte antes
  de medir; la reducción no debe convertirse en un juicio subjetivo del LLM.
