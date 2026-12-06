# Tabla de pendientes — 2026-12-06

**Fuente:** verificado contra el código y los documentos de esta fecha, no de
memoria. Cada fila indica cómo se comprobó. Lo que no se pudo verificar se
declara.

**Estado global:** `cargo test` 567 passed / 21 ignored / 0 failed; clippy y fmt
limpios; metarreglas 103/103; 36 subcomandos; 27 herramientas.

Leyenda: ❌ pendiente · ⚠️ parcial · 🔶 decisión del operador · ✅ hecho (se
incluye solo cuando corrige una afirmación previa).

---

## A. Capacidad y resultados (lo que decide si el proyecto mejora)

| # | Pendiente | Estado | Evidencia de por qué está pendiente | Qué falta |
|---|---|---|---|---|
| A1 | Campaña SWE E0–E8 con árbol congelado | ❌ | `swebench/data/registry.jsonl` tiene 7 corridas, ninguna posterior a los cambios de hoy; IC95 de 7/62 y 8/62 se solapan | Congelar con `git archive`, correr ablaciones, registrar con Regla 12/13 |
| A2 | Comparación «modelo pequeño + metodología» vs «modelo grande sin metodología» | ❌ | No hay ningún run con contrato en el registro | Definir muestra, correr ambos brazos, publicar tasa de aceptación y resolución |
| A3 | Best-of-N: generador y selector | ✅ | `best_of_n.rs`: selector determinista (contrato), `pass@N` vs `best@N`, 5 tests | Falta campaña que lo mida sobre tareas reales |
| A4 | Síntesis por sub-objetivo | ✅ | `synthesize_decomposed` + `--decompose`: si la tarea completa falla, prueba cada `SubGoal` y escribe `subgoals.jsonl` | Muestras parciales no entran en `train.jsonl` (no son soluciones completas) |
| A5 | Selector automático entre modelos distintos | ❌ | `DOCS/ENTRENAMIENTO_METODOLOGIA.md` §6 lo declara | Regla de elección por coste y tasa de aceptación observada |

## B. Contratos (la metodología)

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| B1 | Lenguajes de contrato más allá de Python | ✅ | `!cmd == código`: contrato de comando, independiente del lenguaje (3 tests) | Un arnés nativo por lenguaje sigue pendiente |
| B2 | Propiedades, no solo igualdad de resultados | ⚠️ | `idempotent` y `deterministic` implementadas y probadas | Terminación, complejidad y efectos secundarios no cubiertos |
| B3 | Arnés en el entorno del proyecto | ✅ | `python_interpreter_for`: `LAI_PYTHON` → `.venv` → `venv` → `python3` | — |
| B4 | Casos ocultos como mecanismo (no manual) | ✅ | Campo `hidden` en la tarea: se evalúa sobre lo aceptado **sin filtrar**; `holdout_checked/passed` en el manifiesto | — |

## C. Tokens (Regla 14)

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| C1 | Tokenizador exacto en `lai tokens` | ✅ | `lai tokens --exact` consulta `/tokenize` del runtime | Requiere servidor local levantado |
| C2 | Medir reutilización de caché por perfil | ⚠️ | `cache_reuse_ratio` + `lai tokens --cache-cached/--cache-prompt` | No se lee automáticamente de la corrida; el operador aporta las cifras |
| C3 | Perfil por tarea, no solo por ventana | ✅ | `classify_task` + `suggest_profile_for_task`; `auto` lo usa (5 tests) | Clasificación por palabras clave, no semántica |

## D. Seguridad y garantías

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| D1 | Independencia real de autoridad | ⚠️ | Se **declara** `authority_model` en el artefacto y `LAI_REQUIRE_SEPARATE_AUTHORITY` lo exige | Separar privilegios de verdad requiere root (prohibido por P0.5) |
| D2 | Custodia de la clave Ed25519 fuera del worker | ✅ | `check_key_custody`: rechaza modo distinto de 600 y no-archivos (2 tests) | La ubicación sigue siendo responsabilidad del operador |
| D3 | Presupuesto durable activo por defecto | ✅ | `enabled()` es `true` salvo `LAI_DURABLE_BUDGET=0` | — |
| D4 | Presupuesto global por workspace | ✅ | `workspace_total` + `LAI_WORKSPACE_MAX_TOKENS` (2 tests) | — |
| D5 | Presupuesto de CPU-seconds | ⚠️ | `cpu_time_ms()` con `getrusage` (medido, no estimado) | Se mide; aún no bloquea por sí solo |
| D6 | Aceptación integrada en `auto` | ✅ | `decide_auto` al terminar `auto`: exige edición + tests en verde, sin violaciones ni bloqueo | Es más débil que `verify-clean` (no prueba el parche en limpio) |
| D7 | Landlock cubre red/visibilidad | ⚠️ | Por diseño restringe solo escrituras | Se cubre con bubblewrap; no es un fallo, es alcance |

## E. Tests pendientes

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| E1 | Speculative decoding E2E | ✅ | Aceptación parcial con dos servidores HTTP; **destapó un bug real** (comparaba logprobs de tokens distintos) | Sigue sin probarse con dos modelos reales |
| E2 | RAPL E2E | ⚠️ | Test real escrito; se ejecuta con `make tests-rapl` | Requiere `energy_uj` legible (root), prohibido aquí: se omite declarándolo |

## F. Higiene y decisiones

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| F1 | `lai_fixed.py` versionado | ✅ | Era un fragmento muerto (`_run_quality_cycle` no existe en `lai.py`): eliminado y quitado de exclusiones | Recuperable con `git show 5700e4e:lai_fixed.py` |
| F2 | Entrenamiento real con los datos verificados | ❌ | **Bloqueado**: `llama-finetune` no está instalado (`which` → vacío) | Instalar llama.cpp con `LLAMA_BUILD_TESTS=ON`; el fallo ya es explícito y probado |
| F3 | Documentos de estado anteriores obsoletos | ✅ | Banner «Histórico» con enlace al estado vigente en los 4 documentos anteriores | — |

---

## Correcciones a afirmaciones previas

| Afirmación anterior | Realidad verificada |
|---|---|
| «`write_scope` no está cableado a subagentes» | **Sí lo está**: `subagent_executor.rs:464` llama a `set_write_scope` y `:474` a `set_protect_tests` |
| «`stagnation.rs` existe pero `auto` no lo usa» | **Ya lo usa**: `stagnation_stop` aparece 3 veces en `commands.rs` |
| «`verify-clean` sin firma ni aislamiento» | **Ambos existen**: `verify_signing.rs`, `require_isolation`/`LAI_VERIFY_SANDBOX` |

---

## Estado tras el ataque de 2026-12-06

| Estado | Cuenta |
|---|---:|
| ✅ Resuelto | 13 |
| ⚠️ Parcial | 6 |
| ❌ Pendiente | 4 |
| 🔶 Decisión del operador | 0 |

Los 4 pendientes que quedan, con su razón concreta:

| # | Por qué sigue abierto |
|---|---|
| A1 | Requiere horas de cómputo; el registro SWE no debe recibir corridas parciales |
| A2 | Depende de A1 y del rendimiento en CPU (1.7B tarda ~2 min por candidato) |
| A5 | Selector entre modelos: necesita datos de A2 para tener una regla |
| F2 | `llama-finetune` no está instalado; instalarlo es una decisión del operador (P0.5) |

## Orden recomendado (actualizado)

Hecho en esta sesión: A3, A4, B1, B3, B4, C1, C3, D2, D3, D4, D6, E1, F1, F3.
Parciales: B2, C2, D1, D5, E2.

Lo que queda, en orden:

1. **F2** — instalar `llama.cpp` con `LLAMA_BUILD_TESTS=ON` y correr
   `lai specialist train` sobre `train.jsonl`. Sin eso no se puede decir que el
   pipeline de entrenamiento funciona de punta a punta, solo que la síntesis sí.
2. **A2** — comparación pequeño+metodología vs grande sin metodología, con la
   misma muestra y contrato. Necesita GPU o paciencia: en CPU, 1.7B tarda ~2 min
   por candidato.
3. **A1** — campaña E0–E8 con árbol congelado (`git archive`) y registro
   Regla 12/13. Solo tiene sentido cuando A2 dé una señal.
4. **A5** — selector entre modelos, con los datos de A2.
5. **B2/D5** — completar propiedades (terminación, coste) y hacer que el
   presupuesto de CPU bloquee además de medir.

**Bloqueado por reglas, no por falta de trabajo:** D1 (separación real de
privilegios) requiere root, prohibido por P0.5; E2 requiere leer `powercap`,
que en este equipo exige root.

**Cómo se ejecuta lo privilegiado:**

```bash
make tests-privileged   # Landlock + bubblewrap (12 tests, pasan aquí)
make tests-rapl         # RAPL real; falla si powercap no es legible
make tests-services     # llama.cpp :8080 + gateway :8081
```
