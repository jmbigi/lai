---
id: REQ-060
titulo: Especialista local agéntico validado con A/B n≥30 y control de olvido
estado: Borrador
prioridad: P1
version: "0.1"
fecha_creacion: 2026-12-17
responsable: Operador de lai / investigadores-programadores
---

# REQ-060 — Especialista local agéntico validado con A/B n≥30 y control de olvido

Categoría de tablero: **13 — Especialización con modelos pequeños (45/100)**.
Relacionado con REQ-013, REQ-015, REQ-017, REQ-048 y REQ-050.

## Problemas encontrados

1. **Dominio ≠ comportamiento agéntico.** El adaptador PEFT/LoRA de tool-call
   mejoró mucho la tarea de clasificación/generación de llamadas (EM/F1 de
   dominio altos; v1 F1 0,988; v2 EM 0,747/F1 0,871), pero en `lai auto`
   completo el v1 rindió **2/6 vs 4/6 de la base** y H1 quedó falsada
   (`DOCS/MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md`).
2. **n agéntico insuficiente.** v2 con trayectorias verificadas mejoró a 5/6
   en una corrida preliminar; la batería ampliada quedó en **15/20 vs 15/20**
   (McNemar p=1,0). No existe A/B agéntico pareado **n≥30** con artefacto
   correcto, gate de aceptación y control de olvido para desplegar.
3. **Servicio y formato frágiles.** El despliegue medido requiere
   `llama-server` con `--lora`/GGUF; en Windows/CPU la conversión, carga y
   rutas citadas son frágiles. Ollama no emite `tool_calls` nativas en varios
   modelos pequeños (0/105 en una medición), y 0.5b/1.5b omiten argumentos
   (`path`, `new_content`) o usan nombres incorrectos. La reparación
   determinista de `path` y alias ayuda, pero no sustituye la capacidad del
   modelo.
4. **Especialización de código no siempre mejora.** El adaptador
   `adapter-lora-r16` versionado en el repo rindió 9/12 vs base 11/12 en
   tareas heldout de código, con control +1,0 pp; no debe presentarse como
   mejora agéntica. El olvido se auditó en conocimiento general/control
   (n=5224, +4,54 pp Deployable para v2), pero falta control en tareas
   agénticas y de herramientas.
5. **Coste de entrenamiento/datos.** El entrenamiento rápido v2 usó 664
   ejemplos + 24 trayectorias multi-turno verificadas por ejecución y ~427 s
   de GPU; en CPU es mucho más lento. Sin datos agénticos verificados por
   ejecución, el LoRA aprende formato y no cierre de tarea.

## Objetivo general

Demostrar con evidencia local, reproducible y pre-registrada si un modelo
pequeño especializado (LoRA/QLoRA o adaptador equivalente servido localmente)
mejora o iguala de forma no inferior el cierre de tareas de `lai auto` frente
al modelo base, sin olvido severo, con latencia/coste medidos y sin
despliegue por defecto si la hipótesis se falsa.

## Objetivos específicos

- Cerrar la brecha entre métricas de dominio (EM/F1) y éxito agéntico
  (aceptación + artefacto correcto + tests).
- Producir un arnés A/B pareado n≥30, con directorios limpios, tareas
  acotadas y verificación oculta/visible, ejecutable en CPU/GPU local.
- Definir datos de entrenamiento multi-turno verificados por ejecución, sin
  fuga de tests, con hash y manifiesto; incluir diversidad de herramientas y
  contextos, y referencias de modelos pequeños globales (Regla 25).
- Dejar servido el adaptador o documentar el bloqueo real de conversión/carga
  sin simular despliegue.
- Medir olvido y coste: control de conocimiento, tasa de éxito, tokens,
  latencia, tiempo y regresiones.

## Metodología solicitada a investigadores/programadores

1. **Pre-registro antes de entrenar/medir:** hipótesis H1 (superioridad o no
   inferioridad), margen, n por brazo, tareas, temperatura, perfil de
   herramientas, timeout, criterio de artefacto correcto, umbral de olvido,
   análisis Wilson/McNemar y regla de publicación de resultados negativos.
2. **Datos:** dividir train/dev/heldout; trayectorias con herramientas
   reales (`write_file`, `edit`, `replace_lines`, `read_file`, `bash`/test),
   verificadas por ejecución; rechazar ejemplos con tests modificados o
   parches que solo imprimen el valor esperado; registrar SHA-256 y número de
   ejemplos. No usar el heldout para entrenar ni ajustar umbrales.
3. **Entrenamiento:** LoRA/QLoRA reproducible (semilla, versión de
   dependencias, modelo base, hash de datos, hiperparámetros, logs de
   pérdida/validación); una variable por experimento (datos multi-turno,
   r/alpha, lr o épocas); conservar adaptador y manifiesto. Si se usa
   `adapter-lora-r16`, tratarlo como baseline negativo, no como solución.
4. **Auditoría de olvido (REQ-048):** conjunto de control congelado,
   base vs adaptado ítem a ítem, McNemar exacto, control nulo y umbral
   efectivo; veredicto `Deployable` solo si no hay olvido severo. Añadir o
   declarar explícitamente la limitación de que el control actual es
   conocimiento general, no agéntico.
5. **Evaluación agéntica A/B n≥30:** mismo `lai auto`, modelo base vs
   adaptado, mismo contexto/perfil/temperatura; tareas acotadas con tests
   ocultos y artefacto verificable; directorio limpio por corrida; registrar
   tool calls nativas vs fallback, reparaciones de argumentos, reintentos,
   timeout, tokens y latencia. Éxito = gate de aceptación **y** artefacto
   correcto; no contar aceptaciones con contenido incorrecto.
6. **Análisis estadístico:** IC95 Wilson por brazo, McNemar pareado,
   on_only/off_only, tamaño de efecto y potencia/MDE; si n<30, etiquetar
   PRELIMINAR y no desplegar. Si H1 se falsa, publicar resultado negativo y
   no marcar `measured:true` ni enrutar por defecto.
7. **Despliegue condicionado:** solo con olvido Deployable, mejora/no
   inferioridad agéntica significativa y serving reproducible
   (`llama-server --lora`, GGUF/Ollama o equivalente local); routing opt-in
   con compuerta de calidad medida (`min_measured_success_rate`), rollback y
   documentación de limitaciones Windows/CPU.
8. **Fuentes globales (Regla 25):** revisar y contrastar con Qwen2.5/Qwen3
   (China), Falcon-H1 0.5B–3B (EAU), InkubaLM (África), Sarvam-M/Mantra
   (India), Swallow (Japón), SEA-LION (Sudeste Asiático) y Latam-GPT
   (Latinoamérica), sin presentar sus cifras como resultados de lai; ver
   `DOCS/FUENTES_GLOBALES_2026-12-17.md`.

## Entregables

- Adaptador + hash, datos y manifiesto de trayectorias; comando de
  entrenamiento y logs.
- Informe de olvido REQ-048 y control nulo.
- Script/arnés A/B agéntico reproducible y logs crudos n≥30 por brazo.
- Pre-registro, medición, cambio antes/después y actualización del tablero
  solo con evidencia ejecutada.
- Registro de modelo/endpoint si se despliega; si no, documento de bloqueo
  real (hardware, conversión, tool calling o datos).

## Criterios de aceptación de REQ-060

- [ ] Pre-registro v2 aprobado antes de la corrida n≥30.
- [ ] A/B agéntico base vs especialista con tareas limpias y tests ocultos.
- [ ] Artefacto correcto + gate; Wilson/McNemar y mecanismo de herramientas
      verificado.
- [ ] Auditoría de olvido y control nulo; veredicto explícito.
- [ ] Serving local reproducible o bloqueo documentado sin simular.
- [ ] Resultado negativo publicado sin inflar la nota 13; si positivo,
      despliegue opt-in con rollback y routing medido.

## Trazabilidad actual

- `DOCS/MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md` — H1 falsada v1.
- `DOCS/MEDICION_ENTRENAMIENTO_AGENTICO_V2_2026-12-14.md` — v2 preliminar.
- `DOCS/MEDICION_DESPLIEGUE_V2_2026-12-14.md` — n=20 empate y perfil opt-in.
- `DOCS/MEDICION_OLVIDO_PEFT_TOOLCALL_2026-12-14.md`,
  `DOCS/MEDICION_OLVIDO_PEFT_AGENTICO_V2_2026-12-14.md` — olvido/control.
- `experiments/forgetting/runs/peft-agentic-v2-*` — evidencia cruda.
- `DOCS/PREREGISTRO_MEMORIA_AUTO_V2_2026-12-17.md` y
  `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md` — arnés A/B real y
  reparaciones de tool-calling/Windows que desbloquean corridas locales.
- `DOCS/FUENTES_GLOBALES_2026-12-17.md` — referencias globales.
