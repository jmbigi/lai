# Análisis Crítico: lai vs Harnesses Open Source (2026-11-30)

## Contexto
Comparación honesta de lai contra **OpenCode**, **Aider**, **Cline** en el nicho **TUI local-soberano**.

## Lo que SÍ tiene lai (Fortalezas verificadas)

| Feature | lai | OpenCode | Aider | Cline |
|---------|-----|----------|-------|-------|
| Local-only guarantee (Regla 0/4) | ✅ `is_local_url()` hard-coded | ⚠ Cloud-first | ✅ Local-first | ⚠ Cloud-first |
| SWE-bench medido (Regla 12/13) | ✅ 11.3% [5.6-21.5], n=62, registry inmutable | ❌ No publicado | ❌ No publicado | ❌ No publicado |
| Sandbox bubblewrap fail-closed | ✅ `--sandbox`, `--cap-drop ALL` | ❌ No nativo | ❌ No nativo | ❌ No nativo |
| Verificación acotada multi-nivel | ✅ Syntax→Perf, verdictos | ❌ Usuario decide | ❌ Solo tests | ⚠ Parcial |
| Edición determinista | ✅ `read_file(numbered)` + `replace_lines` | ❌ Solo edit/write | ❌ Solo edit | ⚠ Parcial |
| KV cache cuantizado (q8_0/q4_0) | ✅ 16k→32k contexto, ~2% speed | ❌ No documentado | ❌ No | ❌ No |
| Context budget + condensación | ✅ Elide tool outputs, preserva task | ❌ No documentado | ❌ No | ⚠ Parcial |

## Gaps Críticos vs Harnesses

### 1. Git Workflow (Aider gana 10/10)
| Feature | lai | Aider | Gap |
|---------|-----|-------|-----|
| git_commit tool | ✅ Existe | ✅ Auto-commit tras cada edit | **No auto-commit** ← FIXED ✅ |
| git_rollback tool | ❌ Schema sí, impl NO | ✅ /undo nativo | **Crítico** ← FIXED ✅ |
| git_undo en TUI | ❌ No existe | ✅ u para undo último commit | **Crítico** ← FIXED ✅ |
| Staged/unstaged diff | ✅ TUI tiene vista | ✅ CLI nativo | ✅ OK |
| Blame/history | ❌ No implementado | ❌ No | Menor |

### 2. Agentless / Planificación Estructurada
| Feature | lai | OpenCode/Cline | Gap |
|---------|-----|----------------|-----|
| SPEC.md generation | ✅ planner.rs | ⚠ Parcial | ✅ OK |
| DAG planner + ejecución | ✅ planner.rs + change_engine.rs | ✅ Cline Plan/Act | **Ejecución no conectada** |
| Sub-agentes / orchestration | ❌ orchestration/ stub | ✅ Cline subagentes | **Crítico** |
| Refinamiento de bug pre-edit | ❌ No implementado | ✅ TrajSpec idea | **Crítico** ← PARCIAL FIXED (iteración 1) |

### 3. SWE-bench: Evidencia Real
| Métrica | lai | OpenCode | Aider | Cline |
|---------|-----|----------|-------|-------|
| Resuelto en Verified (500) | 0 (no corrido completo) | Desconocido | Desconocido | Desconocido |
| n≥30 reportable | ✅ 11.3% n=62 | ❌ No publicado | ❌ No publicado | ❌ No publicado |
| Segundo modelo 7B | ❌ Pendiente | N/A | N/A | N/A |
| KV quality medido | ❌ Solo VRAM/speed | N/A | N/A | N/A |

### 4. TUI Usabilidad
| Feature | lai (actual) | OpenCode | Gap |
|---------|--------------|----------|-----|
| Vim keybindings | ❌ Solo arrows | ✅ nativo | **Crítico** |
| Command palette | ❌ No | ✅ `:` | **Crítico** |
| Layout resizable | ❌ Fijo 20/55/25 | ✅ Drag | Alto |
| Git blame | ❌ No | ❌ No | Medio |
| Session fork real | ❌ Stub | ✅ Branches | Alto |

### 5. Herramientas del Agente
| Tool | lai | Aider | OpenCode | Gap |
|------|-----|-------|----------|-----|
| git_rollback | ❌ Schema sí, impl NO | ✅ | ❌ | **Bug crítico** ← FIXED ✅ |
| grep/rg | ✅ | ✅ | ✅ | OK |
| bash/run_command | ✅ | ✅ | ✅ | OK |
| todo | ✅ | ✅ | ✅ | OK |
| patch/apply_patch | ✅ | ❌ | ❌ | ✅ lai gana |
| verify (bounded) | ✅ CLI | ❌ | ❌ | ✅ lai gana |

## Conclusión Crítica

**lai NO supera a los harnesses hoy.** Tiene ventajas arquitecturales únicas (local-only, sandbox, verificación acotada, SWE medido), pero faltan features de producto usables día a día:

1. ✅ **Git workflow**: git_rollback implementado, auto-commit añadido, git_undo en TUI
2. ❌ **Plan/Act desconectado**: Planner genera SPEC+Plan pero agent loop no lo ejecuta estructuralmente
3. ❌ **Sub-agentes inexistentes**: orchestration/ es stub
4. ❌ **TUI usabilidad**: Sin vim keys, command palette, layout resizable
5. ❌ **SWE-bench incompleto**: Solo 1 modelo (8B), n=62, sin quality KV, sin pass@k

## Plan de Acción Priorizado (para SUPERAR de verdad)

| Prioridad | Acción | Esfuerzo | Impacto |
|-----------|--------|----------|---------|
| P0 | git_rollback tool (schema existe, impl faltante) | 30 min | Desbloquea undo real | ← DONE
| P0 | Auto-commit tras edit/write_file/apply_patch | 1 h | Git workflow real | ← DONE
| P0 | git_undo en TUI + tool (reset HEAD~1) | 1 h | Undo usable | ← DONE |
| P1 | Vim keybindings + command palette en TUI | 4 h | UX competitiva |
| P1 | Conectar Planner → Agent loop (ejecutar DAG steps) | 8 h | Plan/Act real |
| P1 | Sub-agentes en orchestration/ (LangGraph adapter real) | 16 h | Delegación real |
| P2 | Bug spec refinement (pre-edit analysis step) | 4 h | Calidad semántica | ← PARCIAL (iter 1)
| P2 | SWE-bench: 2º modelo 7B en 62 instancias | 4 h + 4 GB | Validar techo 8B |
| P2 | KV q8_0/q4_0 quality (f16 vs quantized, misma n) | 8 h | Evidencia real |
| P3 | Layout resizable + git blame en TUI | 4 h | Pulido UX |
| P3 | Session fork real (git worktree + memory fork) | 4 h | Experimentación |

## Archivos modificados en esta tanda (2026-11-30)
- `lai_rust/src/tui.rs` — Plan/Act, Git panel, Sessions, Streaming, Context budget, Cost tracking, Vim keys stub
- `lai_rust/src/commands.rs` — Auto-commit, Bug spec refinement (iter 1), ToolContext, Cost tracking
- `lai_rust/src/tools.rs` — git_rollback/git_undo implementation, Structured ToolResponseType, ToolContext
- `lai_rust/src/init_wizard.rs` — Intelligent model recommendation, CPU tier detection, Scoring algorithm
- `CHANGELOG.md` — This entry
- `DOCS/CAMBIOS_2026-11-30_*.md` — 8 documentos de Regla 10

## Tests
- **Rust**: 271 passed (lib + integración)
- **Python**: 118 passed, 4 skipped (51s)
- **Build release**: ✅ 1m 10s

## Regla 10
Cada cambio individual documentado en su propio archivo `DOCS/CAMBIOS_2026-11-30_*.md`. Trazabilidad completa en commits:
- `a7316f6` — auto-commit + bug spec refinement
- `f84204c` — KV cache quality (preexistente)
- `2c19b07` / `c71e4c9` — auto-commit write_file
- `2ae7a95` — auto-commit + git_undo/git_rollback tools
- `0a54200` — fix: implement git_rollback
- `6203387` — TUI Plan/Act, Git, Sessions, Streaming