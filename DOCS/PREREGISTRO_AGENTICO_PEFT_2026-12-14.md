# Pre-registro: medición agéntica base vs adaptado PEFT (2026-12-14)

**Regla 18.** Antes de ejecutar. Rama:
`DOCS/CAMBIOS_2026-12-14_AGENTICO_PEFT.md`.

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Pregunta

¿El adaptador PEFT tool-call (Deployable en olvido, superior en dominio
de clasificación) sostiene el bucle agéntico completo de `lai auto`
(percibir → llamar herramienta → observar → terminar con aceptación) al
menos tan bien como su base, en la misma tarea acotada?

Contexto honesto: la batería de routing (2026-12-14) mostró que el
pequeño genérico crea artefactos (4/6) pero el gate no lo acepta (0/6).
La pregunta aquí es si la especialización en formato cierra ese hueco.

## 2. Hipótesis y predicciones

**H1 (agéntico no peor):** adaptado ≥ base − 1 tarea (de 6) en ±aceptación
del gate, con artefacto correcto en al menos las mismas tareas.

| Métrica | Predicción | Falsación |
|---|---|---|
| Aceptación del gate (6 tareas) | adaptado ≥ base − 1 | adaptado ≤ base − 2 |
| Artefacto correcto | adaptado ≥ base | adaptado < base |
| Tokens totales | adaptado ≤ base × 1,5 | adaptado > base × 1,5 sin ganar aceptación |

n=6 por brazo: PRELIMINAR (Regla 12). Solo WITHDRAW explícito de
despliegue si H1 se falsifica; si no se falsifica, tampoco se despliega
sin n mayor (se deja como evidencia para el siguiente nivel).

## 3. Protocolo (equidad)

- **Servido:** mismo `llama-server --jinja -c 8192`, base en `:18080`,
  base+`--lora` en `:18081`. ``lai auto`` con `--lora-adapter` apuntando
  al GGUF convertido en el brazo adaptado (mismo mecanismo que serviría
  el despliegue); brazo base sin flag.
- **Tareas:** las 6 acotadas del pre-registro de routing (crear archivo
  con contenido exacto / función trivial), directorio limpio por tarea,
  perfil `full`, 3 iteraciones, temperatura 0,2 por defecto.
- **Una variable:** modelo+adaptador. Mismo endpoint-shape `/v1`, mismo
  contexto, mismo arnés.
- **Mecanismo verificado:** se registra por tarea si hubo tool calls
  nativos, de fallback de texto, o ninguno; una corrida sin tool calls
  no cuenta como evidencia del brazo.
- **Éxito:** aceptación del gate (salida ✅) **y** artefacto correcto.
  Se reportan separados (la batería anterior enseñó que divergen).

## 4. Decisión condicionada

- Si H1 no se falsifica: se documenta como evidencia PRELIMINAR y se
  propone (sin aplicar) el siguiente nivel: batería n≥20 y recién ahí
  `measured:true` + routing.
- Si H1 se falsifica: falsación publicada; ningún cambio de despliegue.

## 5. Referencias

Biderman 2024 arXiv:2405.09673 · `DOCS/PREREGISTRO_ROUTING_ESPECIALISTA_2026-12-14.md`
§8 · `DOCS/MEDICION_OLVIDO_PEFT_TOOLCALL_2026-12-14.md` ·
`DOCS/MEDICION_DOMINIO_PEFT_TOOLCALL_2026-12-14.md`.

## 6. Resultado (añadido tras medir, 2026-12-14)

**H1 FALSADA.** Base: 4/6 aceptadas con artefacto correcto. Adaptado:
2/6 (aceptó el gate con artefacto incorrecto en 4 corridas). Tokens
equivalentes (~187k por brazo). Veredicto completo en
`DOCS/MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md`: sin despliegue.
Deuda detectada: el gate acepta contenido incorrecto en tareas sin
tests que lo verifiquen (ambos brazos).
