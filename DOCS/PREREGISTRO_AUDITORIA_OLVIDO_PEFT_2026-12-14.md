# Pre-registro: auditoría de olvido REQ-048 del adaptador PEFT tool-call (2026-12-14)

**Regla 18.** Escrito antes de servir el adaptador y antes de ejecutar la
auditoría. Rama del cambio: `DOCS/CAMBIOS_2026-12-14_AUDITORIA_OLVIDO_PEFT.md`.

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Objeto y procedencia (verificada hoy)

| Elemento | Valor |
|---|---|
| Adaptador | `experiments/especializacion/out/toolcall_lora_qwen0.5b/` (PEFT safetensors, 34 MB) |
| Base | `Qwen/Qwen2.5-0.5B-Instruct` (`~/models/hf/Qwen2.5-0.5B-Instruct`, sha256 en metrics) |
| Entrenamiento | LoRA r=16 α=32 dropout 0,05, lr 5e-5, 3 épocas, 664 ejemplos tool-call, batch efectivo 4, CPU (~73 min) |
| Rendimiento en dominio | EM 26,5 % (22/83), F1 39,4 % (`DOCS/CAMBIOS_2026-12-11_LORA_TOOLCALL.md`) |
| Auditoría previa | **ninguna ejecutada** sobre este adaptador |

Contexto que motiva: los adaptadores de `llama-finetune` fueron rechazados
(−10 pp/−11,5 pp, ADR-0011). Biderman et al. (2024, arXiv:2405.09673)
predicen que LoRA real olvida menos que full FT y que el olvido crece con
el rango. Este experimento pone a prueba esa predicción en el adaptador
real de lai, con el mecanismo de REQ-048 ya implementado y probado.

## 2. Hipótesis y predicciones

**H1 (sin olvido severo):** adaptado vs base en control combinado
(5224 ítems, MDE 2,71 pp): Δ ≥ −1 pp y McNemar no significativo al 5 %
tras elevar el umbral con el control nulo.

**H2 (olvido moderado posible):** Δ entre −1 y −2,71 pp (bajo el MDE):
conclusión honesta = «no concluyente para olvido ≤2,71 pp», nunca
«sin olvido».

| Resultado | Predicción | Falsación / lectura |
|---|---|---|
| Δ ≥ −1 pp, p ≥ 0,05 | Compatible con H1 | Deployable según REQ-048 (con límites declarados) |
| Δ < −1 pp y p < 0,05 | H1 falsada | Rechazado; no desplegable |
| Δ en (−2,71, −1) pp | H2 | Inconcluso para efectos ≤ MDE; no desplegar sin n mayor |
| Control nulo con ruido > 1 pp | Arnés ruidoso | Repetir nulo; si persiste, veredicto Inconclusive |

## 3. Protocolo (una variable por vez, Regla 11/18)

1. **Servido equitativo:** dos `llama-server` locales con el mismo binario
   y flags (`--jinja`, mismo contexto), uno con el GGUF base 0.5B
   (`models/qwen2.5-0.5b-instruct-q4_k_m.gguf`) y otro con el mismo GGUF
   + adaptador convertido (`convert_lora_to_gguf.py` → `--lora`).
   Verificación previa obligatoria: `/props` responde en ambos y una
   pregunta de control de humo recibe letra en ambos; si el adaptado no
   carga o no responde como modelo de letras, se detiene y se documenta
   (no se sustituye por otro mecanismo).
2. **Conjunto:** `experiments/forgetting/control_combined.jsonl`
   (5224 ítems, sha256 `86be8e88…`, MDE 2,71 pp). Si el tiempo por ítem
   hace inviable el total en una sesión, se pre-registra aquí el recorte
   **antes** de ver resultados: primeros 1000 ítems (MDE ≈ 6 pp,
   declaración explícita de solo-olvido-severo).
3. **Runner:** `lai forgetting-run` (generación de 1 letra, temp por
   defecto del cliente, mismo prompt para ambos) → outcomes JSONL.
4. **Control nulo:** mismo modelo base en ambos papeles, 200 ítems,
   `--null-control` en la auditoría.
5. **Auditoría:** `lai forgetting-audit --null-control` (McNemar exacto,
   MDE, umbral elevado al ruido). Sin juez LLM (REQ-048).

## 4. Criterios de aceptación de este experimento

- [ ] Ambos servidores verificados antes de puntuar (humo superado).
- [ ] Outcomes con n, sha256 del conjunto y contexto completos.
- [ ] Control nulo ejecutado y umbral aplicado; veredicto reproducido
      desde el JSONL de outcomes (no solo desde la salida en vivo).
- [ ] Si deployable: registro en `specialist_registry.json` vía
      `register_trained` (exige veredicto) — y ni así se enruta en
      `auto` sin la medición de dominio §4 del pre-registro de routing.
- [ ] Si rechazado/inconcluso: cero cambios de despliegue; documento
      con la falsación publicada igual (Regla 18 §5).

## 5. Amenazas y controles

| Amenaza | Control |
|---|---|
| Adaptador no aplicado en el servidor | Humo + `/props`; el GGUF convertido se genera desde el safetensors con hash registrado |
| Comparación injusta (flags distintos) | Mismos flags salvo `--lora`; mismo conjunto, orden y prompt |
| Ruido del arnés enmascara olvido | Control nulo con umbral elevado (REQ-048) |
| n insuficiente | Combinado 5224 (MDE 2,71 pp); recorte pre-registrado si aplica |
| Sesgo de confirmación | Este documento existe antes de ejecutar; umbrales intactos |

## 6. Referencias

- Biderman et al. (2024) arXiv:2405.09673 — LoRA olvida menos que full FT.
- Hu et al. (2021) arXiv:2106.09685 — LoRA.
- REQ-048 (`.docs/requirements/REQ-048-auditoria-olvido.md`), ADR-0011,
  `DOCS/MEDICION_OLVIDO_ADAPTADOR_2026-12-09.md` (precedente rechazado).
- llama.cpp `convert_lora_to_gguf.py` + `--lora` (fuente local vendored,
  verificado con `--help` 2026-12-14).
