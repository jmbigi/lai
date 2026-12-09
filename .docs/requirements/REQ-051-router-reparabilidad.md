---
id: REQ-051
titulo: Router por reparabilidad observada y recalibración
estado: Borrador
prioridad: P1
version: 0.1
fecha_creacion: 2026-12-09
responsable: Operador de lai
---

# REQ-051 — Router por reparabilidad observada y recalibración

## Contexto

Karim & Jamshidi (2026, NeurIPS MLForSys workshop) muestran que la incertidumbre
predice mal la reparabilidad (AUROC 0,531–0,569 en GPT) y que es específica del
despliegue. Wang et al. (2026, `arXiv:2609.07786`) obtienen mejor AUACC separando
probabilidad de rescate y de daño (0,6811 frente a 0,6659 de entropía).

Hoy `repair_router.rs` clasifica fallos y propone una estrategia, pero no decide
**si escalar o abstenerse** ni mide el daño del escalado.

## Requisito

lai debe enrutar el escalado por reparabilidad observada (rescate menos daño
medidos en este despliegue), recalibrar tras cada adaptador desplegado y reportar
las métricas de decisión.

## Criterios de aceptación

- [ ] Se registran, por tarea y par de modelos, los cuatro resultados
      emparejados (ambos bien, rescate, daño, ambos mal).
- [ ] El router puntúa por ganancia firmada estimada y no por incertidumbre o
      longitud de la respuesta.
- [ ] Se reportan `R_fallback` (tasa de escalado) y `H_harm` (tasa de daño) con
      denominador e IC.
- [ ] Existe un disparador de recalibración ligado al identificador y hash del
      adaptador activo; cambiar de adaptador invalida la calibración.
- [ ] Test que falla de verdad: un router que escala siempre donde el modelo
      grande daña más debe ser rechazado por la comparación contra no enrutar.
- [ ] Se declara explícitamente que los AUROC/AUACC citados son de terceros y no
      de lai.

## Trazabilidad

- `lai_rust/src/repair_router.rs` — clasificación de fallos (REQ-037/REQ-051,
  propuesto).
- `lai_rust/src/routing.rs` — registro y selección de modelos (REQ-007,
  REQ-014).
- `lai_rust/src/measurement.rs`/`baseline.rs` — medición y regresiones
  (REQ-012/REQ-035).

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-09 | Lectura de `repair_router.rs` (líneas 1–60) | Clasifica fallos por nivel y propone `RepairStrategy`; no enruta por reparabilidad ni mide daño. |

## Notas

- Depende de datos propios: sin corridas emparejadas no hay calibración posible.
- La recalibración tras adaptadores conecta con REQ-048 y REQ-053.
- El router no aplica cambios por sí solo (decisión de diseño ya existente).
