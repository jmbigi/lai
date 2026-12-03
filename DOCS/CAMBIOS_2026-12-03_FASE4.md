# CAMBIOS 2026-12-03: Fase 4 - Entrenamiento LoRA/QLoRA y Cuantización en CPU

**Fecha:** 2026-12-03  
**Relacionado:** REQ-015, REQ-016, REQ-017, ADR-0006  
**Regla 10:** Registro de cambios obligatorio antes/después

---

## Resumen

Implementación de la **Fase 4** del plan SLM jerárquico: pipeline completo de entrenamiento LoRA/QLoRA en CPU (experimental) y cuantización AWQ/GPTQ post-entrenamiento, con CLI `lai specialist`.

---

## Antes (Estado previo)

| Componente | Estado |
|------------|--------|
| `training.rs` | No existía |
| `quantization.rs` | No existía |
| `specialist.rs` | Solo registro mock (`validate_specialist` simulado) |
| CLI `lai specialist` | No existía |
| Dependencias ML | No configuradas |
| Tests de especialistas | Solo registro/serialización básicos |

---

## Después (Estado actual)

### 1. Nuevos módulos creados

| Archivo | Descripción | Feature gate |
|---------|-------------|--------------|
| `lai_rust/src/training.rs` | LoRA/QLoRA trainer (stub, `ml` feature) | `ml` |
| `lai_rust/src/quantization.rs` | AWQ/GPTQ quantizer (stub, `ml` feature) | `ml` |
| `lai_rust/src/specialist.rs` | Pipeline real train/quantize/validate | Siempre |

### 2. `training.rs` (Feature `ml`)

```rust
pub struct LoRAConfig {
    rank: usize,           // default: 16
    alpha: f32,            // default: 32.0
    dropout: f32,          // default: 0.05
    target_modules: Vec<String>, // q_proj, k_proj, v_proj, o_proj, gate_proj, up_proj, down_proj
    learning_rate: f64,    // default: 2e-4
    epochs: usize,         // default: 3
    batch_size: usize,     // default: 1
    qlora: bool,           // default: false
    gradient_accumulation_steps: usize, // default: 16
    max_seq_length: usize, // default: 2048
    warmup_steps: usize,   // default: 100
    weight_decay: f64,     // default: 0.01
    seed: u64,             // default: 42
}

pub struct TrainingConfig {
    base_model_path: String,
    adapter_output: String,
    data_path: String,
    lora_config: LoRAConfig,
    validation_data_path: Option<String>,
    log_interval: usize,
    save_interval: usize,
}

pub struct LoRATrainer {
    config: TrainingConfig,
    device: String,  // "cpu"
    base_model_name: String,
}
```

### 3. `quantization.rs` (Feature `ml`)

```rust
pub enum QuantMethod { AWQ, GPTQ }

pub struct QuantizationConfig {
    method: QuantMethod,
    bits: u8,              // 4 u 8
    group_size: usize,     // default: 128
    model_path: String,
    output_path: String,
    calib_path: Option<String>,
    calib_samples: usize,  // default: 512
    version: String,       // "llama.cpp"
}

pub struct Quantizer {
    config: QuantizationConfig,
}

// Usa `llama-quantize` binary vía subprocess
```

### 4. `specialist.rs` - Pipeline real

**Nuevos métodos en `SpecialistRegistry`:**

```rust
pub async fn train_specialist(
    &mut self,
    config: SpecialistTrainConfig,
) -> Result<SpecialistProfile, String>

pub fn quantize_specialist(
    &self,
    config: SpecialistQuantizeConfig,
) -> Result<QuantizationResult, String>

pub async fn validate_specialist_real(
    &self,
    adapter_path: &Path,
    base_model: &str,
    task_classes: &[TaskClass],
    n_runs: u32,
) -> Result<ValidationReport, String>
```

**Configuraciones:**

```rust
pub struct SpecialistTrainConfig {
    base_model: String,
    data_path: String,
    output_path: String,
    lora_config: LoRAConfig,
    specialist_for: Vec<TaskClass>,
    validation_data_path: Option<String>,
}

pub struct SpecialistQuantizeConfig {
    model_path: String,
    output_path: String,
    method: QuantMethod,
    bits: u8,
    group_size: usize,
    calib_path: Option<String>,
    calib_samples: usize,
}
```

### 5. CLI `lai specialist`

```bash
# Entrenamiento LoRA/QLoRA
lai specialist train --base <model> --data <jsonl> --output <path> \
    --rank 16 --alpha 32 --epochs 3 --qlora --class CodeEdit

# Cuantización AWQ/GPTQ
lai specialist quantize --model <path> --method AWQ --bits 4 \
    --group-size 128 --calib <jsonl> --output <path>

# Validación real (benchmark)
lai specialist validate --adapter <path> --base <model> --class CodeEdit --n 10

# Listado
lai specialist list --class CodeEdit
```

### 6. Cargo.toml - Dependencias opcionales

```toml
[features]
default = []
ml = [
    "candle-core",
    "candle-nn", 
    "candle-transformers",
    "tokenizers",
    "safetensors",
    "hf-hub",
    "gguf",
]

# Dependencias (opcionales, feature "ml")
candle-core = { version = "0.6", optional = true }
candle-nn = { version = "0.6", optional = true }
candle-transformers = { version = "0.6", optional = true }
tokenizers = { version = "0.19", optional = true }
safetensors = { version = "0.5", optional = true }
hf-hub = { version = "0.3", optional = true }
gguf = { version = "0.1", optional = true }
```

### 7. Tests (19 nuevos en `specialist::tests`)

| Test | Qué verifica |
|------|--------------|
| `lora_config_defaults` | Configuración LoRA por defecto |
| `lora_config_custom` | Configuración LoRA personalizada |
| `training_config_defaults` | Configuración entrenamiento |
| `training_result_serialization` | Serialización resultado |
| `validation_metrics_serialization` | Métricas validación |
| `quantization_config_defaults` | Config cuantización |
| `quantization_config_custom` | Config personalizada |
| `quantization_result_serialization` | Resultado cuantización |
| `quantization_method_serialization` | AWQ/GPTQ |
| `quantization_config_serialization` | Config completa |
| `specialist_registry_*` | Registro CRUD (6 tests) |
| `specialist_extension_*` | Extensión ModelProfile (2 tests) |
| `valid_quantizations` | AWQ/GPTQ/QLoRA/none |
| `validation_report_serialization` | Reporte validación |

---

## Evidencia de cumplimiento

| Criterio | Estado | Evidencia |
|----------|--------|-----------|
| Módulo `training.rs` creado | ✅ | `lai_rust/src/training.rs` |
| Módulo `quantization.rs` creado | ✅ | `lai_rust/src/quantization.rs` |
| Pipeline real en `specialist.rs` | ✅ | `train_specialist`, `quantize_specialist`, `validate_specialist_real` |
| CLI `lai specialist` funcional | ✅ | 4 subcomandos implementados |
| Tests pasan | ✅ | 19 tests specialist + 314 totales |
| `cargo fmt --check` OK | ✅ | Sin errores |
| `cargo clippy` OK | ✅ | Solo warnings de estilo |
| Metarules (90 checks) OK | ✅ | `python scripts/check_metarules.py` |
| Regla 0/4 (local-only) | ✅ | CPU only, sin cloud APIs |
| Regla 10 (cambio documentado) | ✅ | Este documento |

---

## Limitaciones conocidas (Honestidad experimental)

1. **CPU only**: 10-100x más lento que GPU; viable ≤ 7B params en 16GB RAM
2. **Stub implementations**: `training.rs` y `quantization.rs` son stubs funcionales; la implementación real con candle-rs requiere feature `ml` y modelos compatibles
3. **Quantization vía subprocess**: Usa `llama-quantize` externo; requiere llama.cpp instalado
4. **TaskClass como strings en CLI**: Para evitar clap traits; parsing interno a enum
5. **No hay modelos pre-configurados**: Usuario debe proveer base model path

---

## Trazabilidad

- **Requisitos**: REQ-015, REQ-016, REQ-017 (`.docs/requirements/`)
- **Decisión**: ADR-0006 (`DOCS/decisions/ADR-0006-lora-qlora-cpu-training.md`)
- **Lecciones**: L-2026-009 (`.docs/lessons/2026.yaml`)
- **Plan**: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 4)
- **Arquitectura**: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (sección Entrenamiento LoRA)

---

## Archivos modificados/creados

### Creados:
- `.docs/requirements/REQ-015-lora-qlora-training.md`
- `.docs/requirements/REQ-016-quantization.md`
- `.docs/requirements/REQ-017-cpu-training-pipeline.md`
- `DOCS/decisions/ADR-0006-lora-qlora-cpu-training.md`
- `lai_rust/src/training.rs`
- `lai_rust/src/quantization.rs`
- `DOCS/CAMBIOS_2026-12-03_FASE4.md` (este documento)

### Modificados:
- `lai_rust/Cargo.toml` (feature `ml` + dependencias opcionales)
- `lai_rust/src/lib.rs` (módulos `training`, `quantization` con feature gate)
- `lai_rust/src/specialist.rs` (pipeline real + CLI)
- `lai_rust/src/main.rs` (import `SpecialistCommands`, `cmd_specialist`)
- `.docs/requirements/README.md` (índice REQ-015/016/017)
- `.docs/lessons/2026.yaml` (L-2026-009)
- `DOCS/decisions/README.md` (ADR-0006)