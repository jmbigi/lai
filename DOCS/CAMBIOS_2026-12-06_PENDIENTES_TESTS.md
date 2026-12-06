# Cambios 2026-12-06 — Pendientes: tests de los cuatro componentes

**Regla 10** — registro antes/después del cierre de `ESTADO_2026-12-06` §4.1–4.2.

## Antes

- `HybridRagBudget`, `RaplMonitor` y `extract_symbols_tree_sitter` no tenían
  tests de su comportamiento real; solo existían pruebas de `condense`.
- El decodificador especulativo del gateway no tenía ningún test Go.
- Los tests nuevos destaparon tres defectos reales:
  1. `extract_rust_name` solo miraba `identifier`, así que `struct`/`enum`/
     `trait` (nombre en `type_identifier`) no aparecían en el RepoMap.
  2. `extract_key_entities` tomaba `parts[1]` también para `pub fn`, de modo que
     registraba `fn` en vez del nombre de la función.
  3. `VerifyDraftTokens` construía `json.RawMessage(fmt.Sprintf("\"%s\"", prompt))`.
     Un prompt con salto de línea o comillas no es JSON válido, `json.Marshal`
     fallaba y el verificador **aceptaba todos los borradores en silencio**.

## Después

- `context_budget.rs`: tests de embedding normalizado, coseno (identidad,
  ortogonalidad, longitud distinta), `score_relevance` con caché,
  `extract_key_entities` y `condense_hybrid` con presupuesto.
- `benchmark/rapl.rs`: `fake_powercap` construye un árbol temporal; tests de
  descubrimiento, suma de zonas, error sin `powercap`, `stop` sin `start`,
  delta µJ→Wh, filtro `LAI_RAPL_ZONES` y `measure`.
- `repomap.rs`: tests de símbolos por lenguaje (Rust, Python, JS, Go, C/C++),
  *fallback* regex y `RepoMap` sobre un repositorio temporal multi-lenguaje.
- `gateway-go/speculative_test.go`: URLs por defecto/override, generación de
  borradores con `httptest`, aceptación y rechazo por umbral, fallback sin
  borradores y aceptación total.
- Correcciones:
  - `extract_rust_name` acepta `type_identifier`.
  - `extract_cpp_name` acepta `function_declarator`, `pointer_declarator` y
    `type_identifier`; `extract_go_name` entra en `type_spec`.
  - `function_definition` de C/C++ ya no se pierde frente al de Python.
  - `extract_key_entities` usa el índice correcto tras `pub fn`/`async fn`.
  - `VerifyDraftTokens` y las respuestas de `GenerateWithSpeculation` usan
    `json.Marshal` para el contenido, no `fmt.Sprintf` con comillas.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | **527 passed**, 21 ignored, 0 failed |
| `cd gateway-go && go test ./...` | OK (6 tests nuevos) |
| `python3 scripts/check_metarules.py` | OK (103) |
| `python3 scripts/check_docs_stats.py` | OK |

## Límites declarados

- `SpeculativeDecoder` E2E con modelos reales y RAPL con hardware real siguen
  sin ejecutarse; se declaran como tales.
- Los tests Go usan `httptest`: verifican el protocolo y el flujo, no la
  calidad del modelo borrador.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
