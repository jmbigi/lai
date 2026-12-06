# Cambios 2026-12-06 — Contratos por paso y Regla 14 (tokens)

**Regla 10** — registro antes/después.

## Antes

- Un `PlanStep` solo se sometía a verificación estática (sintaxis/lint/tipos).
  El plan entero era una promesa: si un paso producía código incorrecto, se
  detectaba (si acaso) al final.
- El contrato no entendía casos de error: `f('bad') raises ValueError` se
  descartaba al parsear, así que la validación de entrada no era verificable.
- `auto` enviaba el perfil `full` (27 esquemas) con cualquier ventana de
  contexto. Medido: 12 584 caracteres ≈ **4 195 tokens**, un **102 %** de una
  ventana de 4 096. El modelo no tenía espacio para razonar.

## Después

### Contratos por paso

- `PlanStep` incorpora `contract: Vec<String>`; el planner lo lee del JSON del
  plan. Un paso con contrato no se considera completado hasta que sus casos
  pasan (`run_step_contract` en `commands.rs`), y si falla se revierte a su
  checkpoint igual que cualquier otro fallo.
- El contrato soporta **casos de error**: `f(x) raises ValueError`. El arnés
  comprueba el tipo de excepción; no lanzarla, o lanzar otra, es un fallo.
- `lai contract <spec>` descompone un contrato en **sub-objetivos**:
  - agrupa por función;
  - separa el comportamiento normal de la validación de errores
    (`parse_duration` vs `parse_duration__errors`);
  - cada sub-objetivo emite un bloque `CONTRACT:` reutilizable como contrato de
    un paso del plan.
  La descomposición es determinista y no inventa sub-objetivos.

### Regla 14: optimizar tokens

- Nuevo `token_audit.rs` y comando `lai tokens`:
  - desglosa ventana → esquemas, sistema, respuesta, margen, disponible;
  - falla con código 1 si el perfil `full` no cabe en la ventana;
  - sugiere el perfil más capaz que cabe.
- `auto` deriva el perfil de la ventana real (`--profile auto` es el nuevo
  valor por defecto). Si el operador fuerza un perfil que no cabe, se avisa con
  el porcentaje medido y se continúa (decisión explícita, no silenciosa).

## Medición

| Perfil | Herramientas | Tokens de esquema | % de ventana 4096 |
|---|---:|---:|---:|
| `full` | 27 | 4 195 | 102 % |
| `lazy` | 9 | 2 226 | 54 % |
| `bash` | 1 | 258 | 6 % |

Con `LAI_CONTEXT_WINDOW=4096`, `auto` eligió `lazy` y `qwen3:1.7b` generó
`rle_encode` correcto (**4/4 casos**). Antes, con `full`, el prompt no cabía.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo test` | **567 passed, 21 ignored, 0 failed** |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo fmt --check` | OK |
| `lai tokens --window 4096` | sale con 1 (full no cabe) y sugiere `lazy` |
| `lai tokens --window 32768` | sale con 0 (full cabe) |
| `lai contract spec_duration.txt` | 2 sub-objetivos a partir de 5 casos |
| `check_metarules.py` | OK (103) |
| `check_docs_stats.py` | OK (36 subcomandos, 27 herramientas) |

## Límites declarados

- `lai tokens` usa estimación por caracteres (≈3/token); no consulta el
  tokenizador exacto.
- La descomposición separa por función y por tipo de caso; no descubre
  sub-objetivos semánticos que el operador no haya declarado.
- La síntesis sigue exigiendo que un candidato pase **todos** los sub-objetivos
  a la vez; no se generan muestras por sub-objetivo todavía.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
