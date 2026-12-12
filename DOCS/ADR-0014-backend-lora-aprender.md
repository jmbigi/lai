# ADR-0014: Sustitución de `llama-finetune` por `aprender-train` como backend LoRA/QLoRA

**Fecha:** 2026-12-11
**Estado:** Aprobado para implementación inmediata
**Autor:** Operador LAI
**Reglas aplicables:** 0, 16, 17, 18, 19

---

## Contexto y problema

El pipeline de especialistas locales (Fase 4, REQ-013/015/016) usa `llama-finetune` (binario de llama.cpp) para entrenar adaptadores LoRA. **Evidencia medida en LAI (ADR-0011, 2026-12-09):**

- `llama-finetune` realiza **fine-tune completo** (reescribe todos los pesos), no LoRA real.
- Dos corridas LoRA (r=16, α=32, 3 épocas, Qwen2.5-0.5B) **fallaron la auditoría de olvido** (REQ-048):
  - Δcontrol = **−10 pp** (McNemar exacto, p=0.0008)
  - Ruido intrínseco del modelo base (control-set 400 ítems): 10%
- No existe hiperparámetro que corrija esto con `llama-finetune`; el backend es estructuralmente incompatible con LoRA.

**Consecuencia:** El pilar 2 de la hipótesis central ("especialización con modelos pequeños ajustados a distribución concreta") está **bloqueado**. Sin backend LoRA real, no se pueden generar adaptadores que pasen la auditoría de olvido.

---

## Decisión

**Sustituir `llama-finetune` por `aprender-train` (v0.76.1+) como backend principal de entrenamiento LoRA/QLoRA en `lai_rust/src/training.rs` y `training_pipeline.rs`.**

### Justificación técnica (Regla 17: investigación externa verificable)

| Crate | Versión | Capacidad verificada | Fuente |
|-------|---------|---------------------|--------|
| **`aprender-train`** | 0.76.1 (2026) | Autograd nativo Rust, optimizadores (AdamW, SGD), **LoRA/QLoRA (4-bit NF4)**, exportación **GGUF compatible con llama.cpp**, model merging (TIES, DARE, SLERP), destilación multi-profesor | crates.io, repo `aprender-org/aprender` |
| `entrenar` | 0.8.1 (deprecated) | Re-exporta `aprender-train` para compatibilidad | crates.io |
| `axolotl-rs` | 1.4.0 (ago 2026) | Orquestador LoRA para familia LLaMA, features `peft`/`qlora` | crates.io |

**Evidencia clave de `aprender-train`:**
- **LoRA/QLoRA nativo**: implementa adaptadores de bajo rango con cuantización 4-bit NF4, sin reescribir pesos base.
- **Exportación GGUF nativa**: el adaptador se guarda directamente en formato GGUF que `llama.cpp` carga sin scripts de conversión externos (elimina dependencia de `convert_lora_to_gguf.py`).
- **Merging y destilación integrados**: TIES, DARE, SLERP + destilación progresiva por capas (paper Finetune-Then-Merge, IEEE feb 2026).
- **Puro Rust**: cero dependencias Python/CUDA obligatorias; compila en CPU y opcionalmente usa `candle`/`tch` para GPU.

---

## Plan de implementación

| Paso | Acción | Entregable | Responsable | Tiempo |
|------|--------|------------|-------------|--------|
| 1 | Añadir `aprender-train = "0.76"` a `Cargo.toml` (feature `lora`, `qlora`, `gguf`) | `Cargo.toml` actualizado | Dev | 0.5 día |
| 2 | Crear `LoRATrainerApprender` en `training.rs` que implemente `LoRATrainer` trait usando `aprender-train` API | `training.rs` + tests | Dev | 2 días |
| 3 | Integrar en `training_pipeline.rs::full_pipeline()` como backend alternativo (feature flag `lora-backend = "aprender"`) | `training_pipeline.rs` | Dev | 1 día |
| 4 | **Prueba de humo**: entrenar LoRA r=16, α=32, 4-bit NF4 sobre Qwen2.5-0.5B; exportar GGUF; cargar en `llama.cpp` | Adaptador `.gguf` funcional | Dev | 1 día |
| 5 | **Auditoría de olvido (REQ-048)**: ejecutar `lai forgetting-baseline` + `lai forgetting-run` con control-set 400 ítems (target Δcontrol ≤ 1 pp) | `forgetting_audit_report.md` | Dev + QA | 2 días |
| 6 | Si pasa auditoría: registrar adaptador en `registry.jsonl` (Regla 13) y actualizar `MODELOS_LOCALES.md` | Registro inmutable | Dev | 0.5 día |
| 7 | Documentar en `CHANGELOG.md` y actualizar `ADR-0011` (superseded) | ADR-0011 marcado superseded | Dev | 0.5 día |

**Total estimado:** 7.5 días

---

## Criterios de aceptación (Regla 16: mejora real medible)

1. **Funcionalidad**: `cargo test training::tests` pasa con backend `aprender`.
2. **Carga real**: el GGUF exportado se carga en `llama.cpp` (`llama-server --lora adapter.gguf`) sin errores.
3. **Auditoría de olvido**: McNemar exacto sobre control-set 400 ítems → **Δcontrol ≤ 1 pp** (p > 0.05 vs baseline).
4. **Rendimiento**: tiempo de entrenamiento ≤ 2× el de `llama-finetune` (objetivo: ~30 min para 0.5B en CPU).
5. **Reversión**: feature flag `lora-backend` permite volver a `llama-finetune` sin breaking changes.

---

## Riesgos y mitigaciones

| Riesgo | Probabilidad | Impacto | Mitigación |
|--------|--------------|---------|------------|
| `aprender-train` no compila en el toolchain actual (Rust 1.82+) | Baja | Alto | Probar compilación en paso 1; si falla, evaluar `axolotl-rs` como alternativa |
| Exportación GGUF incompatible con `llama.cpp` actual | Media | Alto | Test de carga en paso 4; mantener `convert_lora_to_gguf.py` como fallback explícito (Paso 9 de mejoras externas) |
| Auditoría de olvido sigue fallando (problema de datos, no backend) | Baja | Medio | Si Δcontrol > 1 pp, diagnosticar: ¿dataset contaminado? ¿hiperparámetros? Ajustar antes de culpar al backend |

---

## Referencias (Regla 17)

1. **`aprender-train` v0.76.1** — crates.io, `aprender-org/aprender` (2026). Training & Optimization library with autograd, LoRA, quantization, model merging, GGUF export.
2. **ADR-0011** — `llama-finetune` hace fine-tune completo, no LoRA; olvido catastrófico −10 pp (McNemar p=0.0008).
3. **REQ-048** — Auditoría de olvido obligatoria antes de desplegar adaptadores (McNemar + control-set SHA-256).
4. **Finetune-Then-Merge** (IEEE, feb 2026) — Validación de merging TIES/DARE/SLERP preserva conocimiento especializado.
5. **Dikici & Bilgin (2026)** DOI 10.1111/exsy.70331 — LoRA retiene 95–99% precisión con 90% menos params entrenables.

---

## Estado posterior a implementación

- [ ] Paso 1–3: Código integrado, `cargo test` pasa
- [ ] Paso 4: GGUF carga en `llama.cpp`
- [ ] Paso 5: Auditoría de olvido **PASA** (Δcontrol ≤ 1 pp)
- [ ] Paso 6: Registro en `registry.jsonl` + `MODELOS_LOCALES.md`
- [ ] Paso 7: ADR-0011 superseded, CHANGELOG actualizado

> **Nota:** Este ADR debe cerrarse solo cuando el paso 5 (auditoría) pase. Si la auditoría falla, se abre un issue de diagnóstico y se vuelve a `llama-finetune` via feature flag mientras se investiga.