# Cambios 2026-12-11 — guardas de escritura y read-before-edit

Registro antes/después (Regla 10) de la revisión de los commits de las últimas
24 h (`68e770b..a8e283d`). La evidencia se ejecutó en este equipo; las cifras
externas se citan como externas (Reglas 11 y 17).

- **Autor:** jmbigi
- **Assisted-by:** DeepSeek V4.1 Flash (opencode)
- **Revisión humana:** pendiente

## 1. Alcance revisado

| Commit | Tema |
|---|---|
| `68e770b` | Portabilidad Windows, fallback de tools, LoRA en CPU |
| `7c359db` | `write_file` bloquea cualquier archivo existente |
| `e46d1ab` | `write_file` permite reescritura con "verificación AST" por regex |
| `f66a38f` | Tracker read-before-edit y `read_file` numerado por defecto |
| `a8e283d`, `4f778b3`, … | Commits automáticos de `lai auto` sobre `test-project/` |

## 2. Hallazgos

### 2.1 `write_file` revertía justo el cambio que la tarea pide

La verificación de `e46d1ab` comparaba el cuerpo de **todas** las funciones
existentes y devolvía error ante cualquier diferencia. Como una tarea normal
consiste en corregir el cuerpo de una función, la reescritura "whole file"
siempre se revertía. Evidencia ejecutada antes del arreglo:

```text
$ cargo test --lib write_file_allows_rewriting_a_function_body
thread ... panicked at src/tools.rs:3202:
called `Result::unwrap()` on an `Err` value:
write_file REVERTIDO: verificación AST falló -
Cuerpo de función 'add' modificado sin autorización explícita. Archivo restaurado.
test result: FAILED. 0 passed; 1 failed
```

Además, la implementación no era un AST: usaba regex. Fallaba con llaves
anidadas (`[^}]*`), con líneas en blanco en Python (el cuerpo se cortaba en la
primera), con funciones genéricas (`fn foo<T>`) y no revisaba bloques `impl`.
No se podía afirmar "verificación AST" (Reglas 15 y 17).

### 2.2 El test del caso Django se invirtió

`write_file_refuses_to_destroy_a_large_file` pasó de exigir el bloqueo a
afirmar que destruir 1911 líneas era correcto. Se perdió la regresión del
piloto (1911 líneas del core de Django sustituidas por 18). Un test que afirma
la conducta contraria a la guarda no protege nada (Regla 15).

### 2.3 El tracker de lectura no era operativo

- Registraba la ruta tal cual, pero `read_file` resuelve rutas y `edit` no:
  la misma ruta podía no coincidir.
- No se actualizaba tras una escritura propia: la segunda edición de la misma
  sesión se habría rechazado como "archivo modificado".
- `record_read` se ignoraba con `let _ =` (error silencioso, P1.26).
- `ttl` no se leía en ninguna parte (dead code).

### 2.4 La línea base no compilaba limpia

`cargo clippy --all-targets -- -D warnings` fallaba con tres problemas
introducidos en los commits revisados: faltaba `anyhow::Context` en
`sandbox_crossplatform.rs`, sobraba `path_buf` en `tools.rs` y
`init_wizard.rs` tenía un `collapsible_if`. El mensaje de `68e770b` afirmaba
que clippy pasaba; no era cierto en este árbol.

### 2.5 Deriva de documentación y prompts

- `CHANGELOG.md` decía que `write_file` bloquea cualquier archivo existente,
  pero `e46d1ab` ya lo permitía.
- Los system prompts (Full y Lazy) decían "reverts if untouched functions
  change", que describe la conducta que se elimina en este cambio.
- El schema de `write_file` no declaraba `allow_shrink` ni
  `allow_manifest_overwrite`, aunque el código los leía.

### 2.6 Artefactos de `lai auto`

`lai_rust/hello.py` (`print('Hello World')`) y varios commits automáticos en
`test-project/` son residuos de las corridas de prueba. No se borraron en esta
revisión (P0.3); quedan como pendiente explícito en la sección 7.

## 3. Investigación externa (Regla 17)

| Fuente | Hallazgo | Aplicación |
|---|---|---|
| [Aider: code editing benchmarks](https://aider.chat/docs/benchmarks.html) y [edit formats](https://aider.chat/docs/more/edit-formats.html) | El formato "whole file" es el más fiable para modelos pequeños; aider lo usa por defecto en modelos débiles (p. ej. Qwen2.5-Coder-1.5B) | Se mantiene `write_file` whole-file como vía válida, en vez de bloquearlo |
| [Análisis de las file tools de Claude Code](https://blog.lienjack.com/en/blog/AI/Claude%20code/05-1-file-tools) y [bug de falsos positivos](https://github.com/anthropics/claude-code/issues/12462) | Read-before-edit compara el contenido (hash/mtime) y **actualiza el estado tras escribir**; el mtime solo produce falsos positivos | Clave canónica + SHA-256, actualización tras escritura propia y comparación de contenido |
| [CODESTRUCT (ACL 2026, arXiv:2604.05407)](https://arxiv.org/abs/2604.05407) | Editar sobre entidades AST con validación sintáctica reduce parches vacíos (GPT-5-nano: 46.6 % → 7.2 %) | Verificación tree-sitter antes de escribir y rechazo de errores de sintaxis |
| [NeuroAST (IEEE 11754088)](https://ieeexplore.ieee.org/document/11754088) | La comparación estructural detecta el 100 % de fallos estructurales (símbolos perdidos), pero solo 22–24 % de cambios semánticos que preservan la estructura | Se bloquean símbolos perdidos y sintaxis inválida; **no** se bloquean cambios de cuerpo |
| [CleanCode (IRJET)](https://irjet.net/archives/V13/i10/IRJET-V13I10145.pdf) | Validación con tree-sitter: 98.6 % de salidas sintácticamente válidas frente a 74.1 % con prompting ingenuo | Refuerza el uso de tree-sitter como verificador rápido |

La referencia interna "Big Iron 2026-11-19: 7/7 vs 2/7" no se pudo localizar ni
en el repositorio ni en internet. No se usa como evidencia en el código; la
justificación verificable es el benchmark público de Aider.

## 4. Antes / después

| Aspecto | Antes | Después |
|---|---|---|
| `write_file` sobre archivo existente | Verificación regex **después** de escribir; cualquier cambio de cuerpo se revertía | Verificación tree-sitter **antes** de escribir; permite cambiar cuerpos |
| Pérdida de funciones/clases | Detectaba nombres con regex, con falsos negativos | Multiconjunto de símbolos tree-sitter; rechaza símbolos perdidos |
| Sintaxis inválida | No se comprobaba en `write_file` | Se rechaza si el original era válido y el nuevo no |
| Recorte destructivo | Guarda eliminada en `7c359db`/`e46d1ab` | Restaurada: ≥40 líneas y <25 % requiere `allow_shrink: true` |
| Archivo si la verificación falla | Se escribía y se intentaba revertir | No se toca (se verifica antes) |
| Tracker read-before-edit | Ruta sin canonicalizar, sin actualización tras escribir, errores silenciosos | Ruta canónica, actualización tras escritura, errores propagados |
| `read_file` | `numbered` por defecto `false` | `numbered` por defecto `true`; schema y prompts coherentes |
| Schema `write_file` | Sin `allow_shrink` ni `allow_manifest_overwrite` | Ambos declarados |
| `cargo clippy -D warnings` | Fallaba | Pasa |

## 5. Verificación

| Comando | Resultado |
|---|---|
| `cargo test --lib write_file_` | 16 passed, 0 failed |
| `cargo test --lib file_tracker` | 2 passed, 0 failed |
| `cargo test --lib read_file_` | 8 passed, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | Pasa |
| `cargo test` (suite completa) | 729 passed, 0 failed, 36 ignored |
| `python3 scripts/check_metarules.py` | OK (110 comprobaciones) |
| `python3 scripts/check_docs_index.py` | OK (4 comprobaciones) |
| `python3 scripts/check_tests.py` | OK (sin tests vacíos) |

### 5.1 Salida completa

- `cargo test`: **729 passed, 0 failed, 36 ignored** (707 en la librería + 22 de
  integración; los ignorados requieren llama.cpp/gateway real o son doc-tests).
- `cargo fmt --check`: OK.
- `cargo clippy --all-targets -- -D warnings`: OK.
- `python3 scripts/check_metarules.py`: OK (110 comprobaciones).
- `python3 scripts/check_docs_index.py`: OK (4 comprobaciones; se corrigió un
  enlace roto preexistente a `docs/SWE_PILOT_GUIDE.md`).
- `python3 scripts/check_tests.py`: OK (ningún test vacío ni skip silencioso).

## 6. Límites

- Los tests son sintéticos y no se midió con un modelo real en esta revisión:
  no se afirma mejora de pass@k ni de tasa de éxito (Regla 12).
- La verificación **no** detecta cambios semánticos dentro de un cuerpo que
  conserve la estructura; es una limitación conocida de los verificadores
  estructurales (NeuroAST).
- Si el archivo original ya tenía errores de sintaxis, se omite la comparación
  de símbolos para no culpar a la reescritura de errores preexistentes.
- `LAI_ENFORCE_READ_BEFORE_EDIT` sigue siendo opt-in para no romper flujos
  existentes sin medición; activarlo por defecto requiere una corrida con
  modelo real (Regla 18).
- La comparación cubre las entidades que reconoce `repomap`
  (fn/class/struct/trait/impl/mod/const/type); no cubre interfaces TypeScript
  ni declaraciones exóticas.
- El repo map sigue usando la gramática JavaScript para TypeScript; el
  verificador de escritura usa la gramática TypeScript. Son rutas separadas.

## 7. Pendientes

- Decidir si se elimina `lai_rust/hello.py` (artefacto de `lai auto`).
- Corregir la anotación de `test-project/python-demo/math_utils.py::divide`
  (`-> int` devuelve un `float`).
- Medir la guarda nueva con un modelo local (n ≥ 30) antes de afirmar una
  mejora de éxito (Reglas 12 y 18).
- Evaluar read-before-edit por defecto tras esa medición.

## 8. Referencias

- Aider benchmarks: <https://aider.chat/docs/benchmarks.html>
- Aider edit formats: <https://aider.chat/docs/more/edit-formats.html>
- Claude Code file tools: <https://blog.lienjack.com/en/blog/AI/Claude%20code/05-1-file-tools>
- Claude Code falso positivo de archivo modificado: <https://github.com/anthropics/claude-code/issues/12462>
- CODESTRUCT: <https://arxiv.org/abs/2604.05407>
- NeuroAST: <https://ieeexplore.ieee.org/document/11754088>
- CleanCode: <https://irjet.net/archives/V13/i10/IRJET-V13I10145.pdf>
