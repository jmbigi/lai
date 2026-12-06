# Plan maestro — estado de ejecución (2026-12-06)

**Fuente:** los planes reales del repositorio, no una lista inventada:

- `DOCS/PLAN_SUPERAR_OPENCODE_2026-12-04.md` (4 oleadas, 12 semanas)
- `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (fases 0–5)
- `DOCS/PLAN_MEJORAS_2026-11-28.md` (lotes A–G)

Este documento audita qué está hecho, qué no, y con qué evidencia.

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
| 3.1 | Especialistas train→quantize→validate | ⚠️ | pipeline implementado; **bloqueado**: `llama-finetune` no instalado y no hay GGUF FP32 |
| 3.2 | Verificación formal externa | ✅ | Dafny 4.11 instalado y probado: `good.dfy` → SUCCESS (exit 0), `bad.dfy` → BLOCKED (exit 2). **Corregido un falso positivo**: un programa rechazado se reportaba SAFE |
| 3.3 | Benchmark SWE real + Wilson | ✅ | 7 corridas en `registry.jsonl`, IC95, McNemar |
| 3.4 | Energía RAPL + memoria real | ⚠️ | código y tests; **RAPL exige root** en este equipo |

### Oleada 4 — Pulido y evaluación

| # | Mejora | Estado | Evidencia |
|---|---|---|---|
| 4.1 | Paridad CLI Rust/Python | ✅ | `serve`, `review`, `fix`, `search`, `project` en Rust |
| 4.2 | Tests de integración reales | ✅ | `tests/integration_services.rs` (marcados `#[ignore]`, `make tests-services`) |
| 4.3 | Hardening sandbox/Landlock | ✅ | `landlock_guard.rs` + 12 tests privilegiados que pasan |
| 4.4 | Evaluación real vs opencode | ⚠️ | Herramienta lista (`scripts/compare_agents.py`) + 5 tareas verificables que fallan sin agente. Corrida con `qwen2.5-coder:7b` completa (0/5 ambos, pero **no comparable**: el modelo no emite tool_calls). Con `qwen3:1.7b` se cortó a 8/10 por límite de sesión. Falta la corrida completa |

---

## 2. PLAN_2026-12-03_SLM_JERARQUICO — Fases

| Fase | Estado | Evidencia |
|---|---|---|
| 0 — Evidencia y límites | ✅ | registro SWE con IC95 |
| 1 — Routing y jerarquía determinista | ✅ | `routing.rs`, `hierarchy.rs` |
| 2 — Descomposición y subagentes | ✅ | `planner.rs`, `subagent_executor.rs` |
| 3 — Medición y calibración | ✅ | `measurement.rs`, `lai measure`/`calibrate` |
| 4 — Especialistas locales | ⚠️ | implementado; sin `llama-finetune` no se puede entrenar |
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

**Estado:** herramienta lista (`scripts/ablate.py`), corrida pendiente.

Lo que ya está:

- Árbol congelado por `git archive HEAD` + SHA-256 registrado.
- Una variable de entorno por variante.
- Comparación pareada con McNemar exacto.
- Aviso PRELIMINAR con n < 30.
- 13 tests que verifican el parseo y el estadístico.

Lo que falta: ejecutarla con tiempo de CPU suficiente (5 tareas × 2 variantes ×
~8 min ≈ 80 min).

---

## 5. Bloqueos reales (no falta de trabajo)

| Bloqueo | Detalle verificado |
|---|---|
| Entrenamiento | `which llama-finetune` → vacío; no hay GGUF FP32 en `~/models` (varios `.gguf` son de 0 bytes) |
| RAPL real | `/sys/class/powercap/intel-rapl:0/energy_uj` → *Permission denied* (root) |
| Autoridad separada | requiere root/namespace (P0.5 prohíbe `sudo`) |
| Verificación formal | Dafny/TLA+/CROWN/Marabou no instalados |
| SWE n=62 | horas de cómputo; no se registran corridas parciales (Regla 13) |

---

## 6. Cómo se ejecuta

```bash
make compare-agents   # lai vs opencode, mismo modelo local (4.4)
make ablate           # ablaciones con árbol congelado (Fase 6)
make tests-privileged # Landlock + bubblewrap (12 tests)
make tests-rapl       # RAPL real (necesita root)
make tests-services   # llama.cpp + gateway
```

---

*Auditoría basada en el código y en la salida de los comandos citados. Lo que no
se ejecutó se marca como pendiente, no como hecho.*
