# Pre-registro: SWE con contexto real de 16k en el servidor (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 13, 14, 15, 18, 21, 22, 24, 26.
**Requisito:** REQ-061. **Categoría:** 14.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Bloqueo medido que se resuelve

`retry8-numctx-20261218` demostró que el cliente declara 16 384 tokens (8/8
logs) pero **Ollama carga `context_length = 4096`** vía
`/v1/chat/completions` (`/api/ps`): el `num_ctx` del cuerpo se ignora en ese
endpoint. El servidor trunca el prompt y el modelo pierde lo que acaba de leer
(placeholders en 5/8 logs).

Hasta ahora **ninguna** conclusión sobre el efecto del contexto en SWE es
válida, porque el contexto real nunca fue 16k.

## 2. Intervención (una variable)

Reiniciar el servidor Ollama con `OLLAMA_CONTEXT_LENGTH=16384` y **verificar en
`/api/ps`** que la ventana efectiva es 16 384 antes de correr. Nada más cambia:
mismo modelo, mismo binario, mismas 8 instancias, misma configuración.

Nota: el servidor Ollama es un proceso compartido; se reinicia de forma
controlada (PID concreto, sin matar procesos ajenos) y se restaura al terminar
si el operador lo requiere.

## 3. Hipótesis

- **H-C1:** con 16k efectivos, al menos **1 de las 8** produce parche no vacío
  (las 4 corridas anteriores con 8k/4k efectivos dieron 0/8).
- **H-C2:** la tasa de placeholders baja respecto de 5/8
  (`<path>`, `old_code_here`, `start_line: "N"`).
- **H-C3:** no aumentan timeouts ni errores de infraestructura.

Predicción honesta: H-C1 incierta; H-C2 plausible. Si ambas fallan, el contexto
no es el cuello y el siguiente paso es capacidad (campaña con 1.7b) o
localización más fina (línea/hunk).

## 4. Diseño congelado

| Elemento | Valor |
|---|---|
| Instancias | las mismas 8 del piloto (`django-12209`, `pytest-5809`, `sklearn-14141`, `astropy-12907`, `astropy-13033`, `astropy-13236`, `sphinx-8595`, `sympy-20916`) |
| Modelo | `qwen2.5-coder:7b` (Ollama, GPU) |
| Servidor | `OLLAMA_CONTEXT_LENGTH=16384`, verificado en `/api/ps` antes de correr |
| Binario | `swebench/bin/lai` recompilado (incluye `num_ctx` derivado del entorno) |
| Config | perfil `full`, 10 iteraciones, `--context-window 16384`, timeout 1800 s, red host |
| Evaluación | `evaluate.py` oficial, timeout 1800, red none |
| Registro | fila `retry8-ctx16k-20261218` |
| Comparación | contra `retry8-numctx-20261218` (misma config, contexto efectivo 4k) |

## 5. Regla de decisión

1. Si H-C1 se cumple → se documenta y se reporta n=8 PRELIMINAR; si hay
   resueltas, con denominador 8.
2. Si H-C2 se cumple y H-C1 no → avance de mecanismo; el cuello pasa a
   capacidad y se propone campaña con `qwen3:1.7b`.
3. Si nada cambia → el contexto no era el cuello; se publica negativo.
4. Timeouts/infra se cuentan aparte y se investigan antes de concluir.

## 6. Límites

- n=8 PRELIMINAR; muestra por disponibilidad; un modelo y un binario.
- Comparación entre corridas (no pareada por instancia).
- Reiniciar el servidor introduce una diferencia de estado; se mitiga corriendo
  las 8 en la misma sesión de servidor y verificando `/api/ps` al inicio.

## 7. Referencias

Ollama `OLLAMA_CONTEXT_LENGTH` / `num_ctx`; Regla 14 (presupuesto real);
SWE-agent/ACI (arXiv:2405.15793) sobre la importancia del contexto en agentes.
Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
