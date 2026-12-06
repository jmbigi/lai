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
| A3 | Best-of-N: generador y selector | ❌ | `grep best_of` en `lai_rust/src` → sin resultados; solo existe `swebench/bestof_metrics.py` | Generar N candidatos y elegir con el contrato; medir `best@k`, no `pass@k` |
| A4 | Síntesis por sub-objetivo | ❌ | `specialist_data.rs` exige que el candidato pase **todos** los casos a la vez | Generar/verificar por `SubGoal` y componer; hoy `parse_duration__errors` arrastra a toda la tarea |
| A5 | Selector automático entre modelos distintos | ❌ | `DOCS/ENTRENAMIENTO_METODOLOGIA.md` §6 lo declara | Regla de elección por coste y tasa de aceptación observada |

## B. Contratos (la metodología)

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| B1 | Lenguajes de contrato más allá de Python | ❌ | El arnés es Python (`contract.rs::harness`) | Arnés por lenguaje (Rust/JS) o protocolo de ejecución |
| B2 | Propiedades, no solo igualdad de resultados | ❌ | `Contract` compara `call == expected` o `raises` | Invariantes (terminación, idempotencia, complejidad) |
| B3 | Arnés en el entorno del proyecto | ⚠️ | `run_contract` usa `python3` del sistema | Usar venv del proyecto; hoy puede fallar por dependencias ausentes |
| B4 | Casos ocultos como mecanismo (no manual) | ❌ | El análisis midió 1/6 muestras que falla fuera del contrato | Reservar un conjunto oculto que no esté en el filtro y evaluarlo automáticamente |

## C. Tokens (Regla 14)

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| C1 | Tokenizador exacto en `lai tokens` | ⚠️ | Estimación ≈3 caracteres/token, declarada como tal | Consultar `/tokenize` también en la auditoría (en `auto` ya se hace cerca del límite) |
| C2 | Medir reutilización de caché por perfil | ❌ | `lai tokens` no informa de caché | Leer `cache_n`/`prompt_n` por corrida y publicarlo |
| C3 | Perfil por tarea, no solo por ventana | ❌ | `ToolProfile::for_window` solo mira la ventana | Clasificar la tarea (compilación, tests, refactor) y elegir el conjunto mínimo |

## D. Seguridad y garantías

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| D1 | Independencia real de autoridad | ⚠️ | El verificador corre con el mismo usuario | Usuario/namespace separado o contenedor |
| D2 | Custodia de la clave Ed25519 fuera del worker | ❌ | `verify_signing.rs` lee `LAI_VERIFIER_SIGNING_KEY`; no comprueba permisos ni ubicación | Validar propietario/permisos y documentar la custodia |
| D3 | Presupuesto durable activo por defecto | 🔶 | `DurableBudget::enabled()` requiere `LAI_DURABLE_BUDGET=1` | Decidir ciclo de vida de `.lai/session_budget.db` (ya en `.gitignore`) |
| D4 | Presupuesto global por workspace | ❌ | `budget_store` es por sesión | Agregado entre sesiones; hoy dos sesiones suman por separado |
| D5 | Presupuesto de CPU-seconds | ❌ | `grep cpu_budget` → sin resultados | Medir CPU real por sesión y bloquear |
| D6 | Aceptación integrada en `auto` | ❌ | `acceptance::decide` solo se llama en `verify-clean` (commands.rs:6686) | Invocar la puerta al terminar `auto` |
| D7 | Landlock cubre red/visibilidad | ⚠️ | Por diseño restringe solo escrituras | Se cubre con bubblewrap; no es un fallo, es alcance |

## E. Tests pendientes

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| E1 | Speculative decoding E2E | ❌ | Los tests Go usan `httptest` | Dos modelos reales (draft + target) |
| E2 | RAPL E2E | ❌ | Tests con árbol `powercap` falso | Hardware con `powercap` real |

## F. Higiene y decisiones

| # | Pendiente | Estado | Evidencia | Qué falta |
|---|---|---|---|---|
| F1 | `lai_fixed.py` versionado | 🔶 | Archivo de 3 294 B del 4 dic, sin relación con el código | Decidir: borrar o documentar |
| F2 | Entrenamiento real con los datos verificados | ❌ | `synthesize` produjo `train.jsonl` (6 muestras) pero no se entrenó | Correr `specialist train` sobre ese dataset y medir |
| F3 | Documentos de estado anteriores obsoletos | 🔶 | `PENDIENTES_2026-11-30.md`, `ESTADO_2026-11-30.md`, etc. | Archivar o marcar como históricos |

---

## Correcciones a afirmaciones previas

| Afirmación anterior | Realidad verificada |
|---|---|
| «`write_scope` no está cableado a subagentes» | **Sí lo está**: `subagent_executor.rs:464` llama a `set_write_scope` y `:474` a `set_protect_tests` |
| «`stagnation.rs` existe pero `auto` no lo usa» | **Ya lo usa**: `stagnation_stop` aparece 3 veces en `commands.rs` |
| «`verify-clean` sin firma ni aislamiento» | **Ambos existen**: `verify_signing.rs`, `require_isolation`/`LAI_VERIFY_SANDBOX` |

---

## Orden recomendado

1. **A4** (síntesis por sub-objetivo) — ataca el caso que hoy falla 0/4 sin
   cambiar de modelo.
2. **D6** (aceptación en `auto`) — cierra el ciclo sin depender de un comando
   aparte.
3. **C1 + C2** — completa la Regla 14 con medición real y caché.
4. **A3** (Best-of-N con selector) — solo tiene sentido cuando A4 exista.
5. **A1 + A2** — la campaña, al final: sin las anteriores mediría el sistema
   viejo.
6. **B1/B2/B4** — ampliar contratos cuando haya un caso real que lo exija.

**No recomendado ahora:** D1/D2 (autoridad y custodia) exigen infraestructura
de privilegios; aportan garantía pero no capacidad, y hoy no hay campaña que
las necesite.
