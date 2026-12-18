# Medición: A/B pareado intra-corrida de la reparación guiada (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTIC_REPARACION_PAREADO_2026-12-18.md`.
**Reglas:** 12, 18, 21, 22, 24, 26. **REQ-060.**
**Crudo:** `experiments/agentic_ab/runs/paired-repair-n32.json`.

---

## 1. Diseño

Mismo servidor y modelo (`adapted-0.5b`, `:18081`) para ambos brazos; por cada
tarea, dos ensayos consecutivos que solo difieren en `LAI_REPAIR_EXCERPT`:

- `base` = `0` (mensaje genérico, comportamiento anterior),
- `adapted` = `1` (mensaje con la salida real del test).

Orden alternado por índice de par, directorio limpio y verificador oculto por
ensayo, `--preflight 4`. Esto elimina la varianza de servidor entre brazos y
evita que el KV cache caliente favorezca siempre al mismo brazo.

## 2. Resultado (n=32 pareado)

| Brazo | Éxito | Mutaciones válidas | Errores | p50 / p95 | s por éxito |
|---|---:|---|---:|---|---:|
| Control (`EXCERPT=0`) | **3/32** | 27/57 (47,4 %) | 68 | 10,0 / 13,5 s | 150,0 |
| Tratamiento (`EXCERPT=1`) | **3/32** | 30/56 (53,6 %) | 72 | 10,3 / 13,2 s | 106,7 |

- **0 discordancias**: los dos brazos resuelven exactamente `a01, a06, b13`.
  McNemar p=1,0.
- Mutaciones válidas +6,2 pp a favor del tratamiento (no significativo) y
  errores +4.
- Coste por éxito 150 → 107 s, pero con **los mismos 3 éxitos**: la diferencia
  es de latencia, no de capacidad.

## 3. Contraste con las hipótesis

| Hipótesis | Veredicto |
|---|---|
| H-P1: el tratamiento resuelve más tareas | **Falsada** (3=3, 0 discordancias) |
| H-P2: la tasa de mutaciones válidas no baja | Se cumple (47,4 % → 53,6 %) |
| H-P3: el coste por éxito no empeora | Se cumple (150 → 107 s) |

## 4. Lectura honesta

- Con el diseño correcto (pareado, mismo servidor), **el extracto no cambia la
  tasa de resolución**. La subida 2/32 → 4/32 observada antes era **ruido entre
  corridas**, como sospechaba el canario.
- El extracto sí mejora ligeramente el mecanismo (mutaciones válidas) y no
  degrada el coste, pero no cierra tareas: coincide con el diagnóstico de que
  el cuello es la corrección semántica, no la información disponible.
- Regla de decisión aplicada: al no haber señal en n=32, **no se replica con
  n≥51** (no se persigue ruido).

## 5. Decisión

- **El extracto queda APAGADO por defecto** (`LAI_REPAIR_EXCERPT=1` para
  opt-in). Sin beneficio demostrado, no se gastan tokens de prompt (Regla 14).
- **Nota 13 permanece en 45.** No hay mejora de capacidad que documentar.
- Se conserva el código y los tests porque la palanca es reutilizable para
  modelos mayores y para el experimento de reparación determinista.

## 6. Límites

- n=32, un modelo, un set sintético; 0 discordancias ⇒ el intervalo de la
  diferencia es amplio incluso con pareado.
- No se repitió el canario (la decisión de no replicar lo hace innecesario).

## 7. Reproducir

```bash
python3 scripts/agentic_ab.py --pair-order alternate \
  --base-url-base http://127.0.0.1:18081/v1 --model-base adapted-0.5b \
  --base-url-adapted http://127.0.0.1:18081/v1 --model-adapted adapted-0.5b \
  --base-env LAI_REPAIR_EXCERPT=0 --adapted-env LAI_REPAIR_EXCERPT=1 \
  --preflight 4 \
  --json-out experiments/agentic_ab/runs/paired-repair-n32.json \
  --logs-dir experiments/agentic_ab/runs/logs-paired-repair
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
