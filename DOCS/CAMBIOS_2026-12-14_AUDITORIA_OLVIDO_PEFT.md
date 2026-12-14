# CAMBIOS_2026-12-14_AUDITORIA_OLVIDO_PEFT

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 10, 12, 15, 17, 18, 19 · REQ-048, REQ-013
**Estado:** medición ejecutada y archivada; sin cambios de despliegue
**Pre-registro:** `DOCS/PREREGISTRO_AUDITORIA_OLVIDO_PEFT_2026-12-14.md`
**Medición:** `DOCS/MEDICION_OLVIDO_PEFT_TOOLCALL_2026-12-14.md`

---

## Antes

- El adaptador PEFT tool-call (0.5B, EM 26,5 %) carecía de auditoría
  REQ-048: por gobernanza no era desplegable aunque nadie hubiera
  medido olvido en él.
- Los únicos veredictos REQ-048 en el repo eran rechazos de
  `llama-finetune` (full FT), lo que dejaba la pregunta «¿olvida LoRA?»
  sin respuesta local.

## Después

- Auditoría pareada completa (5224 ítems, control nulo 200):
  **Deployable** — Δ +5,34 pp, McNemar p=2,6e-19, umbral efectivo
  1,50 pp. Evidencia JSONL versionada en `experiments/forgetting/runs/`.
- **Sin cambios de comportamiento:** ningún perfil pasa a
  `measured:true`, `auto` no enruta al adaptado y el registro de
  especialistas no se toca. El veredicto habilita el paso siguiente
  (medición de dominio), no el despliegue.

## Archivos

- `DOCS/PREREGISTRO_AUDITORIA_OLVIDO_PEFT_2026-12-14.md` (nuevo)
- `DOCS/MEDICION_OLVIDO_PEFT_TOOLCALL_2026-12-14.md` (nuevo)
- `experiments/forgetting/runs/peft-toolcall-*.jsonl/.json` (evidencia)
- `DOCS/README.md`, `CHANGELOG.md` (índice)

## Verificación

- Humo de ambos servidores antes de puntuar; outcomes reproducidos con
  `lai forgetting-audit --null-control` desde el JSONL archivado.
- `check_docs_index.py`/`check_metarules.py` deben quedar OK (índice).

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
