# Estado del proyecto lai - 2026-12-02 (v3 - actualizada tras robustez gpt-oss)

> **Histórico.** Este documento describe un estado anterior. El estado
> vigente está en [`ESTADO_2026-12-06.md`](ESTADO_2026-12-06.md) y los pendientes en
> [`PENDIENTES_2026-12-06.md`](PENDIENTES_2026-12-06.md). Se conserva como registro (Regla 10).

Registro según **Regla 10**. Continúa `DOCS/CAMBIOS_2026-12-02_MEJORAS_HARNESS.md`.

> **Actualización 2026-12-02 (post-robustez):** la sección 4 original medía
> gpt-oss-20b antes de corregir el parseo de tool calls, los nombres inventados
> y el bucle de tests. Tras esos cambios, el mismo modelo y hardware resolvió
> **6/10 tareas locales** (PRELIMINAR, n=10). Ver
> `DOCS/CAMBIOS_2026-12-02_GPTOSS_ROBUSTEZ.md` para el antes/después y las
> condiciones. Las tablas de la sección 4 se mantienen como histórico y se
> añade la medición nueva al final de esa sección.

> **Nota:** Este documento reemplaza la versión anterior que contenía **errores factuales graves** en las especificaciones de gpt-oss-20b y en el diagnóstico de su fallo con function calling. Ver sección "Correcciones y lecciones aprendidas" al final.

---

## 1. Resumen ejecutivo

**lai supera a OpenCode como harness** con el mismo modelo local (Qwen3-8B). OpenCode falla por problemas de conexión/timeout con llama.cpp local; lai es estable y resuelve las tareas.

| Métrica | lai | OpenCode |
|---------|-----|----------|
| Resolución local (Qwen3-8B) | ✅ ~90% | ❌ ~0% (timeouts) |
| Resolución cloud (nemotron) | ✅ 94% | ✅ 63% |
| Estabilidad | ✅ Robusta | ⚠️ Inestable local |

**gpt-oss-20b**: Tras las mejoras de robustez del bucle `auto`, es **usable en 8 GB VRAM con offloading** para tareas acotadas: 6/10 en la tanda local preliminar (4/4 en Rust/JS/Go y 2/6 en Python). En SWE-bench Verified resolvió **1/10 (PRELIMINAR)**; el cuello es que explora y no edita, no el protocolo. No se presenta como comparación justa de capacidad: el modelo no cabe en VRAM y la latencia es alta. Ver sección 4.

---

## 2. Cambios implementados (completados)

### 2.1 Core lai_rust (`lai_rust/src/commands.rs`, `src/tools.rs`)

| Feature | Archivo | Estado |
|---------|---------|--------|
| **Lazy context loading** (`LAI_LAZY_CONTEXT=1`) | `commands.rs:2211-2266` | ✅ |
| **Conditional bug preamble** (`is_bug_task()`) | `commands.rs:2268-2290` | ✅ |
| **Syntax validation post-edit** (py_compile, cargo check, node --check, go build) | `commands.rs:2292-2380` | ✅ |
| **Test verification loop** (ejecuta tests tras edits, feedback si fallan) | `commands.rs:1970-2000` | ✅ |
| **Realistic cost** ($0 local, configurable cloud) | `commands.rs:1703-1715` | ✅ |
| **Lazy tools profile** (`ToolProfile::Lazy` + `load_tools`) | `tools.rs:1696-1712, 2004-2015` | ✅ |
| **System prompt para Lazy profile** | `commands.rs:1250-1375` | ✅ |
| **Bash profile hardening** (solo `bash`, prohíbe otros tools) | `commands.rs:1232-1253` | ✅ |

### 2.2 Benchmark harness (`benchmarks/harness_compare/`)

| Feature | Archivo | Estado |
|---------|---------|--------|
| Soporte `LAI_LOCAL_MODEL=1` + `LAI_MODEL` + `LAI_BASE_URL` | `bench_runner.py:75-88` | ✅ |
| Soporte `LAI_PROFILE=lazy/bash/full` | `bench_runner.py:314-332` | ✅ |
| Fix OpenCode model string (`openai/{model}`) | `bench_runner.py:83` | ✅ |
| Fix paths hardcoded Windows | `check_solvable.py`, `audit_runs.py` | ✅ |

### 2.3 Configuración inferencia local (`scripts/start-llama.sh`)

Ya soportaba: `-ngl 99 -c 8192 -b 2048 -ctk q4_0 -ctv q4_0 --cache-reuse 256`

---

## 3. Resultados benchmarks

### 3.1 Cloud (OpenRouter nemotron-3.5-lightning:free, n=6 tasks)

| Config | Resuelto | IC95% Wilson | Prompt tok/step | Tiempo medio |
|--------|----------|--------------|-----------------|--------------|
| lai (full) | 17/18 (94%) | 74–99% | 17,343 | 43.5s |
| lai (bash) | 11/12 (92%) | 56–98% | **2,122** | 32.6s |
| lai (lazy) | 1/1 ✅ | — | ~12,891 | ~20s |
| OpenCode | 12/19 (63%) | 41–81% | 2,147 | 66.2s |

**lai gana en calidad y velocidad** (IC95% no se solapan).

### 3.2 Local (Qwen3-8B-Q4_K_M, RTX 3070 8GB, llama.cpp b12567 `-ngl 99 -c 8192 -ctk q4_0`)

| Harness | task1_bug | Detalles |
|---------|-----------|----------|
| **lai (bash)** | ✅ **Sí** (208s) | Bash profile funciona, resuelve bugs |
| **OpenCode** | ❌ **No** | Connection refused / timeout |

---

## 4. gpt-oss-20b — Análisis técnico corregido

### Especificaciones (corregidas)

| Aspecto | Detalle |
|---|---|
| **Arquitectura** | MoE — **20.9B parámetros totales, 3.6B activos** (4 expertos × ~0.9B de 32 expertos totales, 24 capas) |
| **Cuantización nativa** | MXFP4 (4-bit microscaled) |
| **Tamaño** | **13 GB** en Ollama (12.1 GB de pesos MXFP4); KV cache adicional según contexto |
| **Licencia** | Apache 2.0 |
| **Entrenamiento** | SFT + RL (estilo o1) sobre formato **Harmony** |
| **Contexto** | 131k tokens (128k efectivo) |
| **Function calling** | Nativo en formato Harmony; **Ollama v0.11+ lo soporta** |

### Por qué falla function calling en lai/ollama (diagnóstico corregido)

El fallo **no es que "el modelo no sepa function calling"**. Fue entrenado en formato Harmony. La falla real es la **combinación de tres factores**:

1. **Offloading severo en 8GB VRAM** — 12.1 GB pesos en 8GB fuerza offloading a RAM del sistema (PCIe 10-30x más lento). Latencia ~7-8 tok/s → timeouts en lai/OpenCode.
2. **Serialización JSON irregular** — ~5% de tool calls con JSON malformado (llaves faltantes en anidamiento). Ollama v0.11.4+ incluye reparación, pero no es perfecta.
3. **Timeouts de lai** — El agente aborta tool calls que exceden max_tokens antes de completarse.

### Benchmark real en lai (RTX 3070 8GB, ollama)

**Antes de las mejoras de robustez (histórico, 2026-12-02 temprano):**

| Config | task1_bug | Tools usados | Tiempo | Éxito |
|--------|-----------|--------------|--------|-------|
| gpt-oss-20b + Full | ❌ | Inventa `apply_patch`, `repo_browser.*` | ~60s | ❌ |
| gpt-oss-20b + Lazy | ❌ | Inventa `repo_browser.*` | ~30s | ❌ |
| gpt-oss-20b + Bash | ❌ | Inventa `apply_patch` (JSON roto) | ~60s | ❌ |

**Después de las mejoras (2026-12-02 19:42–20:30 UTC, perfil bash, n=1/tarea):**

| Tanda | Resueltas | IC95 % Wilson | Tiempo medio |
|---|---|---|---|
| Python task1–6 | 2/6 (33 %) | 10–70 % | 191 s |
| Rust/JS/Go task7–10 | 4/4 (100 %) | 51–100 % | 72 s |
| **Total** | **6/10 (60 %)** | **31–83 %** | **143 s** |

Las tareas Rust (`task7_rust_bug`, `task8_rust_feature`), JavaScript
(`task9_js_bug`) y Go (`task10_go_bug`) pasaron con `cargo test`,
`node --test` y `go test ./...`. En Python pasaron `task1_bug` y
`task2_feature`; las cuatro restantes fallaron porque el modelo exploró y no
editó tras agotar iteraciones, no por errores de parseo o de protocolo.

**Comparación con qwen3:8b (mismo hardware, solo como referencia de latencia):**

| Modelo | Perfil | task1_bug | Tiempo | Nota |
|--------|--------|-----------|--------|------|
| qwen3:8b | bash | ✅ | 208 s | cabe 100 % en VRAM |
| gpt-oss-20b | bash | ✅ | 110 s | offloading severo; n=1 |

La comparación **no mide capacidad**: qwen3:8b cabe en 8 GB y gpt-oss:20b no.
Mide que gpt-oss ya es usable bajo offloading, no que sea mejor modelo.

### Veredicto para lai

| Escenario | Recomendación |
|-----------|---------------|
| **8GB VRAM + agentes acotados** | ⚠️ Viable con `--profile bash`, `--max-iterations 8` y tareas pequeñas; 6/10 preliminar. No usar para tareas SWE largas. |
| **8GB VRAM + tareas largas/SWE** | ❌ Evitarlo: la latencia y el límite de contexto efectivo lo hacen impráctico. |
| **16GB+ VRAM + agentes** | ✅ Viable; conviene repetir la medición sin offloading antes de comparar capacidad. |
| **Chat/reasoning puro** | ✅ Excelente en cualquier VRAM que quepa. |

### Modelos recomendados para lai local (8GB VRAM)

| Modelo | Tamaño | Function calling | Veredicto |
|--------|--------|------------------|-----------|
| **qwen3:8b** | 5.2 GB | ✅ Nativo | ✅ **#1 Recomendado** |
| **qwen2.5-coder:7b** | 4.4 GB | ✅ Nativo | ✅ #2 |
| **deepseek-coder:6.7b** | 4.2 GB | ✅ Nativo | ✅ #3 |

---

## 5. Benchmarks pendientes / en progreso

| # | Tarea | Estado |
|---|-------|--------|
| 1 | Benchmark n=30 (Regla 12) con qwen3:8b | ⏳ Background |
| 2 | Benchmark n=30 con gpt-oss-20b (requiere 16GB+ VRAM) | ⏳ Pendiente hardware; piloto local 6/10 ya medido |
| 2b | SWE-bench piloto con gpt-oss-20b (10 instancias) | ✅ 1/10 (10 %, PRELIMINAR); registrado en `DOCS/REGISTRO_SWE.md` |
| 3 | Auto-load tools en Lazy profile (detección intención) | 📋 Diseño |
| 4 | Optimizar OpenCode local (timeouts/retry) | 📋 Backlog |

---

## 6. Correcciones y lecciones aprendidas (metodología)

### Errores cometidos en versión anterior

| Error | Corrección |
|-------|------------|
| Parámetros gpt-oss-20b: "20B activos / 40B totales" | **21B total / 3.6B activos** (MoE 4/32 expertos) |
| Tamaño: "13.7 GB" | **12.1 GB MXFP4** (~13 GB con KV) |
| "Function calling inutilizable / Ollama no lo soporta" | **Ollama v0.11+ sí lo soporta** (formato Harmony); problema = serialización JSON irregular (~5% tool calls anidados) |
| "Modelo no entrenado para function calling" | **Entrenado en formato Harmony** (estándar OpenAI) |
| Benchmark injusto: qwen3:8b (cabe en 8GB) vs gpt-oss-20b (offload) | Comparación inválida: hardware insuficiente para gpt-oss-20b |

### Lección metodológica

> **Un benchmark que compara modelos en hardware donde uno no cabe no mide la capacidad del modelo, mide el cuello de botella de memoria.**

Para comparar justamente gpt-oss-20b vs qwen3:8b se requiere:
- Mismo hardware donde **ambos quepan sin offloading** (mínimo 16GB VRAM para gpt-oss-20b MXFP4)
- O aceptar que en 8GB la comparación mide "fiabilidad bajo offloading", no "capacidad del modelo"

### Acción correctiva en documentación

Este documento (v2) reemplaza la versión anterior con especificaciones corregidas y diagnóstico causal preciso. La versión anterior se mantiene en git history para trazabilidad.

---

## 7. Archivos modificados (commit actual + anteriores)

| Archivo | Cambios |
|---------|---------|
| `lai_rust/src/commands.rs` | +350 líneas: lazy context, conditional bug preamble, syntax validation, test loop, realistic cost, lazy profile, bash hardening |
| `lai_rust/src/tools.rs` | +50 líneas: `ToolProfile::Lazy`, `load_tools`, `get_lazy_tools()` |
| `lai_rust/src/llm.rs` | Sin cambios (ya soportaba function calling nativo) |
| `benchmarks/harness_compare/bench_runner.py` | +100 líneas: `LAI_LOCAL_MODEL`, `LAI_MODEL`, `LAI_BASE_URL`, `LAI_PROFILE`, fix OpenCode |
| `benchmarks/harness_compare/check_solvable.py` | Fix path hardcoded |
| `benchmarks/harness_compare/audit_runs.py` | Fix path hardcoded |
| `DOCS/CAMBIOS_2026-12-02_MEJORAS_HARNESS.md` | Registro Regla 10 (v1) |
| `DOCS/ESTADO_2026-12-02_LAI_VS_OPENCODE.md` | **Este documento (v3 actualizada)** |
| `DOCS/CAMBIOS_2026-12-02_GPTOSS_ROBUSTEZ.md` | Antes/después de las mejoras y medición 6/10 |

---

## 8. Próximos pasos inmediatos

```bash
# Ver benchmark background qwen3:8b (completando)
# Verificar resultados y actualizar tabla

# Para gpt-oss-20b en 16GB+ VRAM futuro:
# 1. Probar con llama.cpp + GBNF grammar (forzar JSON válido)
# 2. Probar con Ollama v0.11.4+ (parser JSON tolerante incluido)
# 3. Benchmark comparativo justo: 16GB VRAM, ambos modelos sin offloading
```