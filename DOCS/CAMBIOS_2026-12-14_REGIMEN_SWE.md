# CAMBIOS_2026-12-14_REGIMEN_SWE

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 10, 11, 12, 13, 17, 18 · Tema 10 Roadmap grande
**Estado:** ejecutado (régimen viable, 1/35 PRELIMINAR); pre-registro:
`DOCS/PREREGISTRO_REGIMEN_SWE_2026-12-14.md`

---

## Antes

- Piloto con `qwen2.5-coder:7b` (default histórico del script):
  0/8 PRELIMINAR registrado; el modelo devuelve JSON en texto y en el
  bucle emite placeholders. El propio `MODELOS_LOCALES.md` ya avisaba
  que para medir agentes hay que usar un modelo con tool calling nativo.

## Después (ejecutado)

- Piloto con `qwen3:1.7b` (nativo verificado por probe: emite
  `tool_calls`), contexto Ollama 16384 declarado, mismo binario e
  instancias: **2 parches nuevos evaluables** en el piloto de 5
  (pytest-5809 y scikit-learn-14141, ambos RESOLVED_NO) y, en el
  predictions file acumulado evaluado (35 instancias históricas),
  **1 resuelta** (`astropy__astropy-7336`).
- Registro Regla 13: fila `piloto-20261214-qwen31_7b` 1/35 = 2,9 %
  [0,5–14,5 %] PRELIMINAR (n≥30 intentadas; IC de clusters
  [0,0–4,3 %] es el que debe citarse al mezclar repos). 0 errores de
  infraestructura. El régimen deja de ser estéril: hay parches que el
  harness puntúa, que es exactamente H1 del pre-registro.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
