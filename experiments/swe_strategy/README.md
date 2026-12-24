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
  `9f43db47c4bbbf46128eda8b7269acabf6d0b7b85babbc92fb396e51d5306de0` (build con
  reparación de indentación).
- **Primer parche:** `django-15814` con `lai-v10-3b-chat` + Agentless lines +
  reparación de indentación + ruta/línea explícita → **633 B en el archivo
  correcto**, compila, **no resuelve**. La brecha restante es semántica.
- **Campaña n=30 previa (2026-12-23): INVÁLIDA como evidencia.** El baseline
  `runs/baseline_n30.jsonl` contiene 30 parches vacíos, pero el `meta` compartido
  `lai-v10-3b-chat_latest.meta.json` corresponde a la intervención Agentless y
  los logs se sobrescribieron entre brazos. Además `swebench/run_eval.py`
  exponía nombres `FAIL_TO_PASS` en el prompt y en `LAI_TEST_CMD`. No usar esos
  archivos como baseline ni como medición de capacidad. El arreglo de arnés
  (slug por brazo, `--no-oracle-hints`, `.config.json` con SHA-256) está en
  `swebench/run_eval.py` y cubierto por 78 tests.
- **P3 válido (2026-12-24):** pre-registro
  `DOCS/PREREGISTRO_SWE_P3_BASELINE_2026-12-24.md` (RP-2026-011) con enmiendas
  §6 y §7. La auditoría S0 completa terminó **NO VÁLIDA para 30**: 29/30
  válidas; `django__django-10097` queda fuera porque gold no resuelve y el
  no-op deja 431/438 `FAIL_TO_PASS` en verde
  (`DOCS/MEDICION_S0_VALIDEZ_2026-12-24.md`). La muestra primaria pareada es
  **n=29**. `baseline_n30_v3` se está generando con binario congelado; la
  categoría 14 sigue en 45 hasta la medición válida.
- **P3 baseline (2026-12-24): completado.** **0/29 válidas** (0/30 intentos),
  19 parches evaluados, 18 válidos, 11 vacíos, 0 errores de infraestructura;
  cota superior 95 % ≈3/29 = **10,3 %** (Wilson [0–11,7 %]). Los 18 parches
  válidos fallan al menos un `FAIL_TO_PASS` y 7 rompen además algún
  `PASS_TO_PASS`. Sin señal para una intervención con ≥6 ganancias netas; **no
  se inicia**. **14 sigue en 45.**
  Evidencia: `DOCS/MEDICION_SWE_BASELINE_N30_2026-12-24.md`; registro en
  `swebench/data/registry.jsonl`.
- **P4 especialización real (2026-12-24): negativo.** 328 parches gold del
  split train (conan/celery/compose), QLoRA 3B; adaptador + Agentless block
  **0/29**; control base + mismo block **0/29**; 0 ganancias/0 regresiones.
  No transfiere. **14 sigue en 45.** Evidencia:
  `DOCS/MEDICION_SWE_REAL_3B_2026-12-24.md`.
- **S5a:** contexto realista (archivo largo + distractores), 240/24/60,
  60/60 diffs de referencia válidos; QLoRA en curso.
- **S4:** componente sintético **8/60 → 60/60**; integración real con
  `swe-edit-3b` + Agentless diff falló (`unrecognized input`). Negativo
  publicado.
- **Pendiente:** S3 con verificador/test-feedback y S4 con datos más realistas.
  Nota 14 = 45.

## Modelo principal

**`lai-v10-3b`** (Qwen2.5-3B + QLoRA v10 local), elegido por evidencia medida:
62/96 = 64,6 % en L2 frente a 55/96 de su base 3B (+7,3 pp, p=0,34
exploratorio), el mayor éxito bruto entre los modelos locales entrenados.
Alternativas: `lai-v10-15b` (24/96) y `lai-v10-0.5b` (24/192 OOD, p=2e-5).

## Orden obligatorio

1. S0: build en contenedor + oráculo 1/1 + escritura real con `working_dir`.
2. S1: baseline n=30 con el modelo local entrenado (`lai-v10-3b`) y registro.
3. S2: `--locate-hint` + `--line-edit`/Agentless lines, misma muestra pareada.
4. S3: reparación guiada por verificador/best-of-N.
5. S5: held-out n≥30 o 3 semillas.

## Artefactos esperados

- `sample_n30.json` con IDs y SHA-256.
- `runs/` con JSON de evaluación y logs.
- Entradas en `swebench/data/registry.jsonl` y en
  `experiments/research/registry.jsonl` (RP-2026-002).

No se sube la nota sin Δ≥10 pp, McNemar p<0,05, oráculo íntegro y registro.
