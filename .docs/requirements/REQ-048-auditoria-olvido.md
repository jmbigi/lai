---
id: REQ-048
titulo: Auditoría de olvido obligatoria antes de desplegar adaptadores
estado: Borrador
prioridad: P0
version: 0.1
fecha_creacion: 2026-12-09
responsable: Operador de lai
---

# REQ-048 — Auditoría de olvido obligatoria antes de desplegar adaptadores

## Contexto

`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §2.4 y
`DOCS/VERIFICACION_REFERENCIAS_2026-12-09.md` §2. Zhang et al. (2026,
`arXiv:2611.37140`) documentan que seis adaptadores QLoRA encadenados con r=8 y
batch efectivo 1 pierden −2,43 a −3,75 pp en 1.359 preguntas objetivas no
contaminadas, y que un juez LLM de 144 ítems enmascara la mejora real. lai no
tiene hoy ningún mecanismo que detecte ese olvido.

## Requisito

lai debe negarse a marcar como desplegable un adaptador entrenado localmente si
no existe una auditoría de olvido ejecutada sobre un conjunto de control fijo,
con comparación emparejada base vs adaptado y prueba de McNemar exacta.

## Criterios de aceptación

- [ ] Existe un conjunto de control fijo, versionado y con hash SHA-256, de
      preguntas objetivas de opción múltiple no contaminadas; su tamaño y su
      potencia mínima detectable están declarados en el propio fichero.
- [ ] El runner compara base y adaptado sobre el **mismo** conjunto y emite
      aciertos por ítem (no solo la media), McNemar exacto, tamaño del efecto en
      pp e IC.
- [ ] Si el conjunto tiene <1.000 ítems, el informe declara explícitamente que
      solo detecta olvido severo (≈10–15 pp) y no caídas de 2–3 pp.
- [ ] Un adaptador con pérdida >1 pp en el control se marca `rejected` y no se
      registra como especialista utilizable.
- [ ] El veredicto no depende de un juez LLM: el juez, si existe, es un dato
      adicional y nunca el criterio de aceptación.
- [ ] Test que falla de verdad: un adaptador sintético que empeora el control
      debe ser rechazado por el verificador.

## Trazabilidad

- `lai_rust/src/specialist.rs` — `SpecialistRegistry` (REQ-013), punto de
  enganche del veredicto (propuesto).
- `lai_rust/src/specialist_data.rs` — datos verificados (REQ-048, propuesto).
- Módulo propuesto: `lai_rust/src/forgetting_audit.rs`.
- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` — Fase 0.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-09 | Revisión de `lai_rust/src/` | No existe auditoría de olvido (solo la mención de `training_pipeline.rs:9`). |

## Notas

- Depende de una decisión previa sobre el tamaño del conjunto (coste de
  inferencia por ítem × 2 modelos).
- Sin este requisito, REQ-053 no debe ejecutarse: el riesgo es desplegar un
  adaptador dañino sin saberlo.
- Fuente del umbral de 1 pp: `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §1.2. Es un
  umbral de política, no un resultado medido.
