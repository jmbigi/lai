# Correcciones de medición: tool calls JSON y Dafny (2026-12-06)

Dos bugs reales encontrados al ejecutar las mediciones del plan maestro. Ninguno
se veía en los tests existentes.

---

## 1. El agente no ejecutaba las tool calls del modelo

### Síntoma

Al comparar lai contra opencode con el mismo modelo (`qwen2.5-coder:7b`), lai
creó **0 archivos** en las 5 tareas. La traza mostraba:

```text
--- Iteration 1 of 4 ---
{"name": "find_files", "arguments": {"pattern": "hello.py"}}
{"name": "bash", "arguments": {"command": "touch hello.py"}}
↻ No tool call emitted; asking the model to act (1/3)
```

El modelo **sí** pedía la acción; lai no la reconocía.

### Causa

Ollama, con el endpoint compatible `/v1/chat/completions`, **no emite
`tool_calls` nativos** para este modelo. Verificado directamente:

```bash
curl -s http://localhost:11434/v1/chat/completions -d '{"model":"qwen2.5-coder:7b", ..., "tools":[...], "tool_choice":"auto"}'
# → "tool_calls": null
# → "content": "{\"name\": \"write_file\", \"arguments\": {...}}"
```

El modelo devuelve el JSON en el texto. Los dos fallbacks existentes solo
cubrían vallas ```` ```json ```` y XML; ninguno el JSON desnudo por línea.

### Corrección

Tercer fallback `parse_bare_json_tool_calls` (`commands.rs`):

- Solo acepta líneas que empiezan por `{` y terminan en `}`.
- Reutiliza `parse_tool_call_json`, que ya valida nombre de herramienta y
  argumentos objeto.
- No inventa llamadas: prosa o JSON incompleto se ignoran.

5 tests nuevos cubren el formato, varias llamadas por respuesta, alias
(`tool`/`name`), y el rechazo de prosa o JSON sin herramienta.

**Efecto verificado:** las llamadas se ejecutan (`🔧 Executing 1 tool call(s)`).
El modelo sigue cometiendo errores de contenido (elige `edit` sobre un archivo
que no existe), pero eso es capacidad del modelo, no del parser.

---

## 2. Dafny reportaba SAFE un programa incorrecto

### Síntoma

```text
$ lai verify-external dafny bad.dfy --required
Verificación externa [dafny]: SAFE → SUCCESS
```

`bad.dfy` es un programa que Dafny rechaza:

```dafny
method Broken(x: int) returns (y: int)
  ensures y > x
{ y := x; }
```

### Causa

```rust
// antes
if lower.contains("dafny program verifier finished with") && lower.contains("verified") {
    (ExternalVerdict::Safe, None)
}
```

La salida real de fallo es:

```text
Dafny program verifier finished with 0 verified, 1 error
```

Contiene la palabra `verified`, así que pasaba la comprobación.

### Corrección

`dafny_counts()` extrae los recuentos numéricos del resumen y decide:

| verified | errors | Veredicto |
|---:|---:|---|
| 1 | 0 | `Safe` |
| 0 | 1 | `Unsafe` |
| 2 | 1 | `Unsafe` |
| 0 | 0 | `Unknown` (no se probó nada) |

**Efecto verificado:**

```text
$ lai verify-external dafny good.dfy   → SAFE → SUCCESS      (exit 0)
$ lai verify-external dafny bad.dfy    → UNSAFE → BLOCKED    (exit 2)
```

### Por qué el test no lo detectó

El test anterior usaba un formato **inventado**:

```rust
let output = "Dafny program verifier finished with 0 errors, verified";
```

Ese texto no lo produce Dafny 4.11. Con datos inventados, el test aprobaba
mientras el comportamiento real era un falso positivo de seguridad. Los tests
nuevos usan la salida real capturada en este equipo.

---

## 3. Lección aplicable a todo el proyecto

Ambos bugs comparten la misma forma: **el test usaba una suposición en lugar de
una observación**.

- Un formato de tool call que el modelo no emite.
- Un mensaje de Dafny que el binario no produce.

La Regla 15 exige tests que puedan fallar. Estos *podían* fallar, pero solo
frente a la suposición equivocada, no frente al sistema real. Por eso la
medición con el binario de verdad es parte de la verificación, no un extra.

---

## Verificación

| Comprobación | Resultado |
|---|---|
| `cargo test` | 597 passed, 35 ignored, 0 failed |
| `cargo clippy -D warnings` / `fmt` | OK |
| `check_tests.py` | 0 tests vacíos |
| `verify-external dafny good.dfy` | `SAFE → SUCCESS`, exit 0 |
| `verify-external dafny bad.dfy` | `UNSAFE → BLOCKED`, exit 2 |
| `auto` con qwen2.5-coder:7b | las tool calls JSON se ejecutan |
