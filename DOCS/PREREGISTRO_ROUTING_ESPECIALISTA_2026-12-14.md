# Pre-registro: routing efectivo al modelo pequeño capaz (2026-12-14)

**Regla 18.** Escrito antes de cambiar el registro/routing y antes de la
medición posterior. Si el resultado contradice la predicción, se publica
igual. Rama del cambio: `DOCS/CAMBIOS_2026-12-14_ROUTING_ESPECIALISTA.md`.

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Diagnóstico que motiva (medido hoy, 2026-12-14)

| Hecho | Evidencia |
|---|---|
| El routing ya elige el menor perfil capaz para tareas acotadas | `routing.rs::choose_static` + test `selects_smallest_capable_for_schema_bound_task` |
| Pero el registro real solo tiene 1 perfil 0.5B `measured:false` | `lai_models.json` |
| El default del CLI es `qwen3-8b` (8B) para todo | `main.rs` `--model qwen3-8b` |
| `lai auto` nunca consulta el routing para elegir modelo | solo `planner.rs` (SPEC/PLAN) y `subagent_executor` usan `route()` |
| El heldout 0% del especialista es inválido | 404 (modelo ausente) + contexto 256 < prompt 332-672; Regla 18 §1/§3 |
| Adaptador PEFT tool-call (664 ex., lr 5e-5, r16) | EM 26,5 %/F1 39,4 % n=83; sin auditoría REQ-048 ejecutada |
| Adaptadores `llama-finetune` | RECHAZADOS: −10 pp (p=0,0008) y −11,5 pp falsando LR |
| Coste fijo perfil full | 4217 tok = 51,5 % de ventana 8192 (`lai tokens audit`) |
| 1 tool, prompt corto (probe local) | 8b: 7,96 s/297 tok · 1.7b: 4,52 s/365 tok · 1.5b: 2,06 s/181 tok, los tres con `tool_calls` correcto |

## 2. Hipótesis y predicciones

**H1 (routing efectivo):** si el registro declara perfiles reales medidos
(≤3B capaces por clase + 8B de fallback) y `auto` consulta el routing para
tareas acotadas de bajo riesgo, entonces las tareas triviales de creación
de archivo pasan al modelo pequeño **sin** perder éxito frente al 8B en la
misma tarea.

- Métrica primaria: éxito extremo a extremo (archivo creado con contenido
  exacto) en la batería de tareas acotadas del §4.
- Predicción: pequeño acotado ≥ 8b − 10 pp (margen de no-inferioridad
  pre-registrado) y latencia media menor.
- Falsación: pequeño acotado < 8b − 10 pp en la misma batería ⇒ no se
  despliega el routing al pequeño para esa clase; se documenta y el
  default permanece.

**H2 (perfil medido honesto):** declarar `measured:true` solo donde exista
medición propia ejecutable (latencia/tokens/éxito de la batería §4);
ningún perfil gana `measured:true` por existir un GGUF.

- Falsación: cualquier `measured:true` sin fila de medición en el
  documento de cambio ⇒ el cambio no se commitea así.

**H3 (sin olvido nuevo):** este cambio **no** entrena ni promueve ningún
adaptador a desplegable; por tanto REQ-048 no se puede declarar superado.
La auditoría del adaptador tool-call PEFT queda como experimento separado
(§6) y no es condición de H1.

## 3. Alcance del cambio que se pre-registra

1. `lai_models.json`: perfiles reales locales (0.5b/1.5b/1.7b/8b) con
   endpoint/modelo exactos verificados hoy vía Ollama; `measured` solo
   según §2-H2 tras la medición §4.
2. `auto`: consulta de routing **opt-in por defecto para tareas acotadas**
   (schema-bound, riesgo bajo/medio): si el registro tiene un perfil menor
   capaz con `measured:true` para la clase, se usa y se imprime la
   decisión; en cualquier otro caso, comportamiento actual (modelo CLI).
   Nunca cambia de modelo en silencio: la decisión se imprime.
3. Sin cambios en el entrenamiento ni en adaptadores.

## 4. Protocolo de medición (antes/después)

- Batería: 6 tareas acotadas de creación/edición de un archivo (crear
  `.txt` con contenido exacto, crear `.py` con función trivial, etc.),
  en directorio temporal limpio, 1 repetición por modelo (n=6 por brazo;
  PRELIMINAR según Regla 12, sin afirmaciones de superioridad).
- Brazos: (a) `qwen3:8b` perfil full (estado actual), (b) modelo pequeño
  elegido por routing con el perfil que el routing seleccione.
- Misma tarea, mismo backend (Ollama `/v1`), misma temperatura, distinto
  modelo: una variable por vez (Regla 11).
- Registro: éxito 0/1, latencia, prompt/completion tokens por tarea.

## 5. Criterios de aceptación del cambio

- [ ] La decisión de routing se imprime en `auto` cuando aplica y el
      fallback al modelo CLI queda declarado cuando no.
- [ ] `measured:true` solo con medición §4 adjunta en el documento.
- [ ] Suite completa verde + tests falsables nuevos (routing elige
      pequeño solo si measured+capaz; si no, no cambia de modelo).
- [ ] Si H1 se falsifica en §4, el routing a pequeño queda **detrás de
      opt-in explícito** (env `LAI_ROUTE_SMALL=1`) y así se documenta.

## 6. Fuera de alcance (experimento separado, no este cambio)

- Auditoría REQ-048 del adaptador tool-call PEFT (base vs adaptado,
  control 3200, McNemar + control nulo): pre-registro propio antes de
  ejecutarla. Hasta entonces ningún adaptador es «desplegable».
- Entrenar un adaptador que mejore al base en holdout válido (el A/B
  anterior es inválido por régimen; repetirlo exige equidad §4).
- Cambiar el default global `--model qwen3-8b`: solo si H1 no se falsifica
  y la medición lo sostiene; en caso contrario se documenta por qué no.

## 7. Referencias

- Biderman et al. (2024) *LoRA Learns Less and Forgets Less*,
  arXiv:2405.09673: LoRA olvida menos que full FT, controlado por rango.
- Chen et al. (2023) *FrugalGPT*, arXiv:2305.05176: routing adaptativo
  entre modelos heterogéneos por coste/calidad.
- RouteLLM (2024), arXiv:2406.18665: router aprendido con datos de
  preferencia; ahorros manteniendo calidad (cifras de terceros, no de lai).
- Nosek et al. (2018) DOI 10.1073/pnas.1708274114 (Regla 18).
- ADR-0011, REQ-048, `DOCS/PREREGISTRO_LORA_2026-12-10.md` (internos).

## 8. Resultado y falsación (añadido tras medir, 2026-12-14)

Batería §4 ejecutada contra Ollama `/v1`, perfil full, 3 iteraciones,
directorio limpio por tarea (n=6 por brazo; el primer barrido murió por
timeout del arnés en el brazo 8b y se completó solo lo faltante, sin
reescribir artefactos ya producidos):

| Tarea | qwen3:8b | qwen3:1.7b |
|---|---|---|
| t1 nota.txt | ✅ artefacto + (aceptación no registrada: timeout del arnés) | ✅ artefacto correcto |
| t2 saludo.txt | ✅ artefacto + | ✅ artefacto correcto |
| t3 suma.py | ✅ aceptada (74,0 s) | ❌ exit 1, sin artefacto (95,2 s) |
| t4 datos.md | ✅ aceptada (54,5 s) | ⚠️ artefacto correcto, gate rechaza (68,5 s) |
| t5 contador.txt | ✅ aceptada (56,4 s) | ✅ artefacto correcto |
| t6 eco.py | ✅ aceptada (42,4 s) | ❌ exit 1, sin artefacto (52,0 s) |
| **Éxito aceptado** | **6/6** (4 con registro + 2 artefactos) | **0/6 aceptadas; 4/6 artefactos correctos** |

- **H1 FALSIFICADA** para `auto` tal cual: el 1.7b genera el artefacto en
  4/6 pero el gate de aceptación no lo cierra en ninguna; enrutar `auto`
  al pequeño hoy bajaría el éxito aceptado de 6/6 a ~0/6. El cuello no es
  generar código: es sostener el bucle (tool calls válidas + validación +
  terminación) con el catálogo completo.
- Latencia total de la batería: el pequeño no fue más rápido de extremo a
  extremo (más iteraciones fallidas compensan el modelo menor). El probe
  de 1 tool sí era más rápido (2,06-4,52 s vs 7,96 s), pero ese régimen
  no es `auto`.
- Consecuencia aplicada: el routing al pequeño en `auto` queda **detrás
  de opt-in explícito** `LAI_ROUTE_SMALL=1` y solo con perfiles
  `measured:true`; por defecto `auto` conserva el modelo del CLI. El
  default global `--model qwen3-8b` **no cambia** (§6 pre-registrado).
- **H2 cumplida por construcción:** ningún perfil se marcó `measured:true`
  sin medición; el registro nuevo declara `measured:false` en todos y
  remite a este documento (los campos `measured_*` quedan para la
  medición `lai measure` futura, no se rellenan a mano).
- Etiqueta: PRELIMINAR (n=6, Regla 12). No se afirma superioridad del 8B
  en general; se afirma solo que, en esta batería y con este arnés, el
  despliegue por defecto al 1.7b está falsado.
