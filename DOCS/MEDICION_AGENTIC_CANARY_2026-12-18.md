# Medición: canario de generalización n=16 (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTIC_CANARY_2026-12-18.md`.
**Reglas:** 0, 10, 12, 18, 21, 22, 24, 26. **REQ-060. Categoría 13.**
**Etiqueta:** **PRELIMINAR** (n=16 < 30, Regla 12).

---

## 1. Qué se ejecutó

| Elemento | Valor |
|---|---|
| Batería | `experiments/agentic_ab/canary_v1.json` — 16 tareas de **familias nuevas** (añadir/quitar línea, añadir función a módulo existente, corregir operador/off-by-one/método/dict, cambiar default, clase, dos funciones, CSV, recursión con caso base) |
| SHA-256 | `b937c112f9ebf7028d17efd1a95a91eb1dbadacfa7acc75d7137bdf5a70bfe93` |
| Validez | `validate_agentic_ab_tasks.py --canary` → 16/16 pasan con referencia y 16/16 fallan sin solución |
| Brazos | base `:18080` vs v2 `:18081`, mismo GGUF, binario y config que el A/B principal |
| Gate | `--preflight 3` activo |
| Crudo | `experiments/agentic_ab/runs/canary-n16.json` + logs |

## 2. Resultado

| Brazo | Éxito | Wilson 95 % | Mutaciones válidas | Errores de herramienta | p50 / p95 | s por éxito |
|---|---:|---|---:|---:|---|---:|
| Base | **0/16** | [0,0 – 19,4] % | 5/29 (17,2 %) | 28 | 27,5 / 170,7 s | — |
| Adaptado v2 | **1/16** | [1,1 – 28,3] % | **18/27 (66,7 %)** | 20 | 27,8 / 180,2 s | 624,1 |

- Discordantes: `base_only=0`, `adapted_only=1` (tarea `k15`, CSV de una línea).
  **McNemar p=1,0**; con 1 discordancia el test no puede rechazar nada.
- MDE: **no alcanzable** con 1 discordancia.
- Diferencia +6,2 pp; IC amplio. **No hay evidencia de superioridad.**

### Gate de preflight (nuevo)

```
✅ gate OK: mutaciones válidas base=3/6 adaptado=6/6
```

El gate **no abortó** (ambos brazos actúan) pero habría abortado si algún brazo
hubiera quedado a 0 mutaciones válidas. Es el mecanismo que faltaba: en el
piloto roto anterior se habrían gastado 64 ensayos antes de detectar el fallo.

## 3. Lectura honesta

1. **El techo es del conjunto modelo+arnés, no del set congelado.** En familias
   nuevas el éxito es aún menor (0/16 y 1/16) que en el set congelado (3/32 y
   3/32). La conclusión del A/B principal se replica: a 0,5B, estas tareas de
   edición no se cierran.
2. **El adaptador sí cambia el mecanismo**: su tasa de mutaciones válidas es
   **4× mayor** (66,7 % vs 17,2 %) y comete menos errores de herramienta
   (20 vs 28). Actúa mejor, pero no cierra tareas: la brecha está entre «editar
   correctamente» y «resolver la tarea pedida».
3. Esto es coherente con la evidencia externa de que el andamiaje domina en
   modelos pequeños, y señala dónde mirar: no hace falta más LoRA para emitir
   buenas ediciones, sino **verificación y reparación guiadas** que conviertan
   una mutación válida en una tarea resuelta.
4. El único éxito (`k15`) es la tarea más simple del canario (una línea CSV):
   no se presenta como generalización.

## 4. Límites

- n=16 PRELIMINAR; 1 sola discordancia ⇒ cero potencia. No se usa para subir
  ni bajar la nota.
- Un solo modelo (0,5B) y un solo tipo de tarea (archivos Python/texto).
- No garantiza ausencia de solapamiento con el preentrenamiento del modelo base
  (sí garantiza que no se usó para ajustar el arnés ni el adaptador).
- El canario se midió **después** del set congelado con el mismo binario; no es
  un test ciego de un cambio nuevo.

## 5. Decisión

- **Nota 13 permanece en 45.** El canario añade evidencia de que el techo no es
  un artefacto del set congelado y localiza el siguiente cuello con un
  indicador medido (mutaciones válidas vs tareas resueltas).
- Siguiente mejora priorizada: **reparación guiada por verificador** sobre las
  mutaciones válidas que ya produce el adaptado (18 en 27 intentos), midiendo
  cuántas se convierten en tareas resueltas con el mismo presupuesto.

## 6. Reproducir

```bash
python3 scripts/build_agentic_canary.py
python3 scripts/validate_agentic_ab_tasks.py --canary
python3 scripts/agentic_ab.py \
  --tasks experiments/agentic_ab/canary_v1.json --preflight 3 \
  --json-out experiments/agentic_ab/runs/canary-n16.json \
  --logs-dir experiments/agentic_ab/runs/logs-canary
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
