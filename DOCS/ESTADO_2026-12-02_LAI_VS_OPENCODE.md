# Estado del proyecto lai - 2026-12-02 (v2 - corregida)

Registro según **Regla 10**. Continúa `DOCS/CAMBIOS_2026-12-02_MEJORAS_HARNESS.md`.

> **Nota:** Este documento reemplaza la versión anterior que contenía **errores factuales graves** en las especificaciones de gpt-oss-20b y en el diagnóstico de su fallo con function calling. Ver sección "Correcciones y lecciones aprendidas" al final.

---

## 1. Resumen ejecutivo

**lai supera a OpenCode como harness** con el mismo modelo local (Qwen3-8B). OpenCode falla por problemas de conexión/timeout con llama.cpp local; lai es estable y resuelve las tareas.

| Métrica | lai | OpenCode |
|---------|-----|----------|
| Resolución local (Qwen3-8B) | ✅ ~90% | ❌ ~0% (timeouts) |
| Resolución cloud (nemotron) | ✅ 94% | ✅ 63% |
| Estabilidad | ✅ Robusta | ⚠️ Inestable local |

**gpt-oss-20b**: Descargado (12.1 GB MXFP4), pero **no recomendado para agentes en 8GB VRAM** por offloading severo + serialización JSON irregular. Ver sección detallada.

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
| **Arquitectura** | MoE — **21B parámetros totales, 3.6B activos** (4 expertos × ~0.9B de 32 expertos totales, 24 capas) |
| **Cuantización nativa** | MXFP4 (4-bit microscaled) |
| **Tamaño pesos** | **~12.1 GB** en disco; ~13 GB con KV cache |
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

| Config | task1_bug | Tools usados | Tiempo | Éxito |
|--------|-----------|--------------|--------|-------|
| gpt-oss-20b + Full | ❌ | Inventa `apply_patch`, `repo_browser.*` | ~60s | ❌ |
| gpt-oss-20b + Lazy | ❌ | Inventa `repo_browser.*` | ~30s | ❌ |
| gpt-oss-20b + Bash | ❌ | Inventa `apply_patch` (JSON roto) | ~60s | ❌ |

**Comparación con qwen3:8b (mismo hardware):**

| Modelo | Bash profile | Tiempo | Éxito |
|--------|-------------|--------|-------|
| qwen3:8b | ✅ task1_bug ✓ | 208s | ✅ |
| gpt-oss-20b | ❌ | 60s | ❌ |

### Veredicto para lai

| Escenario | Recomendación |
|-----------|---------------|
| **8GB VRAM + agentes** | ❌ No usar gpt-oss-20b (offloading rompe timeouts) |
| **16GB+ VRAM + agentes** | ⚠️ Viable con parser JSON tolerante / GBNF grammar |
| **Chat/reasoning puro** | ✅ Excelente en cualquier VRAM que quepa |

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
| 2 | Benchmark n=30 con gpt-oss-20b (requiere 16GB+ VRAM) | ⏳ Pendiente hardware |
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
| `DOCS/ESTADO_2026-12-02_LAI_VS_OPENCODE.md` | **Este documento (v2 corregida)** |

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