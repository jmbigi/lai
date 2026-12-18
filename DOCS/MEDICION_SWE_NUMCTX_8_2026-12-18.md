# Medición: `num_ctx` alineado con el presupuesto (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_SWE_NUMCTX_8_2026-12-18.md`.
**Reglas:** 12, 13, 14, 18, 21, 22, 24, 26. **REQ-061. Categoría 14.**
**Registro:** `retry8-numctx-20261218`. **Etiqueta:** PRELIMINAR (n=8).

---

## 1. Bug corregido en el cliente

`LlmClient` enviaba **`num_ctx = 8192` fijo** aunque `LAI_CONTEXT_WINDOW=16384`.
Ahora se deriva de la variable (`parse_num_ctx`, mínimo 512, `None` si no hay
valor válido) y hay test de regresión. El presupuesto de `lai` y la ventana
declarada ya coinciden (Regla 14).

## 2. Resultado de la corrida (n=8)

| Corrida | Parches | Resueltas | Infra | Ventana efectiva |
|---|---:|---:|---:|---|
| `retry8-localizacion-20261218` | 0/8 | 0/8 | 0 | 8192 (cliente) |
| `retry8-readbefore-20261218` | 0/8 | 0/8 | 0 | 8192 (cliente) |
| `retry8-numctx-20261218` | **0/8** | **0/8** | 0 | **16384 declarados** |

Wilson `[0 – 32,4] %` (cota superior ≈3/n). H-N1 **falsada**; H-N3 se cumple
(sin timeouts ni infra).

## 3. Lo que sí quedó verificado (y un hallazgo nuevo)

- El binario **declara** 16 384 tokens en los 8 logs (`Context window: 16384`),
  así que el arreglo del cliente funciona.
- **Pero Ollama carga el modelo con `context_length = 4096`** (medido en
  `/api/ps` durante la corrida) cuando se usa el endpoint compatible
  `/v1/chat/completions`: el `num_ctx` del cuerpo **no se aplica** en esa ruta.
  El truncado del servidor persiste, ahora a 4 096.
- Los placeholders siguen apareciendo en **5 de 8** logs
  (`old_code_here`, `<path>`, `start_line: "N"`): H-N2 **no se cumple**.

Esto convierte la hipótesis anterior («`num_ctx` mal puesto») en un hallazgo más
preciso: **el cliente no puede fijar la ventana por esta vía**; hay que fijarla
en el servidor (`OLLAMA_CONTEXT_LENGTH` al arrancar Ollama, o API nativa
`/api/chat` con `options.num_ctx`).

## 4. Decisión

- **Nota 14 permanece en 45.** Cuarto 0/8 consecutivo en SWE con este modelo.
- Se conserva el arreglo del cliente (coherencia presupuesto/ventana, con test);
  es correcto aunque el endpoint compatible lo ignore.
- **Pendiente identificado y acotado** (no ejecutado):
  1. arrancar Ollama con `OLLAMA_CONTEXT_LENGTH=16384` y repetir las 8;
  2. o usar el endpoint nativo `/api/chat` con `options.num_ctx`.
  Sin uno de los dos, cualquier conclusión sobre el efecto del contexto en SWE
  es inválida y no se intenta.

## 5. Límites

- n=8 PRELIMINAR; muestra por disponibilidad; un modelo.
- Comparación entre corridas.
- El contador de placeholders es un indicador de texto en logs, no una medida
  semántica.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
