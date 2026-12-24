# Medición — cribado Dev6 de MiniCPM5-2B (categoría 14, 2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 22, 24, 26.
**Categoría 14: sigue en 45/100.** Este cribado no es una medición
confirmatoria ni una intervención pareada sobre la muestra congelada.
**Pre-registro:** `DOCS/PREREGISTRO_SCREEN_MINICPM5_2026-12-24.md`.

## 1. Motivo y candidato

Búsqueda primaria del 2026-12-24: el cuello de SWE con ≤3B no es solo el
modelo. El paper *Who Should Own the Loop? Harness Decomposition for
Small-Model Repository Repair* (AgenticDev 2026, DOI
10.1145/3843282.3844442) muestra que un arnés determinista por etapas sube a
modelos pequeños muy por encima del bucle libre; en sus datos, Qwen3.5 2B
pasa de 16,1 % libre a 13,5 % (+Loc) / 8,9 % (+Loc+Exec) auto-proveído, y
Gemma 4 E2B de 5,0 % a 27,4–29,4 %. Los mejores números “delegados” usan
modelos de 9B/27B y no se adoptan aquí.

Se identificó `openbmb/MiniCPM5-2B` (Apache-2.0, **2.516.756.480 parámetros
totales**, ≤3B, GGUF Q4_K_M en Ollama). Cifras del fabricante: SWE-bench
Verified 46,4 % (model card; no independiente); la eval de LFM3 reporta
34,8 % con OpenCode. No se asume que se reproduzcan con el arnés lai.

También se probó como smoke de ingeniería `Qwen3.5-2B` (2B, Ollama):
requiere `reasoning_effort: "none"` en `/v1`; con `lai auto` 5–10
iteraciones entra en bucle de `grep`/`read_file` y no edita; con Agentless
block devolvió bloques con error de sintaxis. No se usó en Dev6.

## 2. Protocolo (Dev6 congelado, fuera de las 29 S0-válidas)

- Modelo: `minicpm5-2b-16k:latest` (copia Ollama de
  `openbmb/minicpm5-2b:latest`, Q4_K_M, `num_ctx=16384`,
  `temperature=0.2`), thinking desactivado (`reasoning_effort=none`,
  `LAI_OLLAMA_THINK=0`).
- Tareas Dev6 (imágenes cacheadas, disjuntas de la muestra primaria):
  `sympy__sympy-17630`, `sympy__sympy-13647`, `sphinx-doc__sphinx-8595`,
  `scikit-learn__scikit-learn-25747`, `django__django-14999`,
  `matplotlib__matplotlib-25775`.
- Arnés A (`lai auto`): `--no-oracle-hints --max-iterations 8 --timeout 220`,
  perfil full, planner hybrid.
- Arnés B (Agentless block, exploratorio post-hoc tras el no-go de A):
  `--agentless --agentless-mode block --no-oracle-hints --timeout 180`,
  `LAI_AGENTLESS_REASONING_EFFORT=none`.
- Evaluación oficial local `swebench/evaluate.py`, red `none`, sin tests
  ocultos en el prompt.

## 3. Resultados

### Arnés A — `lai auto` (8 iteraciones, pre-registrado)

| Instancia | Estado | Resuelta | Parche |
|---|---|---|---:|
| sympy__sympy-17630 | no_patch | no | 0 B |
| sympy__sympy-13647 | no_patch | no | 0 B |
| sphinx-doc__sphinx-8595 | no_patch | no | 0 B |
| scikit-learn__scikit-learn-25747 | evaluated | no (F2P 0/1; P2P 14/14) | 750 B |
| django__django-14999 | no_patch | no | 0 B |
| matplotlib__matplotlib-25775 | no_patch | no | 0 B |

**Resueltas 0/6; parches no vacíos 1/6 (5 vacíos); 0 infra.** El modelo
pasa las iteraciones leyendo y no llega a editar en 5/6.

### Arnés B — Agentless block (post-hoc, exploratorio)

| Instancia | Estado | Resuelta | F2P / P2P | Parche |
|---|---|---|---:|---:|
| sympy__sympy-17630 | evaluated | no | 0/2 · 0/19 | 2.354 B |
| sympy__sympy-13647 | evaluated | no | 0/1 · 58/76 | 10.328 B |
| sphinx-doc__sphinx-8595 | empty (sintaxis) | no | — | 0 B |
| scikit-learn__scikit-learn-25747 | empty (sintaxis) | no | — | 0 B |
| django__django-14999 | empty (sintaxis) | no | — | 0 B |
| matplotlib__matplotlib-25775 | empty (sintaxis) | no | — | 0 B |

**Resueltas 0/6; parches no vacíos 2/6; 0 infra.** Los dos parches
aplicables no solo fallan F2P: rompen P2P (19/19 y 18/76 regresiones).
Los otros 4 fallan validación de sintaxis tras el bloque generado
(el modelo incluye explicación o desalinea el bloque).

## 4. Decisión (puerta pre-registrada)

Criterio go: **≥2/6 resueltas** y ≥4/6 con parche no vacío. Resultado:
**0/6 resueltas** en ambos arneses → **NO-GO**. No se ejecuta la corrida
completa sobre las 29 S0-válidas con este modelo/arnés. Se publica el
negativo. **Categoría 14: 45/100.**

## 5. Lectura honesta

- No se refuta la cifra del fabricante de MiniCPM5-2B: su eval usa otro
  arnés (OpenCode, hasta 250 turnos, contexto grande); el nuestro es
  `lai auto` a 8 iteraciones/16k o Agentless block de una pasada. La
  diferencia de arnés es enorme y es exactamente lo que señala el paper
  de 2026.
- El smoke de `sympy__sympy-20590` (fuera de Dev6) sí produjo un parche
  de 281 B, pero cambió `Str(Atom)`→`Str(Symbol)`, sin relación con el
  issue; confirma edición, no corrección.
- **El cuello medido es el arnés y la realimentación de ejecución**, no
  la falta de modelos ≤3B con cifras reportadas altas.
- Límites: Dev6 n=6; Q4_K_M; una corrida; no prueba ausencia de capacidad
  ni estima con precisión la tasa; el pre-registro A se cumplió y B es
  exploratorio.

## 6. Evidencia

- `experiments/swe_next/screen/screen-dev6-minicpm5-20261224.*`
- `experiments/swe_next/screen/screen-dev6-minicpm5-block-20261224.*`
- `swebench/data/evaluation/screen-dev6-minicpm5-20261224/report.{json,md}`
- `swebench/data/evaluation/screen-dev6-minicpm5-block-20261224/report.{json,md}`
- `swebench/data/logs/screen-dev6-minicpm5-*/`
- `swebench/agentless_repair.py` (soporte opt-in `LAI_AGENTLESS_REASONING_EFFORT`)
