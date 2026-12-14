# CAMBIOS_2026-12-14_ENTRENAMIENTO_AGENTICO_V2

**Fecha:** 2026-12-14
**Reglas aplicables:** 0, 6, 10, 12, 17, 18, 19 · REQ-013, REQ-048
**Estado:** entrenado, medido en 3 ejes y registrado; sin despliegue por defecto
**Pre-registro:** `DOCS/PREREGISTRO_ENTRENAMIENTO_AGENTICO_2026-12-14.md`
**Medición:** `DOCS/MEDICION_ENTRENAMIENTO_AGENTICO_V2_2026-12-14.md`

---

## Antes

- v1 (solo formato): dominio 91,6 % pero agéntico 2/6 (H1 falsada).
  Base 0.5B agéntica: 4/6.

## Después

- v2 (+24 trayectorias verificadas por ejecución): agéntico **5/6** con
  artefacto correcto, olvido Deployable (+4,54 pp, n=5224), dominio
  74,7 %/F1 0,871. Entrenamiento GPU 427 s, loss 0,076.
- Registrado `peft-agentic-0.5b-v2`. Sin `measured:true` nuevo ni
  routing por defecto (n=6 PRELIMINAR; siguiente nivel n≥20).

## Archivos

- `experiments/especializacion/train_lora.py` (flag `--device` cuda)
- `experiments/especializacion/out/toolcall_agentic_v2/` (adaptador, local)
- `experiments/forgetting/runs/peft-agentic-v2-*` (evidencia)
- `DOCS/PREREGISTRO_ENTRENAMIENTO_AGENTICO_2026-12-14.md`,
  `DOCS/MEDICION_ENTRENAMIENTO_AGENTICO_V2_2026-12-14.md`, índice, changelog

## Verificación

- `py_compile` del script; tres ejes medidos con el mismo arnés que v1;
  `check_docs_index`/`check_metarules` OK en la entrega.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
