# Medición: auditoría de olvido REQ-048 del adaptador PEFT tool-call (2026-12-14)

**Propósito:** ejecutar por primera vez la auditoría completa sobre un
adaptador LoRA real (PEFT) de lai, con pre-registro previo
(`DOCS/PREREGISTRO_AUDITORIA_OLVIDO_PEFT_2026-12-14.md`).
**Reglas:** 6, 12, 17, 18, 19 · REQ-048.

---

## 1. Qué se hizo

| Paso | Detalle |
|---|---|
| Convertir | `convert_lora_to_gguf.py` (f16) del adaptador safetensors → GGUF 17,6 MB, sha256 `1dfef86b…` |
| Servir | Dos `llama-server` (mismo binario/flags `--jinja -c 4096`): base `:18080`, base+`--lora` `:18081`; humo de letra superado en ambos |
| Ejecutar | `lai forgetting-run` sobre `control_combined.jsonl` (5224 ítems, sha256 `86be8e88…`), generación de 1 letra |
| Control nulo | Mismo modelo base en ambos papeles, 200 ítems |
| Auditar | `lai forgetting-audit --null-control` desde el JSONL archivado |

Evidencia versionada en `experiments/forgetting/runs/`:
`peft-toolcall-combined5224.jsonl` (sha256 `ab35642a…`),
`peft-toolcall-null200.jsonl` (sha256 `9cfc80c3…`),
`peft-toolcall-audit.json`.

## 2. Resultado

| Métrica | Valor |
|---|---|
| Exactitud base | 9,74 % (509/5224) |
| Exactitud adaptado | 15,08 % (788/5224) |
| **Delta** | **+5,34 pp** |
| Rescates / daños | 625 / 346 (discordantes 971) |
| McNemar exacto | p = 2,6e-19 |
| MDE (n=5224) | 1,94 pp |
| Control nulo (200) | +1,50 pp (ruido del arnés) |
| Umbral efectivo | 1,50 pp |
| **Veredicto REQ-048** | **Deployable** (exit 0, reproducido desde el JSONL) |

## 3. Interpretación honesta

- **No hay olvido catastrófico en este adaptador**: gana +5,34 pp con
  significación abrumadora, muy por encima del ruido del control nulo
  (+1,50 pp) y del MDE. Es el resultado opuesto al de los adaptadores
  `llama-finetune` (−10 pp, rechazados), coherente con Biderman et al.
  (2024): LoRA real olvida menos que el fine-tune completo.
- **La exactitud absoluta es baja en ambos** (9,7 %/15,1 % sobre azar del
  25 % en opción múltiple por posición…): el 0.5B apenas supera el azar
  con generación de 1 letra sobre CEval/MMLU en español/chino. El
  veredicto dice «el adaptador no degrada al base»; **no** dice «el
  0.5B sea capaz» en conocimiento general.
- **Formato:** el adaptado responde a menudo con su formato entrenado
  (`{"tool_calls": ...}`), que el extractor de letra cuenta como fallo;
  aun contando eso, gana. El daño por formato está incluido en la
  medición, no oculto.
- **Dominio:** esta auditoría no mide la tarea tool-call (EM 26,5 % ya
  registrado en su momento, n=83, PRELIMINAR). Deployable-en-olvido no
  implica desplegado en `auto` (pre-registro de routing, H1 falsada).

## 4. Límites declarados

| Límite | Consecuencia |
|---|---|
| Conjunto combinado CEval+MMLU sintético-adaptado | Mide conocimiento académico básico, no capacidad de agente |
| Generación de 1 letra (no logprob) | Incluye fallos de formato; conservador para el adaptado |
| Un adaptador, un runtime | No generaliza a otros r/lr/backends |
| Sin medición de dominio pareada aquí | El despliegue en `auto` sigue exigiendo su propia medición |

## 5. Decisión

- **Deployable según REQ-048** para el criterio de no-olvido. Se archiva
  la evidencia; **no** se promueve a `measured:true` en `lai_models.json`
  ni se enruta en `auto` sin la medición de dominio correspondiente.
- Siguiente paso honesto (separado): A/B de dominio base-vs-adaptado en
  régimen válido (mismo contexto, modelo presente) y, si gana, registro
  vía `register_trained` con este veredicto adjunto.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
