# Medición: escalada local medida 0,5B → 7B sobre el mismo arnés (2026-12-18)

**Reglas:** 0, 10, 12, 18, 21, 22, 24, 26. **REQ-060. Categorías 12/13.**
**Crudo:** `experiments/agentic_ab/runs/ab-n32-coder7b.json`,
`experiments/agentic_ab/runs/canary-n16-coder7b.json`.
**Etiqueta:** medición de capacidad (un brazo) — no es A/B de especialización.

---

## 1. Pregunta

Las tres palancas de arnés medidas (presupuesto de iteraciones, salida real del
test, guarda de ruta) **no** cerraron tareas a 0,5B. Quedaba sin responder:

> ¿El techo lo pone el **arnés** o el **modelo**?

Se midió el mismo arnés, misma batería, misma configuración, con un modelo
local mayor: `qwen2.5-coder:7b` en Ollama (`127.0.0.1:11434`, GPU RTX 3070).
Es una **escalada local explícita y medida** (Regla 26), no una dependencia de
nube (Regla 0).

## 2. Resultado

| Set | Modelo | Éxito | Wilson 95 % | Mutaciones válidas | p50 / p95 | s por éxito |
|---|---|---:|---|---:|---|---:|
| `tasks_v1` (32) | 0,5B (v2) | 2–3/32 | ~[2–24] % | 47–57 % | 20 / 27 s | 182–373 |
| `tasks_v1` (32) | **7b** | **31/32** | [84,0 – 99,5] %* | **33/33 (100 %)** | 3,9 / 6,3 s | **4,1** |
| `canary_v1` (16) | 0,5B (v2) | 0–1/16 | [0 – 28] % | 50–67 % | 28 / 180 s | — |
| `canary_v1` (16) | **7b** | **14/16** | [64,0 – 96,5] % | 19/21 (90,5 %) | 3,3 / 25,1 s | 7,5 |

\* IC calculado con los 31/32 observados; se redondea al alza por espacio.

Fallos del 7b en el canario: `k05` y `k06` (añadir una función a un módulo
existente conservando la anterior) — una familia concreta, no un fallo general.

## 3. Interpretación

1. **El arnés no es el cuello a 0,5B; el modelo sí.** El mismo arnés pasa de
   3/32 a 31/32 y de 0/16–1/16 a 14/16 solo cambiando el modelo local.
2. **Las palancas de arnés probadas no rescataban al 0,5B**, y ahora se entiende
   por qué: el modelo no produce el contenido correcto; no es un problema de
   turnos, de información del test ni de nombres de archivo.
3. **La escalada local es 10× más eficaz y 40–90× más barata por éxito** en
   estas tareas (4,1 s vs 182–373 s). Con 7b, además, la tasa de mutaciones
   válidas es 100 % en `tasks_v1`.
4. Esto **no** invalida la Regla 26: la preferencia por modelos pequeños sigue
   siendo el defecto, pero la evidencia obliga a que la escalada sea una opción
   **medida y disponible** (routing con compuerta), no un tabú. Con 0,5B en
   estas tareas el producto no cierra.

## 4. Consecuencias para las notas

- **Categoría 13 (especialización) sigue en 45:** el adaptador no demuestra
  mejora de cierre. Pero el diagnóstico cambia: el siguiente experimento de
  especialización debe hacerse **sobre una base que ya cierra tareas** (7b),
  no sobre 0,5B, donde el techo aplasta cualquier efecto.
- **Categoría 12 (routing):** se añade evidencia local fuerte para la compuerta
  de calidad medida: 0,5B 3/32 vs 7b 31/32 ⇒ el routing debe negarse a usar el
  pequeño cuando no alcanza la tasa mínima. La nota no sube por esta sola
  medición (sigue 70), pero la justificación de la compuerta queda respaldada.
- **Categoría 14 (SWE):** confirma que un modelo local mayor es la vía para
  mover la resolución; el refinador no era el cuello.

## 5. Límites

- Un solo modelo mayor (7b) y dos sets sintéticos; no se extrapola a SWE-bench.
- La comparación 0,5B vs 7b es **entre modelos**, no pareada por ensayo; el
  tamaño del efecto (3→31 y 1→14) hace implausible que sea ruido, pero se
  declara.
- El 7b corre en GPU con Ollama; el 0,5B en CPU con llama.cpp. El hardware
  difiere, así que la latencia no es una comparación limpia de eficiencia
  (sí lo es la tasa de éxito).
- No se probó el adaptador LoRA sobre 7b (no existe todavía): es el siguiente
  paso propuesto, no un resultado.

## 6. Reproducir

```bash
# 7b en tasks_v1 (un brazo)
python3 scripts/agentic_ab.py --only-arm base \
  --base-url-base http://127.0.0.1:11434/v1 --model-base qwen2.5-coder:7b \
  --preflight 4 --json-out experiments/agentic_ab/runs/ab-n32-coder7b.json \
  --logs-dir experiments/agentic_ab/runs/logs-coder7b

# 7b en el canario
python3 scripts/agentic_ab.py --tasks experiments/agentic_ab/canary_v1.json \
  --only-arm base --base-url-base http://127.0.0.1:11434/v1 \
  --model-base qwen2.5-coder:7b --preflight 4 \
  --json-out experiments/agentic_ab/runs/canary-n16-coder7b.json \
  --logs-dir experiments/agentic_ab/runs/logs-canary-coder7b
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local (Ollama + GPU).
