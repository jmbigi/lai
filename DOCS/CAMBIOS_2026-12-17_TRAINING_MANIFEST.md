# Cambio 2026-12-17 — Manifiesto reproducible de entrenamiento

**Reglas:** 10, 17, 19 y 22.
**REQ:** REQ-015, REQ-050.
**Estado:** implementado y probado.

---

## 1. Problema

Una corrida de entrenamiento registraba la pérdida y el adaptador, pero no
**qué datos** ni **qué configuración** los produjeron. Sin hashes, dos
`adapter.gguf` con el mismo nombre podían provenir de datasets distintos y no
había forma de auditarlo; la reproducibilidad de la especialización quedaba
dependiente de la memoria del operador.

## 2. Antes → después (fechado 2026-12-17)

| Estado | Comportamiento |
|---|---|
| Antes | Solo `TrainingResult` con pérdida, duración y config; sin hash del dataset |
| Después | Antes de entrenar se escribe `adapter.manifest.json` con SHA-256 del dataset, SHA-256 de la config, seed, epochs, qlora y rank |

El manifiesto se escribe junto al adaptador (`adapter_output` con extensión
`.manifest.json`) y **antes** de lanzar el entrenamiento: incluso una corrida
fallida deja constancia de qué se intentó.

## 3. Investigación aplicada (Regla 17)

- Pineau et al. (2021), *Improving Reproducibility in Machine Learning
  Research* (JMLR): checklist de reproducibilidad; datos y configuración deben
  registrarse, no solo el resultado.
- Mitchell et al. (2019), *Model Cards for Model Reporting*: documentar datos,
  entrenamiento y limitaciones del artefacto.
- Regla 19: toda base de conocimiento/modelo debe documentar datos, fecha,
  alcance y validación.

## 4. Funcionalidad

- `lai_rust/src/training.rs`: `TrainingManifest { data_sha256, config_sha256,
  seed, epochs, qlora, rank, created_at_unix }`, `for_config` y `save`.
- `LoRATrainer::train` escribe `training_manifest.json` junto al adaptador.
- Test: mismo dataset y config → mismos hashes; dataset cambiado → hash
  distinto; seed cambiada → hash de config distinto.

## 5. Evidencia

| Comando | Resultado |
|---|---|
| `cargo test --lib training::tests` | **14/14 passed** |
| `cargo clippy --all-targets -- -D warnings` | OK |

## 6. Límites

- Hashea el archivo de datos resuelto (incluido el `.txt` materializado para
  FIM), no el dataset lógico si se compone de varios archivos.
- El manifiesto no sustituye a la auditoría de olvido (REQ-048).
- `created_at_unix` cambia entre corridas; la comparación de reproducibilidad
  debe hacerse con `data_sha256` y `config_sha256`.
- No se ejecutó un entrenamiento nuevo; se probó la generación del manifiesto.

## 7. Coste de reversión

Bajo: quitar la escritura del manifiesto no afecta al entrenamiento; se pierde
la trazabilidad de datos/config.

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana