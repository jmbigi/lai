# CAMBIOS_2026-12-17_HARNESS_FASE2

**Fecha:** 2026-12-17
**Reglas:** 6, 10, 15, 16, 17, 18, 21, 22, 24, 25
**Estado:** implementado en fase de código; experimentos largos bloqueados o pre-registrados.

---

## Antes

- El bloque de memoria episódica inyectaba fecha y contenido, pero no identificador ni tipo de recuerdo; la procedencia (`source_id`) quedaba implícita.
- `HierarchyNode` trazaba routing, riesgo, verificación y agregación, pero no contratos por etapa (`stage`, `owner_model`, `owner_profile`, `artifact_contract`, `success_criterion`, `fallback_policy`).
- El perfil `lazy` ya existía con `load_tools`, pero no había una medición A/B real `full` vs `lazy`; no se podía afirmar menor contexto sin corrida.
- No había evidencia local de soporte de `logprobs` para un gate de confianza/no-think.
- Especialización agéntica n≥30 y campaña SWE local siguen bloqueadas por cómputo/datos/serving; REQ-060/REQ-061 quedaron como investigación/programa.

## Después

### WP-C — Procedencia de memoria

- El bloque `<memoria_previa>` incluye `source_id` corto, `type` y fecha por recuerdo, manteniendo el canal de **dato no confiable, no orden**.
- No se ejecuta ninguna acción desde el recuerdo sin una llamada explícita a herramienta; no cambia el comportamiento de inyección ON/OFF medido en el A/B v2.

### WP-E — Contratos jerárquicos opcionales y fail-closed existente

- `HierarchyNode` añade metadatos opcionales con `#[serde(default)]`:
  `stage`, `owner_model`, `owner_profile`, `artifact_contract`,
  `success_criterion`, `fallback_policy`.
- Constructores de `hierarchy.rs`, `decomposition.rs` y tests de
  `subagent_executor.rs` actualizados; planes v1 siguen deserializando.
- La agregación y el fail-closed de hojas fallidas ya tenían cobertura
  (`hierarchy_e2e_battery`, `subagent_executor`); esta fase añade trazabilidad
  de contrato, no cambia el algoritmo de agregación ni sube la nota 16.

### WP-B — Perfiles de herramientas y telemetría

- No se cambia el default ni se afirma mejora sin A/B. `lazy` sigue siendo
  carga diferida con `load_tools`; `token_audit` ya audita contexto por perfil.
- Los eventos `ToolCall` de telemetría incluyen ahora `profile`
  (`full`/`lazy`/`atomic`/`bash`/`minimal`) en el auto loop; los llamados desde
  subagentes registran `None`. Esto permite agrupar cierre, errores,
  herramientas inexistentes (`load_tools`/resultados `Unknown tool`) y latencia
  por perfil sin cambiar el comportamiento del agente.
- Experimento pendiente: pre-registrar y ejecutar A/B `full` vs `lazy` (y
  opcional `atomic/bash`) con tareas acotadas, n≥30 o batería determinista +
  piloto real; métrica primaria cierre/1k tokens y tasa de herramientas
  inexistentes. No se activa `lazy` por defecto para modelos ≤4B sin esa
  evidencia.

### WP-D — Routing por confianza / logprobs

- No se implementa gate `no-think/always-think/confidence` sin soporte
  verificado de `logprobs` en Ollama/llama.cpp ni fuente primaria de
  SecondThought (búsqueda externa no disponible por cuota HTTP 429).
- Si el servidor no devuelve `logprobs`, el gate queda **BLOCKED**; no se
  simulan AUROC ni umbrales. La compuerta de calidad medida de routing
  (`min_measured_success_rate`, H4) ya está implementada y medida por separado.

### WP-F / WP-G — Especialización y SWE

- REQ-060 y REQ-061 documentan objetivos, problemas, metodología,
  pre-registro, n≥30, control de olvido y campaña SWE/Multi-SWE-bench.
- No se entrenan adaptadores nuevos ni se ejecuta campaña SWE en esta fase;
  13 y 14 permanecen en **45** con bloqueo honesto. El adaptador
  `adapter-lora-r16` sigue siendo baseline negativo en heldout de código.

## Verificación

- `cargo fmt --manifest-path lai_rust/Cargo.toml`
- `cargo test --lib memory_injection`: 2 passed.
- `cargo test --lib hierarchy`: 14 passed.
- `cargo test --lib telemetry`: 5 passed.
- `cargo clippy --all-targets -- -D warnings`: OK.
- `python scripts/check_metarules.py`: 126 comprobaciones OK.
- `python scripts/check_docs_index.py`: documentos sin enlaces rotos.

## Referencias

- `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md` — A/B real memoria n=30.
- `DOCS/MEDICION_SERVING_DIAGNOSTICS_2026-12-17.md` — diagnóstico L4 y tool calls.
- `DOCS/PREREGISTRO_MEMORIA_AUTO_V2_2026-12-17.md`,
  `DOCS/PREREGISTRO_ROUTING_H4_2026-12-17.md`.
- `.docs/requirements/REQ-060-especialista-agente-n30.md`,
  `.docs/requirements/REQ-061-campana-swe-local.md`.
- `DOCS/FUENTES_GLOBALES_2026-12-17.md` — Regla 25 y fuentes globales.

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
