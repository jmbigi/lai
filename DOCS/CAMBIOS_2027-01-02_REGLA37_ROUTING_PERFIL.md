# Cambios 2027-01-02 — Regla 37: perfil medido integrado en el router (incremento B)

**Reglas:** Regla 10 (registro antes/después), Regla 17 (investigación
declarada), Regla 22 (evidencia reproducible), Regla 24 (honestidad),
Regla 38 (verificación permanente anti-regresión).

## Motivo

El proceso `c_routing_medido` de `scripts/check_regla37.py` quedaba
**PARCIAL** porque el perfil medido H2 no estaba integrado en
`lai_models.json`, y la comprobación era débil: bastaba la subcadena
`regla37` en cualquier `lai_models.json` para dar CUMPLE (un perfil
incompleto —solo con `id`— pasaba). El plan (`PLAN_MEJORA_REGLA37_2027-01-02.md`,
§5 F4/F5 y §12) exige perfil medido integrado + test
falla-antes/pasa-después.

## Cambio (después)

1. **Perfil medido honesto** `regla37-qwen25coder-1p5b-harness-v1` en
   `lai_models.json`: `model=qwen2.5-coder:1.5b`, endpoint loopback
   Ollama (`127.0.0.1:11434`), `parameter_count_b=1.5`,
   `measured_success_rate=0.833333` (25/30 estricto en `real_dev_v1`
   bajo `harness_policy_v1`), `measured_sample_size=30`,
   `measured_timestamp` = fin de la corrida H2
   (`2027-01-02T19:18:26.343120+00:00`); latencia y energía `null`
   (no medidas → no se inventan cifras); `evidence` con alcance
   explícito (SOLO 1.5b + `harness_policy_v1` + uso advisory,
   Reglas 24/35).
2. **Checker endurecido** (`scripts/check_regla37.py`): la subcadena
   `regla37` se sustituye por `_integrated_profile()`, que exige en el
   `lai_models.json` un perfil con `model` igual al aceptado en
   `routing_profile.json`, `measured: true`, `measured_success_rate`
   coherente (±1 pp) y `measured_sample_size` idénticos a la evidencia,
   endpoint loopback (Regla 4), `task_classes` no vacías y `evidence`
   que declare el alcance del harness; si el modelo coincide pero el
   perfil es inválido, falla ruidosa con el motivo.
3. **Tests +2** (`scripts/test_check_regla37.py`, 6 → 8):
   `test_process_c_rejects_shallow_profile_regla38` (el `id` incompleto
   que antes pasaba ahora da PARCIAL) y
   `test_process_c_rejects_rate_mismatch_with_evidence` (tasa
   incoherente con la evidencia → PARCIAL); el test del repo real
   exige ahora `c_routing_medido == CUMPLE`.
4. **Contrato Rust verificado**: `lai_rust/tests/lai_models_registry.rs`
   carga el `lai_models.json` real con `ModelRegistry::load` y exige el
   perfil Regla 37 con rate/n/loopback coherentes (Regla 38).

## Investigación (Regla 17)

- Fuente primaria: el contrato del propio proyecto — `ModelProfile`
  (`lai_rust/src/routing.rs:208-251`), `ModelRegistry::load`
  (`routing.rs:579`) y `from_env_or_single` (`routing.rs:681-732`,
  carga `lai_models.json` desde cwd o junto al ejecutable).
- **Sin literatura externa aplicable**: es validación de contrato
  interno; se declara explícitamente en lugar de inventar fuentes
  (Reglas 17/25).
- La cifra que alimenta el perfil procede de la evaluación pareada
  local H2 (pre-registro `prereg/H2_harness_policy_v1_1p5b.json`,
  corrida `runs/H2_harness_policy_v1_1p5b.json`), sin cloud (Regla 0).

## Verificación real (antes → después)

| Comprobación | Antes | Después |
|---|---|---|
| `python scripts/test_check_regla37.py` | 6 PASS | **8 PASS, 0 failed** |
| `python scripts/check_regla37.py` | PARCIAL **2/5** (c=PARCIAL) | PARCIAL **3/5** (c=**CUMPLE**) |
| `cargo test --test lai_models_registry` | inexistente | **1 passed** (`ModelRegistry` acepta el registro real) |
| `python scripts/test_regla37_eval.py` | 7 PASS | 7 PASS (sin regresión) |
| Test Regla 38 (falla-antes/pasa-después) | subcadena `regla37` → CUMPLE con `id` incompleto | PARCIAL con motivo; `rate` 1.0 vs evidencia 0.833333 → PARCIAL |

## Límites honestos (Regla 24)

- `measured_success_rate=0.833333` es éxito **estricto en la suite
  `real_dev_v1` bajo `harness_policy_v1` (n=30)**; no es una tasa de
  capacidad general del modelo.
- Latencia y energía no se midieron en H2 → `null` (sin cifras
  inventadas, Regla 11).
- Alcance SOLO `qwen2.5-coder:1.5b`; el resultado H1 negativo se
  conserva visible; uso advisory con revisión humana.
- `c_routing_medido = CUMPLE` **no** activa sustitución automática de
  modelo: `LAI_ROUTE_SMALL=1` sigue siendo opt-in explícito.
- El veredicto global sigue PARCIAL (3/5): `a` bloqueado por entorno y
  `d` parcial por falta de medición neuronal hoy.

## Reversión

`git revert` de este commit: elimina el perfil de `lai_models.json`,
restaura el chequeo por subcadena en `_process_c` y retira los tests
nuevos. Sin migración de datos ni cambios en el ledger.

## Assisted-by

- Asistente IA (OpenCode) redactó el cambio y ejecutó tests/checkers en
  este host; toda la verificación es salida real local, sin cloud
  (Regla 0).
