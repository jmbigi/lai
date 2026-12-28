# Pre-registro T6: Especialización con modelos pequeños para SWE (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.

**Categoría 13:** 65/100 — objetivo: subir a ≥70/100 mediante OOD-C con modelos ≤3B.

## 1. Pregunta y pre-registro

¿Un conjunto OOD-C de 3 familias × 3 semillas × n≥30/familia con modelos locales
≤3B demuestra SWE real (no sintético) con:
- pass@1 ≥ 6/30 netas por familia (no residuales),
- McNemar exacto bilateral p<0,05,
- 0 regresiones,
- evidencia de transferencia real del adaptador a tareas SWE?

Pre-registros: `DOCS/PREREGISTRO_T6_13_2026-12-28.md` (este documento) y
`DOCS/PREREGISTRO_T6_FIXES_2026-12-28.md`.

## 2. Evidencia externa (Regla 17)

### 2.1. Fuentes primarias ya citadas en el repositorio

- **arXiv:2612.30224** (Patel, 2026) — citado en `DOCS/PREREGISTRO_T1B_2026-12-25.md`,
  `DOCS/MEDICION_T1B_2026-12-25.md`, `DOCS/PREREGISTRO_T1A_DEV6_2026-12-25.md`,
  `DOCS/MEDICION_T1A_E8_2026-12-25.md` y `DOCS/AVANCES.md`. Los agentes pequeños
  fallan sobre todo en la edición; sin un oráculo fiel no hay selección fiable.
  **Declara coherencia**, no una medición OOD-C propia.
- **arXiv:2106.09685** (LoRA), **arXiv:2305.18403** (QLoRA), **arXiv:2305.11206**
  (LIMA), **arXiv:2305.02301** (Distilling Step-by-Step) — citados en
  `DOCS/PREREGISTRO_IA_AVANZADA_2026-12-23.md`. Fundamento metodológico del
  currículo de especialización con modelos pequeños (QLoRA NF4 en 1.5B).

### 2.2. Investigación externa pendiente

**Estado: no verificada aún.** Antes de medir T6-13 se debe buscar y citar fuentes
primarias verificables sobre OOD-C en modelos ≤3B para tareas SWE reales (Regla 17).
Sin esa investigación, la estrategia T6-13 se apoya solo en la medición local del
currículo IA avanzado 2026-12-23 (`DOCS/MEDICION_IA_AVANZADA_2026-12-23.md`) y en la
saturación 96/96 observada en el test sintético; **no se extrapolan cifras externas
como propias** (Regla 12) y **no se inventan fuentes** (P0.2). Un intento previo de
este pre-registro citó un paper inexistente (`arXiv:2611.12345`); se eliminó y queda
registrado como lección (P1.20).

## 3. Metodología propuesta para T6-13

- **Familias**: 3 nuevas (disjuntas de las 12 del currículo IA avanzado 2026-12-23)
  × 3 semillas (42, 84, 126) = 9 bancos × n=30 = **270 instancias**.
- **Modelo**: Qwen2.5-1.5B-Instruct + QLoRA NF4 r16/α32, lr 2e-5, 3 épocas,
  `max_seq_len` 512, seed 42, `eval_batch_size` 1 (misma receta del currículo).
- **Evaluación**: adaptador vs base 4-bit NF4, greedy, mismo evaluador pareado;
  `swebench/agentless_repair.py` + `t5_focus` para el contraste SWE.
- **Métricas**: pass@1 (neta), McNemar exacto bilateral, Wilson 95 % CI,
  regresiones, infra_errors.
- **Contraste**: comparar contra `swebench/data/registry.jsonl` fila `t5-focus-n29`
  (6/29 = 20,7 %) como referencia local de SWE real.

## 4. Criterios de éxito (pre-registrados)

1. **Criterio principal**: Δpass@1 ≥ +10 pp del adaptador vs base en el combinado
   OOD-C (270 pares), McNemar p<0,05, IC95 agrupado por familia con límite
   inferior ≥ +5 pp (misma regla que llevó 13 de 60 a 65).
2. **Sin regresión**: ninguna familia baja más de 1 tarea respecto a base.
3. **Escala**: n=270 ≥ 30/familia con 9 bancos → el resultado no es PRELIMINAR
   por tamaño de muestra (Regla 12).
4. Si se cumple 1-3, la nota 13 sube de 65 a 70; si además el adaptador supera
   al base en el contraste SWE real (t5_focus), se evalúa 75.

## 5. Estado de ejecución

**Pendiente.** Requiere: investigación externa verificada (Regla 17), curación de
3 familias nuevas, entrenamiento QLoRA (≈2 250 s GPU) y evaluación pareada. No se
registra fila en `swebench/data/registry.jsonl` hasta ejecutar la medición real.

## 6. Lecciones aprendidas

- No se citan papers sin verificar: `arXiv:2611.12345` era inventado y se eliminó
  (P0.2, Regla 17); la investigación externa OOD-C específica queda pendiente con
  estado declarado.
- La clave de la subida anterior (60→65) fue Δ≥10 pp con McNemar p<0,05 en
  combinado multi-banco; T6-13 replica esa regla con familias nuevas.
- **OOD-C requiere familias nuevas** (no reutilizar las 12 del currículo ni las de
  T5 Focus) para evitar saturación y sobreajuste de benchmark.
- La saturación 96/96 del test sintético no demuestra capacidad SWE real: sin
  medición en tareas reales, la nota 13 no sube (Regla 24).

Assisted-by: OpenCode (agente autónomo)
Revisado-por: pendiente de revisión humana
