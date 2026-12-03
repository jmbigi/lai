---
id: REQ-044
titulo: Benchmark SWE-bench Verified local
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-044: Benchmark SWE-bench Verified local

## Descripción
El comando `lai bench-swe` ejecuta el benchmark SWE-bench Verified (500 instancias) contra modelos locales, midiendo tasa de resolución con intervalos de confianza Wilson 95% (Regla 12).

## Criterios de aceptación (MoSCoW)

### Must Have
- Descargar dataset SWE-bench Verified (500 instancias) localmente
- Ejecutar contra modelo local (llama.cpp/Ollama) via gateway
- Métricas: resolved/total, Wilson 95% CI, sample size, run context
- Modo `--quick`: solo subset fácil (ej. 10 instancias) para iteración rápida
- Modo `--compare`: comparar contra run anterior
- Registro en `swebench/data/registry.jsonl` (Regla 13)
- Generación `DOCS/REGISTRO_SWE.md` desde registry

### Should Have
- Estimación de capacidad SWE total (extrapolación a 500 con etiqueta)
- Filtrado por categoría (bug fix, feature, refactor)
- Paralelización controlada (max concurrent instances)

### Could Have
- Integración con `lai swe-estimate` para Wilson CI
- Reportes HTML con detalles por instancia

### Won't Have
- Ejecución en cloud (solo local por Regla 0)
- Modificación del dataset original

## Referencias de implementación
- `lai_rust/src/commands.rs` - `cmd_bench_swe()`
- `swebench/estimate.py` / `lai swe-estimate` - Wilson CI
- `swebench/registry.py` / `lai swe-register` - Registro histórico

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Resultados publicados: Qwen3-8B 7/62 = 11.3% [5.6-21.5% IC95] (PRELIMINAR n=62). Ver `DOCS/REGISTRO_SWE.md`.