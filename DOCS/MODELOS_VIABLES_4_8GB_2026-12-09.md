# Modelos viables en 4–8 GB: mapeo contra el Roadmap grande (2026-12-09)

**Propósito:** establecer, modelo por modelo y condición por condición, qué del texto aportado por el operador está **dentro del Roadmap grande** (`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md`) y qué **no está**, y el **estado actual** de cada uno (medido/en curso/bloqueado/no iniciado).

**Reglas aplicables:** Regla 17 (evidencia trazable), Regla 12 (estimaciones con denominador), Regla 18 (pre-registro y falsación). Ninguna cifra de terceros se presenta como resultado de lai.

---

## 1. Tabla de mapeo: modelo → roadmap → estado actual

| Modelo (del texto del operador) | Tamaño / Quant | ¿Está en el Roadmap grande? | Fase / REQ del Roadmap | Estado actual | Evidencia |
|---|---|---|---|---|---|
| **Qwen2.5-Coder-7B-Instruct** | 7B · Q4_K_M (~4,4–4,7 GB) | **NO** — no aparece como modelo objetivo | Ninguna fase; Qwen3-8B es el modelo por defecto de `scripts/start-llama.sh` | No medido en lai. El roadmap usa Qwen3-8B Q4_K_M como modelo por defecto (72 tok/s, `-ngl 99 -c 16384`). | `DOCS/README.md` (Model Configuration) |
| **Gemma 4 E4B** | ~4B · Q4_0 exacto (cabe en 4 GB) | **NO** | Ninguna fase | No medido en lai. | — |
| **MiniCPM5-2B** | 2,52B · Q4_K_M (~1,45 GB) o Q8_0 (~2,8 GB) | **NO** | Ninguna fase | No medido en lai. | — |
| **Qwen3-Coder-Next-8bit (MLX)** | ~8B · 8-bit (probablemente >4 GB, ajustado en 8 GB) | **NO** | Ninguna fase; MLX no es el runtime de lai (llama.cpp) | No medido en lai; MLX no es el runtime de lai. | — |
| **Qwen2-1.5B** | 1,5B · QLoRA (citado como viable en 4 GB VRAM) | **SÍ** | Fase 4a (QLoRA 1.5B–3B, REQ-053) | Bloqueado: `llama-finetune` hace fine-tune completo, no LoRA real (ADR-0011). | `DOCS/MEDICION_OLVIDO_ADAPTADOR_2026-12-09.md` |
| **DeepSeek-R1-Distill-Qwen-1.5B** | 1,5B · QLoRA (motor nativo, 40 pasos sin OOM en RTX 3060 Ti) | **SÍ** — citado como evidencia de viabilidad | Fase 4a (referencia TERCEROS, no medido por lai) | Referencia tercera, no medida por lai. | `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §2.2 |
| **Qwen3-8B Q4_K_M** | 8B · Q4_K_M (~4,7 GB) | **SÍ** | Modelo por defecto de `scripts/start-llama.sh`; no es objeto de entrenamiento en el roadmap | Medido: 72 tok/s, contexto 16 K, cabe entero en GPU (8 GB). | `DOCS/README.md` (Model Configuration) |

**Nota clave:** de los cuatro modelos que el operador presentó como «viables en 4–8 GB», **ninguno está en el Roadmap grande**. El roadmap se centra en 1.5B–3B para QLoRA (Fase 4a) y reserva el 7B solo como reserva (Fase 4b). El 7B Qwen2.5-Coder que el operador cita con 42,4 % en SWE-bench Verified **no es el modelo por defecto de lai** ni está en ninguna fase de entrenamiento del roadmap.

---

## 2. Condiciones operativas del texto → mapeo contra fases/REQs del Roadmap

El texto del operador establece cuatro condiciones mínimas para que un modelo de 4–8 GB funcione en opencode / harness Kimi. Cada una mapea a fases y requisitos del Roadmap grande:

| Condición (texto del operador) | Qué exige | Fase / REQ del Roadmap | Estado actual | ¿Está cubierta? |
|---|---|---|---|---|
| **1. Cuantización ≥8-bit cuando el presupuesto lo permite** (especialmente 1,5–3B; Q4_K_M si no cabe 8-bit en 7B) | Elegir quant según memoria disponible | Fase 2 (KV `q8_0`, REQ-051 implícito vía `LAI_KV_CACHE_TYPE`); Fase 4a | **Parcial.** KV `q8_0` medido (104 MiB menos en 8K, sin diferencia de velocidad detectable con n=3). No hay informe de quant de pesos por modelo. | `DOCS/MEDICION_KV_CACHE_2026-12-09.md` |
| **2. Documentación de referencia adjunta al prompt** (ej. Gemma 4 E4B pasa 4/4 con ella, 0/16 sin ella) | Inyectar contexto factual externo antes de generar | No hay fase dedicada. H2 (router por reparabilidad) y H3 (refinador) no cubren inyección de docs de referencia. | **No iniciado.** No hay mecanismo de adjuntar documentos de referencia al prompt en el flujo de `auto`. | — |
| **3. Verificación determinista externa en el bucle** (tests, linters, guards; no auto-verificación del modelo) | Puerta de aceptación antes de desplegar parche/adaptador | Fase 0 (auditoría de olvido, REQ-048); REQ-049 (refinador no toca pruebas); `verification_engine` | **Parcial.** `verify_clean`, `test_manifest`, `acceptance` existen; `repair_router` clasifica fallos pero no mide daño ni enruta por reparabilidad observada. | `lai_rust/src/verify_clean.rs`, `test_manifest.rs`, `repair_router.rs` |
| **4. Tool-calling con ejecución real** (no solo generación de JSON) | El harness ejecuta el comando y devuelve el resultado | Fase 1 (refinador determinista, REQ-049); `change_engine` aplica cambios; sandbox bubblewrap | **Parcial.** `change_engine` aplica diffs; `sandbox` existe (bubblewrap, opt-in, fail-closed con `LAI_REQUIRE_SANDBOX=1`). | `lai_rust/src/change_engine.rs`, `sandbox.rs` |

---

## 3. Lo que la evidencia del texto **no respalda** → posición del Roadmap

| Afirmación rechazada por el texto | Qué dice el Roadmap grande | Estado |
|---|---|---|
| «Un 7B no puede hacer tareas agénticas complejas» | El roadmap no asume esto: Qwen3-8B es el modelo por defecto y cabe entero en 8 GB GPU. La Fase 4b (7B) se reserva solo si el 3B es demostrablemente insuficiente. | Fase 4b existe como reserva, no como objetivo primario. |
| «Un modelo de 2–4B no puede verificar sus acciones» | El roadmap no delega la verificación al modelo: usa `verify_clean` (worktree limpio, SHA-256), `test_manifest` y `acceptance` (evidencia + hashes + manifiesto). | Implementado; verificado en `verify_clean.rs`, `test_manifest.rs`, `acceptance.rs`. |
| «Cuantización no importa tanto como el tamaño» | El roadmap mide KV `q8_0` (Fase 2) y concluye que ahorra memoria sin diferencia de velocidad detectable (n=3). La cuantización de **pesos** (no solo KV) no se ha medido como decisión de entrenamiento. | Fase 2 medida parcialmente; quant de pesos no medido como decisión de entrenamiento. |

---

## 4. Requisitos (REQ) relacionados con este mapeo

| REQ | Título | Prioridad | Estado | Relación con el texto del operador |
|---|---|---|---|---|
| REQ-048 | Auditoría de olvido obligatoria antes de desplegar adaptadores | P0 | Implementado (control a escala 5.224 ítems reales, MDE 1,94 pp desde 2026-12-11; falta suite agéntica) | Condición 3 (verificación determinista externa) |
| REQ-049 | Refinador determinista de parches post-generación | P0 | Implementado (`patch_refiner.rs`, `lai patch refine\|compare`) | Fase 1; condición 4 (tool-calling real) parcialmente |
| REQ-050 | Métricas y validación de entrenamiento | P1 | Implementado (`training_metrics.rs`) | Fase 4 |
| REQ-053 | Protocolo QLoRA de 4 bits para equipos de 4–8 GB | P1 | Borrador (bloqueado: `llama-finetune` no hace LoRA real, ADR-0011) | Fase 4a/4b; modelos 1.5B–3B |
| REQ-051 | Router por reparabilidad observada y recalibración | P1 | Borrador | Fase 3; condición 3 (verificación externa) |
| REQ-052 | Piloto IFIM mínimo con métrica propia | P2 | Borrador | Fase 5 |

---

## 5. Conclusión operativa

- **Ninguno de los cuatro modelos del texto del operador está en el Roadmap grande** como objetivo de entrenamiento o despliegue. El roadmap se centra en Qwen3-8B (modelo por defecto, cabe en 8 GB GPU) y en QLoRA sobre 1.5B–3B (Fase 4a), con el 7B como reserva (Fase 4b).
- **Las cuatro condiciones operativas del texto están parcial o totalmente cubiertas** por el roadmap, excepto la inyección de documentos de referencia (condición 2), que no tiene fase dedicada.
- **El hallazgo central del texto —que el límite no es el número de parámetros sino las condiciones de despliegue (andamiaje, cuantización, soporte externo, verificación determinista)— es coherente con el diseño del roadmap**, que prioriza RECAP, KV `q8_0`, auditoría de olvido y verificación determinista sobre escalar el modelo.

## 6. Qué falta para integrar esta evidencia

| # | Acción | Prioridad | Qué falta exactamente |
|---|---|---|---|
| I1 | Añadir Qwen2.5-Coder-7B, Gemma 4 E4B, MiniCPM5-2B, Qwen3-Coder-Next-8bit al modelo de decisión de `lai init`/`models` | 🔶 Decisión del operador | `lai models` / `modelos-locales` no los incluye; `MODELOS_LOCALES.md` no los tiene |
| I2 | Medir KV `q8_0` de **pesos** (no solo de cache) como decisión de entrenamiento | ❌ | Solo se midió KV de cache (104 MiB en 8K); quant de pesos no medido |
| I3 | Mecanismo de adjuntar documentos de referencia al prompt (condición 2) | ❌ | No existe en `auto` ni en `code` |
| I4 | Medir Qwen2.5-Coder-7B en este equipo (8 GB VRAM, cabe justo) | ❌ | No descargado ni medido; el 14B sí está descargado pero no cabe entero en GPU |
