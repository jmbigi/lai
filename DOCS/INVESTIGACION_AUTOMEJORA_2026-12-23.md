# Investigación avanzada para automejora — 2026-12-23

**Reglas:** 17, 18, 21, 22, 24, 25, 27, 28, 31, 32. 
**Fuente:** `scripts/research_program.py` (determinista, local).

## 1. Frentes priorizados

### Calidad de resolución SWE
- Tipo: `score`; prioridad 60
- Categoría: 14; nota: 45
- Registro abierto: RP-2026-002
- Causa/límite: **Bloqueo**: no hay medición SWE válida y pareada n≥30 tras los arreglos; qwen3-8b 12,9 % es la mejor referencia, no una mejora; los pilotos 0/5 midieron un arnés roto; no se sube sin Δ≥10 pp, McNemar p<0,05 y oráculo íntegro
- Siguiente mejora: S0 validez (oráculo 1/1 + escritura real con `working_dir`), S1 baseline n=30, S2 localización code-only, S3 reparación guiada por verificador, S5 held-out; registrar en `swebench/data/registry.jsonl`

### Especialización con modelos pequeños
- Tipo: `score`; prioridad 35
- Categoría: 13; nota: 65
- Registro abierto: ninguno
- Causa/límite: Test sintético de 96 tareas de 12 familias, un modelo 1.5B y un seed; **saturado 96/96**; no mide SWE ni conocimiento factual abierto; la categoría 14 sigue en 45. Subida 60→65 por criterio nuevo pre-registrado (Δ≥10 pp, p<0,05, sin regresión); 70 exige OOD-C más difícil, 3 semillas y n≥30/familia
- Siguiente mejora: OOD-C con formas/valores más difíciles y familias nuevas, 3 semillas, n≥30/familia y contraste con SWE/agéntico; mantener evaluación 4-bit emparejada y checks de tipo/longitud

### Lección L-2026-020: recuperacion-lai-py
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: `lai.py` quedó estructuralmente corrupto en el commit e33a406 ("auto commit after replace_lines"): sus primeras líneas fueron sustituidas por un módulo `fibonacci` de ejemplo y el CLI real quedó anidado dentro de una función. El archivo "compilaba" porque todo el cuerpo era válido dentro de esa función, así que ninguna comprobación sintáctica lo detectó; solo falló al importarlo (`NameError: Optional`) y al recolectar los tests.
- Siguiente mejora: Tras cualquier edición hecha por `auto`, comprobar el efecto con el verificador (importar el módulo, no solo `py_compile`) y con `git diff` del archivo completo. Un archivo que compila puede seguir estando destruido. Recuperar el encabezado sano del historial (`git show <commit>`) y validar con `pyflakes` que no quedan nombres indefinidos.

### Lección L-2026-022: entrenamiento-metodologia
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: `lai code` consideraba "validación" a `ast.parse`, así que un modelo débil podía escribir código sintácticamente válido e incorrecto y darlo por bueno (`def my_method(): pass` pasaba). El dataset de especialistas se construía partiendo cuerpos de funciones, sin ningún oráculo: se entrenaba a autocompletar, no a acertar.
- Siguiente mejora: Poner el oráculo en el centro: el operador declara casos ejecutables en la especificación y el código solo se acepta si los pasa. Para datos de entrenamiento, usar rejection sampling contra ese mismo contrato, de modo que los errores del modelo nunca entren en el dataset. Publicar la tasa de aceptación: mide la capacidad real del modelo y el coste de generar datos. No afirmar que el método convierte un modelo pequeño en uno grande; sí que un aprobado significa algo.

### Lección L-2026-023: analisis-entrenamiento
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: Verificación independiente del dataset sintetizado: 6/6 muestras superaban los casos declarados del contrato, pero 1 de 6 (`is_balanced`) fallaba un caso no declarado (`'a(b)c'`), porque metía en la pila cualquier carácter que no fuese de cierre. La tasa de aceptación de qwen3:1.7b fue 66.7 % y falló 3/3 intentos en la tarea con validación de entrada.
- Siguiente mejora: Tratar la cobertura del contrato como el techo real de calidad: el contrato garantiza solidez (lo aceptado cumple lo declarado), no completitud. Medir siempre con casos reservados que no estén en el filtro, y ampliar el contrato cuando aparezca una brecha (al añadir `'a(b)c'` la muestra pasa a 5/6 y se rechaza). Publicar la tasa de aceptación para no ocultar que el modelo apenas acierta en tareas con validación.

### Lección L-2026-059: evaluacion
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: Dos corridas del mismo A/B (mismo binario, misma muestra de 5 tareas, mismo modelo) dieron resultados distintos: clásico 4/5 vs jerárquico 2/5, y luego clásico 2/5 vs jerárquico 3/5. La variabilidad del modelo es mayor que la diferencia entre variantes.
- Siguiente mejora: Con n=5 no se puede concluir nada en ninguna dirección, y publicar la primera corrida como si lo fuera sería un error (Reglas 6 y 12). Antes de ampliar la muestra, medir la varianza: repetir las mismas tareas varias veces para estimar cuántas repeticiones hacen falta. Reducir varianza con temperatura 0 si el objetivo es comparar mecanismos, no explorar.

### Lección L-2026-074: medicion
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: Al medir el ahorro de KV q8_0 frente a f16, la primera versión comparó contextos distintos (f16 a 2k vs q8_0 a 8k) y usó prompt_per_second de llamadas sucesivas, que es artefacto del caché de prompt. Además, dos comandos de limpieza (pkill -f "port N") mataron el propio shell porque el patrón casaba con su propia línea de comandos.
- Siguiente mejora: Una sola variable por medición y mismo contexto en ambos brazos; descartar métricas contaminadas por caché (usar solo la primera llamada) y no afirmar diferencias de velocidad con n=3 cuando los rangos se solapan. Para señalar procesos, usar pgrep -x con el nombre exacto: los patrones amplios de pgrep/pkill -f coinciden con el comando que los lanza.

### Lección L-2026-085: evaluacion
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: Se esperaba que el refinador determinista redujera un parche real de auto. Medido: 0 % de reducción, porque el parche estaba en alcance y no tocaba pruebas. El refinador no detecta borrado de código ni verbosidad.
- Siguiente mejora: No atribuir al refinador determinista la función de RECAP: filtra alcance y pruebas, no calidad. Para verbosidad/borrado hace falta un modelo. Medir con parches reales antes de prometer reducciones; el 0 % es un resultado, no un fallo.

### Lección L-2026-094: medicion
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: El primer experimento de calidad thinking ON/OFF fue inconcluyente por dos defectos de medición, no por el modelo: --max-seconds 90 es presupuesto duro (casi todas las corridas salieron con rc=3 sin editar) y una tarea se evaluaba por igualdad de línea ("True\nFalse" contaba como fallo). Además, la ganancia de 4-5x del chat trivial no se reprodujo en auto: OFF fue más lento.
- Siguiente mejora: Antes de medir, separar el presupuesto duro (que corta) del tiempo de ejecución; dimensionarlo para que la corrida pueda terminar. Comparar salidas por tokens normalizados, no por igualdad de línea. No extrapolar una mejora medida en un régimen (chat trivial) a otro (bucle de agente): medir en el régimen que se quiere afirmar. Si el pre-registro marca inconcluyente, se declara y se repite con protocolo corregido, sin editar el anterior.

### Lección L-2026-095: medicion
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: El recorte de thinking (reasoning_effort=none) no degrada la calidad a n=30 (ON 29/30 vs OFF 29/30, IC Wilson [83.3%,99.4%]), pero tampoco aporta ventaja de velocidad en auto (OFF más lento: 83.6s vs 69.5s mediana). La ganancia de 4-5x medida en chat trivial no se reproduce en el bucle de agente.
- Siguiente mejora: Mantener el recorte de thinking como opt-in (LAI_AUTO_THINK=0); no activar por defecto. La calidad no degrada pero no hay beneficio medido en auto, y el IC de Wilson [83.3%,99.4%] a n=30 no permite afirmar equivalencia fuerte. Para activar por defecto haría falta n >= 100 con tareas multifichero y medir tasa de verificacion, no solo acierto de tarea.

### Lección L-2026-102: herramientas
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: Descripciones contrastivas de read_file/list_dir/find_files subieron la ejecucion e2e de 29/32 a 31/32, pero la seleccion n=105 bajo de 100 a 98 y, tras revertir la pista de grep, quedo en 99: por debajo del umbral pre-registrado (>=100). Sin la regla de falsacion se habria presentado como mejora neta.
- Siguiente mejora: Pre-registrar umbrales para TODAS las metricas afectadas (seleccion y ejecucion) y revertir si cualquiera falla. Las descripciones contrastivas pueden mejorar una metrica y degradar otra; una diferencia de 1-2 tareas exige n mayor o repeticiones para separar efecto de ruido. No ajustar el texto a posteriori sobre el mismo conjunto.

### Lección L-2026-159: servicio
- Tipo: `lesson`; prioridad 35
- Categoría: metodología; nota: n/a
- Registro abierto: ninguno
- Causa/límite: El ciclo 2 del servicio acepto un candidato usando guardianes con familias CANARY2, que son exactamente las familias de L2. Al confirmar en L2 dio +13,5 pp (p=0,0106), pero L1 (familias y estilos distintos) dio +2,1 pp (p=0,754): el resultado era seleccion sobre las familias del test, no generalizacion. Ademas, el guardian usaba la semilla 20261221, la misma que el flywheel del ciclo 1, y el chequeo anti-fuga encontro 9 tareas del guardian dentro del dataset de entrenamiento.
- Siguiente mejora: Los guardianes de aceptacion deben ser disjuntos de TODOS los tests externos (familias y estilos), no solo del entrenamiento. Verificar la semilla y ejecutar un chequeo anti-fuga que falle cerrado al construir el guardian. Una confirmacion en el mismo conjunto que guio la seleccion no es confirmacion. Declarar el resultado como interno y no subir notas con el.

## 2. Registros abiertos

- **RP-2026-002** [preregistered] cat 14: SWE: validez y localización/edición guiada
  - Pregunta: ¿Una pista de localización code-only mejora la tasa resuelta de qwen3-8b en 30 tareas SWE-bench Verified pareadas?
  - Predicción: Delta >=10 pp y McNemar p<0,05 en n=30
  - Falsación: Intervención <= baseline o p>=0,05; o fallo de oráculo/working_dir
  - Métrica/n: resolved rate / 30
  - Pre-registro: `DOCS/PREREGISTRO_SWE_2026-12-23.md`
  - Experimento: `experiments/swe_strategy`

## 3. Resultados finales

- **RP-2026-001** [confirmed] Currículo inicial de conocimiento avanzado de IA
  - Resultado: Base 30/96 -> adaptador 96/96 (+68,8 pp), McNemar p=2,71e-20, sin regresión; H1/H2 cumplidas
  - Evidencia: `DOCS/MEDICION_IA_AVANZADA_2026-12-23.md`
  - Cambio de nota: 13: 60 -> 65

## 4. Protocolo obligatorio

1. Toda hipótesis se registra **antes** de medir, con predicción numérica y falsación.
2. Un resultado exige evidencia local verificable; sin evidencia no hay nota.
3. Un negativo se publica y no se reutiliza el mismo test para confirmar.
4. Las notas del tablero solo cambian con evidencia y decisión humana registrada.
5. Sin cloud obligatorio, API keys ni datos personales (Regla 0).

## 5. Comandos

```bash
python3 scripts/research_program.py --status
python3 scripts/research_program.py --next 8
python3 scripts/research_program.py --check
python3 scripts/research_program.py --report
```

Assisted-by: DeepSeek V4.1 Flash (opencode)
