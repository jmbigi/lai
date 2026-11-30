# Cambios 2026-11-30: init_wizard recomendación inteligente de modelos

## Resumen
El wizard `lai init` ahora detecta hardware y recomienda modelos basándose en VRAM real, RAM, CPU (cores, GHz, SIMD), y caso de uso.

## Antes
- Lista estática de modelos (qwen3-coder:480b, 30b, 14b, 7b, 1.5b, etc.)
- Ordenamiento simple por "fit" de VRAM
- No consideraba CPU tier, SIMD, ni caso de uso
- Modelo por defecto: qwen3-8b (no optimizado para coding)

## Después
### Detección de hardware mejorada
- **GPU VRAM**: `nvidia-smi`, `rocm-smi`, `system_profiler` (macOS)
- **RAM total**: `sysinfo`
- **CPU**: cores, GHz, modelo, SIMD (AVX2, AVX512, NEON)
- **CPU Tier**: Low (< 2.5GHz, < 4 cores, no SIMD) / Medium (2.5-3.5GHz, 4-8 cores, SIMD) / High (> 3.5GHz, 8+ cores, SIMD)
- **Ollama**: detección de versión instalada

### Modelo recomendado por defecto: `qwen2.5-coder:7b-q4`
- **Evidencia**: 63% pass@1 en HumanEval, 245s en CPU, cabe en 8GB RAM
- **Cuantización**: Q4_K_M (balance óptimo calidad/tamaño)
- **CPU tier**: Medium
- **Use case**: CodingAssistant

### Lista completa de modelos con metadata
| Modelo | VRAM | Tier | Use Case | Notas |
|--------|------|------|----------|-------|
| qwen3:1.5b-q4 | 1.5GB | Low | ChatOnly | Solo chat, sin tool calling |
| qwen2.5-coder:1.5b-q4 | 1.5GB | Low | CodingAssistant | Mínimo viable |
| **qwen2.5-coder:7b-q4** ⭐ | **5.5GB** | **Medium** | **CodingAssistant** | **DEFAULT** |
| qwen2.5-coder:7b-q8 | 8GB | Medium | CodingAssistant | Mayor calidad si 16GB+ RAM |
| qwen2.5-coder:14b-q4 | 11GB | Medium | HeavyCoding | Refactoring complejo |
| deepseek-coder-v2:16b-q4 | 12GB | High | HeavyCoding | Arquitectura |
| qwen2.5-coder:32b-q4 | 22GB | High | HeavyCoding | Nivel GPT-4 coding |
| qwen3-coder:30b (MoE) | 24GB | High | FullAgent | 3.3B active/token |
| qwen3-coder:480b (MoE) | 48GB | High | FullAgent | 35B active/token |
| gemma-2-27b-q4 | 18GB | High | FullAgent | Reasoning + coding |

### Algoritmo de scoring
1. **VRAM fit** (0-40 pts): fits 70% → 40, fits 90% → 25, fits 100% → 10
2. **CPU tier match** (0-30 pts): exact → 30, adjacent → 15
3. **Use case relevance** (0-20 pts): CodingAssistant → 20, HeavyCoding → 15, FullAgent → 10, ChatOnly → 5
4. **MoE bonus** (0-10 pts): si MoE y VRAM ≥ 24GB
5. **Qwen coder family** (0-10 pts): preferencia empírica

### UI mejorada
- Marcador `✓`/`⚠` si cabe en VRAM
- Etiqueta `[MoE]` para Mixture of Experts
- Tier/UseCase/Size visible: `MED/CODE ~4.4GB`
- Info hardware en panel inferior

## Archivos modificados
- `lai_rust/src/init_wizard.rs` — `HardwareInfo`, `ModelRecommendation`, `CpuPerfTier`, `ModelUseCase`, `detect_cpu_features()`, `determine_cpu_tier()`, `score_model()`, `generate_recommendations()`, `render_model_selection_static()`

## Tests
- 271 tests Rust pass
- 118 tests Python pass

## Regla 10
Documentado antes/después. Trazabilidad en commit `a7316f6`.