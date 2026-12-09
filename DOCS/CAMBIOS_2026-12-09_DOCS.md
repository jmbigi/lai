# CAMBIOS 2026-12-09 — Mejora integral de la documentación y verificación del repositorio

**Regla 10:** antes/después. **Regla 15:** la verificación incluye un test nuevo
que puede fallar. **Alcance:** documentación, índice, un verificador nuevo y
corrección de la compilación/lint preexistente.

---

## 1. Antes

Auditoría con evidencia ejecutada (no impresiones):

| Hecho medido | Comando |
|---|---|
| `DOCS/` tenía **117** documentos y `DOCS/README.md` indexaba **56** (61 invisibles) | `ls DOCS/*.md \| wc -l` vs enlaces del índice |
| `AGENTS.md` listaba **45** de los **65** módulos de `lib.rs`, y decía «33 subcommands» cuando hay **37** | `grep '^pub mod' lib.rs`, `lai --help` |
| El bloque generado de `AGENTS.md`/`README.md` sí estaba en sync (**37** subcomandos, **27** herramientas) | `python3 scripts/check_docs_stats.py` |
| `DOCS/README.md` afirmaba que el CLI Rust **no** incluye `serve`, `review`, `fix`, `search`, `project`; es **falso**: los cinco existen | `lai --help` |
| La tabla de comandos de `README.md` omitía 20 subcomandos reales (`project`, `review`, `fix`, `search`, `serve`, `tokens`, `contract`, `verify-clean`, `verify-external`, `routing`, `measure`, `calibrate`, `models`, `modelos-locales`, `git`, `acp`, `plan`, `memory`, `checkpoint`, `metrics`) | `lai --help` |
| **32 documentos de la raíz** no estaban enlazados desde `README.md`; varios se llaman «Actual» o «Final» sin serlo | búsqueda de enlaces |
| `ESTADO_ACTUAL.md` se titula «Actual» pero describe **2026-11-21** | cabecera del archivo |
| `lai_rust/src/training_metrics.rs` citaba `REQ-050`, que **no existía** como requisito (trazabilidad rota) | `grep -rn REQ-050 lai_rust/src` |
| `cargo test --lib` **no compilaba**: `repair_router.rs` tenía 2 errores (WIP sin commitear) | `cargo test --lib` |
| `cargo clippy -D warnings` fallaba con **14 errores** preexistentes | `cargo clippy --all-targets -- -D warnings` |
| `cargo fmt --check` fallaba en **14 archivos** | `cargo fmt --check` |
| Dos artefactos `.gguf` de **1,9 GB y 380 MB** estaban sin ignorar | `du -sh experiments/**/*.gguf` |

## 2. Después

### Documentación

| Archivo | Cambio |
|---|---|
| `DOCS/README.md` | Reescrito como índice completo en 10 secciones: indexa **los 116 documentos**, corrige la afirmación falsa sobre `serve`/`review`/`fix`/`search`/`project`, y documenta los cuatro verificadores de documentación |
| `AGENTS.md` | Inventario de módulos completo (**65**) agrupado por área, con `main.rs` sin el «33 subcommands» obsoleto y la nota de paridad corregida en ambos sentidos |
| `README.md` | Tabla de comandos Rust completa (37); nueva sección **Documentation** con dos tablas: *current* (19 entradas) e *historical* (24 entradas); «Python (legacy)» pasa de `Stable` a `Maintenance only`; Rust listado como primario primero |
| `DOCS/DOCS_REFERENCE.md` | Cabecera de aviso: es la referencia del **CLI Python legado**, no del Rust |
| `ESTADO_ACTUAL.md` | Aviso de documento histórico y enlace al estado vigente |
| `.gitignore` | Ignora `experiments/**/*.gguf` (pesos, nunca versionar) |

### Verificación nueva (Regla 15)

`scripts/check_docs_index.py` — 4 comprobaciones que pueden fallar:

1. Todo `DOCS/*.md` está indexado en `DOCS/README.md`.
2. Todo `pub mod` de `lib.rs` aparece en `AGENTS.md`.
3. Todo `*.md` de la raíz está enlazado desde `README.md`.
4. Ningún enlace relativo de `DOCS/*.md`, `AGENTS.md` y `README.md` está roto.

Integrado en `make docs-check` (y por tanto en `make check`) y en
`.pre-commit-config.yaml`.

### Requisitos

| Archivo | Cambio |
|---|---|
| `.docs/requirements/REQ-050-metricas-entrenamiento.md` | **Nuevo.** Cierra la referencia huérfana de `training_metrics.rs` (estado: Implementado) |
| `.docs/requirements/REQ-053-qlora-4-8gb.md` | Renombrado desde `REQ-050` para no colisionar con el identificador que ya usaba el código |
| `.docs/requirements/README.md` | Altas y cabecera duplicada corregida |

### Compilación y lint (higiene)

| Archivo | Cambio |
|---|---|
| `repair_router.rs` | `impl Display for ErrorCategory`; préstamo de `err_hash` corregido; rama `StyleError` duplicada eliminada (era inalcanzable: la primera rama ya la cubría); closure redundante |
| `cache.rs`, `commands.rs`, `training.rs`, `training_metrics.rs`, `checkpoint_store.rs` | Correcciones clippy mecánicas (`to_string` en `format!`, `assert_eq!(x, true)`, `&mut` innecesario, `push_str(" ")` → `push(' ')`, import sin usar, `format!` inútil, línea en blanco tras doc-comment) |
| Crate completo | `cargo fmt` |

> **Nota de autoría:** `repair_router.rs` llegó con 199 líneas de trabajo en
> curso **sin commitear** y sin compilar. Se conservó la funcionalidad y solo se
> corrigieron los dos errores de compilación y una rama muerta. El diseño de esa
> clasificación avanzada no es de esta sesión.

## 3. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `python3 scripts/check_metarules.py` | **OK (108 comprobaciones)** |
| `python3 scripts/check_docs_stats.py` | OK: 37 subcomandos, 27 herramientas |
| `python3 scripts/check_docs_index.py` | **OK (4 comprobaciones)**: 116 docs indexados, 65 módulos, 33 docs de raíz, 119 sin enlaces rotos |
| `python3 scripts/check_docs.py` | 0 fallos, 14 avisos informativos históricos |
| `python3 scripts/check_tests.py` | OK: ningún test vacío |
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test --lib` | **626 passed; 0 failed; 14 ignored** |

## 4. Pendiente declarado

- Los 14 avisos de `check_docs.py` son de documentos históricos y se conservan
  a propósito.
- Quedan sin commitear artefactos de medición del operador
  (`experiments/especializacion/data/`, `heldout/`, `varianza/*.json`): no son
  de esta tarea.
- El roadmap de gama baja sigue sin ejecutar (REQ-048…053 en Borrador).

## 5. Declaración de IA

```text
Assisted-by: DeepSeek V4.1 Flash Fast (refuseless) vía OpenCode
Revisado-por: pendiente (operador de lai)
```
