# Cambio: alineación del Roadmap grande con las Reglas 30/31

**Fecha:** 2026-12-20. **Reglas:** 10, 17, 21, 22, 24, 30, 31.

## Antes

- `ROADMAP.md` mantenía la palanca de especialización como bloqueada por
  «backend LoRA real» y citaba la categoría 13 = 45.
- `ROADMAP_STATUS_TABLE.md` (25 temas) y `ROADMAP_DETAILED_TABLE.md` no
  recogían el servicio de especialización ni el desbloqueador anti-excusas.
- El plan maestro (`DOCS/PLAN_MAESTRO_ESTADO.md`) seguía afirmando que
  `llama-finetune` impedía cualquier adaptador.

## Después

- `ROADMAP.md`: la palanca de especialización pasa a `[x]` con la evidencia v10
  (3/192 → 24/192 OOD, p=2,0e-05; 3/3 semillas en L2; categoría 13=60) y se
  añade la palanca del servicio + anti-excusas (Reglas 30/31). Se declaran los
  pendientes duros: auditoría de olvido a escala, SWE real y comparación de
  tamaños concluyente. La métrica de éxito incorpora KPIs del servicio.
- `ROADMAP_STATUS_TABLE.md`: Tema 5 actualizado (LoRA real + v10), Tema 20 en
  uso por el servicio, nuevo **Tema 26** (servicio + anti-excusas). Recuento
  corregido (12/9/5; total 26). Bloqueos actualizados: backend LoRA resuelto;
  quedan olvido a escala y SWE n≥30. Próximos pasos reordenados.
- `ROADMAP_DETAILED_TABLE.md`: 26 temas; Reglas 30/31 en la tabla de reglas;
  Tema 5 (75/70 %), Tema 20 (75/80 %) y Tema 26 (70/80 %); resumen recalculado
  (64 % media, 68 % probabilidad) porque el anterior no cuadraba con las filas.

## Evidencia citada

- v10 OOD: `DOCS/MEDICION_V10_ESTILOS_2026-12-19.md` (n=192, McNemar
  p=2,0e-05; 3 semillas).
- SWE real: `DOCS/MEDICION_SWE_PILOTO_V10_2026-12-20.md` (0/5 parches,
  PRELIMINAR).
- Servicio: `DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md`, guardián 32+32,
  18 tests.
- Fuentes: LoRA (2106.09685), rechazo verificado (2305.02301), Qwen2.5
  (2412.15115), Hoffmann (2203.15556).

## Limitaciones

- El Tema 5 no es «completado»: la auditoría de olvido a escala y SWE siguen
  pendientes; la calificación sube por evidencia real, no por optimismo.
- El Tema 26 está implementado pero su primer ciclo real aún no se ha
  ejecutado; no se le atribuyen KPIs todavía.
- El 3B de la comparación usa licencia `qwen-research` (solo medición).

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.

Revisado-por: operador (2026-12-20).
