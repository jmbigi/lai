# CAMBIOS_2026-12-14_AGENTICO_PEFT

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 10, 12, 17, 18, 19 · REQ-013, REQ-048
**Estado:** falsado y publicado; cero despliegue
**Pre-registro:** `DOCS/PREREGISTRO_AGENTICO_PEFT_2026-12-14.md`
**Medición:** `DOCS/MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md`

---

## Antes

- Adaptador con REQ-048 Deployable y dominio de clasificación ganado,
  pero sin ninguna medición agéntica: desplegarlo en `auto` habría sido
  una afirmación sin evidencia.

## Después

- `lai auto` completo, A/B equitativo (n=6, PRELIMINAR): base 4/6,
  adaptado 2/6 con artefacto correcto. **H1 falsada.**
- Cero cambios de comportamiento: sin `measured:true`, sin routing al
  adaptado, default intacto. Deuda anotada: el gate acepta artefactos
  incorrectos en tareas sin tests (ambos brazos).

## Archivos

- `DOCS/PREREGISTRO_AGENTICO_PEFT_2026-12-14.md`, `DOCS/MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md`
- `experiments/forgetting/runs/peft-toolcall-agentic-ab.log`
- `DOCS/README.md`, `CHANGELOG.md`

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
