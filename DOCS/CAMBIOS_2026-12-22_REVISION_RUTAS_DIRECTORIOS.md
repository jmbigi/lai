# Cambio 2026-12-22 — Pistas de ruta: mensajes en español y rutas de Windows

**Regla 10:** registro antes/después.
**Regla 15:** tests que pueden fallar.
**Regla 16:** propósito medible (evitar que un modelo pequeño pierda iteraciones).
**Regla 17:** fuentes de la biblioteca estándar de Rust.
**Regla 22:** cambio con verificación reproducible.
**Estado:** implementado y verificado en local.

---

## 1. Problema (antes)

Los cambios locales de la rama `windows` añadieron dos guards que devuelven
mensajes en español cuando `read_file` o `write_file` reciben un directorio:

```text
la ruta es un directorio, no un archivo
```

Al revisarlos aparecieron tres defectos:

1. **Regresión de recuperación:** `directory_as_file_hint` solo reconocía
   `Is a directory (os error 21)` (mensaje del sistema en inglés). Los nuevos
   mensajes en español no activaban la pista que lista el contenido real del
   directorio, así que el modelo pequeño perdía la ayuda justo en el caso que
   el guard pretendía mejorar.
2. **Rutas absolutas de Windows:** `nearby_files_hint` separaba el encabezado
   del error por el primer `:`. En `read_file C:\repo\nota.txt: ...` cortaba en
   la unidad (`C`) y no podía extraer la ruta. Después hacía un
   `strip_prefix` sobre texto y dejaba un `\` inicial, por lo que podía listar
   el directorio equivocado.
3. **Nombre base en Windows:** `tool_name_path` separaba el nombre base solo
   por `/`, de modo que una ruta `C:\repo\todo.md` no se reconocía como nombre
   de herramienta.

Además, construir la ruta mostrada con `replace('\\', "/")` podía alterar un
nombre Unix que contuviera una barra invertida literal.

## 2. Cambio (después)

- Nuevo helper `error_path_from_message`:
  - separa el encabezado por `": "` (no por `:`), por lo que conserva `C:`;
  - toma el resto tras el nombre de la herramienta, conservando espacios en la
    ruta;
  - devuelve `None` si no hay una ruta reconocible.
- `nearby_files_hint`:
  - interpreta rutas absolutas con `Path::strip_prefix(root)`, comparando
    componentes y no texto;
  - rechaza rutas fuera del workspace y componentes `ParentDir`, `Prefix` o
    `RootDir` en la parte relativa;
  - construye la ruta mostrada uniendo componentes `Normal` con `/`, sin
    sustituir barras invertidas dentro de nombres.
- `directory_as_file_hint` reconoce también `es un directorio`.
- `tool_name_path` usa el mismo parser y acepta `/` y `\` como separadores.
- Tests nuevos:
  - `missing_path_hint_handles_absolute_paths` (ruta absoluta, ruta con
    espacios y ruta fuera del workspace);
  - mensaje español en `directory_as_file_hint_lists_real_entries`;
  - `read_file_rejects_directories_with_an_actionable_error` (incluye
    `working_dir` relativo);
  - `write_file_rejects_a_directory_target_without_touching_it`;
  - ruta absoluta en `tool_name_as_path_detects_tool_confusion`.

## 3. Verificación

```text
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --lib
```

Resultado local: `814 passed; 0 failed; 12 ignored` en la librería al cerrar
este cambio. La suite posterior, con el test de timeout de `auto`, reporta
`815 passed; 0 failed; 12 ignored`.
La suite completa se ejecuta además con `cargo test` (ver salida adjunta en el
informe de la sesión).

## 4. Lo que este cambio NO hace

- No revierte los commits automáticos que crearon
  `lai_rust/data/hello.py`; son artefactos del bucle `lai auto` y se reportan
  por separado.
- No cambia el modelo, la configuración de servicios ni el tablero de 20
  categorías.
- No promete que un modelo pequeño acierte siempre: solo evita perder la pista
  determinista cuando la ruta es un directorio o una ruta absoluta de Windows.

## 5. Fuentes (Regla 17)

- Rust std, `Path::strip_prefix`:
  <https://doc.rust-lang.org/std/path/struct.Path.html#method.strip_prefix>
  — compara componentes completos y devuelve el resto que, unido a la base,
  reconstruye la ruta.
- Rust std, `Component`:
  <https://doc.rust-lang.org/std/path/enum.Component.html>
  — variantes `Prefix`, `RootDir`, `CurDir`, `ParentDir` y `Normal`; en Windows
  `Prefix` representa `C:` o `\\servidor\share`.
- Rust std, `Path::join` (misma página de `Path`) — en Windows una ruta con
  raíz sin prefijo reemplaza el destino; un prefijo sin raíz ignora el destino.
