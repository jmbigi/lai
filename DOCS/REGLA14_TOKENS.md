# Regla 14: optimizar el número de tokens

**Vigente desde:** 2026-12-06
**Alcance:** todo uso de IA y de modelos en `lai`.
**Verificación:** `lai tokens` (comando determinista, falla si el coste fijo no
cabe en la ventana).

---

## 1. Por qué es una regla, no una preferencia

En un modelo local pequeño el token es el recurso escaso. Cada token de prompt
desplaza un token de contexto útil, y el coste no es solo económico: es
**capacidad**.

Medición de este repositorio (`lai tokens --window 4096`):

| Perfil | Herramientas | Tokens de esquema | % de una ventana 4096 |
|---|---:|---:|---:|
| `full` | 27 | 4 195 | **102 %** |
| `lazy` | 9 | 2 226 | 54 % |
| `bash` | 1 | 258 | 6 % |

Un perfil `full` sobre una ventana de 4 096 tokens **no cabe**: no queda espacio
ni para el historial ni para la respuesta. Parte del mal rendimiento que se
atribuía al modelo era, en realidad, un prompt que no cabía.

---

## 2. Reglas operativas

1. **Medir antes de optimizar.** Ninguna afirmación de ahorro sin `lai tokens`.
   Las cifras por caracteres se marcan como estimación (≈3 caracteres/token).
2. **El perfil se deriva de la ventana.** `auto` (por defecto en `auto`) elige el
   perfil más capaz que quepa, no el de costumbre. `full` solo cuando cabe.
3. **Coste fijo auditado.** Esquemas + prompt de sistema se cuentan por turno;
   si superan la ventana, el comando falla en vez de degradar en silencio.
4. **Salidas acotadas.** Toda salida de herramienta tiene presupuesto derivado
   de la ventana, con marcador explícito de truncamiento.
5. **No repetir lo estable.** El prefijo estable va primero y se reutiliza; la
   reutilización se mide, no se supone.
6. **El objetivo es el par (corrección, tokens).** Reducir tokens empeorando la
   resolución no es una mejora y no se publica como tal.

---

## 3. Cómo se verifica

```bash
# Auditoría por perfil; falla si 'full' no cabe en la ventana
lai tokens --window 4096

# Sugerencia de perfil y JSON estable para comparar versiones
lai tokens --window 4096 --json
```

`lai tokens` sale con código 1 si el perfil `full` no cabe: así la regla es
comprobable en CI y no depende de que alguien recuerde aplicarla.

En `auto`:

```text
Context window: 4096 tokens
Token budget: 1640 disponibles (system 409, tools 819, respuesta 1024, margen 204)
Tool profile: Lazy (sugerido por ventana: Lazy)
```

---

## 4. Evidencia medida

| Antes | Después |
|---|---|
| `auto` usaba `full` con cualquier ventana | `auto` deriva el perfil de la ventana |
| 4 195 tokens de esquemas en una ventana de 4 096 | `lazy`: 2 226 tokens, 641 libres para historial |
| El fallo se atribuía al modelo | Parte del fallo era el prompt: con `lazy`, `qwen3:1.7b` generó `rle_encode` correcto (4/4 casos) |

No se afirma que la optimización de tokens mejore por sí sola la resolución; se
afirma que **elimina un fallo que no era del modelo**, y eso se midió.

---

## 5. Límites declarados

- Las cifras son estimaciones por caracteres; el tokenizador exacto del modelo
  cargado no se consulta en `lai tokens` (sí en `auto`, vía `/tokenize`, cuando
  la estimación se acerca al límite).
- El coste del prompt de sistema se audita con el texto real en `auto`; en
  `lai tokens` se cuenta como 0 si no se pasa, y el comando lo indica.
- No hay todavía medición de reutilización de caché por perfil en `lai tokens`.

---

## 6. Referencias internas

- `DOCUMENTACION_REGLAS.md` — Regla 14.
- `lai_rust/src/token_audit.rs` — implementación y 9 tests.
- `lai_rust/src/token_budget.rs` — presupuesto de contexto por tokens.
- `DOCS/INFERENCIA_LOCAL_BAJA_GAMA.md` — contexto de hardware limitado.
