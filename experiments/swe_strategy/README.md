# Estrategia SWE (categoría 14)

Scaffold de la estrategia `DOCS/ESTRATEGIA_SWE_2026-12-23.md` y del pre-registro
`DOCS/PREREGISTRO_SWE_2026-12-23.md`.

## Estado

- Estrategia y pre-registro: **congelados**.
- Muestra n=30: **fijada** en `sample_n30.json` (5 repos × 6, SHA-256
  `9777d5c17639903b4bab5bb239524793ea23bd601d0ef48239863b56d92ec228`).
- S0 oráculo: **1/1 resolved** (`s0-oracle-20261223`, 12,1 s, 0 errores de
  infraestructura); `working_dir_tests`: **2/2**.
- S0 binario de contenedor: **OK** en Ubuntu 22.04/glibc 2.35, probado dentro de
  imagen SWE-bench (`lai 0.1.0`); SHA-256
  `82ebd553dfcc9dec83576f4f67c96e52ef07d5cff2cf953d5b13a760c92ad390`.
- **Pendiente S0:** smoke de agente n=5 con escritura real dentro del
  contenedor. S1/S2 no ejecutados; la nota 14 sigue en **45**.

## Orden obligatorio

1. S0: build en contenedor + oráculo 1/1 + escritura real con `working_dir`.
2. S1: baseline n=30 (qwen3-8b) y registro.
3. S2: `--locate-hint` code-only, misma muestra pareada.
4. S3: reparación guiada por verificador/best-of-N.
5. S5: held-out n≥30 o 3 semillas.

## Artefactos esperados

- `sample_n30.json` con IDs y SHA-256.
- `runs/` con JSON de evaluación y logs.
- Entradas en `swebench/data/registry.jsonl` y en
  `experiments/research/registry.jsonl` (RP-2026-002).

No se sube la nota sin Δ≥10 pp, McNemar p<0,05, oráculo íntegro y registro.
