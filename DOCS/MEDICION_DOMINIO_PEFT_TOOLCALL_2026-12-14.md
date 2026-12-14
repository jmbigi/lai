# Medición: dominio base vs adaptado PEFT tool-call (2026-12-14)

**Pre-registro:** `DOCS/PREREGISTRO_DOMINIO_PEFT_2026-12-14.md` (firmado
antes de ejecutar). **Reglas:** 6, 12, 17, 18, 19 · REQ-048, REQ-013.

---

## 1. Qué se hizo

Dos `llama-server` (mismo binario, `--jinja`, contexto 8192 en ambos):
base 0.5B en `:18080` y base+adaptador (`--lora` GGUF convertido) en
`:18081`. Mismo prompt por ítem (mensaje `user` = campo `prompt` del
dataset, temperatura 0,2, sin tools nativas del endpoint), 83 ítems de
`data/toolcall/test.jsonl` (sha256 `8e7c8109…`, nunca entrenados).
Puntuación idéntica para ambos: parseo de `{"tool":…}`/`{"tool_calls":[…]}`
con regex de respaldo, EM exacto y F1 multi-label por ítem.
Evidencia: `experiments/forgetting/runs/peft-toolcall-domain-ab.json`.

## 2. Resultado

| Métrica | Base 0.5B | Adaptado PEFT | Predicción (pre-registro) |
|---|---:|---:|---|
| Exact match | 28,9 % (24/83) | **91,6 % (76/83)** | adaptado > base ✅ |
| F1 tools (media) | 0,289 | **0,988** | adaptado ≥ base+0,10 ✅ |
| Parseable JSON | 0 %* | 100 % | — |
| Latencia media | 3,49 s | **0,69 s** | adaptado ≤ base×1,5 ✅ |
| McNemar EM | — | base_solo=0, adaptado_solo=52, **p=4,4e-16** | — |

\* El 0 % parseable de la base y su EM idéntico a F1 (0,289) delatan el
efecto suelo: la base acierta exactamente los 24/83 ítems sin
herramientas (gold vacío) y no emite JSON de tool calls en ninguno con
herramientas. El adaptado acierta también en los 24 vacíos (responde
`tool_calls: []`) y en 52 de los 59 restantes. La comparación es justa
(mismo prompt/backend/contexto); la base simplemente no hace la tarea.

## 3. Interpretación honesta

- **H1 no falsada, con margen enorme:** el adaptador aprendió el formato
  y la selección de herramientas de lai (F1 0,988) donde la base no
  emite ni el formato. Junto al veredicto REQ-048 Deployable (+5,34 pp
  en control general), el adaptado queda **registrado** en
  `specialist_registry.json` vía `register_trained` con su resumen de
  auditoría adjunto (`peft-toolcall-0.5b`, clase ToolCalling).
- **Esto no despliega nada en `auto`:** sigue sin haber perfil
  `measured:true` en `lai_models.json` ni routing al adaptado; la
  medición de dominio es de clasificación de tools en texto, no de
  ejecución agéntica completa.
- **n=83, PRELIMINAR** (Regla 12): la diferencia es tan grande que el IC
  no la amenaza, pero no se extrapola a otras tareas ni a otros tamaños.

## 4. Límites

| Límite | Consecuencia |
|---|---|
| Dataset sintético generado con la misma plantilla que entrenó | Mide adherencia al formato de lai, no generalización a consultas reales |
| Generación sin tools nativas del endpoint | Mide el comportamiento entrenado, no el canal nativo de Ollama |
| Un adaptador, un backend | No generaliza a otros especialistas |

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
