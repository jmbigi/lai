# Cambio 2027-01-01 — `lai config` portado a Rust (paridad CLI, Tema 1)

- **Reglas**: 10 (antes/después), 17 (fuentes primarias), 22 (avance verificable),
  24 (fidelidad al alcance), 38 (esta vez sin defecto reproducido: es un puente
  de paridad, no una corrección; se deja constancia de que no aplica el gate
  falla-antes/pasa-después).
- **Fecha**: 2027-01-01
- **Rama**: `windows`

## Problema

El pendiente del Tema 1 del roadmap decía: «algunos comandos `lai.py` no
portados: `init`, `config`, `doctor`». Al verificarlo contra el binario real
(`lai --help`, 2027-01-01) el texto era **obsoleto**: `init` y `doctor` ya
estaban portados. El único puerto real que faltaba era `config`.

## Antes

- `lai config` inexistente en Rust (41 subcomandos listados por `lai --help`).
- Especificación disponible solo en el legado Python: `lai.py::config_cmd`
  (líneas 2416–2433), parser en `lai.py:3070–3075`.
- `ROADMAP_DETAILED_TABLE.md` (Tema 1) con el texto obsoleto citado arriba.

## Después

- Nuevo subcomando `lai config <get|set|list|edit> [key] [value] [--global]`:
  - `lai_rust/src/commands.rs`: `config_path`, `load_config_map`,
    `config_action` (núcleo testeable) y `cmd_config`.
  - `lai_rust/src/main.rs`: variante `Commands::Config` + despacho.
- Semántica en paridad con el legado (fuente primaria `lai.py:2416–2433`):
  - Archivo `./.lai/config.json` (proyecto) o `~/.lai/config.json` con
    `--global` (resolución de home con la crate `dirs`, igual que
    `init_wizard.rs`).
  - `get` de clave ausente ⇒ `{}` (misma salida que `config.get(key, {})`).
  - `set` parsea el valor como JSON solo si empieza por `{`; si no, cadena
    literal (idéntico a `json.loads(v) if v.startswith("{") else v`).
  - `list` imprime el objeto con sangría de 2 espacios (`serde_json`
    `to_string_pretty`, equivalente a `json.dump(..., indent=2)`).
  - `edit` abre `$EDITOR` (por defecto `notepad` en Windows, `vi` en POSIX),
    creando el archivo si no existe (el legado no lo creaba; mejora menor
    declarada).
  - Acción desconocida ⇒ error explícito con las acciones válidas.
- `ROADMAP_DETAILED_TABLE.md` Tema 1 actualizado con la evidencia real
  (init/doctor ya portados; config portado hoy; resto = comandos legacy
  triviales).

## Fuentes (Regla 17)

- Primaria (contrato de comportamiento): `lai.py` líneas 2416–2433
  (`config_cmd`) y 3070–3075 (parser argparse) de este mismo repositorio.
- Referencias de librería: <https://docs.rs/serde_json> (parseo/serialización
  JSON) y <https://docs.rs/clap> (derivación de subcomandos). No se usaron
  cifras externas; todo lo numérico sale de la ejecución local.

## Evidencia (2027-01-01, host Windows)

| Comprobación | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --lib -- -D warnings` | OK (0 avisos) |
| `cargo test --lib config_cmd_tests` | **6 passed / 0 failed** (roundtrip, objeto JSON, list+ausente, errores, archivo inválido/vacío, rutas global/local) |
| `cargo build` (debug) + smoke `lai config` | ver `Evidencia de ejecución` abajo |

### Evidencia de ejecución (smoke test en directorio temporal)

```text
lai config set model qwen3-8b   → set model guardado en …\config.json
lai config get model            → "qwen3-8b"
lai config set routing {"tier":2}
lai config list                 → { "model": "qwen3-8b", "routing": { "tier": 2 } }
lai config get missing          → {}
```

## Reversibilidad

Cambio aditivo: un subcomando nuevo y dos ediciones de texto. Rollback =
revert del commit. No toca presupuestos, rutas protegidas ni ejecución de
herramientas.

## Relación con Regla 38

No es la corrección de un fallo reproducido: es un puerto de paridad
nuevo. Los tests `config_cmd_tests` cubren las rutas de fallo (clave ausente,
JSON malformado, archivo corrupto, acción inválida), de modo que una
regresión futura del comportamiento queda detectada de forma permanente.

---

Assisted-by: mimo-v2.6-flash (token-plan-sgp)
