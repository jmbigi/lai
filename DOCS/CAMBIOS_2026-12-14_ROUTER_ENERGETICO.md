# CAMBIOS_2026-12-14_ROUTER_ENERGETICO

**Fecha:** 2026-12-14
**Reglas aplicables:** 0, 6, 10, 11, 12, 15, 16, 17 · REQ-014, Tema 8/10 Roadmap grande
**Estado:** implementado y medido en este equipo; pre-registro:
`DOCS/PREREGISTRO_ROUTER_ENERGETICO_2026-12-14.md`

---

## Antes (medido en código)

- RAPL existe (`benchmark/rapl.rs`) y `measurement.rs` lo envuelve,
  pero: (a) ante wrap de contador usa `saturating_sub` y pierde el
  delta; (b) la energía medida no llega al router adaptativo:
  `EvidenceSample` no tiene campo de energía y `learn()`/`score()`
  ignoran el coste energético. En gama baja (4–8 GB), elegir el modelo
  correcto es también una decisión de vatios y RAM, no solo de acierto.

## Después (implementado)

1. **Rollover correcto:** cada zona guarda su `max_energy_range_uj`;
   el delta suma el rango cuando hay wrap (patrón PR #31872). El módulo
   es `max_range` (cuenta `0..max_range-1`): delta = `(max_range - b) + a`,
   sin +1; verificado contra el sysfs local (rango 65_532_610_987 µJ).
   Sin rango legible, delta 0 para esa zona (codecarbon#1309: nunca
   negativo ni inventado). Tests falsables con wrap sintético.
2. **Evidencia con energía:** `energy_j_per_token: Option<f64>` en
   `EvidenceSample` y `MeasurementRecord` (default `None`, historiales
   compatibles), validado finito ≥0. `MeasurementRecord::from_result`
   lo deriva solo de la energía RAPL total y los tokens reales de las
   corridas — nunca del coeficiente declarado del perfil.
3. **Desempate eficiente:** en la selección adaptativa, entre candidatos
   con peso de precisión empatado (≤0,02), gana el de menor J/token
   medido; fuera del margen manda la precisión (test falsable con
   costes invertidos). Sin energía medida en ningún candidato, orden
   actual intacto.
4. **Bug corregido de paso:** `update_profile_with_measurement` usaba
   solo el coeficiente declarado y descartaba la energía RAPL real de
   la corrida; ahora prefiere la medida y solo cae al coeficiente como
   estimación declarada. Verificado: `measured_energy_wh` persiste el
   valor RAPL real (antes quedaba `null` pese a medir 0,0438 Wh).

## Medición real en este equipo (gama baja, 2026-12-14)

`lai measure CodeEdit --n-runs 3` (RAPL legible sin sudo, Ollama local):

| Modelo | Wh (3 corridas) | Tokens | J/token | Latencia media |
|---|---:|---:|---:|---:|
| qwen2.5:1.5b | 0,0283 | 724 | **0,1409** | 1154 ms |
| qwen3:1.7b | 0,2592 | 6506 | **0,1434** | 11443 ms |

Hallazgo honesto: el J/token es casi idéntico (0,141 vs 0,143 J/tok);
el 1.7b consume 9× más energía total porque genera 10× más tokens
(2148 vs 202 de completion: razona mucho más). En gama baja el coste
energético lo domina cuánto texto genera el modelo, no solo su tamaño
— y eso es exactamente lo que un desempate por J/token medido captura
sin tocar la precisión fuera del margen. n=3 por modelo: PRELIMINAR
(Regla 12), sin afirmación de superioridad poblacional.

Alcance deliberado: sin header de gateway (fuera de la ruta del router),
sin cambiar pesos de precisión, sin inventar energía sin contador.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
