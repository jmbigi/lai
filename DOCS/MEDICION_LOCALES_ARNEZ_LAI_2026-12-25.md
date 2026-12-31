# Barrido de modelos locales en el arnés de lai (2026-12-24/25)

**Reglas:** 12, 13, 15, 18, 21, 22, 24, 26, 34, 35.
**Nota 14: 45/100** — ningún local ≤3B resuelve; el barrido lo confirma.

## 1. Tabla completa (mismo oráculo, misma muestra Dev6)

| Modelo | Params | `lai auto` (nativas) | Parches | Vacías | Config extra |
|---|---:|---:|---:|---:|---|
| `deepseek-v4.1-flash-fast` (ref.) | — | **5/6** | 6 | 0 | cloud |
| `qwen3:8b` | 8B | **1/6** | 2 | 4 | — |
| `nanbeige/Nanbeige4.3-3B` | ~4,17B | **1/3** (parcial) | 2 | 1 | ~10 min/tarea |
| `qwen2.5-coder:7b` | 7B | 0/6 | 5 | 1 | — |
| `lai-edits-3b` | 3B | 0/6 | **6** | 0 | — |
| `lai-edits-3b` | 3B | 0/3 | 0 | **3** | tools emuladas + think:false |
| `lai-d1d2-3b` | 3B | 0/6 | 0 | 6 | — |
| `lai-d1d2-3b` | 3B | 0/3 | 0 | 3 | emuladas + think:false |
| `lai-p5-ck16` | 3B | 0/6 | 0 | 6 | — |
| `lai-p5-ck16` | 3B | 0/3 | 0 | 3 | emuladas + think:false |
| `lai-swe-real-3b` | 3B | 0/3 | — | — | (bajo contención, descartado) |
| `openset-llm` | 9B CPU | 0/3 | 0 | 3 | `LAI_NATIVE_TOOLS=0` |
| `openset-llm` | 9B CPU | 0/3 | **3** | 0 | `agentless block` |
| `minicpm5-2b` | 2,52B | 0/6 | 1 | 5 | — |
| **`MenteE-Code-3B`** (GGUF Q4_K_M) | 3,09B | **1/6** | 1 | 5 | 53.567 trayectorias; HumanEval 94→50 % |

## 2. Hipótesis probadas y su resultado (Regla 18)

| Hipótesis | Predicción | Resultado |
|---|---|---|
| H-a: "los 3B no editan por falta de tool-calling nativo" | con emulación editarían | **FALSADA**: 3/3 vacías en los tres |
| H-b: "el thinking consume el presupuesto" | con `think:false` editarían | **FALSADA** (misma corrida) |
| H-c: "el formato es el cuello" | `edits` subiría aciertos | **FALSADA**: 6/6 parches, 0 aciertos |
| H-d: "el bucle de lai es el cuello" | ancla cloud fallaría | **FALSADA**: ancla cloud **5/6** |

## 3. Conclusión

1. **El arnés de lai funciona** (5/6 con un modelo fuerte).
2. **El cuello es la capacidad del modelo local**: ningún ≤3B resuelve; los que
   resuelven son 8B (1/6) y ~4B (1/3 parcial).
3. **No es formato**: `lai-edits-3b` emite 6/6 parches aplicables y no acierta
   ninguno.
4. **MenteE Code 3B** (53.567 trayectorias verificadas, Apache-2.0) hace
   **1/6**, empatando con un 8B genérico: más datos sin *assistant-only loss*
   no bastan, y su HumanEval cayó de 94 % a 50 %.
5. **OpenSet no es una opción**: 0/3 en dos protocolos; en `block` sí parchea,
   pero falla la semántica, y su motor es CPU a 11–17 tok/s.

## 4. Decisión

- **Parar** el barrido de variantes 3B: mismo base, mismo resultado.
- La única vía con literatura y viabilidad local es **T1: trayectorias
  verificadas** (`DOCS/INVESTIGACION_14_TRAYECTORIAS_2026-12-24.md`).
- Alternativa explícita (requiere decisión del operador): **escalada local a
  7–8B**, ya medida en **1/6**, con coste de GPU mucho mayor.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
