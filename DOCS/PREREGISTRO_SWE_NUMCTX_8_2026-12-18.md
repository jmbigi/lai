# Pre-registro: alinear `num_ctx` real con el presupuesto (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 13, 14, 15, 18, 21, 22, 24, 26.
**Requisito:** REQ-061 / REQ-054. **Categoría:** 14 (y 10).
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Bug medido

En la corrida `retry8-readbefore-20261218` el modelo leía el archivo y luego
emitía placeholders (`<path>`, `old_code_here`, `start_line: "N"`) tras
«Contexto condensado: 34506 → 27680 caracteres».

Causa raíz encontrada en el código: `LlmClient` enviaba **`num_ctx = 8192`
fijo** a Ollama, mientras `run_eval.py` pasa `LAI_CONTEXT_WINDOW=16384`. `lai`
presupuestaba 16 384 tokens pero el servidor truncaba a 8 192: el contenido
recién leído se perdía en el truncado del servidor, no en la condensación de
`lai`. Es un desajuste presupuesto ↔ ventana real (Regla 14).

## 2. Cambio (una variable)

`ollama_num_ctx()` / `parse_num_ctx()` en `llm.rs`: el `num_ctx` enviado se
deriva de `LAI_CONTEXT_WINDOW` (mínimo 512; `None` si no hay valor válido, sin
inventar). Sustituye los 8 `Some(8192)` fijos. Test
`num_ctx_follows_context_window_env`.

## 3. Hipótesis

- **H-N1:** con `num_ctx` = 16 384, al menos **1 de las 8** produce parche (las
  anteriores dieron 0/8).
- **H-N2:** la tasa de placeholders en los logs baja respecto de
  `retry8-readbefore-20261218` (indicador leading: `<path>`, `old_code_here`,
  `start_line` no numérico).
- **H-N3:** no aumentan timeouts ni errores de infraestructura.

Predicción: H-N2 plausible; H-N1 incierta (el 7b resolvió 31/32 sintético pero
0/62 en SWE con otro régimen).

## 4. Diseño congelado

| Elemento | Valor |
|---|---|
| Instancias | las mismas 8 del piloto/reintentos |
| Modelo | `qwen2.5-coder:7b` (Ollama, GPU) |
| Binario | recompilado de este árbol (`swebench/bin/lai`) |
| Config | perfil `full`, 10 iteraciones, `--context-window 16384`, timeout 1800 s, red host |
| Variables | **sin** `LAI_ENFORCE_READ_BEFORE_EDIT` (se compara con readbefore solo como referencia; la variable de este experimento es `num_ctx`) |
| Evaluación | `evaluate.py` oficial, timeout 1800, red none |
| Registro | fila `retry8-numctx-20261218` |
| Verificación del mecanismo | `ollama ps` durante la corrida debe mostrar contexto 16384 |

## 5. Regla de decisión

1. Si H-N1 se cumple → se documenta; si hay resueltas se reporta n=8 PRELIMINAR.
2. Si H-N2 se cumple pero H-N1 no → es un avance de mecanismo (se conserva el
   arreglo, que además corrige el presupuesto) y se propone la siguiente etapa.
3. Si no cambia nada → se publica negativo y se descarta el desajuste como
   causa principal.
4. Timeouts/infra se cuentan aparte; si aparecen, se investiga antes de
   concluir.

## 6. Límites

- n=8 PRELIMINAR; muestra por disponibilidad; un modelo y un binario.
- Comparación entre corridas.
- El cambio es global (afecta a cualquier uso de Ollama): se conserva solo si
  no degrada; el arreglo de coherencia presupuesto/ventana es correcto por
  diseño aunque el efecto en SWE sea nulo.

## 7. Referencias

Regla 14 (minimizar tokens sin degradar corrección), Ollama `num_ctx`, Aider
benchmark citado en el propio código. Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
