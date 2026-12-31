# Preregistro v12 local: LoRA de llamadas a herramientas en CPU

Fecha: 2026-12-31
Estado: escrito antes de entrenar y evaluar el adaptador v12.

## Contexto

La evaluación del adaptador anterior de 20 muestras (`adapter-lora-r16`, 1 epoch)
sobre las 12 tareas de código de `eval_lora.py` no mostró mejora: base 11/12,
adaptado 10/12; control MCQ 27/100 contra 28/100. El adaptador perdió
`is_anagram` y `caesar`, y ganó `transpose`.

El dataset histórico `data/toolcall/` tiene duplicados y fuga: `test.jsonl`
(83 filas, 30 pares únicos) está contenido por completo en `train.jsonl`
(664 filas, 43 pares únicos). La medición histórica de 91,6 % de exactitud no
se usará como test válido.

## Hipótesis pre-registrada

Un adaptador LoRA r16 entrenado localmente con el dataset limpio v12 de
transcripciones de edición y flywheel mejora la coincidencia exacta de JSON de
herramienta frente al modelo base en 62 ejemplos heldout.

Predicción: el adaptador supera al base en `exact_ok` por al menos 5 puntos
porcentuales, con prueba de McNemar exacta bilateral p < 0,05.

Criterio de falsación: si el delta es menor que 5 puntos porcentuales o
p >= 0,05, la hipótesis no queda apoyada. Cualquier resultado negativo o nulo
se reportará igual.

## Datos

- Entrenamiento: `experiments/especializacion/data/v12_clean_train.jsonl`,
  666 pares únicos (SHA256
  `d491b7b06182c11f8148e9149fc322ad31279f913c207482621689caac37c86d`).
  Composición: 174 `flywheel_v10_train`, 378 `transcripts_v4_train` y 114
  `create_transcripts_v6` deduplicados. Completions: 552 `edit`, 114 `write_file`.
- Heldout: `experiments/especializacion/data/v12_heldout.jsonl`, 62 pares
  únicos (SHA256
  `22e1a74e9b75b595a3d463fc35dc118894b814a37c89887eb7b73127323881a8`).
  Composición: 20 `flywheel_v10_val` de familias OOD y 42
  `transcripts_v4_train_val`. Todos los completions son `edit`.
- Verificación previa: cero prompts y cero pares en común entre entrenamiento
  y heldout.

## Configuración fija

- Modelo base: `models/qwen2.5-coder-0.5b-instruct` (Qwen2.5-Coder-0.5B-Instruct
  local, `model.safetensors` SHA256
  `f9523886352217ded3aeeef552b381af79d568c6d49a4b9e423288cea56b0a44`).
- LoRA: rango 16, alpha 32, dropout 0,05, módulos objetivo
  q/k/v/o/gate/up/down.
- Entrenamiento: lr 1e-4, 1 epoch, batch 1, grad_accum 8, gradient
  checkpointing activo, max_seq_len 256, warmup 5 pasos, seed 42, threads 3,
  CPU fp32.
- El benchmark descartó `batch-size 4` sin gradient checkpointing para este
  equipo: 239,0 s y 5055,6 MB pico contra 117,3 s del baseline batch 1 con
  checkpointing en las mismas 20 muestras. Se mantiene la configuración segura.
- Adaptador de salida: `experiments/especializacion/adapter-v12-cpu`.

## Evaluación

- Script: `experiments/especializacion/eval_tool_json.py` con decodificación
  greedy (`max_new_tokens=160`), mismo chat template que el entrenamiento y
  parser de llaves equilibradas.
- Métrica primaria: `exact_ok`, herramienta y argumentos equivalentes al JSON
  oro en los 62 ejemplos.
- Métricas secundarias: `json_ok` y `tool_ok`.
- Contraste: McNemar exacto bilateral sobre pares base/adaptado y Wilson 95 %
  por tasa. El adaptador se compara contra el base sobre el mismo archivo.
- n = 62, por lo que el resultado es PRELIMINAR.

## Fuentes externas consultadas

- Biderman et al., 2024, LoRA Learns Less and Forgets Less,
  arXiv:2405.09673v2: medir tanto aprendizaje como olvido; LoRA regulariza y
  puede requerir mayor rank en código.
- Hugging Face PEFT, guía conceptual LoRA:
  https://huggingface.co/docs/peft/main/en/conceptual_guides/lora
- Hugging Face TRL, LoRA Without Regret:
  https://huggingface.co/docs/trl/en/lora_without_regret

Estos trabajos son contexto metodológico, no evidencia de resultados de este
proyecto.

## Límites declarados

- Los datos son sintéticos y comparten plantillas; no demuestran código de
  usuario real.
- El heldout contiene solo ediciones (`edit`), no `write_file`.
- Una semilla, n = 62, CPU única; cualquier conclusión es local y preliminar.
