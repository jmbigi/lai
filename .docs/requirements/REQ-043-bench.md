---
id: REQ-043
titulo: Framework de benchmarks de capacidad
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-043: Framework de benchmarks de capacidad

## Descripción
El comando `lai bench` ejecuta benchmarks estandarizados para medir capacidades del sistema (latencia, throughput, calidad, corrección) con criterios de éxito configurables.

## Criterios de aceptación (MoSCoW)

### Must Have
- `bench all`: ejecutar suite completa de benchmarks estándar
- Benchmarks incluidos: latencia LLM, throughput tool calling, calidad código generado, corrección tests, uso memoria, tiempo build
- Configuración: iteraciones, formato salida (json/csv/markdown/html), criterios de éxito (thresholds)
- `bench run <name>`: ejecutar benchmark individual
- `bench compare <file>`: comparar contra resultado anterior (regresión/progreso)
- Contratos: `BenchmarkResult` con status, métricas, evidencia, timestamp

### Should Have
- Benchmarks específicos por dominio: Rust, Python, SQL, bash
- Suite SWE-bench style: `lai bench-swe` (REQ-044)
- Perfilado de recursos (CPU, memoria, GPU si aplica)
- Reportes HTML interactivos

### Could Have
- Integración continua: fallar CI si benchmark regreda
- Comparación cross-model (Qwen vs Llama vs Gemma)

### Won't Have
- Benchmarks de servicios cloud (solo local por Regla 0)

## Referencias de implementación
- `lai_rust/src/benchmark/` - framework, contracts, standard_benchmarks
- `lai_rust/src/commands.rs` - `cmd_bench()`
- `lai_rust/src/estimate.rs` - Wilson CI, rule of three (Regla 12)

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Base para mediciones honestas (Reglas 6, 7, 11, 12). `lai bench-swe` para SWE-bench Verified.