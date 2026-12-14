# Pre-registro: dominio base vs adaptado PEFT tool-call (2026-12-14)

**Regla 18.** Escrito antes de ejecutar la medición. Rama:
`DOCS/CAMBIOS_2026-12-14_DOMINIO_PEFT.md`.

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Pregunta

¿El adaptador PEFT tool-call (ya Deployable en olvido REQ-048) supera a su
base **en su dominio** (clasificar/emitir tool calls de lai) en régimen
equitativo y válido? La evaluación histórica (EM 26,5 %, F1 39,4 %, n=83)
solo midió al adaptado, con transformers en GPU; nunca hubo brazo base.

## 2. Hipótesis y predicciones

**H1 (dominio):** adaptado > base en F1 de tools sobre `test.jsonl`.

| Métrica | Predicción | Falsación |
|---|---|---|
| F1 multi-label (media por ítem) | adaptado ≥ base + 0,10 | adaptado ≤ base + 0,02 |
| Exact match | adaptado > base | adaptado ≤ base |
| Latencia media | adaptado ≤ base × 1,5 | adaptado > base × 1,5 (coste sin beneficio) |

Con n=83 el resultado es PRELIMINAR (Regla 12): se publican tasas con IC
de Wilson 95 % y McNemar pareado; sin afirmaciones de superioridad
poblacional si el IC de la diferencia incluye 0 con holgura.

## 3. Protocolo (equidad Regla 18 §1-3)

- **Datos:** `data/toolcall/test.jsonl` (83 ítems, sha256
  `8e7c8109…`), jamás usados en entrenamiento (train=664 separado).
  Formatos mezclados single/multi-envelope: se puntúa con el mismo
  parser para ambos brazos (se aceptan `{"tool":…}`, `{"tool_calls":[…]}`).
- **Servido:** dos `llama-server` (mismo binario), `--jinja`, contexto
  **8192** en ambos (el prompt tool-call + catálogo no cabe en 256 ni
  debe diferir entre brazos), mismos flags salvo `--lora` en el adaptado.
- **Prompt idéntico** por ítem para ambos: el campo `prompt` del dataset
  como mensaje `user` único, temperatura 0,2 (la del agente), sin tools
  nativas del endpoint (se mide generación de texto, como entrenó).
- **Mecanismo verificado:** se registra, por brazo, la fracción de
  respuestas parseables como JSON con tool_calls; una corrida con
  fallback silencioso no cuenta como evidencia del brazo.
- **Despliegue condicionado:** solo si H1 no se falsifica **y** el F1 del
  adaptado supera al base con McNemar p<0,05 se registra el adaptador
  vía `register_trained` con el veredicto REQ-048 adjunto. En caso
  contrario se publica la falsación y no se toca ningún registro.

## 4. Referencias

- Biderman et al. (2024) arXiv:2405.09673; Hu et al. (2021) arXiv:2106.09685.
- `DOCS/PREREGISTRO_AUDITORIA_OLVIDO_PEFT_2026-12-14.md` (veredicto previo).
- `experiments/especializacion/gen_toolcall_dataset.py` (procedencia).
