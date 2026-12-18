# Pre-registro: campaña SWE con qwen3:1.7b, 8 instancias (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 13, 14, 18, 19, 21, 22, 24, 26.
**Requisito:** REQ-061. **Categorías:** 14 (y 12).
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Contexto medido

Con `qwen2.5-coder:7b` y contexto real 16k, las 8 instancias dieron **1/8
parches evaluables y 0/8 resueltas**; el parche salió inválido
(`IndentationError`, bucles duplicados). Conclusión previa: el cuello es la
**capacidad de corrección**, no el arnés.

En el arnés sintético, la escalera medida es:

| Modelo | `tasks_v1` | Canario |
|---|---:|---:|
| 0,5B | 3/32 | 1/16 |
| **qwen3:1.7b (≤3B)** | **28/32** | **12/16** |
| qwen2.5-coder:7b | 31/32 | 14/16 |

`qwen3:1.7b` es **≤3B** (Regla 19) y cierra tareas en el arnés. Pero **nunca se
midió en SWE real**; sus únicas corridas SWE registradas son de otro régimen
(`piloto-20261214`, perfil distinto, 1/35).

## 2. Hipótesis

- **H-Q1:** `qwen3:1.7b` produce al menos **1 parche evaluable** en las 8
  (igual que el 7b con 16k).
- **H-Q2:** su tasa de parches **no es peor** que la del 7b en estas mismas 8
  (1/8).
- **H-Q3:** si produce parche, ¿resuelve? Se reporta con denominador 8.

Predicción honesta: H-Q1 plausible; H-Q2 incierta (es 4× menor en parámetros);
H-Q3 improbable.

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Instancias | las mismas 8 del piloto y reintentos |
| Modelo | `qwen3:1.7b` (Ollama, ≤3B) |
| Servidor | `OLLAMA_CONTEXT_LENGTH=16384` (verificado en `/api/ps`) |
| Binario | `swebench/bin/lai` recompilado (parser CLI, localización, read-before-edit disponible) |
| Config | perfil `full`, 10 iteraciones, `--context-window 16384`, timeout 1800 s |
| Evaluación | `evaluate.py` oficial, timeout 1800, red none |
| Registro | fila `retry8-qwen3-1.7b-20261218` |
| Comparación | contra `retry8-ctx16k-20261218` (7b, mismas 8, mismo arnés y contexto) |

## 4. Regla de decisión

1. Si H-Q1 y H-Q2 se cumplen → hay un modelo **≤3B** competitivo en SWE real;
  se documenta con n=8 PRELIMINAR y se propone especializarlo.
2. Si H-Q1 se cumple y H-Q2 no → se documenta la brecha y se mantiene el 7b
  como escalada medida.
3. Si no produce parche → se publica negativo: el 1.7b no basta para SWE real
  aunque cierre tareas sintéticas.
4. Infra se cuenta aparte.

## 5. Límites

- n=8 PRELIMINAR; muestra por disponibilidad; comparación entre modelos no
  pareada por instancia.
- `qwen3:1.7b` es de razonamiento: parte del presupuesto se va en pensamiento;
  no se usa `LAI_OLLAMA_THINK=0` aquí para no cambiar dos variables.
- El servidor es compartido; se verifica la ventana efectiva antes.

## 6. Referencias

Qwen3 (arXiv:2505.09388, advierte que «pequeño» no siempre basta), Mingbird
(arXiv:2610.02001), SWE-agent/ACI (arXiv:2405.15793). Cifras externas =
contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
