# Pre-registro — SWE: validez y localización/edición guiada (2026-12-23)

**Reglas:** 12, 13, 17, 18, 21, 22, 24, 28.
**Requisitos:** REQ-054, REQ-060, REQ-062.
**Categoría:** 14 — Calidad de resolución SWE (nota actual 45).
**Estado:** congelado antes de ejecutar S0/S1/S2. No se cambia la muestra ni el
criterio tras ver resultados.

## 1. Pregunta

¿Una **pista de localización code-only** (`--locate-hint`, excluyendo docs)
mejora la tasa de resolución de qwen3-8b sobre una muestra pareada de 30
instancias de SWE-bench Verified, frente al mismo agente sin la pista?

## 2. Hipótesis

- **H1:** intervención > baseline en tasa resuelta, con **Δ ≥ 10 pp** y
  **McNemar exacto p < 0,05** en 30 pares.
- **H0:** sin diferencia o intervención peor.
- **H2 (secundaria):** la intervención no aumenta los falsos positivos del
  oráculo ni los timeouts invalidantes.

## 3. Muestra

- SWE-bench Verified, **30 instancias** (5 repos × 6), IDs y SHA-256 fijados en
  `experiments/swe_strategy/sample_n30.json` antes de S1.
- La misma muestra para baseline e intervención; no se sustituyen instancias.
- S5 usará una muestra held-out distinta si H1 se cumple.

## 4. Brazos

| Brazo | Modelo | Arnés |
|---|---|---|
| Baseline | qwen3-8b Q4_K_M | `--profile full`, ctx 16384/32768, máx. 10 iteraciones, temp 0, tests congelados |
| Intervención | qwen3-8b Q4_K_M | igual + `--locate-hint` con localizador code-only |

- Mismo binario compilado en contenedor (`LAI_SWEBENCH_BIN`), mismo timeout,
  mismo oráculo y mismo commit.
- S0 debe pasar: oráculo 1/1 y escritura real con `working_dir`; si falla, no se
  ejecuta la comparación.

## 5. Métricas

- Principal: tasa resuelta (harness oficial), McNemar exacto pareado, Wilson 95 %.
- Secundarias: por repo, timeouts, errores de herramienta, falsos positivos del
  oráculo, tiempo/coste por instancia y por éxito.
- Se publica el resultado aunque sea 0/30 o negativo.

## 6. Falsación y decisión de nota

- Si intervención ≤ baseline, o McNemar p≥0,05, **H1 se rechaza** y la nota 14
  sigue en **45**; se publica el negativo.
- Si H1 se cumple, oráculo íntegro y sin test manipulado, la nota sube
  **45 → 50**. Para 55 se exige réplica held-out n≥30 o 3 semillas.
- Un 0/30 válido no sube la nota: solo mejora la validez de la medición.

## 7. Límites

- SWE-bench Verified subset, un modelo local y un seed; PRELIMINAR (Regla 12).
- 8 GB de GPU: qwen3-8b es el techo práctico; 14B se offloadea y se medirá
  coste si se intenta.
- No se extrapola a otros benchmarks ni a capacidad general.

## 8. Fuentes

SWE-bench (arXiv:2310.06770), SWE-bench Verified, Agentless
(arXiv:2407.01489), SWE-agent (arXiv:2405.15793); Reglas 12/13/17/18/22/24.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
