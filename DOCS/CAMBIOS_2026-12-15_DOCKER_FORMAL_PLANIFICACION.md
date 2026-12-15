# CAMBIOS_2026-12-15_DOCKER_FORMAL_PLANIFICACION

**Fecha:** 2026-12-15
**Reglas aplicables:** 0, 4, 6, 10, 12, 15, 16, 17, 18
**Estado:** implementado y probado; planificación jerárquica con smoke parcial (ver límites); checks finales en verde
**Assisted-by:** OpenCode (DeepSeek V4.1 Flash Fast); revisión y verificación humana pendiente

---

## Objetivo

Cerrar brechas reales que la auditoría dejó por debajo de 80 sin usar nube ni
inflar notas:

1. **Sandbox en Windows**: sustituir el backend placeholder por aislamiento real
   con Docker Desktop, sin romper el toolchain del host.
2. **Verificación formal**: instalar y validar localmente Dafny, TLC, Z3 y cvc5,
   y añadir adaptadores SMT (`z3`, `cvc5`) con resolución de binarios en
   `~/.lai/tools`.
3. **Planificación jerárquica**: hacer que `lai auto --structured-planning`
   ejecute de verdad el árbol generado (subagentes por hoja), en vez de
   ignorarlo y recorrer el DAG plano.

---

## Antes (brechas medidas)

| Área | Estado previo |
|---|---|
| Sandbox Windows | `sandbox_crossplatform`/`sandbox.rs` no ofrecía aislamiento real en Windows; el modo opcional no ejecutaba contenedor. |
| Verificación formal | `external_verifiers` solo tenía Dafny/TLC/Crown/Marabou/ERAN; no había adaptadores Z3/cvc5 y los binarios no estaban instalados. TLC se invocaba con `-tool tlc`, argumento incorrecto para `tla2tools.jar`. |
| Planificación | `execute_structured_plan` recibía `_hierarchy` y lo ignoraba; usaba `execute_plan_steps`. Además `execute_tree` devolvía el nodo raíz/fases (marcados `Leaf` pero con hijos) como hojas ejecutables, fallaba en `root`, no acumulaba historial de mensajes en el subagente, no parseaba tool-calls JSON planos de modelos pequeños y contaba las llamadas de análisis contra el presupuesto global. |
| Inferencia activa | `tool_rag::select_tools` usa constantes estáticas; no es EIG exacto. Se mantiene como límite honesto. |

---

## Después (implementado)

### 1. Sandbox real en Windows con Docker Desktop (`sandbox.rs`)

- `run_preflight()` en no-Unix comprueba daemon (`docker info`) e imagen
  (`docker image inspect`), con mensajes accionables.
- `build_docker_command` ejecuta con:
  `--rm --init --network none|bridge --cap-drop ALL --security-opt no-new-privileges`
  `--pids-limit 256 --memory 2g --read-only --tmpfs /tmp:rw,nosuid,size=256m`
  y monta solo el workspace en `/workspace` (más binds explícitos en solo
  lectura). El prefijo Windows `\\?\` se elimina para que `-v` funcione.
- Imagen configurable con `LAI_SANDBOX_IMAGE` (por defecto `python:3.12-alpine`).
- El backend es opt-in (`LAI_SANDBOX_DOCKER=1`) o se activa cuando el sandbox es
  obligatorio (`--sandbox` / `LAI_REQUIRE_SANDBOX=1`), para no romper proyectos
  Rust/Node que necesitan el toolchain del host.
- Evidencia: 12 tests de `sandbox::tests` pasan, incluidos los live gateados con
  `LAI_DOCKER_SANDBOX_TEST=1`; prueba directa con Docker Desktop 4.100.1 /
  server 29.9.3 escribiendo archivo y ejecutando Python dentro del contenedor.

**Referencias (Regla 17):**
- Docker Engine security: <https://docs.docker.com/engine/security/>
- `docker run` CLI reference: <https://docs.docker.com/reference/cli/docker/container/run/>

### 2. Verificación formal local (`external_verifiers.rs`)

- Resolución de binarios: `LAI_<NAME>_BIN`, `PATH` y `~/.lai/tools` (o
  `LAI_TOOLS_DIR`). TLC usa `java -jar tla2tools.jar` y `LAI_TLC_JAR`.
- Nuevos adaptadores `z3` y `cvc5` para SMT-LIB 2:
  - `z3 -smt2 <archivo>`
  - `cvc5 --lang=smt2 <archivo>`
  - Parseo del último veredicto: `unsat` = Safe (sin contraejemplo),
    `sat` = Unsafe (contraejemplo), `unknown` = Unknown.
- Herramientas instaladas y verificadas en `~/.lai/tools`:
  Dafny 4.11.0, tla2tools.jar 1.8.0, Z3 5.5.0, cvc5 1.5.0 (Java 21 presente).
- Evidencia live con `lai verify-external`:
  - Dafny: `good.dfy` SAFE/exit 0; `bad.dfy` UNSAFE/exit 2.
  - TLC: `Good.tla` SAFE/exit 0; `Bad.tla` UNSAFE/exit 2.
  - Z3 y cvc5: SMT válido SAFE/exit 0; `x > 0 ∧ ¬(x > 1)` UNSAFE/exit 2.
- 14 tests de `external_verifiers` pasan.

**Referencias (Regla 17):**
- Dafny: <https://dafny.org/> y <https://github.com/dafny-lang/dafny/releases>
- TLA+ / TLC: <https://lamport.azurewebsites.net/tla/tla.html> y
  <https://github.com/tlaplus/tlaplus/releases>
- Z3: <https://github.com/Z3Prover/z3> y
  <https://microsoft.github.io/z3guide/docs/theories/Satisfiability/>
- cvc5: <https://cvc5.github.io/> y
  <https://github.com/cvc5/cvc5/releases>

### 3. Planificación jerárquica conectada a `auto` (`commands.rs`, `subagent_executor.rs`)

- `execute_structured_plan` usa el `Hierarchy` generado y llama a
  `hierarchy.execute_tree(...)` con `ModelRegistry` y `RoutingPolicy`
  reconstruidos. `LAI_HIERARCHICAL_AUTO=0` vuelve al recorrido secuencial;
  si el árbol falla, se reintenta con `execute_plan_steps` y, si el plan
  estructurado falla, sigue el fallback clásico ya existente.
- `--structured-planning` explícito ya no es descartado silenciosamente por el
  Atomizer en tareas atómicas.
- Correcciones reales de ejecución jerárquica:
  - `collect_leaves_recursive` ignora contenedores con hijos (raíz/fases).
  - El subagente acumula historial `assistant` + `tool`, normaliza tool-calls
    JSON planos a `ToolCall` y da nudges acotados si responde solo prosa.
  - Herramientas por clase de tarea: hojas de edición reciben `write_file`,
    `edit`, `replace_lines`, `apply_patch`, `run_command`, `run_python`; las de
    análisis solo lectura.
  - Presupuesto por hoja (`max_iterations`) y total del árbol
    (`max_iterations × hojas`), evitando que dos hojas de análisis agoten el
    turno de la hoja de código.
  - Fallos de herramienta se devuelven al modelo para corregir; hojas de
    análisis se cierran explícitamente si agotan intentos; hojas de acción
    fallan con rollback.
  - Verificación por paso desactivada en hojas del árbol (el scope por defecto
    ejecutaba tests tras el primer archivo); la puerta final de tests de
    `execute_structured_plan` sigue siendo obligatoria. Se corrigió además el
    chequeo que tomaba `Ok(report)` como éxito aunque el veredicto fuera
    `Blocked`/`Failed`.
- Evidencia: 12 tests de `subagent_executor` pasan (incluye presupuesto por
  hojas, tool-calls JSON planos y guardas de hojas). Los smoke live con
  `qwen2.5-coder:3b` en CPU avanzaron desde fallar en `root`/prosa hasta
  ejecutar hojas de análisis y llegar a la hoja de acción; el último intento
  quedó bloqueado por timeout de 600 s del modelo local en CPU y cayó al
  fallback clásico, que creó archivos y ejecutó tests. **No se declara todavía
  un camino jerárquico exitoso de extremo a extremo**; queda como validación
  pendiente con un modelo más rápido o más tiempo.

**Referencias (Regla 17):**
- Plan-and-Solve prompting (descomposición explícita): arXiv:2305.04091
- ReCAP (re-planificación acotada): arXiv:2510.23822
- SWE-agent (interfaz agente-computadora y feedback de herramientas):
  arXiv:2405.15793
- Aider lint/test loop (feedback de tests tras editar):
  <https://aider.chat/docs/usage/lint-test.html>

---

## Límites que NO se suben por decreto

| Capacidad | Nota honesta | Motivo / evidencia |
|---|---|---|
| Calidad SWE-bench | 25 | Mejor medición local: qwen3-8b 8/62 = 12.9 % IC 95 % [6.7–23.4]; qwen3:1.7b 1/30 = 3.3 % PRELIMINAR. Sin modelo mayor ni campaña nueva medida no se infla. |
| Especialistas LoRA | 45 | Adaptador medido en heldout: 0/36 vs base 0/36; sin ganancia reproducida. |
| Verificación formal | 80 | Dafny/TLC/Z3/cvc5 instalados y validados; Crown/Marabou/ERAN siguen ausentes. |
| Planificación jerárquica | 70 | Cableada, con bugs críticos corregidos y tests; smoke e2e aún no completado por timeout de CPU. |
| Memoria entre sesiones | 45 | Cableada; sin mejora medida en experimento controlado. |
| Inferencia activa | 35 | EIG exacto existe en `active_inference` y `repair_router`, pero `tool_rag` sigue usando constantes estáticas. |
| Sandbox | 80 | Docker real y probado en Windows; sigue siendo opt-in y depende de Docker Desktop. |
| Edición / harness / auto | 78 / 75 / 78 | Sin mejora medida suficiente en esta ronda; no se cambia la nota. |

---

## Verificación ejecutada

- `cargo fmt --check`: pasa.
- `cargo clippy --all-targets -- -D warnings`: sin diagnósticos.
- `cargo test --lib`: **728 passed, 0 failed, 11 ignored**.
- `python scripts/check_metarules.py`: OK (110 comprobaciones).
- `python scripts/check_docs_index.py`: OK (193 docs, 71 módulos, 239 enlaces).
- `python scripts/check_docs_stats.py`: OK (41 subcomandos, 27 herramientas).
- `python scripts/check_tests.py`: OK (sin tests vacíos ni skips silenciosos).
- Evidencia live de verificación formal y sandbox descrita arriba.
- Los dos tests live de Docker quedan `#[ignore]` para no simular ejecución:
  se ejecutaron aparte con `LAI_DOCKER_SANDBOX_TEST=1` y Docker activo (12
  tests de `sandbox` en verde).
