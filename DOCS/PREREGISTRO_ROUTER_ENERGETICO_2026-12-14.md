# Pre-registro: energía en el router adaptativo (2026-12-14)

**Regla 18.** Antes de implementar. **Reglas:** 11 (medir antes de
recomendar), 12 (cifras con denominador), 16 (mejora real), 17 (fuentes).

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Estado medido hoy

- `measurement.rs` ya envuelve runs con `measure_with_rapl` y persiste
  `energy_wh_estimate` (o `None` si RAPL no está disponible). El lector
  de este equipo funciona (`energy_uj` legible, sin sudo).
- `EvidenceSample` del router adaptativo **no** transporta energía:
  solo trials/successes/latency. `learn()` penaliza latencia >5 s;
  la energía no participa en ningún score.
- Defecto del lector actual: `stop()` usa `saturating_sub` ante wrap,
  perdiendo el delta en vez de corregirlo con
  `max_energy_range_uj` por dominio (patrón del PR #31872 de llama.cpp,
  aún abierto: se adopta el patrón, no el código).

## 2. Hipótesis y predicciones

**H1:** añadir `energy_j_per_token` medido como desempate (solo cuando
el peso de precisión empata dentro del margen) ahorra ≥10 % de energía
en una selección simulada con evidencia real, sin degradar precisión
seleccionada en >2 pp.

| Métrica | Predicción | Falsación |
|---|---|---|
| Energía de la selección (simulación) | energética ≤ solo-precisión × 0,90 | ahorro <10 % |
| Precisión seleccionada | caída ≤2 pp | caída >2 pp |
| Rollover RAPL | delta correcto con wrap sintético | saturating_sub legacy |

La simulación usa evidencia sintética declarada como tal (no se
presenta como medición de modelos reales) más una corrida real corta
de `lai measure` si Ollama está disponible.

## 3. Protocolo

1. `RaplMonitor::stop()`: delta con corrección de wrap por dominio
   (`max_energy_range_uj` junto a cada `energy_uj`); test con árbol
   falso que simula wrap.
2. `EvidenceSample.energy_j_per_token: Option<f64>` (serde default
   `None` para compatibilidad de historiales) + validación finita ≥0.
3. `learn()`: peso de precisión intacto; el desempate por energía vive
   solo en el orden de `score()` entre candidatos cuyo peso difiere
   ≤ margen (0,02), registrado en la decisión. Sin energía medida en
   ningún candidato → orden actual sin cambios.
4. Medición con `lai measure` en este equipo para al menos un modelo
   local, si el servidor responde; si no, simulación etiquetada.

## 4. Referencias

- PR ggml-org/llama.cpp #31872: RAPL userspace, wrap por dominio,
  J/token, overhead cero sin `-e` (patrón adoptado; PR abierto).
- Kernel powercap docs: https://www.kernel.org/doc/html/latest/power/powercap/powercap.html
  (`max_energy_range_uj` = rango del contador: el delta corregido es
  `(max_range - baseline) + current`, módulo sin +1; verificado contra
  el sysfs local y el issue codecarbon#1309 — sin rango legible el
  delta se descarta a 0, nunca negativo ni inventado).
- Arm Learning Paths: medición J/token en llama.cpp (contexto de método).

## 5. Resultado (2026-12-14, tras medir)

- Rollover: delta `(max_range - b) + a` verificado contra sysfs local
  (rango 65_532_610_987 µJ) y tests sintéticos de wrap; sin rango
  legible, delta 0 (nunca negativo).
- Medición real en este equipo (n=3/modelo, PRELIMINAR): 1.5b
  0,1409 J/token (0,0283 Wh/724 tok, 1154 ms) vs 1.7b 0,1434 J/token
  (0,2592 Wh/6506 tok, 11443 ms). El J/token empata; el coste total
  difiere 9× por volumen de generación. H1 (ahorro ≥10 % sin perder
  precisión) queda como mecanismo disponible y falsable en el router,
  no como ahorro demostrado entre estos dos modelos concretos — con
  estos dos, el desempate no ahorra porque el J/token es el mismo.

## 6. Nota de implementación (2026-12-14, tras medir)

El test inicial de empate no falsaba la lógica (la ruta estática ya
elegía al modelo barato del fixture). Se invirtieron los J/token —
estático=caro, alternativo=barato — y el desempate energético ganó
de forma falsable; con brecha clara de precisión no gana nunca.
En este equipo `energy_uj` es legible sin sudo (wrap ≈24 min a 45 W
con el rango local 65_532_610_987 µJ), así que el rollover corregido
importa en sesiones reales, no solo en tests sintéticos.
