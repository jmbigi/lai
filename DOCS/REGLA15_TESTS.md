# Regla 15 — Tests eficientes, veraces y efectivos

**Vigente desde:** 2026-12-06
**Verificación:** `python scripts/check_tests.py` (en `make check` y pre-commit).

---

## 1. El principio

> **Un test que nunca falla no es un test.**

Un test sin aserciones, o con un `return` silencioso cuando falta el entorno, no
demuestra nada: ocupa tiempo, infla el conteo y da falsa cobertura. Es peor que
no tenerlo, porque oculta el hueco.

---

## 2. Auditoría: 23 tests que no podían fallar

Al aplicar la regla se encontraron **23 tests preexistentes** en esa situación.

| Categoría | Casos | Ejemplo |
|---|---:|---|
| Sin ninguna aserción | 4 | `let _ = RaplMonitor::new();` |
| Skip silencioso (`return` antes de comprobar) | 19 | `if !sandbox_available() { return; }` |

Distribución: `tools.rs` (13), `sandbox.rs` (3), `landlock_guard.rs` (3),
`benchmark/rapl.rs` (2), `benchmark/memory.rs` (1), `tui.rs` (1),
`verify_signing.rs` (1), `budget_store.rs` (1).

---

## 3. Correcciones aplicadas

| Patrón anterior | Corrección | Por qué |
|---|---|---|
| `let _ = f();` | Aserción sobre el valor real (`abi_version() >= 1`, RSS > 0, etc.) | Ahora falla si el comportamiento cambia |
| `if !sandbox { return; }` | `#[ignore = "requiere bubblewrap"]` + `assert!(disponible)` | Aparece como *ignored*, no como *ok*; al pedirlo, exige el entorno |
| `if !init_git_repo() { return; }` | `assert!(init_git_repo())` | Git es requisito real de esos tests |
| `wrapped_argv()` dependiente de bwrap | `build_command_full(..., &available_status())` | El argv se prueba de forma determinista en cualquier máquina |
| `assert!(granted <= 1)` | `assert_eq!(granted, 1)` | `<= 1` pasaba trivialmente con 0 |
| Helper de proceso hijo como `#[test]` | `#[ignore]` + el padre lo invoca con `--ignored` | No finge ser un test |

**Efecto medido:** de 23 tests que no podían fallar a 0. La suite pasa de
`577 passed / 35 ignored` con todos los tests siendo falsables.

---

## 4. Verificación determinista

`scripts/check_tests.py` analiza el código sin ejecutarlo y detecta:

1. **Tests sin aserción** — ninguna de `assert!`, `assert_eq!`, `assert_ne!`,
   `panic!`, `unwrap_err`, `expect(`, `.unwrap();`.
2. **Skip silencioso** — `return;` antes de la primera aserción.
3. **Skip declarado mal** — `eprintln!("... omitido")` + `return`.
4. Ignora `#[test]` dentro de comentarios o literales de cadena.

```bash
python scripts/check_tests.py          # falla si hay alguno
python scripts/check_tests.py --json
make tests-check                       # incluido en make check
```

El propio verificador tiene **12 tests** (`tests/test_check_tests.py`) que
comprueban que detecta cada patrón y que no da falsos positivos. Un verificador
que no puede fallar tampoco sería un test.

---

## 5. Tests que requieren entorno real

Se marcan `#[ignore = "motivo"]` y se ejecutan explícitamente:

```bash
make tests-privileged   # Landlock y bubblewrap (12 tests, pasan en este equipo)
make tests-rapl         # RAPL real (requiere powercap legible = root)
make tests-services     # llama.cpp :8080 y gateway :8081
```

Si se piden y el entorno no está, **fallan en voz alta**. Es lo correcto: pedir
un test significa querer la comprobación, no un aprobado vacío.

---

## 6. Límites

- El verificador es **estático**: detecta tests que *no pueden* fallar por
  estructura, no tests cuya aserción es demasiado débil pero existente
  (p. ej. `assert!(true)`). Ese caso se revisa en code review.
- No mide la calidad de la aserción: `assert!(x >= 0)` para un `u32` compila y
  pasa siempre; requiere criterio humano.
- La detección de `#[test]` en cadenas es heurística (número impar de comillas
  en la línea); un literal multilínea podría colarse.

---

## 7. Referencias

- `DOCUMENTACION_REGLAS.md` — Regla 15.
- `scripts/check_tests.py` — verificador.
- `tests/test_check_tests.py` — tests del verificador.
- `DOCS/CAMBIOS_2026-12-06_REGLA15_TESTS.md` — registro del cambio.
