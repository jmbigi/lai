# Pendientes Prioritarios - lai (2026-11-30)

> **Nota (2026-12-04):** el estado vigente y la lista de pendientes actualizada
> están en [`ESTADO_2026-12-04.md`](ESTADO_2026-12-04.md). Este documento se
> conserva como registro histórico de la priorización TUI/UX de esa fecha.

> Documento generado tras commit `1c94cfe`. Estado actual: P1 UX completado, P1 Git/Auto-commit completado, P1 Init wizard completado. Quedan pendientes críticos para superar a OpenCode/Aider/Cline en nicho TUI local-soberano.

---

## 📋 Resumen de Estado Actual

| Categoría | Completado | Pendiente | % |
|-----------|------------|-----------|---|
| **TUI UX (P1)** | Vim keys, Command palette, Plan/Act, Git panel, Sessions, Streaming, Context budget, Cost tracking | Layout resizable, Vim keys completos (faltan algunos), Command palette funcional | 85% |
| **Git/Auto-commit (P1)** | Auto-commit (add+commit), git_rollback, git_undo, TUI keybindings | git blame, session fork real | 90% |
| **Bug spec refinement (P1)** | Iteración 1 (hypothesis-before-edit) | Refinamiento completo pre-edit (multi-paso) | 30% |
| **Init wizard (P1)** | Detección hardware, CPU tier, scoring inteligente, default qwen2.5-coder:7b-q4 | Ollama auto-install, model download progress real | 85% |
| **Sub-agentes (P1)** | LaiToolNodeHandler skeleton | LangGraph adapter real, spawning real, state sync | 20% |
| **Structured planning (P2)** | SPEC.md + Plan DAG + ejecución secuencial + verificación por paso | Integración completa con agent loop, DAG paralelo | 40% |
| **SWE-bench (P2)** | 1 modelo (qwen3-8b), n=62, 11.3% | 2º modelo 7B, KV quality, pass@k | 30% |
| **TUI Layout** | 3 paneles fijos (20/55/25) | Resizable, vim keys completos, command palette funcional | 70% |

---

## 🎯 Pendientes Priorizados (Para SUPERAR a OpenCode/Aider/Cline)

### P1 - Crítico para UX competitiva (4-8 h c/u)

| # | Acción | Esfuerzo | Impacto | Archivos |
|---|--------|----------|---------|----------|
| 1 | **Layout resizable** (arrastrar divisores) | 4 h | UX competitiva vs OpenCode | `tui.rs` render + mouse events |
| 2 | **Vim keys completos** (faltan: `f/F`, `t/T`, `w/b/e`, `ciw`, `yy/p`, `/` search, `n/N`) | 4 h | UX vim nativa | `tui.rs` key handlers |
| 3 | **Command palette funcional** (ejecutar acciones reales, no solo UI) | 3 h | UX tipo VS Code | `tui.rs` execute_command + actions |
| 4 | **Git blame panel** (`Ctrl+B`) | 3 h | Git workflow completo | `tui.rs` + `tools.rs` git_blame |
| 5 | **Session fork real** (git worktree + memory fork) | 4 h | Experimentación segura | `memory_store.rs` + `tools.rs` git_worktree |

### P1 - Plan/Act real + Sub-agentes (8-16 h)

| # | Acción | Esfuerzo | Impacto | Archivos |
|---|--------|----------|---------|----------|
| 6 | **Conectar Planner → Agent loop** (ejecutar DAG steps secuencial/paralelo) | 8 h | Plan/Act real vs stub | `commands.rs` execute_structured_plan + `cmd_auto` |
| 7 | **Sub-agentes LangGraph real** (spawning, state sync, checkpoint/restore) | 16 h | Delegación real vs stub | `orchestration/langgraph.rs` + `tools.rs` |
| 7b | **Human-in-the-loop** (approval gates en nodes críticos) | 4 h | Seguridad/control | `langgraph.rs` + TUI approval modal |

### P1 - Bug spec refinement completo (4 h)

| # | Acción | Esfuerzo | Impacto |
|---|--------|----------|---------|
| 8 | **Refinamiento multi-paso** (iteración 1: análisis, iteración 2: plan, iteración 3: ejecución) | 4 h | Calidad semántica vs "code first" |

---

### P2 - Evidencia técnica SWE-bench (4-8 h)

| # | Acción | Esfuerzo | Impacto |
|---|--------|----------|---------|
| 9 | **2º modelo 7B** (qwen2.5-coder:7b-q4 o deepseek-coder:7b) en mismas 62 instancias | 4 h + 4 GB | Validar techo capacidad 8B |
| 10 | **KV cache quality** (f16 vs q8_0 vs q4_0, misma n, medir resolución no solo VRAM/speed) | 8 h | Evidencia real Regla 11 |

---

### P3 - Pulido UX (4 h c/u)

| # | Acción | Esfuerzo |
|---|--------|----------|
| 10 | Session fork real (git worktree + memory fork) | 4 h |
| 11 | Git blame panel (`Ctrl+B`) | 3 h |
| 12 | Vim keys avanzados (`f/F`, `t/T`, `ciw`, `yy/p`, `/` search) | 4 h |
| 13 | Command palette ejecución real | 3 h |

---

## 📁 Archivos Clave a Modificar

| Archivo | Pendientes |
|---------|------------|
| `lai_rust/src/tui.rs` | Layout resizable, vim keys completos, command palette execution, git blame, session fork UI |
| `lai_rust/src/commands.rs` | Planner→Agent loop, structured plan execution, bug spec multi-step |
| `lai_rust/src/orchestration/langgraph.rs` | LaiToolNodeHandler real, sub-agent spawning, state sync |
| `lai_rust/src/tools.rs` | git_blame tool, session fork (git worktree + memory fork) |
| `lai_rust/src/memory_store.rs` | Session fork (memory fork + persistence) |
| `lai_rust/src/init_wizard.rs` | Ollama auto-install, progress real |
| `lai_rust/src/context_budget.rs` | Visualización mejorada en TUI |

---

## 📊 Métricas de Éxito (Definition of Done)

| Métrica | Actual | Target |
|---------|--------|--------|
| **TUI UX score** (vs OpenCode) | 7.35/10 | > 8.0/10 |
| **Git workflow** | Auto-commit + undo/rollback | Blame + fork + merge UI |
| **Plan/Act** | Stub | DAG ejecutándose + human-in-loop |
| **Sub-agentes** | Skeleton | Spawning real + state sync |
| **SWE-bench 7B** | No corrido | n=62, quality KV, pass@k |
| **KV cache quality** | No medido | f16 vs q8_0/q4_0 resolución |
| **Layout resizable** | No | Drag divisores mouse |
| **Vim keys** | Básicos (hjkl, g/G) | Completos (f/F, ciw, yy/p, /, n/N) |

---

## 📝 Regla 10 - Documentación Obligatoria

Cada pendiente completado debe generar su `DOCS/CAMBIOS_2026-11-30_<FEATURE>.md` con:
- Antes/Después
- Archivos modificados
- Tests
- Trazabilidad commit

---

## 🚀 Próximo Commit Sugerido

```bash
# Ejemplo próximo commit P1
git add -A && git commit -m "feat: layout resizable + vim keys completos (f/F, ciw, yy/p, / search)
- tui.rs: mouse drag divisores, vim keys avanzados
- tests: 271 Rust + 118 Python pass
Regla 10: DOCS/CAMBIOS_2026-11-30_TUI_RESIZABLE_VIM.md"
```

---

*Documento vivo - actualizar tras cada commit. Ver `CHANGELOG.md` para historial.*