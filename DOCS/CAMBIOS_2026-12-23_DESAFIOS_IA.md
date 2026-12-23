# Cambio 2026-12-23 — Desafíos ejecutables de IA para entrenar y probar modelos locales

**Reglas:** 10, 15, 17, 18, 22, 24. **Requisito:** REQ-062 (nuevo).
**Estado:** corpus y pipeline implementados; **piloto exploratorio** ejecutado
(sin mejora demostrada).

## 1. Problema

La Regla Primera exige que lai sepa, investigue y entrene sobre IA, agentes y
arneses, pero las pruebas del loop medían sobre todo arreglos de código. No
había un corpus ejecutable que obligara a un modelo local a implementar
funciones de IA (redes, optimización, capas, arquitecturas) ni un ciclo
entrenar → probar sobre ese corpus.

## 2. Antes

- Sin banco de desafíos de IA con oráculo propio.
- Sin dataset de entrenamiento derivado de esos desafíos.
- La evaluación de un adaptador no comprobaba si el modelo implementaba la
  función o solo devolvía código de uso.
- Un piloto previo con prompt crudo daba 0/3 en la base: la evaluación no era
  válida (el modelo instruct espera chat template).

## 3. Después

- `experiments/ai_challenges/bank.py`: 9 tareas con stub, `check` oculto y
  referencia; 6 de train y 3 de test retenidas.
  - redes/capas: linear, ReLU backward, MLP, max-pool, layer-norm;
  - optimización: softmax, cross-entropy, SGD;
  - arquitecturas: atención escalada.
- `validate.py`: exige que el stub **falle** y la referencia **pase**
  (9/9 verificado).
- `experiments/ai_knowledge/build_train.py`: dataset prompt/completion solo
  del split train.
- `eval_adapter.py`: carga base + adaptador PEFT, usa el **chat template**,
  genera código y ejecuta el `check` oculto (pass@1).
- `make tests-ai-challenges`: regenera el banco y valida el oráculo.

## 4. Investigación externa (Regla 17)

- LoRA (arXiv:2106.09685) y QLoRA (arXiv:2305.18403): ajuste eficiente y
  cobertura de módulos; la capacidad importa.
- LIMA (arXiv:2305.11206): calidad/cantidad de datos de ajuste.
- Lee et al. (2022), *Deduplicating Training Data Makes Language Models
  Better*, arXiv:2107.06499: dedup y calidad del corpus.
- SWE-bench harness: separar generación de evaluación y ejecutar un oráculo
  independiente.
- Qwen2.5 (arXiv:2412.15115) como modelo local instruct; el chat template es
  parte del contrato de inferencia.

## 5. Resultados del piloto (exploratorio)

| Brazo | pass@1 (test, n=3) |
|---|---:|
| Base 0.5B (chat template) | **2/3** |
| Adaptador 0.5B lr 1e-4, 3 épocas | **0/3** (olvido) |
| Adaptador 0.5B lr 2e-5, 1 época | **2/3** (empata, sin mejora) |
| Base 1.5B GPU (v1) | **1/3** |
| Base 1.5B GPU + Python estándar (v2) | **2/3** |
| Base 1.5B GPU + fórmula layernorm (v4) | **3/3** |
| Adaptador 1.5B lr 2e-5, 1 época (v4) | **3/3** (empata) |
| Base 1.5B, banco ampliado 6 test | **3/6** |
| Adaptador 1.5B, 180 pasos (20 épocas) | **3/6** (empata) |

La GPU destapó un bug de evaluación: los `input_ids` quedaban en CPU con el
modelo en CUDA (`Expected all tensors to be on the same device`). Se corrigió
moviendo los inputs al device y usando fp16 en CUDA. Con la especificación
clara, el 1.5B pasa de 1/3 a 3/3; el adaptador no añade nada.

- El adaptador agresivo **degradó** la base; el conservador evitó el daño pero
  no añadió capacidad.
- `maxpool2d` falla en todos: el modelo no implementa la función.
- Con prompt crudo la base daba 0/3; el chat template es obligatorio para una
  evaluación válida.

## 6. Verificación

| Comando | Resultado |
|---|---|
| `python3 experiments/ai_challenges/validate.py` | 9/9 stub falla / referencia pasa |
| Entrenamiento CPU (0.5B, LoRA r8) | EXIT 0; adaptadores generados |
| `eval_adapter.py` base / agresivo / conservador | 2/3 · 0/3 · 2/3 |
| `make tests-ai-challenges` | 9/9 stub falla / referencia pasa |
| `cargo test --test requirements_real_corpus` | n=47, criteria 47/47, trace 47/47, `vago` 5/47 (negativo documentado) |
| `make check` | EXIT 0 (docs, metarreglas, autonomía, Rust, Python) |

## 7. Riesgos y límites

- Piloto exploratorio: n=3 test, 6 train, un modelo 0.5B; **no** demuestra
  mejora. La campaña confirmatoria exige n≥30 y pre-registro
  (`DOCS/PREREGISTRO_DESAFIOS_IA_2026-12-23.md`).
- El banco mide implementación de funciones pequeñas, no investigación abierta
  ni entrenamiento de modelos grandes.
- Los adaptadores son artefactos locales; no se publican como modelos.
- GPU reservada al servicio de especialización durante el piloto; entrenamiento
  y evaluación en CPU.

## 8. Coste de reversión

Bajo: los archivos nuevos no alteran el binario; revertir el target y el
corpus restaura el estado anterior. Sin migraciones ni dependencias cloud.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
