# ADR-0008: Medición real y calibración de parámetros (Fase 3)

**Estado:** Aceptado
**Fecha:** 2026-12-03
**Relacionado:** REQ-012, REQ-013, ADR-0003, ADR-0005

---

## Contexto

La Fase 1 implementó routing y jerarquía con perfiles de modelo que incluían campos `measured: bool`, `throughput_tok_s`, `energy_wh_per_1k_tokens`, `max_context_tokens`, `split_utilization`. Sin embargo, estos valores eran estáticos o estimados, no medidos en el hardware real del operador.

La Fase 3 requiere medición real en el hardware del operador para:
1. Calibrar `split_utilization` (fracción de contexto usada para split) basado en throughput real
2. Calibrar `default_max_parameters_b` (o `max_parameters_b` por modelo) basado en VRAM/RAM real
3. Medir tiempo, tokens y energía por modelo y clase de tarea real
4. Separar medición de estimación; no presentar fórmulas como mediciones

---

## Opciones consideradas

### Opción A: Medición sintética (simulada)
- **Ventaja**: Rápida, determinista, no requiere hardware real
- **Desventaja**: No es medición real; viola Regla 12 (no presentar fórmulas como mediciones)

### Opción B: Medición real en hardware del operador
- **Ventaja**: Datos reales, calibración específica al hardware, cumplimiento Regla 12
- **Desventaja**: Más lenta, requiere modelos cargados, variabilidad entre corridas

### Opción C: Híbrida - Medición real con fallback a estimación documentada
- **Ventaja**: Real donde posible, documentado dónde no
- **Desventaja**: Complejidad adicional

---

## Decisión

**Opción B + C híbrida**: Medición real obligatoria donde hay modelos cargados; estimación documentada (con `measured: false`) donde no hay modelos o falla la medición.

### Detalles de implementación

| Componente | Responsabilidad |
|------------|-----------------|
| `MeasurementEngine` | Orquesta medición real por (model, task_class) |
| `measure_model_task()` | Ejecuta prompt representativo, mide tiempo/tokens/energía |
| `calibrate_split_utilization()` | Mide throughput real, calcula fracción óptima |
| `calibrate_max_parameters_b()` | Detecta VRAM/RAM, calcula max params que caben |
| `MeasurementRegistry` | Append-only JSONL en `swebench/data/registry.jsonl` |
| `generate_modelos_locales_md()` | Genera `DOCS/MODELOS_LOCALES.md` desde registry |

### Pipeline de medición

```bash
# Medir modelo en clase de tarea
lai measure qwen3-8b --class CodeEdit --runs 10 --output measurements.jsonl

# Calibrar parámetros globalmente
lai calibrate --model qwen3-8b --runs 5

# Ver modelos locales medidos
lai models list --measured
```

### Esquema de registro (JSONL append-only)

```json
{
  "run_id": "uuid",
  "timestamp": "2026-12-03T10:00:00Z",
  "model": "qwen3-8b",
  "task_class": "CodeEdit",
  "prompt_tokens": 512,
  "completion_tokens": 256,
  "time_ms": 1250,
  "energy_wh": 0.045,
  "success": true,
  "error": null,
  "run_type": "measurement",
  "metadata": {
    "prompt_hash": "sha256...",
    "model_config": {"split_utilization": 0.5, "max_ctx": 32768}
  }
}
```

### Separación estricta medición vs estimación

| Campo | Fuente | Regla |
|-------|--------|-------|
| `throughput_tok_s` | Medición real | Solo si `measured: true` |
| `energy_wh_per_1k_tokens` | Medición real + RAPL/AMD | Solo si `measured: true` y hardware soporta |
| `max_context_tokens` | Config modelo | Siempre real (del config) |
| `split_utilization` | Calibración real | Solo si `measured: true` |
| `default_max_parameters_b` | Calibración real | Solo si `measured: true` |
| Cualquier estimación | Fórmula documentada | `measured: false`, campo `estimation_method` |

---

## Consecuencias

### Positivas
- **Datos reales**: Calibración específica al hardware del operador
- **Regla 12 cumplida**: No se presentan fórmulas como mediciones
- **Trazabilidad**: Registro inmutable append-only (Regla 13)
- **Calibración continua**: Cada `lai measure` mejora los perfiles

### Negativas / Costes
- **Tiempo**: Medición real toma minutos por modelo/clase
- **Recursos**: Requiere modelos cargados en memoria
- **Variabilidad**: Resultados varían entre corridas (mitigado con promedio de N runs)

### Riesgos
| Riesgo | Mitigación |
|--------|------------|
| Modelo no carga (OOM) | Catch error, marcar `measured: false`, loguear |
| Hardware sin RAPL/energia | `energy_wh = None` (no 0), documentar |
| Variabilidad alta entre runs | Promedio de N runs (default 5), desviación estándar |
| Registro crece indefinido | Rotación mensual + compresión gzip |

---

## Referencias

- REQ-012: `.docs/requirements/REQ-012-measurement.md`
- REQ-013: Registro SWE (Regla 13)
- ADR-0003: `DOCS/decisions/ADR-0003-routing-jerarquico.md`
- ADR-0005: `DOCS/decisions/ADR-0005-fase3-agregacion-medicion-especialistas.md`
- Plan: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 3)