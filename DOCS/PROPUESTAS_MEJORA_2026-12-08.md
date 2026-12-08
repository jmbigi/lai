# Propuestas de mejora para LAI — análisis externo (2026-12-08)

## Procedencia y estado de verificación

- **Origen:** análisis externo entregado por el operador el 2026-12-08.
- **Estado:** **no verificado por lai**. Las cifras externas que aparecen
  (SWE-Lego 42,2/44,4; SWE-Protégé 42,4; FIM-8B 35,0; Terminus-Qwen3-8B 15,7;
  etc.) provienen de papers y páginas de terceros. **No se han reproducido
  localmente y no son resultados de lai** (Regla 12/17).
- **Uso previsto:** calibrar el límite superior de lo posible y orientar
  prioridades. Ninguna cifra de este documento debe citarse como medida de lai.
  Los resultados propios solo pueden producirse con `bench_swe --register` y
  registrarse en `swebench/data/registry.jsonl` (Regla 13).
- **Idioma:** versión en español del documento entregado.

---

Basado en papers, documentación y datos de benchmark verificables públicamente
hasta el 8 de diciembre de 2026, a continuación se presentan 10 sugerencias de
mejora para LAI. Cada una intenta anclarse en evidencia concreta e indica **qué
brecha (gap) ya reconocida honestamente en la documentación actual de LAI
resuelve**.

---

## Primero, calibrar un hecho clave: el 12,9 % de LAI no significa que "el modelo no sirva", sino que faltan andamiaje y receta de entrenamiento

El único resultado que LAI mide actualmente es **8/62 = 12,9 %** de Qwen3-8B en
SWE-bench. Pero la evidencia externa coincide en que **Qwen3-8B en crudo sobre
SWE-bench Verified ya tiene una puntuación original muy baja (distintos informes
sitúan entre 0,7 % y 7,6 %)**, y que, una vez equipado con un andamiaje de agente
adecuado y SFT dirigido, el mismo modelo 8B puede saltar a **31,8 %—44,4 %**:

| Configuración | SWE-bench Verified | Fuente |
|---|---|---|
| Qwen3-8B + OpenHands (sin SFT) | **7,6 %** | tabla comparativa de SWE-Lego |
| Qwen3-8B + SWE-Lego SFT (OpenHands) | **44,4 / 42,2 %** (con/sin git hacking) | SWE-Lego |
| Qwen3-8B + reproducción de SWE-Lego | **31,80 %** | TIGER-Lab FIM-8B |
| FIM-8B (Qwen3-8B + FIM mid-training + SWE-Lego post-training) | **35,00 %** | ídem |
| Qwen2.5-Coder-7B + post-entrenamiento SWE-Protégé | **42,4 %** | SWE-Protégé |
| Terminus-Qwen3-8B (fine-tuning de agente de terminal) | **15,7 %** | página del modelo en Featherless |

**La implicación es clara**: el 12,9 % medido actualmente por LAI refleja el
nivel de **"modelo base + andamiaje existente"**, no el límite superior de
Qwen3-8B en esta categoría de tareas. El mismo modelo, con entrenamiento dirigido
y un andamiaje adecuado, puede mejorar **3—5 veces**. Las siguientes 10
sugerencias giran en torno a "cómo acercarse sistemáticamente a ese límite
superior sin violar la Regla 0".

## Sugerencia 1: medir y optimizar el "andamiaje del agente" como ciudadano de primera clase, en lugar de medir solo la puntuación bruta del modelo

Los datos de SWE-Lego muestran que el mismo Qwen3-8B bajo OpenHands obtiene
7,6 %, y tras SFT llega a 42—44 %. SWE-Protégé alcanza 42,4 % con
Qwen2.5-Coder-7B sobre SWE-agent. La principal fuente de diferencia no son los
pesos del modelo, sino el **diseño del andamiaje + entrenamiento de
trayectorias**.

**Acciones concretas**:

- LAI tiene actualmente `bench_swe` y `swebench/run_pilot.sh`; se recomienda que,
  en el informe de medición de SWE, se **distinga explícitamente entre "puntuación
  bruta del modelo" y "puntuación efectiva con andamiaje"**, y que la versión del
  andamiaje (conjunto de herramientas, número máximo de turnos, estrategia de
  compresión de contexto) se escriba como metadatos en `registry.jsonl`.
- Priorizar el soporte/comparación de **OpenHands CodeActAgent** y
  **Mini-SWE-agent**, porque la evidencia externa es más densa en estos dos. LAI
  no necesita reinventar el andamiaje, pero sí necesita saber **en qué posición
  se encuentra su propio andamiaje respecto a las líneas base públicas**.
- **Etiquetar honestamente**: si la puntuación efectiva del andamiaje actual de
  LAI es inferior al 30 %, eso mismo ya es una señal de diagnóstico accionable:
  indica que el cuello de botella está en el andamiaje o en el entrenamiento, no
  en que "los SLM no sirvan para ingeniería de software".

## Sugerencia 2: introducir Fill-in-the-Middle (FIM) mid-training como fase previa estándar para SLM especializados en código

El resultado de FIM-8B ofrece una ablación muy limpia: **añadir una fase de FIM
mid-training consciente de funciones antes del post-entrenamiento con SWE-Lego
hace que SWE-bench Verified pase de 31,80 a 35,00 (+3,2), y SWE-bench-Lite de
27,30 a 32,70 (+5,4)**, y esa es la única diferencia respecto a la reproducción
estándar de SWE-Lego.

**Por qué esto es especialmente relevante para LAI**: el entrenamiento FIM alinea
directamente los patrones de edición local de las tareas de autocompletado y
reparación de código, y su coste es mucho menor que hacer SFT/RL a gran escala
desde cero. LAI ya tiene `training.rs` y el CLI `specialist`, por lo que puede
integrar FIM mid-training como una **receta previa opcional del especialista**.

**Siguiente paso verificable**: añadir una receta FIM en la documentación de
`lai specialist`, hacer un mid-training a pequeña escala con Qwen3-8B o
Qwen2.5-Coder-7B sobre datos FIM públicos, y luego compararlo con el mismo modelo
sin FIM bajo el mismo andamiaje. El coste es controlable y la señal es limpia.

## Sugerencia 3: usar para los hiperparámetros de QLoRA la receta de consenso ya convergida, en lugar de configurarlos por intuición

La documentación de LAI menciona que la Fase 4 tiene un pipeline de LoRA/QLoRA,
pero no divulga los hiperparámetros concretos. La evidencia externa de 2025—2026
ya ha convergido hacia una receta reutilizable:

- **Módulos objetivo: `all-linear`, especialmente las capas MLP (`gate_proj`,
  `up_proj`, `down_proj`)**. La convención antigua de hacer solo atención está
  marcada explícitamente como "más débil".
- **`lora_alpha = 2 × rank`**; no ajustar alpha manualmente de forma
  independiente.
- **La tasa de aprendizaje de QLoRA parte de `2e-4`**; la tasa de LoRA es
  aproximadamente 10 veces la del fine-tuning completo.
- **Elegir el rank según la tarea**: valor general por defecto 16—32; adaptadores
  RL 1—32; SFT a gran escala puede llegar a ~256, pero un rank más alto no
  implica necesariamente mejor rendimiento; **solo aumentarlo cuando haya
  infraajuste medible en la evaluación held-out**.
- **Mantener el batch size efectivo por debajo de 32**; la receta ha sido
  validada a esta escala.

**Acción**: escribir esta receta en la configuración predeterminada de
`specialist` y citar la fuente en `DOCS` (Thinking Machines "LoRA Without
Regret", 2025-09). Cuando LAI genere sus propios adaptadores, registrar
rank/alpha/target_modules/tasa de aprendizaje, de modo que el registry de la
Regla 13 pueda rastrear la configuración de entrenamiento.

## Sugerencia 4: habilitar decodificación especulativa (EAGLE-3 / MTP) en la ruta de llama.cpp; es la optimización de inferencia con mayor beneficio individual en hardware de gama baja

La restricción central de LAI es local y de hardware de gama baja. La evidencia
externa apunta de forma consistente a que **la decodificación especulativa es
actualmente el medio más directo de acelerar la generación de tokens 3—4× en
llama.cpp**:

- llama.cpp soporta de forma nativa modelos borrador EAGLE-3, cargados mediante
  `-md <draft_model>`.
- En la familia Llama/Qwen, la tasa de aceptación del borrador puede llegar a
  **0,80—0,88**.
- Los modelos densos Qwen 3.6 soportan MTP de forma nativa, con una aceleración
  de aproximadamente 2× para un solo usuario.
- Para un modelo objetivo 8B, se puede usar como borrador un **modelo de
  0,5B—1B de la misma familia de tokenizadores**, con un coste adicional de
  memoria muy pequeño.

**Acciones concretas**: añadir una ruta de configuración `--draft-model` en el
backend llama.cpp de `llm.rs`, y detectar en `lai doctor` los modelos borrador
disponibles. Para el escenario CPU-only con 8 GB de RAM, **la decodificación
especulativa puede ser la línea divisoria entre que un modelo 8B sea "usable" o
"no usable"**: un modelo a 3 tok/s es demasiado lento para un bucle de agente,
mientras que 9—12 tok/s empieza a ser viable de forma interactiva.

## Sugerencia 5: habilitar la cuantización de KV Cache (FP8/INT4) para liberar espacio de contexto con una pérdida de calidad casi nula

LAI ya tiene telemetría de `cache_prompt`, pero lo que cachea es la
**reutilización del prefijo del prompt**, no la **compresión de los propios
tensores KV**. La documentación externa distingue claramente ambas cosas:

- **KV Cache Quantization**: almacenar los tensores KV en FP8 o INT4; en
  escenarios de 6 GB de VRAM, la combinación recomendada es pesos cuantizados
  Q4_K_M + cuantización de KV.
- Para inferencia puramente en CPU, llama.cpp también soporta la selección del
  tipo de KV cache; aunque el beneficio no es tan notable como en GPU, en una
  máquina con 8 GB de RAM, **cada 0,5—1 GB ahorrado afecta directamente a la
  posibilidad de cargar un contexto mayor o un modelo mayor**.

**Acción**: añadir en la salida de `lai models recommend` una recomendación
`--kv-cache-type`, y propagar en `llm.rs` los parámetros de cuantización de KV
cache de llama.cpp. Combinado con la sugerencia 4, formar **el stack mínimo
viable de optimización de inferencia para hardware de gama baja: pesos Q4_K_M +
cuantización de KV cache + decodificación especulativa**.

## Sugerencia 6: reorganizar el orden de ensamblaje del prompt para maximizar los aciertos de caché de prefijo; es una ganancia de latencia "gratuita"

LAI ya tiene telemetría de `cache_prompt`, pero la telemetría por sí sola no
produce aciertos. La evidencia externa ofrece un principio de ensamblaje concreto
y accionable:

> **Poner al principio el contenido más estable y al final el más cambiante.** El
> prompt de sistema se congela y no cambia; el espacio de trabajo/archivos
> objetivo cambian poco, así que van delante; el stream/instrucciones que cambian
> en cada tick van al final. Así, tras cada tick, la tasa de aciertos de la caché
> de prefijo puede llegar al **85—95 %**.

**Acción**: revisar `build_autonomous_prompt()` (o la función de ensamblaje
correspondiente en LAI), **congelar completamente** `SYSTEM_PROMPT` y las reglas
estáticas y ponerlos al principio, y colocar al final las salidas de
herramientas/flujos que cambian en cada ocasión. Es un **cambio puramente de
ingeniería, sin necesidad de entrenamiento ni de nuevos modelos**, pero reduce
directamente el coste de prellenado de cada paso del agente. Para trayectorias
largas de SWE en hardware de gama baja, el efecto acumulado es significativo.

## Sugerencia 7: sustituir "cargar un modelo completo por cada specialist" por LoRA hot-swap

El objetivo de la Fase 4 de LAI son los "especialistas locales". Pero si cada
especialista es un modelo completo, una máquina con 8 GB de RAM solo puede
cargar un modelo 8B; incluso con modelos 3B, varios agotan rápidamente la
memoria. La evidencia externa ofrece una arquitectura alternativa ya viable en
llama.cpp:

> **2 modelos base (por ejemplo, Qwen2.5-0.5B + Qwen2.5-Coder-3B, en total unos
> 2,9 GB) + 12 adaptadores LoRA (unos 50 MB cada uno) = 3,5 GB, en lugar de
> cargar 14 modelos completos con 35 GB.** llama.cpp soporta el intercambio en
> caliente en tiempo de ejecución mediante `--lora`.

**Acción**: cambiar la abstracción de `specialist` de `(model_path, ...)` a
`(base_model, adapter_name)`. El enrutador carga el modelo base una sola vez y
cambia de adaptador bajo demanda. Esto sirve directamente al objetivo de LAI de
"múltiples especialistas en hardware de gama baja", manteniendo al mismo tiempo
la Regla 0 (todos los adaptadores se entrenan/cargan localmente).

## Sugerencia 8: la decisión de escalado del enrutador no puede depender solo de la "incertidumbre"; necesita calibrar la "reparabilidad" por par de modelos y tipo de tarea

La Fase 5 de LAI ya implementa enrutamiento adaptativo UCB. Pero un estudio
directamente relacionado de NeurIPS 2026 ofrece una advertencia crucial para LAI:

> **La incertidumbre no es un proxy fiable de la utilidad del escalado.** En
> pares de modelos GPT, las características de incertidumbre/desacuerdo predicen
> "si escalar puede convertir un error en acierto" con un AUROC de solo
> **0,531—0,569**; en Qwen, algunos conjuntos de datos funcionan mejor (FEVER
> 0,644, MMLU 0,679), pero **la transferencia entre modelos es débil y
> asimétrica**. La conclusión es: **la reparabilidad es específica del
> despliegue, y el enrutador necesita calibración por tarea y por par de
> modelos, no un umbral global fijo**.

**Acción**:

- No usar en `AdaptiveRouter` un umbral de incertidumbre fijo transferido desde
  otros pares de modelos.
- En los registros de medición de `adaptation.rs`, además de "si el SLM tuvo
  éxito", registrar también **"cuando la salida del SLM se marcó como de baja
  confianza, si escalar a ese modelo de respaldo específico realmente corrigió el
  problema"**. Esa es la estimación empírica de la reparabilidad.
- Para la arquitectura de LAI "SLM por defecto, LLM como respaldo", **el objetivo
  de respaldo también debería ser un modelo local** (Regla 0). Esto significa que
  LAI necesita medir la reparabilidad de este par específico **Qwen3-8B → modelo
  local mayor (como 14B/32B)**, en lugar de tomar prestados los datos de pares de
  modelos comerciales GPT/Qwen del paper.

## Sugerencia 9: aprovechar la "reparación de código verificable" como ventaja central de los SLM, en lugar de evaluarlos como modelos de conversación generales

La encuesta mencionada indica claramente que los SLM pueden ser "suficientes y a
menudo superiores" en cargas de trabajo agénticas como **restricciones de
esquema, restricciones de API y llamada a herramientas**, mientras que en
razonamiento abierto y planificación de horizonte largo todavía necesitan
respaldo. La reparación de código es precisamente un escenario de **"verificación
ejecutable"**: que las pruebas pasen o fallen es una señal externa, no depende de
la confianza autodeclarada del modelo.

**Acción**:

- Sobre la base de la compuerta `verify-clean`, tratar **el resultado de la
  ejecución de pruebas** como señal de primera clase para el enrutamiento y la
  selección de adaptadores, no como señal auxiliar. Si el parche de un
  especialista pasa las pruebas del repositorio, es una muestra positiva,
  independientemente de cuán incierto "se sienta" el modelo sobre su salida.
- Para la ruta `--verify` de `lai auto`, diseñar explícitamente el **"bucle de
  reparación guiado por verificador"** como el modo principal de trabajo del SLM:
  el SLM genera un parche → el verificador de pruebas local → si falla, se vuelve
  a solicitar al SLM con la información del fallo → hasta N rondas. Trabajos como
  Co-PatcheR muestran que **modelos verificadores pequeños y casos de prueba que
  reproducen el issue** pueden mejorar significativamente el juicio de corrección
  del parche con recursos de entrenamiento mínimos.
- Esto es naturalmente compatible con la restricción local-only de LAI: la
  ejecución de pruebas no requiere la nube.

## Sugerencia 10: elevar la "medición de energía" de estimación declarativa a medición local reproducible, aunque sea solo en CPU

La documentación de LAI etiqueta honestamente "no hay medición de energía, solo
estimaciones". Externamente ya existen métodos maduros y ligeros que permiten
implementarlo a bajo coste:

- **Herramienta `joules`**: envuelve cualquier comando y reporta el consumo real
  de GPU/CPU/DRAM y joules por token.
- **Muestreo con NVML / nvidia-smi** es la práctica estándar en GPU; en
  escenarios CPU-only, se puede hacer una estimación de grano grueso pero
  reproducible mediante RAPL (Linux) o la tasa de descarga de la batería.
- **Lo clave es distinguir entre estado térmico frío y estable**, y hacer
  estadísticas de ventana solo sobre la fase de generación, en lugar de mezclar
  todo el ciclo de vida del proceso.

**Acción**:

- Añadir en `measurement.rs` un parámetro opcional `--energy-backend` (`none` /
  `rapl` / `nvml` / `joules-wrapper`), con `none` por defecto para mantener la
  simplicidad, pero permitiendo que los usuarios que quieran medir obtengan
  **números reales en su propio hardware**.
- La Regla 12 exige que las estimaciones de SWE tengan un denominador claro e
  intervalos de Wilson; los datos de energía también deberían tener el mismo
  etiquetado honesto: **qué hardware se midió, qué cuantización, qué longitud de
  contexto, si hubo arranque en frío**.
- Esto no mejora directamente la tasa de resolución, pero convierte la narrativa
  de LAI sobre "sostenibilidad en hardware de gama baja" de **estimaciones
  citadas de papers externos** a **evidencia local reproducible**, más alineada
  con el espíritu de las Reglas 6/7/17.

## Prioridad y "siguiente paso mínimo honesto"

Si solo se pudieran hacer tres cosas, ordenadas por relación coste-beneficio:

**Primera prioridad: sugerencia 1 + sugerencia 2.** Cambiar la medición de SWE de
LAI de "puntuación bruta del modelo" a una medición conjunta de "modelo +
andamiaje + receta de entrenamiento", e introducir FIM mid-training como fase
previa opcional del especialista. La evidencia externa muestra que el intervalo
del mismo modelo 8B es **7,6 % a 44,4 %**; el 12,9 % actual de LAI indica que
**todavía hay mucho espacio no aprovechado en las dimensiones de
andamiaje/entrenamiento**, no que la elección de modelo sea errónea.

**Segunda prioridad: sugerencia 4 + sugerencia 6.** La decodificación
especulativa y la reordenación del prefijo del prompt son **cambios puramente del
lado de la inferencia**, no alteran la arquitectura local-only de LAI, pero
resuelven directamente el cuello de botella de que "el bucle del agente es
demasiado lento y por eso no es usable" en hardware de gama baja. El soporte
nativo de EAGLE-3 en llama.cpp hace que esto no requiera introducir un nuevo
runtime.

**Tercera prioridad: sugerencia 8 + sugerencia 9.** En la capa de enrutamiento y
verificación, usar la "reparabilidad" y las "pruebas ejecutables" como señales,
en lugar de depender de la incertidumbre autodeclarada del modelo o de benchmarks
de conversación general. Esto requiere cierta infraestructura de medición, pero
una vez establecida hará que la estrategia de LAI **SLM-default,
local-fallback** se base en calibración empírica, en lugar de tomar prestados
umbrales de modelos externos.

**Un límite honesto que debe mantenerse**: todas las cifras externas anteriores
(42,2/44,4 de SWE-Lego, 42,4 de SWE-Protégé, 35,0 de FIM-8B, etc.) son
**obtenidas bajo andamiajes específicos, datos de entrenamiento específicos y
configuraciones de evaluación específicas**, y no pueden trasplantarse
directamente al pipeline actual de LAI. Su valor está en **calibrar el límite
superior y señalar la dirección**, no en servir como resultado esperado de LAI.
Las cifras propias de LAI solo pueden producirse mediante su propio
`bench_swe --register`.
