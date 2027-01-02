# Cambio 2027-01-02 — `lai version` portado a Rust (paridad CLI, Tema 1)

- **Reglas**: 10 (antes/después), 17 (fuentes primarias), 22 (avance
  verificable), 24 (fidelidad al alcance), 38 (sin defecto reproducido: es un
  puente de paridad; se deja constancia de que no aplica el gate
  falla-antes/pasa-después).
- **Fecha**: 2027-01-02
- **Rama**: `windows`

## Problema

El pendiente del Tema 1 del roadmap (`ROADMAP_DETAILED_TABLE.md`, fila 1)
listaba `version` entre los subcomandos legacy triviales sin portar. Aunque
`lai --version` ya funcionaba en Rust vía clap (`#[command(version)]`), el
subcomando `lai version` —el que usan los legacy, las completions y el
roadmap— no existía en el binario Rust.

## Antes

- `lai version` ⇒ error de clap por subcomando desconocido (43 subcomandos
  listados por `lai --help`).
- Legado Python: `lai.py::version_cmd` (líneas 2589–2591) imprime
  `lai {get_version()}`; parser argparse en `lai.py:2966–2967`
  (`help="Show version"`).
- Fuentes de versión: `pyproject.toml` (legado, `0.0.2`) y
  `lai_rust/Cargo.toml` (primaria según `AGENTS.md`, `0.1.0`).

## Después

- `lai_rust/src/main.rs`:
  - nueva variante `Commands::Version` (clap la deriva como subcomando
    `version`, paridad con el legado);
  - despacho: `println!("lai {VERSION}")`, con `VERSION` =
    `env!("CARGO_PKG_VERSION")` (`0.1.0`, fuente primaria `Cargo.toml`; no se
    lee `pyproject.toml`, que es del CLI legacy);
  - test `parses_version_subcommand_like_the_legacy_cli` en el módulo
    `version_subcommand` (`Cli::try_parse_from(["lai","version"])` ⇒
    `Commands::Version`).
- `README.md` y `AGENTS.md`: bloque `GENERATED:STATS` actualizado de 43 a 44
  subcomandos con `scripts/check_docs_stats.py --fix` (el test
  `documented_counts_match_the_real_binary` exige que coincida con el binario).
- `ROADMAP_DETAILED_TABLE.md` Tema 1: `version` deja de figurar como pendiente.

## Fuentes (Regla 17)

- Primaria (contrato de comportamiento): `lai.py` líneas 2589–2591
  (`version_cmd`) y 2966–2967 (parser argparse) de este mismo repositorio.
- Referencias de librería: <https://docs.rs/clap> (subcomandos derivados y
  `#[command(version)]`). No se usaron cifras externas; todo lo numérico sale
  de la ejecución local.

## Evidencia (2027-01-02, host Windows)

| Comprobación | Resultado |
|---|---|
| `cargo test --bin lai version_subcommand` | **1 passed / 0 failed** (`parses_version_subcommand_like_the_legacy_cli ... ok`; compilación 2m57s) |
| `cargo build --bin lai` + smoke `lai version` | OK (1m06s); `lai version` → `lai 0.1.0`; `lai --version` → `lai 0.1.0` |
| `cargo fmt --check` | OK (exit 0) |
| `cargo clippy --bin lai -- -D warnings` | OK (exit 0, 12.55s) |
| `venv\Scripts\python.exe scripts\check_docs_stats.py --fix` | `FIXED: README.md`, `FIXED: AGENTS.md`; 44 subcommands, 27 tools |

### Evidencia de ejecución (smoke test)

```text
> lai version
lai 0.1.0
> lai --version
lai 0.1.0
```

Nota declarada: el legado Python imprime la versión de `pyproject.toml`
(`0.0.2`) y Rust la de `Cargo.toml` (`0.1.0`, fuente primaria según
`AGENTS.md`); el formato `lai <semver>` es idéntico.

## Reversibilidad

Cambio aditivo: una variante de enum, un brazo de despacho, un test y dos
contadores generados. Rollback = revert del commit. No toca presupuestos,
rutas protegidas ni ejecución de herramientas.

## Relación con Regla 38

No es la corrección de un fallo reproducido: es un puerto de paridad nuevo.
El test `parses_version_subcommand_like_the_legacy_cli` falla si el subcomando
desaparece o se renombra, de modo que una regresión queda detectada.

---

Assisted-by: mimo-v2.6-flash (token-plan-sgp)
