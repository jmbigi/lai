# Cambio 2026-12-22 — timeout real en `lai auto`

## Problema

`lai auto` comprobaba el presupuesto de sesión (`--max-seconds`) **antes** de
cada llamada, pero después enviaba la petición HTTP sin timeout. Una inferencia
local que se quedaba generando podía mantener el proceso vivo más allá del
límite: el guard no podía interrumpir una petición ya enviada. En las pruebas
reales con `qwen2.5-coder:1.5b` en CPU se observaron esperas de más de 300 s y
600 s, y el proceso siguió hasta editar `src/main.rs` con una respuesta
incoherente (`println!("Hello, World!")`) que dejó el proyecto sin compilar.

## Cambio

- `lai_rust/src/llm.rs`: nuevo campo `request_timeout` en `LlmClient` y método
  `with_request_timeout(Option<Duration>)`.
- `chat_request()` y `count_tokens()` aplican ese timeout a la petición HTTP.
- `lai_rust/src/commands.rs`: antes de cada llamada del bucle `auto` se calcula
  `session_budget.remaining_duration()` y se pasa como timeout, con un mínimo de
  1 s. Así `--max-seconds` también acota una inferencia en vuelo.
- Sin `with_request_timeout`, el comportamiento anterior se conserva (sin
  timeout explícito), por lo que otros comandos no cambian.

## Antes / después

| Antes | Después |
|---|---|
| `--max-seconds 300` solo bloqueaba la siguiente llamada | La llamada en curso se corta al agotar el tiempo restante |
| Un servidor que acepta y no responde podía colgar el proceso | `reqwest` devuelve timeout y `auto` libera la reserva |
| El límite dependía de que el modelo terminara por sí solo | El límite es efectivo también durante la generación |

## Verificación

- `cargo fmt --check`: OK.
- `cargo clippy --all-targets -- -D warnings`: OK (49,53 s).
- `cargo test --lib llm::tests::request_timeout_aborts_a_stalled_inference`:
  `1 passed` en 0,72 s. El test levanta un servidor local que acepta la conexión
  y no responde; comprueba que el cliente aborta por timeout antes de que el
  servidor conteste.
- `cargo test --lib`: `815 passed; 0 failed; 12 ignored` (49,07 s).
- La suite completa previa a este cambio ya estaba en verde:
  `814 passed` en librería y todas las integraciones activas sin fallos.

## Alcance y límites

- No cambia el backend ni introduce servicios externos (Regla 0/4).
- No reduce el `max_tokens` de salida; una tarea que legítimamente necesite más
  tiempo debe ejecutarse con un `--max-seconds` mayor.
- En Windows el sandbox sigue sin estar disponible; `auto` solo usa `run_shell`
  si el repo es de confianza o se ejecuta en un entorno con sandbox.

## Fuentes (Regla 17)

- Documentación de `reqwest` para el timeout por petición:
  <https://docs.rs/reqwest/0.12/reqwest/struct.RequestBuilder.html#method.timeout>
- Documentación de `reqwest` para detectar timeout:
  <https://docs.rs/reqwest/0.12/reqwest/struct.Error.html#method.is_timeout>
- Semántica del presupuesto de sesión: `lai_rust/src/session_budget.rs`
  (`check_call`, `remaining_duration`, `settle`).
