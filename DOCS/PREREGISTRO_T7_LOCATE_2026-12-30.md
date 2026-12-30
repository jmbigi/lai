# Pre-registro T7 — Localización determinista inyectada en `t5_focus` (categoría 14)

**Fecha:** 2026-12-30 · **Declarado ANTES de ejecutar** (0 corridas de este
experimento) · Reglas 12, 17, 18, 22, 24, 25, 26.

## 1. Pregunta

¿Inyectar en el prompt la **localización determinista** (archivos y líneas
ranked por palabras clave) sobre el modo ya medido `t5_focus` eleva la resolución
de 6/30 a ≥7/30 sin regresiones?

## 2. Por qué este camino (investigación externa)

- **Harness descompuesto para modelos pequeños** — *Who Should Own the Loop?
  Harness Decomposition for Small-Model Repository Repair*,
  DOI `10.1145/3843282.3844442` (ACM, 2026-10-08): entregar los artefactos de
  localización y reproducción **por el arnés determinista** (no por el modelo)
  llevó a modelos de 0,8B de 0,7 % a 15,7 %, y delegar localización en un
  componente más fuerte con el pequeño solo editando sumó +12-22 pp. El paper
  declara además que su localizador es «dos prompts sobre rutas y esqueletos,
  sin retrieval» — es decir, la vía que aquí ya existe (`locate_hint.py`).
- **Por qué no otras rutas** (ya medidas localmente y negativas): selección
  best-of-N por tests públicos (T1b: 6/6 parches, 0/6 resueltas), rondas extra de
  reparación (T1c: 0/6), pistas en modo `hint_search` (T4: 3/29 < 6/29).
  **No se repite lo que ya falló.**
- **Por qué no modelos grandes** (Regla 26): el mecanismo es del arnés, no del
  modelo; se mantiene `lai-t1a-e8-3b` (≤3B).

## 3. Método

- Muestra: `experiments/swe_strategy/sample_n30.json` (las mismas 30 instancias).
- Modelo: `lai-t1a-e8-3b:latest` · binario: `swebench/bin/lai` (SHA registrado) ·
  mismo `run_eval.py`, mismo `--agentless --agentless-mode t5_focus`.
- **Variable única:** se añade `--locate-hint` (inyecta
  `/tmp/locate_hint.py` en el contenedor y concatena el ranking al prompt).
  Todo lo demás idéntico a `t5-focus-n30-confirm`: `--no-oracle-hints`,
  `--timeout 900`, `--max-iterations 1`, `--profile full`, `--planner deterministic`.
- Evaluación con el oráculo oficial (`swebench/evaluate.py`), mismo protocolo.
- Registro inmutable en `swebench/data/registry.jsonl` (Regla 13).

## 4. Criterios (los mismos ya pre-registrados para la categoría 14, sin rebajarlos)

| Criterio | Requerido | Se publica si no se cumple |
|---|---|---|
| Resueltas | **≥ 7/30** (hoy 6/30) | nota **14 sigue en 78** |
| Regresiones | 0 (las 6 actuales deben seguir resueltas) | nota 14 sigue en 78 |
| n | 30 (ya no PRELIMINAR por tamaño) | — |

**Predicción (Regla 18):** ≥7/30. **Falsación:** <7/30 o cualquier regresión →
la hipótesis se da por refutada, no se repite con otro umbral ni con otra muestra.

## 5. Límites declarados

- Una corrida, un modelo, una semilla de muestra; n=30 da IC ancho
  (el actual es [9,5 – 37,3] %).
- `--locate-hint` ya existía y se midió en otro modo (`hint_search`, T4): aquí se
  mide **combinado con `t5_focus`**, que es una configuración nueva.
- El binario es el mismo que el de `t5-focus-n30-confirm`; los cambios de
  `agentless_repair.py` de la fusión ya estaban en esa corrida, así que la
  comparación es 1-a-1.

---

Assisted-by: opencode/mimo-v2.6-flash (xiaomi-token-plan-sgp)
Revisado-por: pendiente de revisión humana (P1.15)
