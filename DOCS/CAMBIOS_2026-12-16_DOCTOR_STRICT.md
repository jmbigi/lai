# Cambio 2026-12-16 — `doctor --strict` y plan-only explícito

**Regla 10:** registro antes/después.
**Regla 17:** documentación oficial citada.
**Requisitos relacionados:** REQ-006 (verificación), REQ-045 (init/doctor), REQ-054 (salud interna).
**Estado:** implementado y verificado.

---

## 1. Problema

`lai doctor` probaba una petición de inferencia contra un modelo **hardcodeado**
(`qwen2.5:1.5b` en `127.0.0.1:11434`), no contra el modelo configurado en
`~/.config/lai/config.yaml`. Por eso podía decir «Inferencia local: Ok» mientras
el modelo por defecto real (`deepseek-coder-v2:16b`) no soportaba tool calling y
`lai chat` fallaba con HTTP 400.

Además, el modo `plan execute --dry-run` ya permitía planificar sin ejecutar,
pero no era evidente para quien buscaba un flag `--plan-only`.

## 2. Antes

```text
$ lai doctor
  ✓ Inferencia local (1 petición): ok
…
$ lai chat "hola"
chat error: HTTP 400 Bad Request:
deepseek-coder-v2:16b does not support tools
```

- El doctor no validaba el modelo configurado.
- No había una comprobación estricta de tool calling para scripts/CI.
- `lai plan execute --dry-run` existía, pero sin alias `--plan-only`.

## 3. Decisión

1. **`doctor` usa el modelo y endpoint efectivos** (`--model`/`--base-url` o
   `config.yaml`), no un modelo hardcodeado.
2. **`lai doctor --strict`** envía una petición real con un esquema de tool
   mínimo. Si el endpoint responde que el modelo no soporta tools, lo registra
   como error y termina con **exit 1**.
3. **No se combina `--json` con `--strict`**: el JSON mantiene su esquema estable
   de admisión; combinarlos en silencio ocultaría una señal. Se rechaza con un
   mensaje explícito.
4. **`plan execute --plan-only`** queda como alias visible de `--dry-run`.
   `plan generate` ya era plan-only; esto elimina ambigüedad sin duplicar lógica.

## 4. Investigación externa (Regla 17)

- Ollama, *OpenAI compatibility — Tools*:
  <https://docs.ollama.com/api/openai-compatibility> — los modelos que no
  declaran soporte de tools devuelven error al enviar `tools`; por eso la
  comprobación se hace con una petición real y no por el nombre del modelo.
- clap, `Arg::visible_alias`:
  <https://docs.rs/clap/latest/clap/struct.Arg.html#method.visible_alias> —
  mecanismo usado para `--plan-only` sin añadir una segunda ruta de código.
- Rust, `std::process::exit`:
  <https://doc.rust-lang.org/std/process/fn.exit.html> — `--strict` debe ser una
  puerta para CI, no solo un mensaje informativo.

## 5. Después

Archivos modificados:

- `lai_rust/src/main.rs`: flag `doctor --strict` y paso de modelo/endpoint
  efectivos a `cmd_doctor`.
- `lai_rust/src/init_wizard.rs`:
  - inferencia contra el modelo configurado;
  - sonda real de tool calling;
  - exit 1 si `--strict` encuentra errores;
  - rechazo explícito de `--json --strict`.
- `lai_rust/src/planner.rs`: `--plan-only` como alias visible de `--dry-run`.
- `README.md`, `CHANGELOG.md`, `DOCS/README.md`: documentación.
- Config local del operador: `model: "qwen2.5-coder:7b"` (antes
  `deepseek-coder-v2:16b`), con backup en
  `/tmp/user/1000/opencode/lai-config.yaml.bak-20261216`.

Ejemplos:

```bash
lai doctor --strict
lai --model qwen2.5-coder:7b doctor --strict
lai plan execute <id> --plan-only
```

## 6. Verificación

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-16 | `lai doctor --strict` con `deepseek-coder-v2:16b` | EXIT 1; explica que no soporta tools |
| 2026-12-16 | `lai --model qwen2.5-coder:7b doctor --strict` | EXIT 0; «Tool calling: acepta tools» |
| 2026-12-16 | `lai chat` con config `qwen2.5-coder:7b` | `CONFIG_OK`, EXIT 0 |
| 2026-12-16 | `lai plan execute --help` | muestra `[alias: --plan-only]` |
| 2026-12-16 | `cargo fmt --check` | OK |
| 2026-12-16 | `cargo clippy --all-targets -- -D warnings` | OK |
| 2026-12-16 | `cargo test --quiet` | OK |
| 2026-12-16 | `make check` | EXIT 0 |

## 7. Riesgos y límites

- `--strict` hace una petición extra al modelo; es intencional y solo bajo flag.
- La sonda comprueba que el endpoint **acepta** `tools`, no que el modelo use
  bien cada herramienta. La calidad de tool calling se mide con el benchmark de
  tool-call y con `scripts/benchmark_models.py`.
- El cambio de configuración local no se versiona; el repo documenta el valor
  recomendado.
- `--plan-only` no ejecuta nada, pero tampoco valida que el plan sea óptimo:
  solo muestra/valida la estructura ya generada.

## 8. Coste de reversión

Bajo: retirar el flag, volver a la sonda hardcodeada y quitar el alias. No hay
migraciones ni datos. El coste de no revertir es que un usuario nuevo vuelva a
ver un doctor en verde con un modelo que no soporta tools.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana
