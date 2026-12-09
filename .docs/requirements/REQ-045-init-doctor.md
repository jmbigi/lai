---
id: REQ-045
titulo: Asistente de configuración y diagnóstico de instalación
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-045: Asistente de configuración y diagnóstico de instalación

## Descripción
Los comandos `lai init` (wizard interactivo) y `lai doctor` (diagnóstico) configuran el entorno local (hardware, modelo, servicios) y validan la instalación.

## Criterios de aceptación (MoSCoW)

### Must Have
- `init` interactivo: detectar CPU/GPU/RAM, recomendar modelo (Qwen3-8B, Llama3-8B, Gemma2-9B), descargar via Ollama/llama.cpp, generar `lai_models.json` y `.env`
- `init --auto`: no interactivo, usar recomendado
- `init --no-ollama`: solo llama.cpp
- `init --reset`: limpiar config y empezar de cero
- `init` escribe `~/.config/lai/config.yaml` con `model` y `base_url`, y el CLI
  los aplica por defecto cuando no se pasan `--model`/`--base-url`
  (`init_wizard::load_config_defaults` + `ValueSource::CommandLine` en `main`)
- Los tags de modelo recomendados deben existir en el registro real de Ollama
  (verificados contra `registry.ollama.ai`); la RAM debe convertirse de bytes a
  MB con `bytes_to_mb`
- `doctor`: verificar instalación completa
  - Rust toolchain, cargo, cargo-audit
  - Go toolchain (gateway)
  - llama.cpp server binary + versión
  - Ollama + modelos instalados
  - Puertos 8080/8081/11434 libres
  - Conectividad loopback
  - Permisos bubblewrap (si `LAI_REQUIRE_SANDBOX`)
- Output: checklist PASS/FAIL/WARN con acciones correctivas

### Should Have
- Detección automática de GPU (NVIDIA/AMD/Apple Metal) y capas `-ngl` óptimas
- Test de inferencia rápido (1 token) para validar pipeline completo
- Generación de `scripts/start-services.sh` personalizado

### Could Have
- Migración de config legacy (Python CLI)
- Validación de modelos descargados (checksum, arquitectura)

### Won't Have
- Instalación de dependencias del sistema (sudo/apt/brew) - requiere confirmación humana

## Referencias de implementación
- `lai_rust/src/init_wizard.rs` - `cmd_init()`, `cmd_doctor()`, detección hardware
- `lai_rust/src/services.rs` - `ServiceManager::check_all()`
- `lai_rust/src/commands.rs` - `cmd_init()`, `cmd_doctor()`

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Punto de entrada para nuevos usuarios. Garantiza soberanía local (Regla 0) desde el primer uso.