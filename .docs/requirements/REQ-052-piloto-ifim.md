---
id: REQ-052
titulo: Piloto IFIM minimo con metrica propia
estado: Borrador
prioridad: P2
version: 0.1
fecha_creacion: 2026-12-09
responsable: Operador de lai
---

# REQ-052 — Piloto IFIM mínimo con métrica propia

## Contexto

Sun et al. (2026, `arXiv:2509.24637`, Findings EMNLP 2026) muestran que
Instruction-aware Fill-In-the-Middle mejora la adherencia a la instrucción del
desarrollador en autocompletado, con ganancias sostenidas de 1.5B a 7B y coste
de entrenamiento modesto. El benchmark es de **100 instrucciones reales** y mide
adherencia, no resolución de issues.

El corpus completo de FIM mid-training (2,6B tokens, `arXiv:2607.12463`) es
prohibitivo en 4–8 GB.

## Requisito

lai debe poder ejecutar un piloto de IFIM sobre 500–2.000 instancias filtradas al
lenguaje objetivo y evaluarlo con **su propia métrica** (adherencia a la
instrucción y calidad de infilling), sin presentar el resultado como mejora del
benchmark SWE privado.

## Criterios de aceptación

- [ ] El dataset del piloto se construye desde el repositorio objetivo y se
      registra con hash; el conjunto de evaluación es disjunto del de
      entrenamiento.
- [ ] La métrica de aceptación es adherencia/infilling (p. ej. proporción de
      generaciones que respetan la instrucción estructural), con IC.
- [ ] El informe declara explícitamente que no mide resolución de issues.
- [ ] Se ejecuta solo si la Fase 4 (REQ-053) terminó sin degradación en REQ-048.
- [ ] Un resultado negativo se documenta como negativo (no se omite).
- [ ] Test que falla de verdad: un piloto que no mejora la métrica propia se
      reporta como `no_mejora`.

## Trazabilidad

- `lai_rust/src/specialist_data.rs` — síntesis de datos verificados (REQ-052,
  propuesto como fuente del dataset).
- `lai_rust/src/training_pipeline.rs` — orquestación (REQ-053).
- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` — Fase 5.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-09 | Revisión de `lai_rust/src/` | No existe pipeline IFIM ni métrica de adherencia. |

## Notas

- Prioridad P2 y condicional: no se ejecuta sin REQ-048 y REQ-053.
- La corrección de alcance (evaluar con su métrica) está motivada en
  `DOCS/VERIFICACION_REFERENCIAS_2026-12-09.md` §6.
- La destilación (Fase 6) queda fuera de este requisito y requiere decisión sobre
  el profesor (Regla 0).
