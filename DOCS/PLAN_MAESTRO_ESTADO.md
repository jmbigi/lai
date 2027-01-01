# Plan maestro — estado de ejecución (2026-12-07, actualizado 2026-12-22)

**Hipótesis central del proyecto.** En hardware de gama baja la capacidad
efectiva **no** la da el número de parámetros. La da la combinación de:

1. **Descomposición en niveles** — partir un problema grande en subproblemas
   pequeños y verificables (plan → pasos → verificación por paso).
2. **Especialización** — modelos pequeños ajustados a una distribución concreta,
   entrenados con datos **verificados por contrato**, no con más tamaño.
3. **Orquestación determinista** — el LLM propone, Rust decide, ejecuta y
   verifica; presupuesto de recursos y fail-closed.

## Actualización 2026-12-22 (estado vigente)

La hipótesis sigue siendo la misma, pero el estado real cambió desde el registro
histórico de abajo:

- **Niveles/capas:** Fases 0–2 implementadas; `decomposition.rs` y
  `subagent_executor.rs` existen con presupuesto, verificación y rollback. La
  contribución e2e frente a un plan plano **no está demostrada** (A/B n=5
  inconcluso).
- **Especialización:** backend LoRA/QLoRA real (PEFT) y v10 con 3/192 → 24/192
  OOD (p=2,0e-05). Siguen pendientes la auditoría de olvido a escala (REQ-048) y
  SWE n≥30 (pilotos 0/5 invalidados como medición del modelo por binario
  obsoleto y bug de `working_dir`; sin medición válida).
- **Active Inference:** núcleo implementado. H1 falsada; H2 cumple criterio
  marginal pre-registrado en holdout n=80 (75/80 vs 73/80; sin `b/c`
  reportados); H3 con EIG activo 27/27 herramientas y 108/108 (techo/saturación;
  sin superioridad demostrada). Falta integrar
  REQ-056/057/058/059 en el loop real de tool calling/reparación/telemetría.
- **Nuevo plan transversal:** `DOCS/PLAN_INTELIGENCIA_POR_COMPUTO_2026-12-22.md`
  propone medir **éxito verificado por unidad de cómputo** y ejecutar tres
  experimentos pre-registrados: cascada con gate, base compartida + LoRA por rol
  y test-time compute condicionado al verificador. No cambia notas ni declara
  mejoras hasta medirlas.

## Estado medido de la hipótesis (2026-12-07, registro histórico)

| Pilar | Qué existe | Evidencia medida | Estado |
|---|---|---|---|
| **1. Niveles / capas** | `plan generate/execute/decompose`, `--structured-planning`, `hierarchy.rs`, `decomposition.rs` | Dos A/B pareados (n=5 cada uno): **4/5 vs 2/5** antes del ciclo de reparación y **2/5 vs 3/5** después (McNemar p=0.5 y p=1.0). La variabilidad del modelo entre corridas es **mayor que la diferencia entre variantes**: con n=5 no se puede concluir. El mecanismo que faltaba (plan a ciegas sin realimentación) está corregido: ciclo **plan → ejecutar → observar → reparar**, puerta de tests y prompt con rutas/herramientas reales. `DOCS/ABLACION_JERARQUIA{,_V2}.md` | ⚠️ sin conclusión estadística; mecanismo implementado, falta n≥30 o medir varianza |
| **2. Especialización** | `specialist synthesize` (rejection sampling por contrato), `train`, `quantize`, `validate`; **entrenamiento real desbloqueado** (2026-12-09) | Pipeline real: `qwen2.5-0.5b` → LoRA (loss 0.83/0.65) → Q4_K_M → validación (n=3). **Nuevo (2026-12-09):** entrenamiento de 1,5B completado en CPU (~16 min, 3,09 GB) y **auditoría de olvido**: −10,00 pp con McNemar p=0,0008 frente a 1 pp de ruido del mismo modelo → el adaptador se **rechaza** (`DOCS/MEDICION_OLVIDO_ADAPTADOR_2026-12-09.md`) | ✅ pipeline y medición de olvido · falta experimento controlado con adaptador que pase la auditoría |
| **3. Orquestación determinista** | Sandbox fail-closed, presupuesto tokens/coste/tiempo/CPU, estancamiento, aceptación, verificación en cascada con verificadores formales en la puerta de `auto` (Z3/Dafny/TLC, fail-closed, 2026-12-16), refinador de parches (REQ-049) | 36 tests `#[ignore]` (privilegiados); presupuesto de CPU bloquea con `getrusage`. **Nuevo (2026-12-09):** se corrigió un **falso positivo de verificación** (un proyecto Python sin manifiesto devolvía éxito sin compilar ni ejecutar); verificado en vivo: `auto` ahora bloquea en `Level 4 (unit_tests)` y detecta estancamiento (`DOCS/MEDICION_REFINADOR_2026-12-09.md`). **2026-12-16:** e2e formal 2/2 con Z3 real (`DOCS/CAMBIOS_2026-12-16_CASCADA_FORMAL.md`) | ✅ |

### Qué falta para cerrar la hipótesis (y no es excusa)

| Falta | Por qué | Herramienta ya lista |
|---|---|---|
| ~~Experimento especializado 0.5B vs 8B generalista~~ **Desbloqueado (2026-12-20)** | El backend ya es LoRA/QLoRA real (PEFT), no `llama-finetune`; v10 se midió en OOD (3/192 → 24/192, p=2,0e-05). Queda la comparación de tamaños con n suficiente | `experiments/especializacion/` · `DOCS/CAMBIOS_2026-12-20_*` |
| ~~**Auditoría de olvido a escala**~~ **Resuelto (2026-12-11)** | `control_combined.jsonl` = 5.224 ítems de conocimiento real (MMLU+C-Eval), SHA-256 `86be8e88…`, MDE 1,94 pp ≤ 2,5 (commit `a9e1395`); 2 auditorías Deployable. Queda la suite agéntica de olvido (REQ-048) | `forgetting_audit.rs` · `forgetting_control.rs` · `DOCS/PREREGISTRO_AUDITORIA_OLVIDO_PEFT_2026-12-14.md` |
| **SWE n≥30 por configuración** | Pilotos 0/5 invalidados (binario obsoleto y `working_dir`; `DOCS/MEDICION_SWE_SCAFFOLDS_2026-12-21.md`), pero **ya hay 1 medición válida (2026-12-30)**: `t5-focus-n30-confirm` 6/30 = 20,0 % [9,5–37,3]. Regla 13 prohíbe parciales; falta cómputo para más configuraciones | `swebench/registry.jsonl` · `lai swe-estimate` |
| ~~**Medir la varianza del arnés**~~ **HECHO (2026-12-08)** | Dos A/B idénticos dieron 4/5 vs 2/5 y 2/5 vs 3/5. Medida: sd entre repeticiones de **11,5 pp** (clásico) y **23,1 pp** (jerárquico) | `experiments/varianza/` · `DOCS/VARIANZA_ARNES_2026-12-08.md` |
| A/B con **n = 11 por brazo** (no 30 genérico) | Derivado de la sd medida: n = ((z_α+z_β)·sd/mde)² con sd = 23,1 pp y mde = 20 pp (α=0.05, potencia 0.8) → 11. Medición del jerárquico en curso (2026-12-08) con binario congelado; el A/B completo queda pendiente | `experiments/varianza/measure_variance.py` + `analyze_ab.py` |
| Registrar el resultado del A/B en el ledger | Regla 13: cada corrida con su contexto | `swebench/registry.jsonl` |

> **Regla 12/17:** ninguna de las cifras de esta tabla se presenta como
> superioridad demostrada. Con n pequeño son PRELIMINAR. Las referencias de
> diseño (least-to-most arXiv:2205.10625, plan-and-solve arXiv:2305.04091,
> STaR arXiv:2203.14465, phi-1 arXiv:2306.11644) son externas y **no** están
> reproducidas por lai.
>
> **Nota sobre el tamaño de muestra (2026-12-08):** el «n ≥ 30» anterior era un
> umbral genérico. La medición de varianza lo sustituye por un número derivado:
> **11 repeticiones por brazo** para detectar 20 pp con la dispersión observada.
> Si la dispersión baja (p. ej. fijando temperatura y separando timeouts), el
> número baja con ella.

---

## 1. PLAN_SUPERAR_OPENCODE — Oleadas

### Oleada 1 — UX crítico (TUI)

| # | Mejora | Estado | Evidencia |
|---|---|---|---|
| 1.1 | Agent switcher (Build/Plan/Debug) | ✅ | `tui.rs`: 3 modos, Tab cycler, badge en status bar |
| 1.2 | Command palette fuzzy (Ctrl+P) | ✅ | `skim` + 40+ acciones |
| 1.3 | Session fork + lista con preview | ✅ | worktree + memory fork, preview, rename, export |
| 1.4 | Git blame + diff inline | ✅ | panel Git con 4 pestañas, blame, búsqueda |
| 1.5 | Layout resizable | ✅ | drag + `Ctrl+Shift+←→↑↓`, ratios persistidos |

### Oleada 2 — Agentes y contexto

| # | Mejora | Estado | Evidencia |
|---|---|---|---|
| 2.1 | RepoMap semántico (tree-sitter) | ✅ | 8 lenguajes, caché incremental SHA-256 |
| 2.2 | Context budget inteligente | ✅ | `token_budget.rs` (tokens) + `condense_rrf` (fusión de recencia + similitud + entidades, 7 tests); `LAI_CONTEXT_RRF_OFF=1` restaura el modo simple. Sin FTS5/ONNX: usa el embedding por feature hashing ya existente |
| 2.3 | Planner spec-first + DAG | ✅ | `SPEC.md` + `PLAN.json` + validador; **añadido** contrato por paso |
| 2.4 | Subagent executor con presupuesto | ✅ | sandbox + token/time budget + verificación por nodo + rollback |

### Oleada 3 — Ventajas locales

| # | Mejora | Estado | Evidencia |
|---|---|---|---|
| 3.1 | Especialistas train→quantize→validate | ✅ | Pipeline ejecutado de extremo a extremo el 2026-12-07: `qwen2.5-0.5b-fp32.gguf` → `llama-finetune` (loss 0.83 train / 0.65 val) → `llama-quantize` Q4_K_M (4.99x) → validación `passed=true, acc=1.00` (n=3, PRELIMINAR). Defaults medidos: `--optimizer sgd`, `n_ctx=256`. Detalle en `DOCS/CAMBIOS_2026-12-07.md` |
| 3.2 | Verificación formal externa | ✅ | Dafny 4.11 verificado hoy: `good.dfy` → SAFE/SUCCESS (exit 0), `bad.dfy` → UNSAFE/BLOCKED (exit 2). Corregido bug que reportaba «dafny no encontrado» con ruta relativa. **2026-12-16:** integrada en la puerta de aceptación de `auto` (Z3/Dafny/TLC, fail-closed) con e2e 2/2 (`tests/formal_gate_e2e.rs`) |
| 3.3 | Benchmark SWE real + Wilson | ✅ | 7 corridas en `registry.jsonl`, IC95, McNemar |
| 3.4 | Energía RAPL + memoria real | ✅ | `energy_uj` legible (`chmod 0444` + regla udev `99-rapl-readable.rules`); `cargo test --lib -- --ignored real_rapl_energy` pasa midiendo energía real |

### Oleada 4 — Pulido y evaluación

| # | Mejora | Estado | Evidencia |
|---|---|---|---|
| 4.1 | Paridad CLI Rust/Python | ✅ | `serve`, `review`, `fix`, `search`, `project` en Rust |
| 4.2 | Tests de integración reales | ✅ | `tests/integration_services.rs` (marcados `#[ignore]`, `make tests-services`) |
| 4.3 | Hardening sandbox/Landlock | ✅ | `landlock_guard.rs` + 12 tests privilegiados que pasan |
| 4.4 | Evaluación real vs opencode | ✅ PRELIMINAR | Corrida completa con `qwen3:8b` (tool calling nativo): lai 1/5, opencode 2/5, n=5 ⇒ PRELIMINAR (Regla 12). Hallazgo medible: lai inyecta ~88k tokens de contexto vs 8k de opencode y tarda 3×. Detalle y límites en `DOCS/COMPARATIVA_AGENTES_2026-12-07.md` |

---

## 2. PLAN_2026-12-03_SLM_JERARQUICO — Fases

| Fase | Estado | Evidencia |
|---|---|---|
| 0 — Evidencia y límites | ✅ | registro SWE con IC95; **Tier 0 medido** (qwen3:1.7b, 1/30 = 3.3 % [0.6–16.7], PRELIMINAR) |
| 1 — Routing y jerarquía determinista | ✅ | `routing.rs`, `hierarchy.rs` |
| 2 — Descomposición y subagentes | ✅ | `planner.rs`, `subagent_executor.rs` |
| 3 — Medición y calibración | ✅ | `measurement.rs`, `lai measure`/`calibrate` |
| 4 — Especialistas locales | ✅ | Pipeline completo ejecutado: train → quantize → validate (acc=1.00, n=3, PRELIMINAR) |
| 5 — Routing adaptativo | ✅ | `adaptive_routing.rs`, `lai routing adapt` |

---

## 3. PLAN_MEJORAS_2026-11-28 — Lotes

| Lote | Estado |
|---|---|
| A — Diagnóstico del sandbox | ✅ |
| B — Sandbox en tareas reales | ✅ |
| C — Guarda de manifiestos en `bash` | ✅ |
| D — Allowlist opt-in | ✅ |
| E — Veracidad documental | ✅ (generada por script) |
| F — Endurecimiento (F1–F6) | ✅ |
| G — Eficiencia de lectura (G1–G16) | ✅ |

Fuera de alcance declarado en ese plan: conectar Dafny/TLA+ y repetir SWE con
`--sandbox` — ambos siguen fuera por las mismas razones (herramientas externas y
horas de cómputo).

---

## 4. Fase 6 del plan 2.0 — Ablaciones E0–E8

**Estado:** ✅ corrida hecha (2026-12-07). 5 variantes × 3 tareas con árbol
congelado: `base` 2/3, `no_autotests` 1/3, `no_rrf` 1/3, `temp0` 2/3,
`durable_budget` 2/3. **Todos los McNemar p=1.0** ⇒ con n=3 no se puede concluir
que ninguna variable sobre o falte. Informe: `DOCS/ABLACIONES_E0_E8.md`.

Lo que ya está:

- Árbol congelado por `git archive HEAD` + SHA-256 registrado.
- Una variable de entorno por variante.
- Comparación pareada con McNemar exacto.
- Aviso PRELIMINAR con n < 30.
- 18 tests en `estimate.rs` que verifican el parseo y el estadístico
  (recuento reproducible: `grep -c '#\[test\]' lai_rust/src/estimate.rs`).

Lo que falta: ejecutarla con tiempo de CPU suficiente (5 tareas × 2 variantes ×
~8 min ≈ 80 min).

---

## 5. Bloqueos reales (no falta de trabajo)

| Bloqueo | Detalle verificado |
|---|---|
| Entrenamiento | **Resuelto y actualizado (2026-12-20):** backend LoRA/QLoRA real con PEFT; ya no se usa `llama-finetune`. v10 medido en OOD (3/192 → 24/192, p=2,0e-05) |
| RAPL real | **Resuelto** el 2026-12-07: `chmod 0444` + regla udev `99-rapl-readable.rules`; el test `real_rapl_energy` mide energía real. El bug que lo hacía fallar era del propio test (bucle plegado a constante, 25 µs) |
| Autoridad separada | requiere root/namespace (P0.5 prohíbe `sudo`) |
| Verificación formal | **Resuelto parcialmente:** Dafny 4.11 ejecuta y discrimina (`good.dfy` SAFE, `bad.dfy` BLOCKED). TLA+/CROWN/Marabou no instalados |
| Auditoría de olvido a escala | **Resuelto (2026-12-11):** 5.224 ítems reales → MDE 1,94 pp; «sin olvido» se afirma con potencia en adaptadores auditados (REQ-048). Queda suite agéntica |
| SWE n≥30 | horas de cómputo; no se registran corridas parciales (Regla 13). Pilotos 0/5 invalidados, pero **1 medición válida n=30** (2026-12-30, 6/30) |
| Jerarquía e2e | A/B n=5 inconcluso; falta n≥30 o n derivado de la varianza medida |

---

## 6. Cómo se ejecuta

```bash
make compare-agents   # lai vs opencode, mismo modelo local (4.4)
make ablate           # ablaciones con árbol congelado (Fase 6)
make tests-privileged # Landlock + bubblewrap (12 tests)
make tests-rapl       # RAPL real (necesita root)
make tests-services   # llama.cpp + gateway
```

> **Herramientas locales (2026-12-07).** `llama-finetune`, `llama-quantize` y
> `llama-server` se resuelven desde `~/llama.cpp/build/bin` (los enlaces de
> `~/.local/bin` apuntan ahí). Si cambias de build, define
> `LAI_FINETUNE_BIN`, `LAI_QUANTIZE_BIN` y `LAI_LLAMA_SERVER_BIN`. RAPL quedó
> legible con `chmod 0444` y la regla udev `/etc/udev/rules.d/99-rapl-readable.rules`
> (reversible: borrar la regla y reiniciar).

---

*Auditoría basada en el código y en la salida de los comandos citados. Lo que no
se ejecutó se marca como pendiente, no como hecho.*
