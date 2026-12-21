# PLAN: Feasibility of integrating TRM / Mamba / World Models / Neuro-symbolic / Neuromorphic architectures inside LAI

## 1. Context
The user asked whether LAI (the Rust CLI + Go gateway described in AGENTS.md) can "implement" the post-transformer AI paradigms presented in the message: Tiny Recursive Models (TRM), Mamba/SSM-based architectures, World Models, neuro-symbolic hybrids, and neuromorphic/thermodynamic computing. I answered that a direct implementation is not possible because LAI is an inference client and orchestrator, not a training framework. This plan formalizes that answer: it (a) justifies why the original request is not being fulfilled as asked, (b) proposes a realistic plan for what LAI *can* do in this space.

## 2. Objective
Define a feasible, documented plan for handling the "post-LLM paradigm" landscape within LAI's existing architecture (Rust client, llama.cpp backend, routing hierarchy, docs/ADR conventions, verification scripts), without building new model architectures.

## 3. Deliverables
1. This plan document (plan.md).
2. A justification memo (justification.md) enumerating every argument for not implementing the original request, so the user can refute each.
3. ADR-0004 (DOCS/decisions/ADR-0004-...) documenting the decision to monitor rather than implement these paradigms.
4. Updates to project docs (README.md, CHECKLIST_ENTREGA.md if required) following the project's own rules (metarules, change records, lessons).

## 4. Options (up to 3)
- **Option A — Pragmatic monitoring & integration hooks (Recommended).** Do not train new architectures. Instead: document each paradigm as research vigilance; add support for serving external Mamba/SSM/World-Model/TRM models if/when they become available (e.g., via llama.cpp backend, GGUF); extend routing hierarchy to select such models; add measurement hooks for energy (kWh), FLOPs, and sequence-length complexity.
- **Option B — Standalone training pipeline (Python/HPC).** Train TRM, Mamba, World Models, SNN locally (e.g., in experiments/). High effort, outside LAI's remit (LAI is inference/orchestration), requires GPUs and external datasets.
- **Option C — Neural-symbolic hybrid layer in orchestration.** Implement symbolic reasoning (constraints, structure, verification) layered on top of neural inference using existing deterministic modules (planner, change_engine, verification_engine, tools). Feasible but changes semantics of LAI; speculative benefit.

Justification for Option A: LAI's role is to consume and route existing models; the paradigms in question have no existing runtime support (no GGUF, no llama.cpp integration, no external checkpoints) and require training capabilities LAI does not have. Monitoring + hooks gives immediate value (documentation, routing decisions, verification) with minimal risk.

## 5. Key changes (grouped)
- **Docs**: add ADR-0004 (decision), a change record (Rule 10), update README overview; add entries in .docs/lessons/2026.yaml if a lesson is learned.
- **Scripts**: add (if needed) a small script to measure/label energy or FLOPs of served models; keep existing deterministic verifiers (scripts/check_metarules.py, scripts/check_autonomy_scores.py) passing.
- **Code (hooks only, no new architectures)**:
  - `orchestration/` routing: allow any model identified as SSM/WoM/TRM to be routed by complexity profile (sequence length, task type).
  - `main.rs` / `commands.rs`: no changes unless a model format needs parsing (e.g., GGUF SSM variants).
  - Verification engine: add checks that flag unsupported models (e.g., "TRM model not available as GGUF").
- **Assumptions**: LAI must not become a training framework; external models (TRM, Mamba, WoM) are assumed to be delivered as runtimes (e.g., llama.cpp plugins/GGUF) or ignored.

## 6. Verification
- All existing checks: `python3 scripts/check_metarules.py`, `python3 scripts/check_autonomy_scores.py` must pass.
- End-to-end: run a normal query via Kimi Code CLI to ensure routing still works.
- If a Mamba/SSM GGUF becomes available, verify it loads through the llama.cpp backend (manual test; cannot automate now).

## 7. Assumptions
- No model of these paradigms is currently available in LAI's dependency set (llama.cpp version, Ollama catalogs).
- The user's question is about "implementar esto en LAI" i.e., making LAI able to run/use these paradigms, not necessarily train them.

## 8. Justification of NOT implementing the original request (all arguments)
1. **Scope mismatch**: LAI is an inference/orchestration client (Rust + Go gateway). TRM, Mamba, World Models, neuro-symbolic and neuromorphic architectures require training pipelines, datasets, GPUs, and external model releases; none of these are part of LAI's architecture or dependencies.
2. **Technical infeasibility today**:
   - TRM: no TRM checkpoint or GGUF; no recursive latent module in the code; no known llama.cpp support.
   - Mamba/SSM: only experimental support inside llama.cpp (not verified here); no Mamba weights available; no public Mamba GGUF.
   - World Models: require interactive simulation, auto-invented experiments; no simulator in repo.
   - Neuro-symbolic (Neuronas Simbólicas, NSR): research architectures; not ready as runtime components.
   - Neuromorphic (SNN) / thermodynamical: require spike-based hardware or physics-based substrates; off-host, incompatible with CPU/GPU inference.
3. **Resource/evidence gap**: the claims (TRM 300× energy reduction, Mamba linear complexity, WoM planning) rely on external benchmarks and hardware measurements; they cannot be reproduced in a software-only environment without those tools.
4. **Risk of wrong-direction work**: building speculative integration for models that cannot be loaded (no weights, no format) would add dead code, tests that cannot pass, and documentation drift.
5. **User's actual need**: the user wants to understand and decide on these paradigms; the productive response is to map them, document decisions, and prepare for future model availability, not to force an impossible implementation.

## 9. Timeline (estimated)
- Week 1: write justification.md, ADR-0004, change record; update README.
- Week 2: probe llama.cpp backend for SSM/Mamba support (read version, help); if supported, document model loading path.
- Week 3: add routing/verification hooks for "known future model types".
- Week 4: run verification suite; update CHECKLIST_ENTREGA.

