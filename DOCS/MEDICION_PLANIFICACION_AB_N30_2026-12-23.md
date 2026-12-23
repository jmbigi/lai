# Medición — Réplica del A/B planificación n=30 (2026-12-23)

**Reglas:** 12, 15, 16, 18, 22. **Pre-registro:**
`DOCS/PREREGISTRO_PLANIFICACION_AB_2026-12-17.md` (no se modificó).
**Requisito:** REQ-008. **Categoría del tablero:** 3 (Planificación y
descomposición, 75).

## 1. Qué se midió

Réplica exacta de la campaña pre-registrada WP7b: 30 tareas de un archivo con
un modelo guionizado (servidor HTTP mock, sin GPU), presupuesto fijo
`--max-iterations 8`, dos brazos:

- **plano:** `lai auto`;
- **jerárquico:** `lai auto --structured-planning --planner deterministic`.

La predicción pre-registrada era 30/30 en ambos brazos, más peticiones en el
jerárquico y ninguna ventaja de calidad en tareas de un archivo.

## 2. Comando

```bash
cd lai_rust
cargo test --test planning_ab_battery -- --ignored --nocapture
```

Salida real (2026-12-23):

```text
planificación n=30: plano 30/30 (requests=60, 5710.3ms/tarea);
jerárquico 30/30 (requests=240, 4999.5ms/tarea); total 333.0s
test result: ok. 1 passed; 0 failed; 0 ignored
```

## 3. Resultado

| Brazo | Éxito | Peticiones LLM | ms/tarea | Fallbacks |
|---|---:|---:|---:|---:|
| Plano | **30/30** | 60 (2/tarea) | 5710,3 | — |
| Jerárquico | **30/30** | 240 (8/tarea) | 4999,5 | **0** |

- El mecanismo jerárquico estuvo activo y no cayó al ejecutor secuencial
  (`Ejecutando el árbol jerárquico` + `Plan estructurado completado`, sin
  “se reintenta con el ejecutor secuencial”); la aserción del test lo exige.
- El jerárquico usa **4× peticiones** para el mismo resultado, tal como predijo
  el pre-registro.
- El tiempo por tarea es similar (≈5,0 s vs 5,7 s); la diferencia no se
  interpreta como ventaja porque el mock es trivial y el host estaba cargado
  (servicio de entrenamiento activo). El total (333 s) es mayor que la corrida
  del 2026-12-17 (206,8 s) por carga del host, no por el brazo.
- 0 fallos de tests, 0 falsos éxitos, 0 fallbacks.

## 4. Lectura honesta

- **Cierra el hueco de mecanismo/e2e**: el árbol jerárquico completo (plan →
  ejecutar → tests) funciona en n=30 sin fallback, replicando el resultado
  previo.
- **No demuestra superioridad de calidad** en tareas de un archivo: ambos
  brazos resuelven 30/30. La descomposición semántica con LLM real en tareas
  multiarchivo sigue sin medir.
- El coste de 4× peticiones es el precio del árbol en este régimen; cualquier
  afirmación de eficiencia requeriría un régimen con descomposición real.

## 5. Estado del roadmap

La fila del Tema 2 decía “falta corrida e2e n≥30” y era **stale**: la campaña
ya existía (2026-12-17) y esta réplica la confirma. Se corrige el estado del
roadmap; no se sube ninguna nota del tablero porque no hay capacidad nueva
medida (la nota 75 ya reflejaba esta evidencia).

## 6. Límites

Modelo guionizado, tareas de un archivo, host compartido con el servicio de
entrenamiento; mide el arnés de planificación, no el LLM real. Sin GPU ni
cloud. El resultado es reproducible con el comando de §2.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
