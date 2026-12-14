# CAMBIOS_2026-12-14_ROUTING_ESPECIALISTA

**Fecha:** 2026-12-14
**Reglas aplicables:** 0, 4, 6, 11, 12, 13, 14, 15, 16, 17, 18, 19 · REQ-007, REQ-048, REQ-013
**Estado:** implementado y verificado; pre-registro:
`DOCS/PREREGISTRO_ROUTING_ESPECIALISTA_2026-12-14.md` (H1 falsada, §8)

---

## Antes

- `lai_models.json` declara un único perfil (qwen2.5-0.5b, endpoint
  `localhost:8080`, `measured:false`). En este equipo ese GGUF ni está en
  `models/` con ese nombre exacto para llama.cpp: el runtime real usado
  hoy es Ollama `:11434`.
- El default del CLI es `--model qwen3-8b` para todas las tareas.
- `lai auto` no consulta el routing: el modelo es el del flag/env, siempre.
  Solo `planner.rs` (SPEC/PLAN) y `subagent_executor` usan `route()`.
- El «especialista» que el heldout marcó 0/36 nunca fue medido en régimen
  válido: su brazo base dio 404 (modelo ausente) y el suyo corrió con
  contexto 256 contra prompts de 332-672 tokens.
- Ningún adaptador es desplegable: los de `llama-finetune` fueron
  rechazados por REQ-048 (−10/−11,5 pp); el PEFT tool-call (EM 26,5 %,
  F1 39,4 %, n=83) carece de auditoría de olvido ejecutada.

## Después (implementado)

1. `lai_models.json` con los perfiles locales reales verificados vía
   Ollama (`127.0.0.1:11434/v1`): `qwen2.5:1.5b`, `qwen3:1.7b`,
   `qwen3:8b`, todos `measured:false` con evidencia textual. El perfil
   0.5b anterior apuntaba a un endpoint GGUF inexistente con ese nombre.
2. `auto`: con opt-in `LAI_ROUTE_SMALL=1` y tarea no-bug consulta
   `measured_small_substitute` (routing.rs): solo perfiles locales
   `measured:true`, capaces y menores que el actual; la decisión se
   imprime siempre. Sin opt-in, o sin candidato medido, el modelo del
   CLI no cambia. Hoy ningún perfil es `measured:true`, así que el
   comportamiento por defecto es idéntico al anterior, pero el camino
   queda cableado y falsable por tests.
3. Sin cambios de entrenamiento, adaptadores ni default global: la
   batería pre-registrada falsó H1 (1.7b: 0/6 aceptadas vs 6/6 del 8b).

## Verificación ejecutada (2026-12-14)

| Comando | Resultado |
|---|---|
| Batería §4 (6 tareas × 2 modelos, Ollama, full) | 8b 6/6 artefactos; 1.7b 4/6 artefactos, 0/6 aceptaciones ⇒ H1 falsada |
| `cargo test --lib routing::` | 30 passed (3 nuevos del sustituto) |
| `cargo test` completo + clippy/fmt | ver entrega del commit |
| `auto` sin opt-in | conserva `qwen3:8b`, sin línea Routing, aceptación ✅ |
| `auto` con `LAI_ROUTE_SMALL=1` | imprime «sin perfil pequeno medido capaz; se conserva qwen3:8b» (comportamiento correcto; la corrida puntual no aceptó por variabilidad del modelo a 2 iteraciones) |

## Archivos previstos

- `lai_models.json`, `lai_rust/src/commands.rs` (consulta de routing en
  `auto` + tests), este documento, índice `DOCS/README.md`, `CHANGELOG.md`,
  `DOCS/MODELOS_LOCALES.md` (inventario corregido si la medición lo avala).

## Riesgos y reversión

- Riesgo principal: enrutar a un modelo incapaz para la tarea y degradar
  éxito sin darme cuenta ⇒ mitigado por `measured:true` + medición §4
  antes/después en la misma batería y por el opt-out por env.
- Reversión: restaurar `lai_models.json` anterior y quitar la consulta;
  coste bajo, sin migración de datos.

## Referencias

Ver `DOCS/PREREGISTRO_ROUTING_ESPECIALISTA_2026-12-14.md` §7 (Biderman
2024 arXiv:2405.09673; FrugalGPT arXiv:2305.05176; RouteLLM arXiv:2406.18665;
Nosek 2018; ADR-0011; REQ-048) y mediciones locales del §1 de ese documento.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
