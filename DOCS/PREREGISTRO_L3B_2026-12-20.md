# Pre-registro L3b: familia OOD con estilos vistos (2026-12-20)

**Estado:** congelado antes de evaluar. **Reglas:** 12, 18, 22, 24, 30.

## Motivo

L3 (CANARY4 + estilos de L1) dio **0/96 en ambos brazos**: doble OOD demasiado
difícil, efecto suelo, no discrimina. L3b usa las **mismas 16 familias nuevas**
con los **8 estilos de entrenamiento** (familia OOD, estilo visto), para medir
generalización de familia sin el suelo de estilo.

## Protocolo

- `canary_L3b.json`: 96 tareas (16 familias × 6 variantes), SHA-256
  `ce3e50ca…`, validado 96/96 referencia y 96/96 rota.
- v10 seed42 vs candidato del ciclo 2, mismo backend (Ollama GPU), brazos en
  pasadas separadas, pareado por tarea.
- Primario: McNemar exacto; Δ pp; Wilson 95 %; bootstrap por familia.
- **Confirmación: p<0,05 a favor y Δ≥+5 pp.** Si no, no confirmado.
- L3b no se usa para entrenar ni aceptar; no se sube la nota 13 sin esto.
- Si L3b también da suelo (0/0), se declara no concluyente y no se reintenta con
  ajustes post-hoc.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).
