# Medición: olvido de un modelo entrenado en local (2026-12-09)

**Propósito:** cerrar el circuito completo de REQ-048 con datos reales:
entrenar → medir → decidir. Sin datos sintéticos y sin jueces LLM.
**Reglas:** 12 (n, IC, McNemar), 17 (evidencia), 18 (control nulo antes de
concluir), 19 (sin presentar el efecto como más de lo que es).

---

## 1. Qué se hizo

| Paso | Detalle |
|---|---|
| 1. Entrenar | `lai specialist train` sobre `qwen2.5:1.5b` de-cuantizado a F16, 20 ejemplos, 1 época, `-ngl 0` (CPU). Ver `DOCS/ESTADO_ENTRENAMIENTO_2026-12-09.md` |
| 2. Servir | Dos `llama-server` independientes: base en `:18080`, modelo entrenado en `:18081` |
| 3. Ejecutar | `lai forgetting-run` con `--base-url` y `--adapted-url`, 200 ítems del conjunto de 3.200 |
| 4. Control nulo | El **mismo modelo base en los dos papeles**, 200 ítems |
| 5. Auditar | `lai forgetting-audit --null-control` con McNemar exacto |

## 2. Resultado

### Control nulo (el mismo modelo dos veces)

| Métrica | Valor |
|---|---|
| Exactitud «base» | 33,00 % |
| Exactitud «adaptado» | 32,00 % |
| Delta | **−1,00 pp** |
| McNemar | p = 0,8388 |

Ruido del arnés en este experimento: **1 pp**. (En la corrida de 40 ítems del
2026-12-09 fue 5 pp; el ruido baja al crecer n, como era de esperar.)

### Modelo entrenado vs base

| Métrica | Valor |
|---|---|
| Exactitud base | 32,50 % |
| Exactitud entrenado | 22,50 % |
| Delta | **−10,00 pp** |
| Pares discordantes | 34 (7 rescates, 27 daños) |
| McNemar exacto | **p = 0,000821** |
| MDE con n=200 | 9,90 pp |
| Umbral aplicado (control nulo) | 1,00 pp |
| **Veredicto** | **RECHAZADO** (exit 2) |

Salida textual de `lai forgetting-audit`:

```
Ítems: 200 usados de 200 (0 duplicado(s) descartado(s))
Exactitud base 32.50 % → adaptado 22.50 %  (-10.00 pp)
Pares discordantes: 34 (rescates 7, daños 27)
McNemar exacto p = 0.000821; MDE (80 % potencia) ≈ 9.90 pp
  · Umbral elevado a 1.00 pp por el control nulo (mismo modelo: -1.00 pp).
  · La pérdida (10.00 pp) supera el MDE (9.9 pp): es detectable incluso con este n.
Veredicto: RECHAZADO
```

## 3. Interpretación honesta

- **El olvido es real y grande.** −10 pp con p=0,0008 y 27 daños frente a 7
  rescates. El control nulo (1 pp) descarta que sea ruido del arnés.
- **Es exactamente el riesgo que el roadmap advierte** (Zhang et al., 2026:
  adaptadores que mejoran en dominio y degradan capacidades generales). Aquí no
  se midió la mejora en dominio: solo el daño.
- **El modelo entrenado es un fine-tune completo**, no un adaptador LoRA:
  `llama-finetune -o` escribe el modelo entero (3,09 GB). Entrenar 1 época con
  SGD `lr=2e-4` sobre 20 ejemplos y sin congelar nada explica el daño.
- **No dice nada sobre QLoRA bien configurado** (r=16, batch efectivo ≥8,
  congelado el resto). Ese experimento es REQ-053 y sigue pendiente.

## 4. Límites (lo que este informe NO afirma)

| Límite | Consecuencia |
|---|---|
| n=200 → MDE 9,9 pp | Solo detecta olvido **severo**. No se puede decir «no hay olvido de 2–3 pp» |
| 20 ejemplos, 1 época | No es un entrenamiento representativo de nada útil |
| Conjunto sintético | Mide capacidades básicas (aritmética, cadenas, orden, código), no conocimiento del mundo |
| Sin métrica de dominio | No se sabe si el modelo mejoró en la tarea para la que se entrenó |
| Un solo modelo y runtime | No se generaliza |

## 5. Qué demuestra

1. **El circuito funciona de punta a punta**: entrenar, servir, ejecutar el
   control, comparar emparejado y emitir un veredicto con código de salida.
2. **La auditoría detecta olvido real** y lo distingue del ruido.
3. **El registro de especialistas lo aplica**: `register_trained` rechaza un
   adaptador con veredicto no desplegable (REQ-048).

## 6. Reproducir

```bash
# 1. Servir base y modelo entrenado en puertos distintos
llama-server -m <base-f16.gguf>   -c 2048 -ngl 0 --port 18080 --alias base  &
llama-server -m /tmp/adapter-q15.gguf -c 2048 -ngl 0 --port 18081 --alias tuned &

# 2. Control nulo (mismo modelo en los dos papeles)
lai forgetting-run experiments/forgetting/control-3200.jsonl \
  --base base --adapted base --base-url http://127.0.0.1:18080/v1 \
  --limit 200 --out null.jsonl

# 3. Comparación real
lai forgetting-run experiments/forgetting/control-3200.jsonl \
  --base base --adapted tuned \
  --base-url http://127.0.0.1:18080/v1 --adapted-url http://127.0.0.1:18081/v1 \
  --limit 200 --out tuned.jsonl

# 4. Veredicto
lai forgetting-audit tuned.jsonl --null-control null.jsonl
```

Ficheros de la corrida: `experiments/forgetting/q15-tuned-vs-base.jsonl`,
`experiments/forgetting/q15-null-200.jsonl`.