# CAMBIOS_2026-12-14_DESPLIEGUE_V2

**Fecha:** 2026-12-14
**Reglas aplicables:** 0, 4, 6, 10, 12, 13, 14, 15, 16, 17, 18, 19 · REQ-007, REQ-013, REQ-048
**Estado:** implementado y verificado; pre-registro:
`DOCS/PREREGISTRO_DESPLIEGUE_V2_2026-12-14.md` (H1 no falsada: empate 15/20)

---

## Antes (Roadmap grande, estado verificado)

- Temas 5/6/9/20 avanzados esta sesión (PEFT real, control 5224,
  elara cableado, datos verificados). Tema 10 (SWE n≥30) sigue PRELIMINAR.
- v2 registrado y Deployable en olvido, pero agéntico n=6: insuficiente
  para `measured:true` (Regla 12).
- `lai_models.json` sin ningún perfil medido; el adaptador solo se sirve
  manualmente con `--lora` en servidores ad-hoc.

## Después (implementado)

1. Batería n=20: v2 15/20 = base 15/20 (McNemar p=1,0), tokens
   equivalentes. H1 no falsada; falsos positivos residuales documentados
   (t09 nombre distinto, t12 firma ausente aceptada por el gate).
2. Perfil `peft-agentic-0.5b-v2` `measured:true` en `lai_models.json`
   (endpoint llama.cpp :18081 con adaptador). `LAI_ROUTE_SMALL=1` lo
   elige en tareas acotadas no-bug; default global intacto.
3. Registro descubierto también junto al ejecutable (no solo cwd):
   bug cazado en verificación en vivo y corregido.

## Verificación ejecutada (2026-12-14)

- Batería n=20 con Wilson y McNemar; evidencia en
  `experiments/forgetting/runs/peft-agentic-v2-agentic20.*`.
- Vivo desde cwd ajeno: routing elige v2 y acepta con contenido
  verificado. Suite/clippy/gobernanza en la entrega del commit.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
