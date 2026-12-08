# Experimento de varianza y A/B clásico vs jerárquico

Este directorio mide **cuánto ruido hay** entre corridas idénticas antes de
afirmar nada sobre diferencias entre variantes, y luego ejecuta el A/B con el
tamaño de muestra que esa medición exige.

> **Regla 12:** ningún resultado de aquí se presenta como superioridad sin su
> `n`, su intervalo y su test. Con muestras pequeñas es PRELIMINAR.

---

## Por qué existe

Dos corridas idénticas del A/B dieron **4/5 vs 2/5** y luego **2/5 vs 3/5** con
el mismo binario y la misma muestra. La variabilidad del modelo era mayor que la
diferencia entre variantes. Sin medir esa dispersión, elegir un tamaño de muestra
es adivinar.

## Flujo en tres pasos

```bash
# 1. Medir la dispersión (pocas repeticiones, barato)
python3 experiments/varianza/measure_variance.py \
    --tasks scripts/tasks_compare \
    --model qwen3:8b --repeats 3 --timeout 900 \
    --variant clasico \
    --variant "jerarquico=LAI_STRUCTURED_PLANNING=1" \
    --json experiments/varianza/varianza_2026-12-08.json \
    --out DOCS/VARIANZA_ARNES_2026-12-08.md

# 2. A/B con el n derivado (caro: horas de GPU)
python3 experiments/varianza/measure_variance.py \
    --tasks scripts/tasks_compare \
    --model qwen3:8b --repeats 11 --timeout 1200 \
    --variant clasico \
    --variant "jerarquico=LAI_STRUCTURED_PLANNING=1" \
    --temperature 0.2 --mde 0.2 --keep-logs \
    --json experiments/varianza/ab_2026-12-08.json \
    --out DOCS/AB_VARIANZA_2026-12-08.md

# 3. Análisis estadístico (Wilson + McNemar pareado)
python3 experiments/varianza/analyze_ab.py \
    --json experiments/varianza/ab_2026-12-08.json \
    --out DOCS/AB_VARIANZA_2026-12-08.md
```

El paso 2 escribe un informe descriptivo; el paso 3 lo reemplaza con el informe
estadístico (IC de Wilson, McNemar exacto, repeticiones necesarias).

---

## Cómo se deriva el tamaño de muestra

```
n = ((z_α + z_β) · sd / mde)²
```

Con `z_α = 1.96` (α = 0.05), `z_β = 0.84` (potencia 0.8), `sd = 23,1 pp`
(jerárquico medido) y `mde = 20 pp`:

```
n = ((1.96 + 0.84) · 0.231 / 0.20)² ≈ 10.46 → 11 repeticiones por brazo
```

Si la dispersión baja (temperatura fija, timeouts separados), el `n` baja con
ella. **No se usa un «n ≥ 30» genérico.**

---

## Qué registra cada corrida

Cada `Run` guarda: `variant`, `repeat`, `task`, `success`, `duration_s`,
`valid` y `status`.

| `status` | Significado |
|---|---|
| `ok` | El agente terminó y `verify.sh` pasó |
| `fail` | El agente terminó y la verificación falló |
| `timeout` | Se agotó el tiempo (límite de recursos, **no** fallo de corrección) |
| `invalid` | El backend no respondió o el binario falló al arrancar (error de arnés) |

Los `invalid` se excluyen de las estadísticas. Los `timeout` se muestran aparte
para no sesgar la tasa de corrección a la baja.

El JSON incluye un bloque `context` con modelo, backend, **sha256 del binario**,
commit, temperatura, iteraciones, timeout y variables por variante, para que el
resultado sea auditable (Regla 12).

---

## Salvaguardas

- **Health-check del backend** (`GET /v1/models`) antes de cada corrida. Si no
  responde, el script aborta con código 3 en vez de registrar «fallos» ficticios.
  Esto nació de un incidente real: Ollama murió a mitad de una corrida y 14 runs
  de 0,0 s se contaron como fallos del modelo (`L-2026-062`).
- **`--only-variant`** re-ejecuta una sola variante.
- **`--merge-json`** fusiona los runs válidos de una medición previa y omite lo
  ya medido; al fusionar JSON antiguos descarta los runs de < 1 s.
- **`--keep-logs`** escribe `<tarea>.log` por corrida (stdout, stderr, rc,
  duración) para diagnosticar sin repetir (P1.30). Los logs están en `.gitignore`.

---

## Tests

```bash
python3 -m pytest experiments/varianza/test_analyze_ab.py -q   # 12 tests
```

Cubren la estadística (media, sd muestral, fórmula de `n`, McNemar) y el
formateo del informe. Los tests pueden fallar de verdad: se corrigieron dos
expectativas que estaban mal (commit truncado a 7 caracteres; 5 discordantes dan
p = 0.0625, no significativo).

---

## Estado (2026-12-08)

- Varianza medida: `clasico` 53,3 % (sd 11,5 pp) · `jerarquico` 26,7 % (sd 23,1 pp).
  Ver `DOCS/VARIANZA_ARNES_2026-12-08.md`.
- A/B con n = 11 por brazo: en ejecución.
