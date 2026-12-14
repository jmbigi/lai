# CAMBIOS_2026-12-14_DOMINIO_PEFT

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 10, 12, 17, 18, 19 · REQ-013, REQ-048
**Estado:** medición ejecutada; adaptador registrado; sin despliegue en `auto`
**Pre-registro:** `DOCS/PREREGISTRO_DOMINIO_PEFT_2026-12-14.md`
**Medición:** `DOCS/MEDICION_DOMINIO_PEFT_TOOLCALL_2026-12-14.md`

---

## Antes

- El adaptador PEFT tool-call solo tenía métrica propia sin brazo base
  (EM 26,5 % histórico con otro runtime); REQ-008/013 exigen evaluación
  pareada antes de declarar superioridad.
- Tras REQ-048 Deployable, faltaba el dominio para registrarlo.

## Después

- A/B equitativo (mismos flags/contexto 8192, test.jsonl n=83):
  adaptado EM 91,6 %/F1 0,988 vs base 28,9 %/0,289 (McNemar p=4,4e-16),
  latencia 0,69 s vs 3,49 s. H1 no falsada.
- Adaptador registrado vía `register_trained`
  (`peft-toolcall-0.5b`, ToolCalling) con el resumen REQ-048 adjunto.
- **Sin despliegue:** ningún `measured:true` nuevo; `auto` no enruta al
  adaptado. La medición es de clasificación de tools en texto.

## Archivos

- `DOCS/PREREGISTRO_DOMINIO_PEFT_2026-12-14.md`, `DOCS/MEDICION_DOMINIO_PEFT_TOOLCALL_2026-12-14.md`
- `experiments/forgetting/runs/peft-toolcall-domain-ab.json`
- `specialist_registry.json` (entrada nueva con auditoría)
- `DOCS/README.md`, `CHANGELOG.md`

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
