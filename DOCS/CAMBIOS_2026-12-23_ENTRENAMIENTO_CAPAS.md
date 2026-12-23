# Cambio 2026-12-23 — Ablación de capas/módulos LoRA y fix del informe `collect_only`

**Reglas:** 10, 15, 17, 18, 22, 30, 31. **Requisitos relacionados:** REQ-013
(especialistas locales), REQ-048 (auditoría de olvido), REQ-051 (recalibración
tras adaptador).
**Estado:** implementado y verificado en tests; **sin medición de capacidad
todavía** (requiere reiniciar el servicio y completar ciclos).

---

## 1. Problema

### 1.1 El servicio no exploraba qué capas reciben LoRA

El trainer aplicaba LoRA a todas las lineales
(`q_proj,k_proj,v_proj,o_proj,gate_proj,up_proj,down_proj`) y el servicio solo
variaba datos, lr, rango, épocas y dropout. No había forma de probar si
**menos capas** (solo superiores) o **solo atención** generalizan mejor con el
mismo guardián congelado: una palanca de investigación distinta a las ya
agotadas en las olas 1–2.

### 1.2 Bug latente en el informe sin entrenamiento

En `training_service.py`, la rama `collect_only`/`blocked` construía el informe
con `train_metrics.get(...)` **antes** de que `train_metrics` se inicializara
(se definía después, solo en la rama de entrenamiento). Al llegar a 12 ciclos
sin aceptar (modo `collect_only`), el ciclo habría terminado con `NameError`.
`ruff check .` no lo detectaba porque `scripts/` está excluido del lint.

## 2. Antes

- `train_lora.py` sin `--target-modules` ni `--layers-to-transform`; capas no
  configurables.
- `training_service.py` sin knobs de capas/módulos; la ola 3 no existía.
- `collect_only_payload` inexistente; la rama usaba una variable no ligada.

## 3. Decisión

1. **Añadir dos knobs de una sola variable** al trainer:
   - `--layers-to-transform` (`'16-23'`, `'12,14'`, vacío = todas), pasado a
     `LoraConfig(layers_to_transform=..., layers_pattern="layers")`.
   - `--target-modules` (lista separada por comas; default = todas las
     lineales).
2. **Ola 3 de hipótesis** en `research_miner.py`, con pre-registro automático
   (SHA-256) y falsación:
   - `upper_layers_w3`: LoRA solo en capas 12–23; predicción: menos sobreajuste
     al estilo manteniendo `guard_id`; falsación: `cand_id < best_id` o
     `cand_style <= best_style`.
   - `attn_only_w3`: LoRA solo en atención (`q,k,v,o`); predicción: menos
     sobreajuste con menos parámetros; falsación: `cand_id < best_id` o
     `cand_style < best_style`.
3. **Corregir el bug** extrayendo `collect_only_payload(...)` como función pura
   con `train_metrics` vacío, y test que falla con el código anterior.

No se cambia el ciclo 20 en curso: el proceso ya cargó el módulo viejo. La
palanca se activa al **reiniciar** el servicio (después de que el ciclo 20
termine; no se aborta entrenamiento en caliente, Regla 23).

## 4. Investigación externa (Regla 17)

- Hu et al. (2021), *LoRA: Low-Rank Adaptation of Large Language Models*,
  arXiv:2106.09685 — §7 analiza a qué módulos aplicar LoRA; adaptar más módulos
  (incluidas MLP) ayuda, lo que hace falsable la hipótesis de que menos capas
  baste en este régimen pequeño.
- Dettmers et al. (2023), *QLoRA: Efficient Finetuning of Quantized LLMs*,
  arXiv:2305.18403 — QLoRA aplica LoRA a todas las capas lineales; el servicio
  entrena en 4-bit NF4, así que la ablación de capas se mide sobre esa misma
  ruta.
- Hugging Face PEFT, *LoRA* (`LoraConfig`: `target_modules`,
  `layers_to_transform`, `layers_pattern`):
  <https://huggingface.co/docs/peft/package_reference/lora>
  — confirma que la selección de capas es una opción soportada, no un parche
  artesanal.
- Documentación local: `DOCS/PREREGISTRO_SERVICIO_ESPECIALIZACION_2026-12-20.md`
  (una variable por ciclo, guardián congelado, promoción solo sin regresión).

Alcance limitado a LoRA/QLoRA local; no es un tema global.

## 5. Después

Archivos modificados:

- `experiments/especializacion/train_lora.py`: `--target-modules`,
  `--layers-to-transform`, `parse_layers` fail-closed y campos en
  `metrics.json` (`config.target_modules`, `config.layers_to_transform`).
- `scripts/research_miner.py`: recetas `upper_layers` y `attn_only`, ola 3.
- `scripts/training_service.py`: argparse y mapeo de knobs; paso al trainer;
  `collect_only_payload` con `train_metrics` vacío.
- `tests/test_train_lora_layers.py` (nuevo), `tests/test_research_miner.py` y
  `tests/test_training_service.py` (tests nuevos).
- `DOCS/README.md` (índice), `DOCS/AVANCES.md`, `.docs/lessons/2026.yaml` y
  `LECCIONES_APRENDIDAS.md`.

## 6. Verificación (salida real, 2026-12-23)

| Comando | Resultado |
|---|---|
| `python3 -m py_compile` (trainer, miner, servicio) | EXIT 0 |
| `pytest tests/test_research_miner.py tests/test_training_service.py tests/test_train_lora_layers.py -q` | **28 passed** |
| `ruff check .` (gate del proyecto) | pendiente de la ejecución completa; los tres scripts están en `exclude` por política |
| Ciclo 20 | sigue en `phase=train`; no se interrumpió |

La verificación de **capacidad** ya existe para el primer ciclo: el ciclo 21
midió `upper_layers` (capas 16–23) y fue **RECHAZADO** con id 3/32 vs base
13/32 y family 2/32 vs 8/32 (McNemar p=0,001953). Resultado negativo publicado
en `DOCS/MEDICION_ESPECIALIZACION_CAPAS_2026-12-23.md`; el default de todas las
lineales se mantiene. El registro del servicio ahora separa `best_stored` de
`baseline_remeasured` para evitar confundir el mejor promovido (id 15) con la
base re-medida en la corrida (id 13).

## 7. Riesgos y límites

- `layers_pattern="layers"` asume la arquitectura Qwen2; si el modelo base
  cambia, el entrenamiento debe fallar en vez de aplicar capas al azar (el
  trainer valida y PEFT lanza error).
- `--resume-adapter` ignora `LoraConfig`: al reanudar desde el mejor adaptador,
  los knobs de capas/módulos no se aplican. El servicio ya distingue
  `resume_best`; se documenta para no atribuir la ablación a un ciclo con
  resume.
- Las hipótesis de capas reducen la capacidad del adaptador; si fallan, es
  información útil (pre-registrada) y no se re-tunea sobre el mismo guardián.
- El fix de `collect_only` no se probó en un ciclo real con GPU: se prueba la
  función pura y el `py_compile`; la rama se ejercitará cuando el contador de
  estancamiento llegue a 12.
- No se afirma ninguna mejora de capacidad. El tablero (Regla 21) no cambia.

## 8. Coste de reversión

Bajo. Revertir los tres scripts y los tests restaura el comportamiento
anterior; no hay migraciones ni datos. El coste de no revertir es nulo: los
knobs son opt-in (vacío = comportamiento actual) y el fix evita un `NameError`.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
