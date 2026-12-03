# ADR-0009: Routing adaptativo basado en fallos observados (Fase 5)

**Estado:** Aceptado
**Fecha:** 2026-12-03
**Relacionado:** REQ-014, REQ-012, REQ-011, ADR-0003, ADR-0004, ADR-0008

---

## Contexto

La Fase 1 implementó routing local por capacidad y planificación jerárquica determinista. La Fase 2 añadió descomposición semántica y subagentes. La Fase 3 implementó medición real y calibración. La Fase 4 implementó especialistas locales.

Ahora la Fase 5 cierra el bucle: el routing debe adaptarse basándose en fallos/éxitos observados. El routing actual es estático (basado en capacidad declarada). Necesitamos que aprenda de la experiencia real.

---

## Opciones consideradas

### Opción A: Routing estático con fallback manual
- **Ventaja**: Simple, predecible
- **Desventaja**: No aprende; operador debe ajustar manualmente

### Opción B: Routing adaptativo con pesos dinámicos
- **Ventaja**: Aprende automáticamente; fallback explícito; trazabilidad completa
- **Desventaja**: Complejidad adicional; requiere historial suficiente

### Opción C: Bandit algorithms (Thompson Sampling / UCB)
- **Ventaja**: Exploración/explotación balanceada matemáticamente
- **Desventaja**: Más complejo; requiere tuning; menos interpretable

---

## Decisión

**Opción B + elementos de C**: Routing adaptativo con pesos dinámicos basados en historial de éxito/fallo por (modelo, task_class), con fallback explícito y trazabilidad completa. Elementos de bandit (UCB) para exploración controlada cuando hay poca data.

### Detalles de implementación

| Componente | Responsabilidad |
|------------|-----------------|
| `AdaptiveRouter` (extendido) | Selecciona modelo basado en pesos dinámicos + UCB para exploración |
| `AdaptationEngine` (nuevo) | Procesa `MeasurementRecord` y `VerificationRecord` → actualiza pesos |
| `RoutingPolicy` (extendido) | Pesos dinámicos por (modelo, task_class) + parámetros UCB |
| `RoutingHistory` (existente) | Almacena decisiones + outcomes para aprendizaje |
| `commands.rs` | CLI `lai routing adapt` para ciclo manual/automático |

### Detalles de adaptación

1. **Peso base**: Capacidad declarada × `measured_throughput` × `success_rate`
2. **UCB bonus**: `c * sqrt(log(total_trials) / node_trials)` para exploración
3. **Fallback**: Si todos los pesos < umbral → modelo mayor (fallback explícito)
4. **Registro**: Cada decisión + outcome guardada en `RoutingHistory` (append-only)

### Restricciones de diseño (hard limits)

1. **Regla 0/4**: Todo local-only. `--allow-remote` solo si operador lo pasa explícitamente.
2. **Trazabilidad 100%**: Cada decisión de routing trazable a `MeasurementRecord`/`VerificationRecord`.
3. **Fallback explícito**: Si todos los pesos < 0.1 → escalar a modelo mayor; loguear razón.
4. **No ocultar fallos**: Cada escalado/fallo queda registrado; no se "aprende a ocultar".
5. **Coste honesto**: `measured: false` si no hay data; `None` para energía si no hay RAPL.

---

## Consecuencias

### Positivas
- **Autonomía real**: Routing mejora con uso real sin intervención manual.
- **Trazabilidad completa**: Cada decisión auditable hasta medición/verificación origen.
- **Control de coste**: `measured: false` si data insuficiente; fallback seguro.
- **Exploración segura**: UCB balancea exploración/explotación sin arriesgar tareas críticas.

### Negativas / Costes
- **Complejidad**: `AdaptationEngine` + pesos dinámicos + UCB + historial.
- **Latencia de aprendizaje**: Necesita N corridas por (modelo, task_class) para converger.
- **Cold start**: Sin historial → pesos base = capacidad declarada (conservador).

### Riesgos
| Riesgo | Mitigación |
|--------|------------|
| Overfitting a noise reciente | Ventana deslizante (últimos 100 runs) + peso mínimo histórico |
| Oscilación de pesos | Suavizado exponencial (alpha=0.1) + umbral mínimo de cambio |
| Modelo pequeño siempre elegido (sesgo) | UCB bonus fuerza exploración de modelos mayores |
| Fallback infinito | Límite de 3 escalados por tarea; luego error explícito |

---

## Referencias

- REQ-014: `.docs/requirements/REQ-014-adaptive-routing.md`
- REQ-012: `.docs/requirements/REQ-012-measurement.md`
- REQ-011: `.docs/requirements/REQ-011-aggregation.md`
- Fase 5: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md`
- ADR-0003: `DOCS/decisions/ADR-0003-routing-jerarquico.md`
- ADR-0004: `DOCS/decisions/ADR-0004-descomposicion-subagentes.md`
- ADR-0008: `DOCS/decisions/ADR-0008-measurement-calibration.md`