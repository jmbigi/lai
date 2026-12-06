# RepoMap con tree-sitter

**Módulo:** `lai_rust/src/repomap.rs`
**Vigente desde:** 2026-12-06
**Estado:** implementado; tree-sitter con *fallback* a regex.

---

## 1. Objetivo

Dar al agente un mapa de símbolos del repositorio (funciones, structs, clases,
métodos) sin volcar archivos completos en el contexto. El mapa se usa en
`repo_map`, en la recuperación de código y en `to_text_with_query`.

---

## 2. Extracción

`extract_symbols(content, language)` elige parser:

| Lenguaje | Parser |
|---|---|
| Rust | `tree-sitter-rust` |
| Python | `tree-sitter-python` |
| JavaScript / TypeScript | `tree-sitter-javascript` |
| Go | `tree-sitter-go` |
| C / C++ | `tree-sitter-cpp` |
| Otro / parser no disponible | `extract_symbols_regex` |

`extract_symbols_tree_sitter` devuelve `extract_symbols_regex` si
`parser.set_language` falla, de modo que un parser roto degrada a regex en vez
de devolver una lista vacía.

`extract_symbols_regex` reconoce, entre otros:

- `fn`, `pub fn`, `async fn`, `def`, `function`, `class`, `struct`, `enum`,
  `trait`, `impl`, `interface`, `type`, `const`, `static`, `var`, `let`.

`extract_call_names` extrae llamadas y filtra palabras clave del lenguaje para
no contar `if`, `for`, `return`, etc. como referencias.

---

## 3. Construcción e índice

| Método | Comportamiento |
|---|---|
| `RepoMap::new(root)` | Mapa vacío |
| `RepoMap::build(root)` | Recorre el árbol sin caché |
| `RepoMap::build_cached(root)` | Usa `.lai/repomap-cache.json` |
| `build_with_cache(root, path)` | Caché explícita o `None` |
| `cache_path(root)` | `.lai/repomap-cache.json` |
| `to_text(max_chars)` | Texto acotado, orden alfabético |
| `to_text_with_query(max_chars, query)` | Prioriza ruta/símbolos/llamadas y referencias entrantes |
| `find_symbol(name)` | Archivos que definen `name` |
| `files_by_language(lang)` | Filtro por lenguaje |

La caché se invalida por SHA-256 del contenido y por versión del parser: si
cambia el archivo o el extractor, se reindexa.

Directorios omitidos: los de `is_skipped_dir` (`.git`, `node_modules`,
`target`, etc.).

---

## 4. Límites declarados

- El mapa es **sintáctico**, no semántico: no resuelve tipos ni visibilidad.
- `to_text_with_query` trunca con `... (truncated)`; si el archivo importante
  no cabe, se ve el corte, no se finge que el mapa está completo.
- La calidad depende del parser instalado; el *fallback* regex es más pobre
  (por ejemplo, no ve métodos dentro de `impl` anidados complejos).
- No sustituye a leer el archivo antes de editar: `read_file` sigue siendo
  obligatorio para ediciones exactas.

---

## 5. Tests

`cargo test repomap` cubre:

- extracción de llamadas y filtrado de palabras clave;
- símbolos por lenguaje con tree-sitter (Rust, Python, JS, Go, C/C++);
- *fallback* regex cuando el lenguaje es desconocido;
- construcción sobre un repositorio temporal multi-lenguaje y consulta por
  símbolo;
- caché: segunda construcción reutiliza el índice.

---

## 6. Referencias

- `lai_rust/src/repomap.rs`
- tree-sitter: https://tree-sitter.github.io/tree-sitter/
