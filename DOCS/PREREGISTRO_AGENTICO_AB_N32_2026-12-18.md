# Pre-registro: A/B agéntico n=32 base vs especialista v2 (2026-12-18)

**Regla 18** (predicción y falsación escritas antes de medir). **Reglas:** 0,
10, 12, 17, 18, 19, 21, 22, 24, 25, 26.
**Requisito:** REQ-060. **Categoría del tablero:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar la corrida principal.

---

## 1. Motivación medida

- v1 del adaptador de tool-call ganó en dominio y **perdió** en `lai auto`
  (2/6 vs 4/6 de la base): `DOCS/MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md`.
- v2 (LoRA r16 sobre Qwen2.5-0.5B-Instruct, 688 ejemplos, 24 trayectorias
  verificadas) empató en una batería de **n=20** (15/20 vs 15/20, McNemar
  p=1,0), con 2 falsos positivos del gate en el brazo adaptado:
  `DOCS/MEDICION_DESPLIEGUE_V2_2026-12-14.md`.
- La batería n=20 no está versionada (definiciones de tarea ausentes), así que
  **no es reproducible** y no puede sostener ni una subida ni un bloqueo
  definitivo. Este pre-registro crea una batería congelada y versionada.

## 2. Hipótesis

- **H13a (no inferioridad):** el adaptador v2 no es peor que la base en cierre
  de tarea agéntica (aceptación **y** artefacto correcto) con margen de no
  inferioridad de **−10 puntos porcentuales**.
- **H13b (superioridad):** el adaptador v2 supera a la base (McNemar exacto,
  dos colas, α=0,05).
- **H13c (mecanismo):** el adaptador no aumenta los falsos positivos del gate
  (aceptado con artefacto incorrecto) por encima de la base.

Predicción previa: con la evidencia n=20, espero **empate** (sin superioridad)
y una tasa de falsos positivos ≤ 2/32 por brazo. Si H13b se falsa, se publica
resultado negativo y **no** se enciende routing por defecto.

## 3. Diseño congelado (antes de correr)

> **Enmienda 2026-12-18 (antes de la corrida principal, tras piloto de
> viabilidad).** El régimen inicial (ventana 4096, perfil `atomic`,
> temperatura 0) produjo un **efecto suelo** en un piloto de 6 tareas: 0/12
> ensayos con éxito, porque ambos brazos gastaban las iteraciones en
> `read_file` del directorio o en `edit` con `old_string == new_string`; el
> presupuesto era 1 640 tokens y el esquema de herramientas 819. Un régimen que
> no permite ni empezar la tarea no da oportunidad justa al mecanismo
> (Regla 18). Se corrigieron primero dos causas del arnés (pista de
> «la ruta no existe → usa write_file» y «el directorio no es un archivo»,
> aplicadas por igual a ambos brazos) y se fijó el régimen de abajo **antes**
> de la corrida principal. El piloto se reporta como viabilidad, no como
> resultado.

| Elemento | Valor |
|---|---|
| Batería | `experiments/agentic_ab/tasks_v1.json`, **32 tareas** con SHA-256 en el manifiesto (`9612e0d2…`) |
| Brazos | base `qwen2.5-0.5b` (:18080) vs adaptado v2 `agentic_v2_f16.gguf` (:18081), mismo GGUF base y mismos flags de `llama-server` (solo difiere `--lora`) |
| Binario | `lai_rust/target/release/lai` compilado del árbol actual (2026-12-18, incluye parser CLI y las dos pistas de recuperación); **idéntico para ambos brazos**; SHA-256 en el JSON |
| Comando | `lai --base-url … --model … auto "<tarea>" --max-iterations 4 --profile atomic` |
| Entorno | `LAI_CONTEXT_WINDOW=8192`, `LAI_TEMPERATURE=0.2`, `LAI_TOOL_CLASSIFIER=0`, `LAI_MEMORY_INJECT=0`, `LAI_AUTO_TEST_TIMEOUT=30`, `LAI_TEST_CMD=<verificador oculto>`, sin `LAI_LOG_DIR` |
| Aislamiento | directorio temporal limpio por ensayo; verificador oculto en otro directorio temporal fuera del workspace |
| Orden | los dos ensayos del par corren **en paralelo**, una petición por servidor; al ser servidores independientes no hay orden intra-par que contrabalancear |
| Timeout | 180 s por ensayo; timeout = fallo (no infra) |
| n | 32 pares (64 ensayos), suficiente para McNemar con discordancias esperadas ≥ 6 |

**Enmienda 2 (antes de la corrida principal).** El perfil `full` con ventana
8192 excede el contexto del servidor (64/64 ensayos del intento anterior
fallaron con `Context size has been exceeded`: 27 esquemas de herramienta +
respuesta 2048 no caben). Se fija `--profile atomic` (5 herramientas, esquema
corto), que sí ejecuta el bucle. Además, el piloto mostró que la frase
«que contenga exactamente …» no es la construcción usada al entrenar
(«con exactamente …»); se ajustó **solo la redacción** de las 6 tareas de
texto a la construcción natural en español, sin cambiar nombres, valores ni
verificadores, para no medir una paráfrasis fuera de distribución. La batería
se regeneró y validó (32/32 con solución de referencia, 32/32 fallan sin
solución) antes de esta corrida.

### Criterio de éxito (primario)

`éxito = (returncode == 0) AND ("Aceptación de \`auto\`" en stdout) AND
(verificador oculto exit 0) AND (artefacto existe)`.

**No cuenta** una aceptación con contenido incorrecto (falso positivo). Se
reporta aparte `accepted`, `artifact_ok`, `false_positive` y `timeout`.

### Métricas secundarias

- artefacto correcto sin gate, aceptación sin artefacto (falso positivo),
  iteraciones usadas, tool calls emitidas, latencia por ensayo.
- Tokens: **no medidos** en esta corrida (el CLI no imprime el acumulado por
  sesión de forma estable); se declara como limitación y no se inventa.

## 4. Estadística

- IC95 Wilson por brazo (éxitos/n).
- McNemar exacto bilateral sobre pares discordantes (`base_solo`, `v2_solo`).
- MDE con n=32 y α=0,05 para el número observado de discordancias; si no hay
  discordancias se reporta el límite superior exacto (regla de tres para
  proporciones).
- n≥30 ⇒ no se etiqueta PRELIMINAR por tamaño, pero sí se declara que la
  batería es sintética y de un solo modelo.

## 5. Regla de decisión (congelada)

1. Si `v2_solo − base_solo` es positivo con McNemar p<0,05 **y** falsos
   positivos v2 ≤ base ⇒ superioridad; el adaptador puede proponerse opt-in
   (nunca por defecto) y la nota 13 puede subir con la evidencia.
2. Si el IC95 de la diferencia queda dentro de ±10 pp ⇒ **no inferioridad**
   (empate); la nota 13 puede subir como máximo a 55 (evidencia n≥30
   reproducible) y el despliegue sigue opt-in con compuerta medida.
3. Si el adaptador es peor con p<0,05 o su IC95 cruza por debajo de −10 pp ⇒
   resultado negativo: adaptador no desplegable, nota 13 **no sube** y se
   documenta el bloqueo real.
4. Cualquier falso positivo del gate se documenta con la tarea y el artefacto;
   si el brazo adaptado tiene ≥2 falsos positivos más que la base, no se
   despliega aunque gane el primario.

## 6. Fuga de datos (leakage) — declarada

- Trayectorias de entrenamiento publicadas en
  `experiments/forgetting/runs/peft-agentic-v2-trajectories-manifest.json`:
  8 casos documentados (`nota.txt`, `saludo.txt`, `contador.txt`, `datos.md`,
  `suma.py`, `eco.py`, `lista.py`, `saludo.py`) y **16 no documentados**
  (`rows: 24` sin listado completo).
- La batería nueva usa nombres, valores y operaciones **distintos** de los 8
  casos documentados; los 16 restantes no son recuperables desde el repo, por
  lo que **no puede garantizarse** ausencia total de solapamiento con ellos.
  Se declara como limitación y no se presenta la batería como heldout puro.
- `data/toolcall/train.jsonl` (664) entrena formato de tool call, no cierre de
  tarea; sus prompts no contienen las tareas de esta batería.

## 7. Olvido (REQ-048) y alcance

- Se referencia la auditoría ya medida: n=5224, base 0,0894 vs adaptado
  0,1348 (Δ +4,54 pp), rescatados 543, dañados 306, McNemar p=3,57e-16,
  MDE 1,94 pp, veredicto `Deployable`
  (`experiments/forgetting/runs/peft-agentic-v2-audit.json`).
- **Limitación:** ese control es conocimiento general (MMLU/C-Eval), no
  agéntico; esta corrida no repite la auditoría de olvido, solo referencia el
  artefacto existente.

## 8. Publicación

- Resultado crudo en `experiments/agentic_ab/runs/ab-n32.json` (por ensayo) y
  logs en `experiments/agentic_ab/runs/logs/`.
- Medición en `DOCS/MEDICION_AGENTICO_AB_N32_2026-12-18.md` con Wilson,
  McNemar, MDE, falsos positivos y limitaciones.
- Cualquier resultado negativo se publica; la nota 13 solo cambia con la
  evidencia ejecutada y `python3 scripts/check_autonomy_scores.py` en verde.

## 9. Referencias externas (Reglas 17/25/26)

Toolformer (arXiv:2302.04761), RAG (arXiv:2005.11401), Reflexion
(arXiv:2303.11366), Agentless (arXiv:2407.01489), FrugalGPT (arXiv:2305.05176),
RouteLLM (arXiv:2406.18665), MiniCPM (arXiv:2404.06395), Qwen2.5
(arXiv:2412.15115) y Qwen3 (arXiv:2505.09388, advierte que «pequeño» no basta
siempre). Cobertura global en `DOCS/FUENTES_GLOBALES_2026-12-17.md`
(Falcon-H1 EAU, InkubaLM África, Sarvam-M India, Swallow Japón, SEA-LION
Sudeste Asiático, LatamGPT). Las cifras externas son contexto, no resultados
de lai.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Sin cloud para inferencia: ambos brazos son locales.
