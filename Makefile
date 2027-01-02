# Python y ruff: preferir el venv del proyecto si existe (POSIX .venv/bin,
# Windows .venv/Scripts); si no, el Python/ruff del PATH. Evita que `python3`
# del sistema (p. ej. sin pytest) haga fallar `make test` con el venv presente.
# `wildcard` es función de make: funciona igual en Linux y Windows.
PY := $(wildcard .venv/bin/python3) $(wildcard .venv/Scripts/python.exe)
ifeq ($(strip $(PY)),)
PY := python3
endif
RUFF := $(firstword $(wildcard .venv/bin/ruff) $(wildcard .venv/Scripts/ruff.exe))
ifeq ($(strip $(RUFF)),)
RUFF := ruff
endif

.PHONY: help check metarules autonomy-scores docs-check docs-fix lint test format type ci ci-quick install dev-install build gateway-build clean smoke rust-check active-inference-check gateway-check sandbox-check swe-estimate swe-register swe-registry vuln-check osv-audit tests-planning-ab tests-ai-challenges research-status research-report research-check regla39-check regla39-suite-check

# Default target
help:
	@echo "Available targets:"
	@echo "  check        Run all quality checks (compile + ruff + pytest + metarules + vuln-check)"
	@echo "  metarules    Verify thinker/better-ai/better-project artifacts and guardrails"
	@echo "  autonomy-scores Verify the 20-category autonomy scoreboard (Regla 21)"
	@echo "  research-status Show the advanced self-improvement research program"
	@echo "  research-report Generate DOCS/INVESTIGACION_AUTOMEJORA_<fecha>.md"
	@echo "  research-check Validate the append-only research registry"
	@echo "  regla39-check E2E Regla 39: crear/editar hola.py con el adaptador local (on-demand)"
	@echo "  regla39-suite-check Suite held-out Regla 39 (4 pares/8 pasos, on-demand)"
	@echo "  docs-check   Verify README/AGENTS stats against lai --help and tools.rs"
	@echo "  tests-check  Verify no vacuous tests or silent skips (Regla 15)"
	@echo "  tests-privileged  Run lib tests that need Landlock/bubblewrap (--ignored)"
	@echo "  tests-rapl    Run the real RAPL test (needs readable powercap)"
	@echo "  tests-services  Run integration tests against llama.cpp/gateway"
	@echo "  tests-estancamiento  E2E stagnation campaign with scripted model (n=40, ~7 min)"
	@echo "  tests-planning-ab  Pre-registered flat vs hierarchical n=30 with mock (no GPU, ~6 min)"
	@echo "  tests-ai-challenges  Validate AI challenge bank (stub fails, reference passes)"
	@echo "  measure-toolcall  Measured tool-call accuracy n=105 (needs Ollama qwen2.5-coder:7b)"
	@echo "  compare-agents  Real lai vs opencode comparison (same local model)"
	@echo "  ablate        E0-E8 ablations with a frozen tree"
	@echo "  docs-fix     Rewrite the generated stats blocks after an intentional CLI change"
	@echo "  vuln-check   Check Rust dependencies for known vulnerabilities (RustSec via GitHub API)"
	@echo "  osv-audit    OSV.dev cross-check of Cargo dependencies (network; writes osv-findings.json)"
	@echo "  lint         Run ruff linter"
	@echo "  format       Format code with ruff and black"
	@echo "  type         Run mypy type checker"
	@echo "  test         Run pytest"
	@echo "  install      Install package in editable mode"
	@echo "  dev-install  Install package with dev dependencies"
	@echo "  gateway-build Build Go gateway"
	@echo "  rust-check   Rust fmt + clippy + tests (implementación principal)"
	@echo "  gateway-check Build the Go gateway"
	@echo "  sandbox-check Verify bubblewrap isolation (if installed)"
	@echo "  swe-estimate Estimate SWE capability from the latest report (Regla 12)"
	@echo "  swe-register Register a run in the historical ledger (Regla 13)"
	@echo "  swe-registry Show the historical SWE table and progress"
	@echo "  clean        Remove build artifacts and caches"

# Quality checks
check: compile lint test rust-check active-inference-check docs-check tests-check metarules autonomy-scores research-check vuln-check progress-check

# Vulnerability check (RustSec advisories for high-profile crates)
vuln-check:
	$(PY) scripts/check_vulns.py

# OSV.dev cross-check (network; opcional, fuera de make check)
osv-audit:
	$(PY) scripts/osv_audit.py --json-out osv-findings.json

# Revision de progreso (Regla 32): tablero + roadmap + KPIs (bloquea make check)
progress-check:
	$(PY) scripts/progress_review.py --check

# Regla 39 (on-demand, fuera de make check por coste CPU): crea y edita hola.py
# con el adaptador local entrenado y verifica la salida impresa de extremo a extremo.
regla39-check:
	$(PY) scripts/check_regla39_hola.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4

# Regla 39: suite held-out preregistrada (4 pares/8 pasos), resultado honesto.
regla39-suite-check:
	$(PY) scripts/check_regla39_suite.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4

# Metarules: ruleset, guardrails, traceability, lessons and secrets.
metarules:
	$(PY) scripts/check_metarules.py

# Regla 21: tablero de 20 categorías, notas 0-100 y justificación de notas bajas.
autonomy-scores:
	$(PY) scripts/check_autonomy_scores.py

# Investigación avanzada para automejora: estado, informe y validación del registro.
research-status:
	$(PY) scripts/research_program.py --status

research-report:
	$(PY) scripts/research_program.py --report

research-check:
	$(PY) scripts/research_program.py --check

# Documented CLI stats must match the binary and tools.rs (no hand-typed counts).
docs-check:
	$(PY) scripts/check_docs_stats.py
	$(PY) scripts/check_docs_index.py
	$(PY) scripts/check_claims.py
	$(PY) scripts/check_evidence_bridge.py
	$(PY) scripts/render_live_status.py --check

# Regla 15: ningún test vacío ni skip silencioso
tests-check:
	$(PY) scripts/check_tests.py

# Ejecuta los tests que requieren entorno real (Landlock, bubblewrap, RAPL).
# `budget_child_reserve` se excluye: es el cuerpo de un proceso hijo, no un test.
# El test de RAPL exige `/sys/class/powercap/*/energy_uj` legible (normalmente
# root); si no lo está, falla en voz alta en lugar de fingir un aprobado.
tests-privileged:
	cd lai_rust && cargo test --lib -- --ignored --skip budget_child_reserve --skip real_rapl_energy

# Tests de integración con servicios reales (llama.cpp :8080, gateway :8081).
# Fallan si los servicios no están levantados: es intencionado.
tests-services:
	cd lai_rust && cargo test --test integration_services -- --ignored

# Campaña e2e de estancamiento con modelo guionizado (n=40, ~7 min, sin GPU).
tests-estancamiento:
	cd lai_rust && cargo test --test stagnation_battery -- --ignored

# A/B pre-registrado plano vs jerárquico n=30 con mock (sin GPU, ~6 min).
tests-planning-ab:
	cd lai_rust && cargo test --test planning_ab_battery -- --ignored --nocapture

# Desafíos de IA: regenera el banco y exige stub falla / referencia pasa.
tests-ai-challenges:
	cd experiments/ai_challenges && $(PY) bank.py && $(PY) validate.py

# Medición pre-registrada de tool calling con modelo local (n=105, requiere Ollama).
measure-toolcall:
	cd lai_rust && cargo test --test tool_call_accuracy -- --ignored --nocapture

# Comparación real lai vs opencode con el mismo modelo local (Oleada 4.4)
compare-agents:
	$(PY) scripts/compare_agents.py --tasks scripts/tasks_compare --model qwen2.5-coder:7b --out DOCS/COMPARATIVA_AGENTES_2026-12-06.md

# Ablaciones E0-E8 con árbol congelado (Fase 6 del plan maestro)
ablate:
	$(PY) scripts/ablate.py --tasks scripts/tasks_compare --model qwen2.5-coder:7b --variant base= --variant landlock=LAI_LANDLOCK=1 --out DOCS/ABLACIONES.md

# Requiere `/sys/class/powercap/*/energy_uj` legible (root). Falla si no lo es:
# es un test real, no un skip disfrazado.
tests-rapl:
	cd lai_rust && cargo test -- --ignored real_rapl_energy

docs-fix:
	$(PY) scripts/check_docs_stats.py --fix

# Quality gates completo (compile + lint + format + type + test + coverage + security + complexity)
quality:
	bash scripts/quality_gates.sh

quality-ci:
	bash scripts/quality_gates.sh --ci

# CI local 100% open source (sin cuentas, sin cloud, sin API keys)
ci:
	bash scripts/ci_local.sh --ci

ci-quick:
	bash scripts/ci_local.sh --quick --ci

compile:
	$(PY) -m py_compile lai.py

lint:
	$(RUFF) check .

format:
	$(RUFF) check --fix .
	black .

type:
	mypy lai.py tests/

test:
	$(PY) -m pytest tests/ -v

# Implementación principal (Rust): formato, lint y tests.
rust-check:
	cd lai_rust && cargo fmt --check
	cd lai_rust && cargo clippy --all-targets -- -D warnings
	cd lai_rust && cargo test

# Gate T-maze con elara-active-inference (Regla 20/18): determinista
# (semilla fija), n=200. Tarda ~16 s; se ejecuta como parte de `check`.
active-inference-check:
	cd lai_rust && cargo test --features active-inference active_inference
	cd lai_rust && cargo test --features active-inference world_model

# Gateway Go (opcional: no lo necesita el agente para funcionar).
gateway-check:
	cd gateway-go && go build -o /tmp/lai-gateway-check .

# Estimación SWE de la última corrida evaluada (Regla 12).
# Uso: make swe-estimate RUN_ID=qwen3-8b-final
swe-estimate:
	@if [ -n "$(RUN_ID)" ]; then \
		$(PY) swebench/estimate.py --run-id "$(RUN_ID)"; \
	else \
		$(PY) swebench/estimate.py --model qwen3-8b; \
	fi

# Inscribe una corrida en el registro histórico (Regla 13).
# Uso: make swe-register RUN_ID=qwen3-8b-n62-ctx16384 CTX=16384 NGL=99
swe-register:
	@if [ -z "$(RUN_ID)" ]; then \
		echo "Uso: make swe-register RUN_ID=<run_id> [CTX=16384] [NGL=99] [HW='RTX 3070']"; \
		exit 1; \
	fi
	$(PY) swebench/registry.py --register "$(RUN_ID)" \
		$(if $(CTX),--context $(CTX),) $(if $(NGL),--ngl $(NGL),) \
		$(if $(HW),--hardware "$(HW)",) $(if $(PROFILE),--profile $(PROFILE),) \
		$(if $(ITER),--max-iterations $(ITER),) $(if $(QUANT),--quantization $(QUANT),) \
		$(if $(SAMPLE),--sample $(SAMPLE),)
	$(PY) swebench/registry.py --doc > DOCS/REGISTRO_SWE.md
	@echo "Registro actualizado: DOCS/REGISTRO_SWE.md"

# Muestra el registro histórico y el progreso por modelo.
swe-registry:
	$(PY) swebench/registry.py --table
	@echo ""
	$(PY) swebench/registry.py --progress qwen3-8b || true

# Verifica que el sandbox aísla de verdad (solo si bubblewrap está instalado).
sandbox-check:
	@if command -v bwrap >/dev/null 2>&1; then \
		cd lai_rust && cargo test --quiet --lib sandbox ; \
		echo "sandbox: pruebas de aislamiento OK"; \
	else \
		echo "sandbox: bwrap no instalado; se omite (instala bubblewrap para probarlo)"; \
	fi

# Installation
install:
	pip install -e .

dev-install:
	pip install -e .[dev]

# Servicio de especialización por entrenamiento (Regla 30)
training-service-start:
	@mkdir -p experiments/especializacion/service
	@setsid nohup $(PY) scripts/training_service.py > experiments/especializacion/service/nohup.log 2>&1 < /dev/null & echo "servicio iniciado; estado con: make training-service-status"

training-service-stop:
	$(PY) scripts/training_service.py --stop

training-service-status:
	$(PY) scripts/training_service.py --status

training-service-once:
	$(PY) scripts/training_service.py --once

training-service-kpis:
	$(PY) scripts/unblocker.py --kpis experiments/especializacion/service

# Revision de progreso (Regla 32): tablero + roadmap + KPIs del servicio
progress-review:
	$(PY) scripts/progress_review.py

# Autoria humana (P1.13): rechaza Co-authored-by de IA en los ultimos commits
authorship-check:
	$(PY) scripts/check_commit_trailers.py --range HEAD~20..HEAD

# Anti-excusas (Regla 31): un "no se puede" sin evidencia se rechaza
unblocker-check:
	@$(PY) scripts/unblocker.py --claim "no se puede" --attempts "reintenté" | $(PY) -c "import json,sys; d=json.load(sys.stdin); assert d['verdict']=='excusa_rechazada', d; print('unblocker OK: excusa sin evidencia rechazada')"

# Gateway
gateway-build:
	cd gateway-go && go build -o gateway

# Cleanup
clean:
	rm -rf __pycache__ .pytest_cache .ruff_cache .mypy_cache .coverage htmlcov dist build *.egg-info
	find . -type d -name __pycache__ -exec rm -rf {} + 2>/dev/null || true
	find . -type f -name "*.pyc" -delete 2>/dev/null || true

# Quick smoke test
smoke:
	$(PY) lai.py status
	$(PY) lai.py tools
	$(PY) lai.py review fib.py