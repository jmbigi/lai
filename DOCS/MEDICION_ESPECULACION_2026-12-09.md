# Medición: decodificación especulativa `ngram-simple` (R9) — 2026-12-09

**Propósito:** R9 pedía medir la especulación en vez de activarla por intuición.
**Reglas:** 11 (una variable), 12 (n declarado), 17 (evidencia).

---

## 1. Condiciones

| Parámetro | Valor |
|---|---|
| Modelo | `qwen2.5-coder:7b` (blob GGUF de Ollama) |
| Runtime | `llama-server` build 12578, `-ngl 0` (CPU, 8 hilos) |
| Contexto | 4096 |
| Prompt | «Escribe en Python una clase Stack con push, pop, peek y is_empty, con docstrings y ejemplos de uso.» |
| Generación | 160 tokens, `temperature=0`, `seed=1`, `cache_prompt=false` |
| Repeticiones | 3 por brazo |
| Estrategia | `--spec-type ngram-simple --spec-ngram-simple-size-n 12 --spec-ngram-simple-size-m 48` |

Sin modelo draft: `ngram-simple` no necesita pesos extra, así que la comparación
no depende de descargar nada (Regla 0).

## 2. Resultados

| Repetición | Base | `ngram-simple` |
|---|---:|---:|
| 1 | 4,45 | 4,47 |
| 2 | 4,40 | 4,74 |
| 3 | 4,69 | 4,79 |
| **Media** | **4,51** | **4,67** |

Diferencia de medias: **+3,5 %**. Con n=3 y esta dispersión, **no es una
diferencia medible**: los rangos (4,40–4,69 vs 4,47–4,79) se solapan.

## 3. Interpretación

La especulación por n-gramas aprovecha **repeticiones** del prompt o de la
salida (refactor, boilerplate). Aquí el modelo **genera código nuevo**, donde no
hay nada que copiar, así que no hay aceptación que explotar.

Esto **coincide con la fuente citada** en el roadmap
(Intelligibberish, 2026), que sitúa el valor de `ngram-*` en «refactor de código,
boilerplate repetido y resumización», no en generación novel.

> El roadmap original atribuía a esa fuente dos cifras concretas («aceptación en
> código ≈0,15» y «`n_max=2` más lento que `n_max=1` en CPU»). El acta
> `DOCS/VERIFICACION_REFERENCIAS_2026-12-09.md` §16 comprobó que **no aparecen**
> en el artículo. Este experimento no las mide tampoco: mide el efecto neto, que
> es lo que importa para decidir.

## 4. Recomendación

- **No activar especulación por defecto** en este equipo y carga de trabajo.
- Probarla solo en tareas con alta repetición (refactor de un archivo grande,
  reescritura de boilerplate) y medir en ese caso concreto.
- Antes de invertir más, usar `--spec-synth-rates` de llama.cpp para estimar el
  techo de ganancia sin necesitar un draft real.

## 5. Límites

- n=3 por brazo: insuficiente para afirmar una diferencia del 3 %.
- Un solo prompt y un solo modelo: no se generaliza.
- CPU sin GPU: en GPU el cuello de botella es distinto y el resultado podría
  cambiar; no se midió.
- No se midió calidad de salida; con `temperature=0` y `seed=1` se asume
  determinismo, pero ya se documentó (L-2026-072) que no es exacto.