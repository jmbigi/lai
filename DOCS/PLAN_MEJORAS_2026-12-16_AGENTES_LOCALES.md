# Plan de mejoras 2026-12-16 — agentes locales y modelos pequeños

**Reglas:** 0, 4, 12, 16, 17, 18.
**Origen:** propuesta de 10 mejoras para LAI basada en agentes locales,
modelos pequeños y verificación.
**Estado:** priorizado; no todo se implementa en este cambio.

---

## 1. Criterio de selección

No se implementan las 10 propuestas a la vez. Se aplica P1.11 (cambios
graduales), P1.21 (prototipo aislado) y P1.16 (mejora medible). El orden es:

1. bajo esfuerzo y alto impacto,
2. sin dependencia cloud ni API keys (Regla 0),
3. con tests y evidencia local,
4. con reversión clara.

## 2. Estado de las 10 propuestas

| # | Propuesta | Estado | Decisión / siguiente paso |
|---:|---|---|---|
| 1 | Experto local selectivo (protegido + experto) | 🔴 Backlog | Requiere `repair_router`/EIG y un modelo mayor local; medir coste/calidad n≥30 |
| 2 | PA-Tool: esquemas adaptados al modelo | 🟡 Medido, no aplicable aún | Medición n=105: selección efectiva 95,2 % [89,3–97,9]; `tool_calls` nativas 0/105 en Ollama con `qwen2.5-coder:7b`. PA-Tool (alias/*peakedness*) no aporta hasta que el endpoint emita tool calls nativas; el camino real hoy es el fallback textual |
| 3 | Adaptadores por rol r32–64 | 🔴 Backlog | Depende de datos por rol y auditoría de olvido; el LoRA de código actual regresó |
| 4 | QLoRA 4-bit + auditoría | 🔴 Backlog | Requiere backend QLoRA real y medir contexto efectivo; no se declara soporte |
| 5 | `plan --plan-only` y ejecución topológica | 🟡 Parcial | `plan generate` ya es plan-only; `plan execute --plan-only` es alias de `--dry-run`; falta e2e jerárquico |
| 6 | Cascada de verificación como puerta de `auto` | ✅ Implementado | `VerificationEngine` con `cascade_fail_fast`; verificadores formales integrados en la aceptación de `auto` (Z3/Dafny/TLC, fail-closed) con e2e 2/2; ver `DOCS/CAMBIOS_2026-12-16_CASCADA_FORMAL.md` |
| 7 | Modelo por defecto + `doctor --strict` | ✅ Implementado | `doctor` usa el modelo configurado y falla si no acepta tools; config local cambiada a `qwen2.5-coder:7b` |
| 8 | Memoria + consolidación procedural | 🔴 Backlog | Requiere campaña `auto` con/sin memoria, hit-rate y McNemar; no se declara mejora |
| 9 | OTel + Langfuse local | 🔴 Backlog | `otel.rs` existe feature-gated; integrar OTLP/Langfuse local sin cloud |
| 10 | Drafting por recuperación | 🔴 Backlog | Requiere medir aceptación y latencia; no se entrena un draft model |

## 3. Lo implementado en este cambio

- `doctor` ya no prueba un modelo hardcodeado.
- `doctor --strict` comprueba tool calling con una petición real y sale con 1 si
  el modelo configurado no lo soporta.
- `--json --strict` se rechaza explícitamente para no romper el esquema JSON.
- `plan execute --plan-only` queda como alias de `--dry-run`.
- Config local recomendada: `qwen2.5-coder:7b` en `~/.config/lai/config.yaml`.

Detalle before/after: `DOCS/CAMBIOS_2026-12-16_DOCTOR_STRICT.md`.

## 4. Próximos pasos con criterio de aceptación

### 4.1 PA-Tool (training-free)

- Extraer nombres y parámetros de las 27 herramientas.
- Medir *peakedness* con el modelo activo en un conjunto de prompts de
  tool-call.
- Seleccionar alias solo si sube EM/F1 y baja la tasa de llamadas inválidas.
- No cambiar el contrato JSON de herramientas sin compatibilidad.

### 4.2 Cascada formal

- Definir orden: sintaxis → tipos → tests → contrato → Dafny/Z3/TLC.
- Cortocircuito en el primer fallo.
- Solo activar en tareas con contrato y verificar que no degrada la tasa de
  aceptación.
- Medir coste extra y falsos rechazos.

### 4.3 E2E jerárquico

- Ejecutar nodos en orden topológico con timeout por nodo.
- Checkpoint/rollback por nodo; no perder el plan si una rama falla.
- Registrar n≥10 corridas y tasa de éxito; no declarar mejora con n=1.

### 4.4 Memoria

- A/B `auto` con/sin memoria, mismo modelo y tareas.
- Medir tokens, hit-rate por tier y McNemar sobre resolved rate.
- Si no hay ganancia, dejar memoria en opt-in.

## 5. Lo que no se hará sin decisión del operador

- Entrenamiento con profesor remoto o API externa (Regla 0).
- RECAP con infraestructura externa.
- Dependencias de memoria/observabilidad que exijan cuentas cloud.
- Declarar superioridad con n<30 o sin intervalo de confianza.

## 6. Anexo 2026-12-16 — monitor de progreso de estancamiento

Implementado el primer paso de bajo esfuerzo: `stagnation.rs` compara el número
de tests fallidos entre intentos y limpia el historial si baja. No se sube la
nota de Estancamiento (75) hasta ejecutar la campaña de fallos repetidos/ruido y
medir falsos positivos. Referencia: ProD, arXiv:2610.19439. Detalle:
`DOCS/CAMBIOS_2026-12-16_STAGNATION_PROGRESS.md`.

## 7. Verificación de este plan

- `make check` debe seguir verde.
- `doctor --strict` debe fallar con un modelo sin tools y pasar con
  `qwen2.5-coder:7b`.
- `plan execute --plan-only` debe mostrar el plan y no escribir.
- Cualquier propuesta futura debe añadir su propio test y evidencia antes de
  subir una nota del tablero de autonomía.

## 8. Anexo 2026-12-16 — cascada formal cerrada

Implementado §4.2: la puerta de `auto` ejecuta Dafny (`.dfy`), Z3
(`.smt2`/`.smt`) o TLC (`.tla`) sobre los artefactos tocados. Si el verificador
falla o no está disponible, la corrida se rechaza (fail-closed). Evidencia:
`cargo test --test formal_gate_e2e -- --ignored` → 2/2 con Z3 real. TLC sigue
sin instalarse en este equipo y se declara como límite. Detalle:
`DOCS/CAMBIOS_2026-12-16_CASCADA_FORMAL.md`.

## 9. Anexo 2026-12-16 — tool calling medido y sonda de doctor

La medición pre-registrada (n=105) cambia el orden de PA-Tool: con
`qwen2.5-coder:7b` en Ollama, la selección efectiva con el parser de texto es
95,2 % [89,3–97,9], pero las `tool_calls` nativas son 0/105. Optimizar esquemas
para tool calling nativo no tiene efecto mientras el endpoint no emita
`tool_calls`; el fallback textual es el camino real. `doctor --strict` ahora
distingue nativo/texto/ninguno en vez de aceptar el campo `tools`. Detalle:
`DOCS/CAMBIOS_2026-12-16_TOOLCALL_MEDICION.md`.

### 9.1 Anexo 2026-12-16 — ejecución end-to-end

Medición n=32 sobre un fixture: selección 29/32 (90,6 %), ejecución end-to-end
6/32 antes y **29/32 (90,6 % [75,8–96,8])** después de corregir `working_dir` en
las herramientas de lectura. Los 3 fallos restantes son de selección
(`list_dir`/`find_files`). Marco: BFCL ejecución y SEAL pass rate. Detalle:
`DOCS/CAMBIOS_2026-12-16_TOOLCALL_E2E.md`.
