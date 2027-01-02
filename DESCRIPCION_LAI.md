# Descripción del proyecto LAI (Local AI Code Assistant)

## Visión y misión

**LAI** es una herramienta de línea de comandos (CLI) diseñada para **revisar, reparar y mejorar** cualquier proyecto de código fuente mediante **modelos de IA locales** (por ejemplo, Qwen3‑8B a través de llama.cpp).  

- **Objetivo principal:** Impulsar el uso de inteligencias artificiales abiertas, soberanas y sin dependencia de servicios en la nube.  
- **Principios clave:**  
  1. **Open source first** – todos los modelos, herramientas y licencias son abiertos.  
  2. **Sin claves/API keys** – el usuario no necesita cuentas externas ni tokens.  
  3. **Sin dependencia de la nube** – inferencia, almacenamiento y procesamiento se realizan en la máquina local por defecto.  
  4. **Privacidad por diseño** – código y datos del usuario permanecen en su dispositivo salvo que él decida explícitamente lo contrario.  

> **Regla 0:** Cualquier feature, arquitectura o dependencia que introduzca dependencia obligatoria de cloud, API keys, cuentas externas o software propietario será rechazada salvo aprobación explícita y documentada del operador.

## Reglas fundamentales (Resumen)

| Regla | Principio |
|-------|-----------|
| **Regla 4** | Todos los comandos que generan código (`code`, `project`, `auto`, `fix`, `review`, `serve`) **deben** usar un modelo local. |
| **Regla 5** | El código interno de LAI (`lai.py`, `gateway-go`, scripts, pruebas, documentación) puede generarse con recursos cloud o locales. |
| **Regla 14** | Minimizar tokens sin degradar la corrección: perfil derivado de la ventana real y `lai tokens` verifica el coste fijo. |
| **Regla 15** | Tests eficientes, veraces y efectivos; sin aserciones se marcan `#[ignore]` y se ejecutan con `make tests-privileged` (`scripts/check_tests.py`). |
| **Regla 18** | Antes de concluir que una técnica “no ayuda”, se debe demostrar que tuvo una oportunidad justa (regimen válido, recursos iguales, mecanismo verificado, predicción pre‑registrada y falsificación honesta). |
| **Regla 19** | Modelos locales ≤3B y bases de conocimiento verificables: LoRA/QLoRA, DeBERTa Tool RAG y flywheel local (`DOCS/MODELOS_LOCALES.md`). |
| **Regla 20** | Inferencia activa con VFE/EFE/EIG y gate T-maze en `make check` (ADR-0015). |
| **Regla 21** | Se mantiene una **scoreboard de autonomía** con **20 categorías** puntuadas de 0‑100, con evidencia real local, justificación de puntuaciones bajas y una mejora verificable. |
| **Regla 22** | Toda mejora debe demostrar avance verificable (antes/después, investigación y evidencia) en `DOCS/AVANCES.md`. |
| **Regla 23** | La contención emocional y la autonomía responsable impiden operaciones irreversibles sin evidencia, revisión, backup, rollback y auditoría. |
| **Regla 24** | El contrato del usuario es vinculante; la fidelidad al alcance y la humildad estructural son obligatorias. |
| **Regla 25** | La investigación externa debe incluir fuentes primarias verificables de Asia, Oriente Medio, África y Latinoamérica, además de Europa/EE. UU., con metadatos completos. |
| **Regla 26** | Se prioriza **modelos pequeños e inteligentes** (≤ 3 B) locales; la escalabilidad de modelo grande se hace explícita y medida, sin usar la nube. |
| **Regla 27** | El planificador de proyectos no depende de LLMs grandes; usa referencias del proyecto, preregistros, reglas y herramientas locales especializadas. |
| **Regla 28** | El razonamiento y arquitectura de los modelos de gestión se basan en DL y redes neuronales locales, con evidencia científica y métricas locales; la “magia” sin evidencia está prohibida. |
| **Regla 29** | Profesor cloud excepcional y acotado: solo propuestas/datos sintéticos, nunca código ni credenciales, verificación local obligatoria y sin dependencia operativa. |
| **Regla 30** | Si hay GPU local, servicio de especialización local-only, incremental, con KPIs, guardián congelado, promoción sin regresión y rollback. |
| **Regla 31** | Anti-excusas: diagnosticar el bloqueo, probar dos alternativas locales y una ruta de innovación antes de escalar (`scripts/unblocker.py`). |
| **Regla 32** | Revisión determinista del progreso: 26 temas y 20 notas con evidencia reciente; veredicto CUMPLE (`scripts/progress_review.py`). |
| **Regla 33** | Gobernanza git/harness y trazabilidad de campañas (`DOCS/GOBERNANZA_HARNESSES_MODELOS_2026-12-20.md`). |
| **Regla 34** | Ejecución gradual opcional y reversible; el operador decide y la capacidad solo se mide completa. |
| **Regla 35** | El umbral de calidad no puede superar la capacidad medida del ancla (`DOCS/UMBRAL_REFERENCIA_CALIDAD_2026-12-24.md`); el ancla no es oráculo ni autoriza cloud. |
| **Regla 36** | Apertura a evidencia externa con deferencia calibrada y defensa anti-inyección; los cambios de alcance requieren decisión humana. |
| **Regla 37** | Uso de modelos locales y entrenados propios para mejorar el desarrollo de LAI, con KPIs y evidencia local. |
| **Regla 38** | Mejora acumulativa: todo fallo reproducido deja una verificación permanente que falla antes y pasa después. |
| **Regla 39** | Capacidad mínima verificable: crear y editar archivos de código básicos (`hola.py`); **CUMPLE** E2E con `adapter-v15-stop` (n=2 PRELIMINAR). |

## Arquitectura y flujo de trabajo

```
┌─────────────┐     ┌─────────────────────┐     ┌─────────────────────┐
│   lai CLI   │────▶│   Gateway Go (8081) │────▶│ llama.cpp (8080)    │
│ (Rust/Py)   │     │  Circuit Breaker    │     │ FP8 KV Cache        │
│             │     │  Load Balancing     │     │ Speculative Dec.    │
└─────────────┘     │  Semantic Cache     │     │ Context Checkpt.    │
                    │  Compression        │     │ Reasoning Budget    │
                    └─────────────────────┘     └─────────────────────┘
                              │
                              ▼
                      ┌─────────────────────┐
                      │   Ollama (11434)    │
                      │   (Fallback)        │
                      └─────────────────────┘
```

- **Fase 1 – Planificación:** `lai plan generate …` crea `SPEC.md`, `PLAN.json` y `PLAN_TREE.json` usando un modelo local.  
- **Fase 2 – Descomposición semántica:** `lai plan decompose` expande nodos en sub‑tareas con validación determinista; `lai plan execute --decompose` ejecuta hojas mediante sub‑agentes acotados (presupuesto de tokens/tiempo, checkpoint/rollback).  
- **Fase 4 – Especialistas LoRA/QLoRA:** pipeline `lai specialist` para entrenar, cuantizar y validar adaptadores locales (requiere feature `ml`).  

## Comandos principales (Rust)

| Comando | Descripción breve |
|---------|-------------------|
| `chat` | Chat interactivo o de un solo prompt, con *tool calling*. |
| `code` | Genera un archivo de código con ciclos de validación (`--dry-run`, límites de tokens/tiempo). |
| `auto` | Agente autónomo (`--profile auto/full/lazy/atomic/bash/minimal`); `--verify` comprueba sintaxis y tests al terminar. |
| `project` | Genera un proyecto completo a partir de una descripción. |
| `review` / `fix` | Revisión y corrección de lint, formato, tipos, etc., usando modelo local. |
| `search` | Búsqueda de código y archivos en el proyecto. |
| `serve` | Servidor local compatible [OI] en `127.0.0.1:8082`. |
| `status` | Estado de llama.cpp, gateway y ollama. |
| `version` | Imprime la versión (`lai 0.1.0`), paridad con el Python legacy. |
| `config` | Gestiona la configuración (`get/set/list/edit`, `.lai/config.json` o `--global`). |
| `models` | Recomendaciones y presets de modelos para hardware de baja gama. |
| `repo-map` | Mapa de símbolos del repositorio. |
| `verify` | Verificación por niveles (sintaxis, lint, tipos, tests…). |
| `verify-clean` | Verifica un parche en un worktree limpio (verificador independiente). |
| `verify-external` | Verificador formal externo (Dafny, TLA+/TLC, α,β‑CROWN, Marabou, ERAN). |
| `contract` | Inspecciona un contrato ejecutable y lo divide en sub‑objetivos verificables. |
| `patch` | Refinador determinista de diffs (`refine`, `compare`). |
| `forgetting‑baseline` | Valida y congela un conjunto de control (SHA‑256 + manifiesto). |
| `forgetting‑run` | Ejecuta el conjunto contra dos modelos locales y escribe resultados por ítem. |
| `forgetting‑audit` | McNemar exacto sobre resultados por ítem (REQ‑048). |
| `tokens` | Audita el coste fijo por perfil de herramientas y sugiere el que cabe (Regla 14). |
| `diagnose` | Diagnóstico de errores o logs. |
| `repair` | Diagnóstico + reparación multi‑estrategia. |
| `baseline` | Baselines y detección de regresiones. |
| `memory` | Memoria local (semántica, episódica, de trabajo). |
| `checkpoint` | Checkpoints de la sesión actual. |
| `metrics` | Métricas del workspace y telemetría de sesión. |
| `plan` | Planificador DAG real (`generate`, `show`, `execute`, `decompose`). |
| `routing` | Routing adaptativo por evidencia observada (Fase 5). |
| `measure` | Mide tiempo, tokens y energía por clase de tarea. |
| `calibrate` | Calibra parámetros de modelo (`split_utilization`, `max_parameters_b`). |
| `bench` / `bench‑swe` | Benchmarks de capacidad y estilo SWE‑bench. |
| `swe‑estimate` | Estimación de capacidad SWE (Wilson 95 %, tamaño de muestra). |
| `modelos‑locales` | Regenera `DOCS/MODELOS_LOCALES.md` desde el registro (Regla 13). |
| `specialist` | Especialistas LoRA/QLoRA (`train`, `quantize`, `validate`, `list`, `pipeline`). |
| `init` / `doctor` | Asistente de instalación y diagnóstico; `doctor --strict` falla si el modelo no soporta *tool calling*. |
| `tui` | Interfaz de terminal (4 paneles). |
| `mcp` / `acp` | Servidor MCP (stdio o `127.0.0.1`) y servidor ACP para editores. |
| `git` | Gestión de worktrees de Git. |

## Documentación y recursos clave

- **Reglas y metarules:** `DOCUMENTACION_REGLAS.md`, `CHECKLIST_ENTREGA.md`, `opencode.json`, scripts `check_metarules.py` y `check_autonomy_scores.py`.  
- **Arquitectura:** `DOCS/ARQUITECTURA_SLM_JERARQUICA.md`, plan `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md`, cambios `DOCS/CAMBIOS_2026-12-03_SLM_JERARQUICO.md`.  
- **Scoreboard de autonomía:** `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`, verificador `scripts/check_autonomy_scores.py`.  
- **Entrenamiento y cuantización:** `DOCS/ENTRENAMIENTO_METODOLOGIA.md`, pipeline `lai specialist`.  
- **Guía rápida:** `QUICKSTART.md` (clonar, instalar Ollama, `lai init --auto`).  
- **Estado actual:** `DOCS/AVANCES.md`, `CHANGELOG.md`, `DOCS/MODELOS_LOCALES.md`, último `DOCS/REVISION_PROGRESO_*.md` y `DOCS/CAMBIOS_2027-01-01_REGLA39_HOLA_PY_E2E.md`. (`ESTADO_2026-12-09.md` es un snapshot histórico del 2026-12-09.)

## Buenas prácticas para no romper nada

1. **Usar siempre modelos locales** (Regla 4). No habilitar `--allow-remote` sin necesidad.  
2. **Ejecutar en sandbox** (`--sandbox` o `LAI_REQUIRE_SANDBOX=1`) cuando se ejecuten comandos externos.  
3. **Realizar backups y checkpoints** antes de cambios críticos; usar `checkpoint` y `forgetting‑run` para validar.  
4. **Verificar cambios con `lai verify‑clean`** y `lai verify‑external` antes de aplicar patches.  
5. **Mantener la scoreboard de autonomía** actualizada; si una categoría baja de 80, investigar la causa raíz; de 60, declarar bloqueo.  
6. **No modificar archivos críticos** sin revisión de pares o sin pasar `lai repair`/`lai fix`.  

## Flujo de trabajo recomendado (ejemplo)

```bash
# 1. Preparar el entorno
git clone https://github.com/jmbigi/lai.git
cd lai/lai_rust
cargo install --path . --locked
curl -fsSL https://ollama.com/install.sh | sh   # instalar Ollama

# 2. Inicializar LAI (crea config básico)
lai init --auto

# 3. Definir objetivo (ejemplo)
lai plan generate "añade pruebas unitarias para el módulo de autenticación"

# 4. Inspeccionar y ajustar el plan
lai plan show <id>

# 5. Descomponer y ejecutar (con verificación)
lai plan execute <id> --verify --decompose
```

## Conclusión

LAI es una plataforma **100 % local**, **open source** y **privacidad‑first** para asistir en el desarrollo de software mediante IA. Su arquitectura modular, su estricto cumplimiento de reglas de uso y su énfasis en la verificación local la hacen adecuada para equipos que requieren **confianza**, **seguridad** y **autonomía** en la generación y revisión de código.

---  
*Fuentes: README.md del repositorio oficial (actualizado 24 dic 2026) y documentación complementaria en `DOCS/`.*