> ⚠️ **DOCUMENTO HISTÓRICO** — Este documento refleja lecciones aprendidas durante el desarrollo.
> La arquitectura actual y comandos pueden haber cambiado.
> Ver `DOCUMENTACION_REGLAS.md` y `DOCS/REVISION_2026.md` para la versión vigente.

# Lecciones Aprendidas - Proyecto Gateway IA Local

> ⚠ **Documento histórico (sin vigencia desde 2026-11-28).**
> Se conserva como registro de decisiones de esa fecha. Para el estado actual
> consulta `ESTADO_ACTUAL.md`, `BENCHMARKS.md` (cifras medidas y Regla 12) y
> `DOCS/AVANCES_2026-11-28.md`. Las cifras de rendimiento o de herramientas de
> este archivo pueden estar desactualizadas y **no deben citarse como resultado
> actual de lai**.


## Resumen del Proyecto

Este proyecto implementa una infraestructura completa para ejecutar LLMs locales (Qwen3-8B) con una arquitectura robusta que incluye:
- **llama.cpp server** (puerto 8080) - Servidor de inferencia optimizado
- **Gateway Go v3.1** (puerto 8081) - Proxy inteligente con circuit breaker, load balancing, caché semántica
- **Harness Python** - Gestor de sesiones, thinking, tools, auto-mode
- **lai.py** - CLI completo para interacción con el modelo local

---

## Cambios Realizados y Lecciones Aprendidas

### 1. Configuración de llama.cpp (Puerto 8080)

#### Configuración Óptima para RTX 3070 8GB + Qwen3-8B-Q4_K_M:

```bash
./llama-server -m /home/kubuntu/models/Qwen3-8B-Q4_K_M.gguf \
  --host 0.0.0.0 --port 8080 -c 32768 -ngl 99 \
  --flash-attn on --cont-batching \
  --alias qwen3-8b \
  --reasoning-format none \
  -ctk f8_e4m3 -ctv f8_e4m3 \
  --spec-type ngram-simple --spec-ngram-simple-size-n 12 --spec-ngram-simple-size-m 48 \
  -b 4096 -ub 512
```

**Lecciones clave:**
- **CRÍTICO**: `--reasoning-format none` es OBLIGATORIO. Con `--reasoning-format deepseek`, Qwen3 se queda en modo thinking infinito y nunca escribe en `content`.
- **FP8 KV Cache** (`-ctk f8_e4m3 -ctv f8_e4m3`): Ahorra ~50% VRAM en KV cache sin pérdida de calidad.
- **Context Checkpoints** (`--ctx-checkpoints 8`): Permite contextos largos sin OOM.
- **Speculative Decoding ngram** (`--spec-type ngram-simple`): 2-3x velocidad sin VRAM extra.
- **Flash Attention + Continuous Batching**: Obligatorios para rendimiento.
- **Context 32K** (`-c 32768`): Necesario para tareas complejas.
- **GPU Layers**: `-ngl 99` (todas las capas en GPU) para RTX 3070 8GB.

### 2. Gateway Go v3.1 - Arquitectura de Producción

#### Características Implementadas:
- **Circuit Breaker** (Closed/Open/HalfOpen) con thresholds configurables
- **Load Balancing Ponderado** con awareness de circuit breaker
- **Retry con Exponential Backoff** en fallback chain
- **Semantic Cache** con cosine similarity (threshold 0.95)
- **LRU Cache** (5000 entries, TTL 1h)
- **Prometheus Metrics** (`/metrics`)
- **Health/Ready endpoints**
- **Request/Response Compression** (gzip)

#### Circuit Breaker States:
```
Closed (Normal) → [5 failures] → Open → [30s timeout] → HalfOpen [3 successes] → Closed
```

#### Load Balancing Score:
```
score = weight × statePenalty × loadPenalty
statePenalty: Closed=1.0, HalfOpen=0.5, Open=0 (skip)
loadPenalty = 1.0 / (1.0 + requests/100)
```

### 3. lai.py - CLI Completo

#### Comandos Implementados:
```bash
lai chat "prompt" [--stream/--no-stream] [--thinking/--no-thinking] [--temp N] [--max-tokens N]
lai chat -i                              # REPL interactivo
lai generate "prompt"                    # Generación simple
lai code "descripción" archivo.py [--auto] [--yolo]
lai think "problema"                     # Modo thinking
lai auto "objetivo"                      # Modo autónomo con tools
lai run script.py                        # Ejecuta script
lai serve --port 8080                    # Servidor API
lai status                               # Estado servicios
lai models                               # Lista modelos
lai tools                                # Lista tools
lai auto "objetivo"                      # Modo autónomo con tools
lai run script.py --yolo                 # Ejecución sin confirmaciones
```

#### Opciones globales:
```bash
-m, --model          Modelo a usar (default: qwen3-8b)
-u, --base-url       URL base API (default: http://localhost:8081/v1)
-t, --temp           Temperatura (default: 0.7)
--max-tokens         Max tokens (default: 4096)
--stream / --no-stream
--thinking / --no-thinking
--tools / --no-tools
--auto               # Modo autónomo
--yolo               # Sin confirmaciones
-v, -vv              Verbose
-q, --quiet          # Modo silencioso
```

### 3.1 Fixes Críticos en lai.py

**Problemas corregidos:**
1. **Dual `_chat` methods** - Eliminado duplicado
2. **Syntax Error** - `except:` sin `Exception` → `except Exception:`
3. **Streaming buffer** - Buffer correctamente inicializado
4. **Thinking mode** - Prefijo `<thinking>\n...\n</thinking>\n\n` funciona correctamente
5. **Streaming response** - Buffer correcto en streaming mode
6. **Non-streaming fallback** - Manejo correcto de respuesta no-streaming

### 4. Harness Python (`harness.py`)

#### Componentes:
- **SessionManager**: Persistencia JSON de sesiones
- **ContextManager**: Truncamiento inteligente (preserva último user message)
- **ThinkingManager**: Extracción de `<thinking>`, `问题...回答`, `|begin_thinking|`
- **ToolRegistry**: 7 built-in tools (read, write, list, run, grep, python, patch)
- **AutoMode**: Loop autónomo con max_iterations
- **ThinkingManager**: Extrae `<thinking>`, `问题...回答`, `|begin_thinking|`

#### Tools Built-in:
| Tool | Descripción |
|------|-------------|
| read_file | Leer archivo |
| write_file | Escribir archivo (crea dirs) |
| list_dir | Listar directorio |
| run_command | Ejecutar shell command |
| grep | Buscar patrón en archivos |
| python_eval | Evaluar código Python |
| apply_patch | Aplicar unified diff |

### 5. Gateway Go v3.1 (puerto 8081)

#### Características:
- **Circuit Breaker**: Closed/Open/HalfOpen con thresholds configurables
- **Load Balancing**: Weighted + Circuit Breaker awareness
- **Semantic Cache**: Cosine similarity (threshold 0.95)
- **LRU Cache**: 5000 entries, TTL 1h
- **Speculative Decoding**: ngram-simple (2-3x speedup)
- **Retry + Exponential Backoff**: En fallback chain
- **Prometheus Metrics**: `/metrics`
- **Health/Ready endpoints**: `/health`, `/ready`

### 5. llama.cpp Server Optimizado (Puerto 8080)

```bash
./llama-server -m /home/kubuntu/models/Qwen3-8B-Q4_K_M.gguf \
  --host 0.0.0.0 --port 8080 -c 32768 -ngl 99 \
  --flash-attn on --cont-batching \
  --alias qwen3-8b \
  --reasoning-format none \
  -ctk f8_e4m3 -ctv f8_e4m3 \
  --ctx-checkpoints 8 --checkpoint-min-step 4096 \
  --spec-type ngram-simple --spec-ngram-simple-size-n 12 --spec-ngram-simple-size-m 48 \
  -b 4096 -ub 512
```

**Parámetros clave:**
| Flag | Valor | Por qué |
|------|-------|---------|
| `-c 32768` | Contexto 32K | Tareas complejas |
| `-ngl 99` | Todas capas GPU | RTX 3070 8GB soporta Q4_K_M completo |
| `--flash-attn on` | Flash Attention | -30% memoria, +20% velocidad |
| `--cont-batching` | Continuous batching | +40% throughput |
| `-ctk f8_e4m3 -ctv f8_e4m3` | FP8 KV Cache | -50% VRAM KV cache |
| `--ctx-checkpoints 8` | Context checkpoints | Contexto largo sin OOM |
| `--spec-type ngram-simple` | Speculative decoding | 2-3x speedup |
| `--reasoning-format none` | **CRÍTICO** | Evita thinking infinito |

---

## Problemas Encontrados y Soluciones

### 1. Qwen3 Thinking Infinito
**Problema**: Qwen3 se queda en `<thinking>` infinito, nunca escribe en `content`.
**Causa**: `--reasoning-format deepseek` en llama.cpp
**Solución**: `--reasoning-format none` (o omitir el flag)

### 2. Streaming Response Buffer
**Problema**: `content_buffer` no definido en streaming mode.
**Fix**: Inicializar `content_buffer = []` antes del loop.

### 3. Streaming Response Buffer
**Problema**: `content_buffer` no definido en non-streaming.
**Fix**: Inicializar `content_buffer = []` antes del loop.

### 4. Duplicate `_chat` Methods
**Problema**: Dos definiciones de `_chat` en LAI class.
**Fix**: Eliminar duplicado, mantener solo la versión con streaming correcto.

### 5. Streaming Buffer Variable
**Problema**: `content_buffer` no definido en non-streaming path.
**Fix**: Inicializar `content_buffer = []` antes del if/else.

### 6. Chat Command Lambda
**Problema**: `lambda a: chat_cmd(LAI(), a)` pasa 2 args a función de 1 param.
**Fix**: `chat_cmd(args)` recibe solo `args`, crea `LAI()` internamente.

### 6. Subparser Lambdas
**Problema**: Lambdas crean nueva instancia `LAI()` cada vez.
**Fix**: Cambiar `lambda a: chat_cmd(LAI(), a)` → `lambda a: chat_cmd(a)` y que `chat_cmd` cree `LAI()` internamente.

---

## Configuración Óptima Actual (v0.0.2)

### llama.cpp (8080):
```bash
./llama-server -m /home/kubuntu/models/Qwen3-8B-Q4_K_M.gguf \
  --host 0.0.0.0 --port 8080 -c 32768 -ngl 99 \
  --flash-attn on --cont-batching --alias qwen3-8b \
  --reasoning-format none \
  -ctk f8_e4m3 -ctv f8_e4m3 \
  --ctx-checkpoints 8 --checkpoint-min-step 4096 \
  --spec-type ngram-simple --spec-ngram-simple-size-n 12 --spec-ngram-simple-size-m 48 \
  -b 4096 -ub 512
```

### Gateway Go (8081):
```bash
cd /home/kubuntu/curso-ia/modelo-local/gateway-go && ./gateway
```

### Gateway Python Fallback (8081):
```bash
cd /home/kubuntu/curso-ia/modelo-local/gateway-go && python3 gateway.py
```

### Ollama (fallback):
```bash
ollama serve  # Puerto 11434
```

### lai.py CLI:
```bash
cd /home/kubuntu/curso-ia/modelo-local
python3 lai.py chat "hola mundo" --max-tokens 100
python3 lai.py code "calculator class" calc.py --yolo
python3 lai.py auto "create REST API with FastAPI" --yolo
lai status
```

---

## Performance Actual (v0.0.2)

| Métrica | Valor |
|---------|-------|
| Throughput | ~71 tok/s |
| VRAM Used | ~6 GB / 8 GB |
| Latencia p50 | ~14ms/token |
| Context Window | 32K tokens |
| Speculative Speedup | ~2-3x |

---

## Próximos Pasos (Roadmap)

### Fase 1: Confiabilidad
- [ ] Circuit breaker metrics export
- [ ] Retry con exponential backoff mejorado
- [ ] Fallback chain completo (llama.cpp → Ollama → Cloud)
- [ ] Request/response compression (gzip)

### Fase 2: Caché Inteligente
- [ ] Semantic cache con embeddings reales (sentence-transformers)
- [ ] Cache warming on startup
- [ ] Cache analytics dashboard

### Fase 3: Routing Avanzado
- [ ] Weighted load balancing mejorado
- [ ] Conditional routing (model selection)
- [ ] Request prioritization

### Fase 4: Enterprise
- [ ] Virtual keys / RBAC
- [ ] Guardrails (PII, content filter)
- [ ] Audit logging
- [ ] Multi-tenancy

---

## Comandos de Verificación Rápida

```bash
# Health checks
curl -s http://127.0.0.1:8080/health   # llama.cpp
curl -s http://127.0.0.1:8081/health   # Gateway Go
curl -s http://127.0.0.1:11434/api/tags # Ollama

# Test chat
curl -s -X POST http://127.0.0.1:8081/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model":"qwen3-8b","messages":[{"role":"user","content":"hola"}],"max_tokens":50}' | jq -r .choices[0].message.content

# lai CLI
python3 lai.py chat "hola" --max-tokens 50
python3 lai.py code "calculator class" calc.py --yolo
python3 lai.py auto "create REST API with FastAPI" --yolo
```

---

## Archivos Clave del Proyecto

| Archivo | Descripción |
|---------|-------------|
| `lai.py` | CLI principal (593 líneas) |
| `harness.py` | Harness Python (742 líneas) |
| `gateway-go/` | Gateway Go v3.1 |
| `gateway.py` | Gateway Python fallback |
| `harness.py` | Harness completo con tools |
| `chess.py` | Ajedrez generado por Qwen3-8B |
| `racing.py` | Juego carreras terminal |
| `tui_app.py` | TUI con curses |
| `project_generator_tui.py` | Generador de proyectos TUI |
| `gateway-go/` | Gateway Go v3.1 (source) |
| `gateway-go/gateway` | Binario compilado |
| `gateway-go/config.yaml` | Configuración gateway |
| `CHANGELOG.md` | Historial de cambios |
| `VERSION` | v0.0.2 |

---

## 2026-12-09 — Verificación de referencias del roadmap de gama baja

Se verificaron una a una las 16 referencias del roadmap de inferencia frugal y
entrenamiento en 4–8 GB (`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md`, acta en
`DOCS/VERIFICACION_REFERENCIAS_2026-12-09.md`).

- **Seis atribuciones incorrectas:** editorial equivocada (Springer citado como
  Taylor & Francis), año equivocado (paper de 2024 citado como PyPI 2026),
  primer autor equivocado (Wang citado como Liu) y un workshop citado como
  conferencia principal.
- **Una fuente sin el dato:** el artículo de decodificación especulativa citado
  no contiene las dos cifras (aceptación ~0,15; `n_max=2` más lento que
  `n_max=1` en CPU) que el roadmap usaba para justificar su recomendación.
- **Un error de potencia estadística:** el conjunto de control de 100–200 ítems
  propuesto no puede detectar una caída de 2–3 pp; el paper citado necesitó
  1.359 ítems y con 144 el MDE es ~13 pp.

Lección: *existe la fuente* y *la fuente dice eso* son dos comprobaciones
distintas; y toda afirmación de potencia estadística debe recalcularse con el n
propuesto. Registrada como `L-2026-068` en `.docs/lessons/2026.yaml`.

---

*Última actualización: 2026-12-09 | Versión: v0.0.2*
## 2026-12-09 — Inventarios escritos a mano que nadie verifica

`DOCS/` tenía 117 documentos y el índice listaba 56. `AGENTS.md` listaba 45 de
65 módulos y decía «33 subcomandos» cuando hay 37. El índice afirmaba que el CLI
Rust no tenía `serve`, `review`, `fix`, `search` ni `project`: los cinco existen.
Nada fallaba, porque ninguna comprobación cubría índices ni inventarios.

Lección: todo inventario manual necesita un verificador que pueda fallar. Se
añadió `scripts/check_docs_index.py` (índice de `DOCS/`, módulos en `AGENTS.md`,
documentos de raíz enlazados y enlaces relativos) y se integró en `make check` y
en pre-commit. Registrada como `L-2026-069`.

---

## 2026-12-16 — Un estado observado dos veces no son dos intentos

La verificación tras una edición y la verificación tras el cierre del modelo
miraban el mismo estado. El detector lo contaba como dos intentos y detenía
ramas que acababan de reducir los tests fallidos (reproducido: 3→2 fallos y
parada como «parche idéntico»). El hash del parche incluía el `id` que inventa
el modelo, y la clave del fallo incluía el parche y los archivos, así que ni el
parche repetido ni el mismo fallo entre parches se acumulaban.

Lección: se cuentan intentos (una edición + su verificación), no ejecuciones de
la suite. La identidad del fallo es el error; el parche se compara aparte. Se
verificó con una batería e2e n=30 y un modelo guionizado: 10/10 ramas
convergentes sin falsos positivos, 10/10 parches idénticos detenidos.
Registrada como `L-2026-097`.

---

## 2026-12-16 — Un presupuesto no debe pagar dos veces el mismo estado

La verificación al cierre re-ejecutaba la suite aunque el modelo no hubiera
hecho nada desde la última verificación. Consumía 2 de las 4 verificaciones por
intento y hacía que `StopBranch` (cuatro intentos) no pudiera dispararse con la
configuración por defecto. Ahora se reutiliza el fallo si no cambiaron ni las
ediciones ni las tool calls; el contador de tool calls cubre el perfil bash.
Medido: `different` 10/10 `StopBranch` en el cuarto intento, sin paradas
previas. Registrada como `L-2026-098`.

---

## 2026-12-16 — Una herramienta de verificación que no está en la puerta no protege

`external_verifiers.rs` ejecutaba Dafny/TLC/Z3/cVC5, pero `auto` nunca lo
llamaba: bastaba con pasar los tests para aceptar un `.smt2` roto. La capacidad
existía; la protección no. Ahora la puerta de aceptación ejecuta el verificador
de los artefactos tocados y bloquea si falla o no está disponible (fail-closed).
Probado con Z3 real: `(assert false)` se acepta y `(assert true)` se rechaza.
Registrada como `L-2026-099`.

---

## 2026-12-16 — Aceptar `tools` no es emitir tool calls

`doctor --strict` daba por bueno un modelo con solo ver que el endpoint
aceptaba el campo `tools`, y la sonda pedía «no uses herramientas». Medido:
`qwen2.5-coder:7b` devuelve la llamada como JSON en `content` (0/105
`tool_calls` nativas); lai funciona por el parser de texto (95,2 % de selección
efectiva, n=105 [89,3–97,9]). La sonda ahora exige una llamada real a `ping` y
distingue nativo/texto/ninguno. Registrada como `L-2026-100`.

---

## 2026-12-17 — `cmd /C` no sigue las reglas de escape de Rust

En Windows, `Command::args(["/C", linea])` entrega a `cmd.exe` las comillas
internas escapadas como `\"`; `python -c "..."` y cualquier `LAI_TEST_CMD` con
comillas fallaba. `tools::shell_command` usa `CommandExt::raw_arg` (append
literal sin quoting) y lo comparte con `tools`, `commands`, `contract` y
`verify_clean`. Registrada como `L-2026-109`.

## 2026-12-17 — El prior de ruta mejora el localizador, con n=5 PRELIMINAR

El piloto offline sobre 5 repos SWE-bench midió baseline hit@1 0,200 / hit@5
0,600 / MRR 0,367. La hipótesis H1 (términos en backticks) solo activaba en
2/5 y no se evaluó (Regla 18). El prior 0.5 para tests, sin excluirlos, mejoró
a hit@1 0,400 / hit@5 0,800 / MRR 0,507; se mantiene como piloto PRELIMINAR.
Registrada como `L-2026-110`.

## 2026-12-17 — Ordenar antes de aplicar un tope = determinismo

`collect_source_files` cortaba según `read_dir` al superar `max_files`, así que
el subconjunto indexado podía variar entre equipos. Ahora ordena por nombre
antes del tope; test con más archivos que `max_files`. Registrada como
`L-2026-111`.

## 2026-12-17 — Arneses Python portables en Windows

`compare_agents.py` y `ablate.py` llamaban a `bash` (stub WSL sin distro en
Windows) y a un binario `lai` sin `.exe`; los tests usaban stubs `#!/bin/bash`.
`resolve_bash()` sondea `bash -c "exit 0"` y prefiere Git Bash; `LAI_BIN` usa
`lai.exe` en Windows y los stubs son `.cmd`/`sys.executable`. 6 fallos → 0.
Registrada como `L-2026-112`.

## 2026-12-17 — Requisitos vagos: avisar antes de planificar

`analyze_requirement_text` detecta texto vacío, términos vagos ES/EN,
placeholders, falta de archivo/símbolo objetivo y falta de criterio
verificable; los avisos salen en consola y en `SPEC.md`. Batería n=32:
recall 16/16, FP 0/16, exactitud 1,000. Registrada como `L-2026-113`.

## 2026-12-17 — No truncar candidatos por confianza antes de puntuar

`MemoryStore::search` cortaba a `limit*20` ordenado por confianza y dejaba
fuera la memoria relevante de menor confianza (Recall@3 0/32). Ahora se
puntúan todos los candidatos que coinciden por token y se trunca al final
(Recall@3 32/32, MRR 1,000). Registrada como `L-2026-114`.

## 2026-12-17 — Un límite anti-bucle no debe bloquear el progreso

`max_writes_per_file=3` impedía la 4ª edición legítima al mismo archivo en la
batería de 20 tareas. Se elevó a 10 con test de cinco ediciones; el detector
de estancamiento y la edición duplicada siguen cubriendo el abuso.
Registrada como `L-2026-115`.

## 2026-12-17 — La hipótesis EIG se falsó; no se tunea la muestra

A/B n=80 pre-registrado: baseline léxico 59/80 vs EIG actual 47/80
(mecanismo activo 80/80). Se documenta la falsación y no se ajusta el umbral
sobre la misma muestra. Registrada como `L-2026-116`.

## 2026-12-17 — H2 EIG confirmada en holdout

Nueva política top-5 por `relevancia + 0,25·EIG`, fijada en dev y confirmada
en holdout n=80: 75/80 vs baseline 73/80, tamaño medio 8,43 vs 8,75, mecanismo
activo 80/80. Registrada como `L-2026-117`.

## 2026-12-17 — La jerarquía cuesta peticiones en tareas atómicas

A/B n=30 plano vs jerárquico con presupuesto fijo: 30/30 en ambos, pero el
jerárquico hizo 240 peticiones frente a 60 del plano. No se justifica la
jerarquía en tareas de un archivo. Registrada como `L-2026-118`.

## 2026-12-17 — El thinking agota el presupuesto antes de la tool call

`qwen3:8b` consumía el presupuesto de salida en razonamiento: con 256 tokens
daba 68/105 NO-CALL y con 2048 agotó 3600 s. `LAI_OLLAMA_THINK=0` envía
`think: false` en el cliente nativo y permitió emitir tool calls nativas en
~3,6 s. Registrada como `L-2026-119` (renumerada desde `L-2026-109` al
integrar `windows`, que ya usaba ese identificador).

---

## 2026-12-18 — Sin potencia no hay empate

A/B agéntico n=32 pre-registrado (base vs LoRA v2 sobre qwen2.5-0.5b): 3/32 vs
3/32 con solo 4 pares discordantes. El test exacto bilateral no puede rechazar
a α=0,05 con 4 discordancias (p mínimo 0,125), así que el resultado correcto es
**inconcluso**, no «empate». Lección: calcular el MDE y las discordancias
esperadas antes de la corrida y publicarlo con el resultado. Registrada como
`L-2026-120`.

## 2026-12-18 — El directorio no es un archivo (y el perfil debe caber)

Con 0,5B el agente usaba el directorio de trabajo absoluto como `path`
(`Is a directory`) y repetía `edit(old == new)` para crear archivos
inexistentes; con `--profile full` y ventana 8192 el esquema de 27 herramientas
desbordaba el contexto en 64/64 ensayos. Se corrigió el contexto (directorio
marcado como directorio), se añadió una pista que lista entradas reales y ofrece
`write_file`, y se fijó `atomic`. Registrada como `L-2026-121`.

## 2026-12-18 — Normalizar el fin de archivo puede romper un parche

El refinador reescribió `django__django-11433` sin ejecutar acciones:
`render()` reubicó `\ No newline at end of file` y `git apply` falló
(`apply_failed`). Ahora, si no hay acciones, se conserva el original byte a
byte. Registrada como `L-2026-122`.

## 2026-12-18 — Indicadores leading y gate barato antes de gastar la corrida

El A/B n=32 se lanzó sin poder saber en minutos si el arnés permitía actuar:
una corrida entera murió por contexto (64/64) y otra gastó 64 ensayos antes de
concluir nada. Ahora el arnés registra **mutaciones válidas** y errores de
herramienta, y `--preflight N` aborta si en N pares ningún brazo muta (o si el
adaptado no muta mientras la base sí). También publica p50/p95 y segundos por
éxito. Registrada como `L-2026-123`.

## 2026-12-18 — La especialización compró fiabilidad, no cierre

El adaptador v2 no mejora el éxito (3/32 vs 3/32; canario 0/16 vs 1/16) pero
logra **47–67 % de mutaciones válidas frente a 17–21 %** de la base y baja el
p95 de latencia 5×. Medir solo «resuelto» ocultaba la mejora; medir solo «tool
call válido» la habría inflado. Hay que reportar siempre el par. Registrada
como `L-2026-124`.

## 2026-12-18 — Más turnos no arreglan lo que la corrección no alcanza

Duplicar `--max-iterations` (4→8) dejó base 4/32 y adaptado 2/32, con más
errores de herramienta (85→100 y 79→96) y peor coste por éxito en el adaptado
(373→557 s). El presupuesto de test-time compute no es la palanca para este
modelo en estas tareas; el cuello es la corrección guiada por el fallo del
test. Registrada como `L-2026-125`.

## 2026-12-18 — Una corrida no es una mejora: el canario la desmintió

Dar al modelo la salida real del test en el mensaje de reparación subió el
adaptado de 2/32 a 4/32 y bajó su coste por éxito de 373 a 182 s en el set
congelado. En el canario de familias nuevas el efecto desapareció (0/16 vs
0/16) y las mutaciones válidas del adaptado bajaron del 66,7 % al 50 %. Se
conserva el cambio (no degrada, aporta información real) pero se registra como
**sin efecto demostrado**. Registrada como `L-2026-126`.

## 2026-12-18 — El pareado intra-corrida desmintió un efecto de arnés

La reparación guiada subió 2/32 → 4/32 comparando corridas distintas y no
replicó en el canario. Con A/B pareado en la misma corrida (mismo servidor,
con y sin extracto, orden alternado) dio 3/32 vs 3/32 con **0 discordancias**:
era varianza de servidor/orden. El extracto queda apagado por defecto (opt-in).
Registrada como `L-2026-127`.

## 2026-12-18 — Un error frecuente no es la causa del fallo

El 34,5 % de los fallos usaba el nombre de una herramienta como ruta de archivo
(`todo`, `todo.md`). Se añadió una guarda que lo detecta y explica; el A/B
pareado dio 3/32 vs 2/32 (p=1,0): **explicar el error no cierra tareas**. La
guarda queda opt-in. La causa sigue estando en la corrección semántica.
Registrada como `L-2026-128`.

## 2026-12-18 — El techo era el modelo, no el arnés

Tres palancas de arnés no cerraron tareas con 0,5B. La medición de referencia
con el mismo arnés y `qwen2.5-coder:7b` dio **31/32** en `tasks_v1` (vs 3/32) y
**14/16** en el canario (vs 1/16), con 100 %/90,5 % de mutaciones válidas y
4,1/7,5 s por éxito. Conclusión: especializar sobre una base que ya cierra
tareas, y mantener la escalada local como opción medida con compuerta.
Registrada como `L-2026-129`.

## 2026-12-18 — Hay base ≤3B viable: qwen3:1.7b

Con el mismo arnés, `qwen3:1.7b` resolvió **28/32** en `tasks_v1` y **12/16** en
el canario (0,5B: 3/32 y 1/16; 7b: 31/32 y 14/16). El tamaño mínimo debe
elegirse midiendo: la especialización debe partir de una base que ya cierra
tareas. Registrada como `L-2026-130`.

## 2026-12-18 — Localizar no es parchear

La localización determinista hizo que el 7b pasara de inventar `compound.py` a
editar `separable.py` (la ruta real) en SWE, pero el reintento siguió en 0/8:
el `old_string` inventado no existe en el archivo. Arreglar una etapa mueve el
fallo a la siguiente; hay que medir la cadena completa. Registrada como
`L-2026-131`.

## 2026-12-18 — La condensación de contexto borra lo que el modelo acaba de leer

Con read-before-edit activo, la guarda rechazó el `edit` sin lectura y el 7b
leyó el archivo; aun así siguió 0/8. Tras condensar (34,5k → 27,7k caracteres)
el modelo emitió placeholders (`<path>`, `old_code_here`, `start_line: "N"`):
perdió el contenido leído. La siguiente palanca es anclar la última lectura del
archivo objetivo al condensar. Registrada como `L-2026-132`.

## 2026-12-18 — Declarar una ventana no es tenerla

`LlmClient` enviaba `num_ctx=8192` fijo con `LAI_CONTEXT_WINDOW=16384`. Se
corrigió el cliente, pero `/api/ps` mostró que Ollama cargaba
`context_length=4096`: el endpoint `/v1/chat/completions` ignora `num_ctx`. El
SWE siguió 0/8 con placeholders en 5/8. Hay que fijar la ventana en el servidor
(`OLLAMA_CONTEXT_LENGTH`) o usar la API nativa. Registrada como `L-2026-133`.

## 2026-12-18 — El contexto real desbloquea el parche, no la corrección

Ollama servía 4096 tokens aunque el cliente pidiera 16384. Al fijarlo en el
servidor (`OLLAMA_CONTEXT_LENGTH=16384`, verificado en `/api/ps`), el 7b pasó
de 0/8 parches y 5/8 placeholders a **1/8 parches y 0/8 placeholders**, pero
siguió 0/8 resueltas: el parche tenía `IndentationError` y bucles duplicados.
Arreglar el contexto era necesario y no suficiente. Registrada como
`L-2026-134`.

## 2026-12-18 — Generar el diff no es corregir el defecto

Con contexto real 16k, `qwen3:1.7b` (≤3B) produjo **4/8 parches evaluables**
frente a 1/8 del 7b, pero **0/8 resueltas** en ambos. El modelo menor incluso
genera más diffs. Hay que medir «parche evaluable» y «resuelto» por separado y
no confundirlos. Registrada como `L-2026-135`.

## 2026-12-18 — n=8 no distingue efecto de varianza

La misma configuración con `qwen3:1.7b` dio 4/8 y luego 0/8 parches SWE, y la
segunda corrida ni siquiera activó la reversión (los `edit` se rechazaron
antes). Con esta varianza, comparar corridas de 8 no atribuye efecto: hacen
falta diseños pareados, n≥30 por brazo o tests unitarios dirigidos. Registrada
como `L-2026-136`.

## 2026-12-18 — La dirección consistente no es significación

El canario v2 repitió la ventaja del adaptador en mutaciones válidas (51,2 % vs
30,0 %) pero Fisher p=0,071 y sign test p=0,065: no cruza α=0,05. Subir la nota
por «va en la dirección esperada» habría sido inflarla. Se queda en 50 y se
publica el negativo. Registrada como `L-2026-137`.

## 2026-12-18 — Muestrear no arregla un fallo sistemático

pass@3 con verificador perfecto sobre el canario v2: base 0/16 y adaptado 1/16
(p=1,0) con 3× coste. El 0,5B no falla «a veces»: no produce el contenido
correcto. Best-of-N solo ayuda cuando pass@1 ya es apreciable. La mejora real es
elegir un modelo con tasa medida suficiente y avisar de la calidad medida.
Registrada como `L-2026-138`.

## 2026-12-18 — La loss baja no es calidad agéntica

El adaptador v3 (540 ejemplos de contenido exacto, loss 0,043) cerró 0/16 y bajó
las mutaciones válidas de 51,2 % a 24,3 %, con más errores. En 0,5B el contenido
exacto interfiere con el formato. No se despliega; la palanca real es un modelo
con capacidad medida. Registrada como `L-2026-139`.

## 2026-12-19 — El sesgo del dataset domina al adaptador

v4 fijó `src/main.rs`; v5 fijó `edit`; v6 (balanceado) quedó en 1/32 vs 3/32 de
la base, aunque con p95 18 s vs 116 s. La especialización sintética en 0,5B
compra formato y velocidad, no corrección. Antes de reentrenar hay que curar
rutas y balancear herramientas; para cerrar tareas, data flywheel con profesor
verificado o un modelo con capacidad medida. Registrada como `L-2026-140`.

## 2026-12-19 — El flywheel verificado sí mueve el cierre (dentro de familia)

Profesor 7b local → 58/60 trayectorias verificadas → alumno 0,5B: en `tasks_v1`
pasa de 2/32 a 11/32 (McNemar p=0,0039), mutaciones válidas 10,4 % → 64,4 % y
p95 180 s → 30 s. En el canario de familias nuevas sigue 0/16: la mejora no
transfiere. Datos correctos, no más parámetros. Registrada como `L-2026-141`.

## 2026-12-19 — El flywheel generaliza dentro de lo visto, no fuera

v8 (107 trayectorias verificadas, 20 familias) subió `tasks_v1` a 13/32
(p=0,00098) y el canario v2 a 5/16, pero en el canario v3 de familias nuevas dio
2/16 vs 0/16 (McNemar p=0,5; mutaciones p=0,235). El límite real del 0,5B es
la generalización fuera de familia. La nota 13 se queda en 55. Registrada como
`L-2026-142`.

## 2026-12-19 — Transferencia OOD parcial y medida

Con 96 tareas de 32 familias no vistas, v9 pasó de 0/96 a 7/96 (McNemar
p=0,0156; bootstrap por familia +7,3 pp, IC95 [3,1–12,5]) con éxito en 7
familias distintas. Es transferencia real pero <10 pp: la nota 13 se queda en
55 y no se declara límite del 0,5B sin comparar tamaños. Registrada como
`L-2026-143`.

## 2026-12-19 — La «transferencia» era el estilo del prompt

v9 pasó de 0/96 a 7/96 en familias nuevas, pero los 7 éxitos eran la variante de
enunciado usada en entrenamiento. Con 5 estilos nuevos (mismo contenido, mismo
verificador) cayó a 4/96 vs base 3/96 (p=1,0). La nota 13 baja de 55 a 50: era
adaptación superficial, no transferencia semántica. Registrada como
`L-2026-144`.

## 2026-12-19 — La diversidad de estilos sí era la palanca (nota 13 a 60)

Tras refutar la «transferencia» de v9 con el control L1, v10 se entrenó con 8
estilos de enunciado disjuntos de los 5 del test, y se evaluó en 192 tareas OOD
de 64 familias con estilos no vistos: base 3/192 vs v10 24/192 (McNemar
p=2,0e-05; bootstrap por familia +10,9 pp, IC95 [5,7–16,7]; 18 familias con
éxito, 16 solo-v10). Se cumple el criterio pre-registrado y la nota 13 sube a 60.

De paso se encontró un bug en `paired_power.reject_threshold` que subestimaba la
potencia; corregido con tests de regresión. Registrada como `L-2026-145`.

## 2026-12-20 — El efecto v10 es estable entre semillas

Reentrenado con `--seed 43` y `--seed 44` (mismo dataset e hiperparámetros) y
evaluado en `canary_L2`: +15,6 / +15,6 / +10,4 pp, las tres significativas
(McNemar p≤0,013), media +13,9 pp con sd 3,0 pp y 0 falsos positivos. Combinado
estratificado p≈0. Queda completo el plan de 3 semillas del pre-registro; la
nota 13 se mantiene en 60 porque más réplicas refuerzan, pero no sustituyen un
experimento nuevo. Registrada como `L-2026-146`.

## 2026-12-20 — El servicio aprendió a no romperse (L-2026-152 a L-2026-156)

- **Guardián no discriminativo (L-2026-152):** `guard_style`/`guard_ood` daban
  0/32; se añadió `guard_family` (CANARY2 + estilos vistos) y el baseline se
  mide en los cuatro.
- **Una fila larga tumbaba el entrenamiento (L-2026-153):** ahora se omite, se
  cuenta (`skipped_truncated`) y el desbloqueador la clasifica.
- **Stop no cancelable (L-2026-154):** los subprocesos se lanzan con `Popen` y
  se terminan en SIGTERM; la recolección tiene deadline de 30 min y conserva
  las filas ya verificadas.
- **La revisión no existía (L-2026-155):** la Regla 32 la hace determinista y
  obligatoria; su primer informe encontró la tabla mal formada, el tema 9 con
  pipes y la Regla 31 huérfana.
- **KPIs y timeouts engañosos (L-2026-156):** se recomputan, separan errores
  recientes y se rechazan evaluaciones con >20 % de timeouts por contención.

## 2026-12-20 — LAI acierta el código pero falla el nombre del archivo

Pedido a LAI local: `suma(a, b)` con test. `lai code` falló el contrato 0/1 en
3 iteraciones con v10 y con base 0.5B. Con `lai auto`, el contenido era
correcto (`def suma(a, b): return a + b`) pero se escribió en `summa.py` en
vez de `suma_lai.py`; el modelo repitió la misma edición y el guard de
estancamiento detuvo el bucle. Al copiar el contenido al archivo pedido, el
test pasa. Lección L-2026-157: la ruta exacta es parte del contrato; el arnés
hizo bien en fallar cerrado.

## 2026-12-20 — El primer ciclo del servicio mejora L2 (+13,5 pp)

El ciclo 2 (recuperación real + flywheel, QLoRA tras OOM) fue aceptado con
evidencia débil en el guardián (id +2, familia +5). La confirmación externa en
L2 dio 11/96 → 24/96 (+13,5 pp, McNemar p=0,0106; IC95 [+4,2,+24,0]; 10
familias solo-candidato). El guardián `family` fue el indicador adelantado; el
doble OOD (0/32) no discrimina. Se endureció la aceptación a v2 y se revisará
con más ciclos. Registrada como L-2026-158.

## 2026-12-20 — El guardián seleccionaba sobre las familias de L2

El ciclo 2 mejoró L2 (+13,5 pp, p=0,0106) pero L1 solo +2,1 pp (p=0,754). La
causa: `guard_family`/`guard_ood` usaban familias CANARY2, las mismas de L2.
Era selección sobre el test, no generalización. Además, la semilla del guardián
(20261221) coincidía con el flywheel y 9 tareas estaban en el dataset; el
chequeo anti-fuga lo detectó. Se creó CANARY3 (16 familias disjuntas), se
cambiaron las semillas y el guardián ahora falla cerrado ante fuga. L-2026-159.

## 2026-12-20 — El profesor 7B ocupaba la GPU al entrenar

El ciclo 3 falló dos veces por OOM: el profesor seguía cargado (5,4 GB) y el
QLoRA solo tenía 574 MB. El fix (keep_alive=0 + QLoRA proactivo) se había
commiteado después de arrancar el proceso, que ejecutaba código viejo. Se
reinició con el código nuevo; ciclo 4 en marcha. Lección L-2026-160: reiniciar
tras cambiar el servicio y verificar recursos antes de entrenar.

## 2026-12-20 — El guardián de una familia no era confirmación

El candidato del ciclo 2 mejoró L2 (+13,5 pp) porque el guardián `family` usaba
las familias de L2. En tests independientes no replicó: L1 +2,1 pp (p=0,754),
L3b (CANARY4 + estilos vistos) +2,1 pp (p=0,754); L3 (doble OOD) dio 0/96 en
ambos brazos (suelo). El guardián CANARY3 mejoró +5 pero no transfirió a
CANARY4. Se revierte el “mejor” del servicio a v10 hasta confirmación externa.
L-2026-161.

## 2026-12-21 — El 3B ya emite tool calls, pero no edita bien en SWE

Piloto SWE 5 instancias con el 3B adaptado: 0/5 parches. El 0,5B escribía prosa
sin editar; el 3B sí emite tool calls, pero falla en `tool_edit_not_found` (2),
`tool_repeat_identical` (2) y `explored_without_edit` (1). El cuello es la
edición/contenido y el bucle de reparación, no el tamaño ni el tool calling.
Próximo paso: scaffold de edición más fuerte; n≥30 solo si aparece un parche.
L-2026-162.

## 2026-12-21 — La guía de edición no arregla al 3B en SWE

El andamiaje v2 (`--edit-hint` + 15 iteraciones) tampoco produjo parche en
django (`tool_edit_not_found`, 73,6 s). La etapa 2 (5 instancias) no se ejecutó:
la etapa 1 no dio parche. El siguiente paso es soporte determinista
(localizador/contenido/rutas), no más prompt. L-2026-163.

## 2026-12-21 — Primer candidato del servicio confirmado en L3b

El ciclo 9 (v3 multi-banco: id +7 p=0,0156, family_b +6 p=0,0312) se confirmó
en L3b (CANARY4 + estilos vistos): 13/96 → 23/96, +10,4 pp, p=0,0129,
IC95 [+5,2,+16,7]. L1 dio +6,2 pp (p=0,18); combinado L1+L3b +8,3 pp
(p=0,0037). El criterio primario pre-registrado (L1) no se cumplió; L3b sí.
La nota 13 sigue en 60 porque el combinado no llega a Δ≥10; subir exige
pre-registrar el criterio y repetir con otro candidato. L-2026-164.

## 2026-12-21 — En SWE el tamaño no era el cuello (0,5B/3B/7B = 0/5)

El piloto con el 7B local dio 0/5 parches (3 `finished_without_edit`, 1
`edit_not_found`, 1 sin clasificar). Con el mismo arnés, 0,5B, 3B y 7B dan 0/5,
pero por modos distintos: prosa sin editar, tool calls con edición fallida,
exploración sin edición. El siguiente paso es soporte determinista de edición,
no otro modelo. L-2026-165.

## 2026-12-21 — SWE: cinco andamiajes, mismo cuello

Probados base, `--edit-hint`, `--locate-hint`, `--agentless` (bloque completo) y
`--locate-hint --edit-hint` con 0,5B/3B/7B: 0 parches. El 7B localiza el
archivo pero no copia el `old_string` exacto (76 %); agentless genera bloques
que no compilan; la combinación termina sin editar. El cuello es producir un
parche correcto, no el tamaño ni solo la interfaz. Próximo: especialista de
edición entrenado con fallos reales (Regla 30) o modelo local mayor medido.
Categoría 14 sigue 45. L-2026-166.

## 2026-12-21 — El diff unificado tampoco basta

El 7B generó un diff con el andamiaje Agentless, pero el primero era inválido y
el segundo apuntaba a `query.py` (el bug está en `base.py`); `git apply` lo
rechazó. 0 parches. El formato ayuda, pero el modelo debe elegir archivo y
contexto correctos. Siguiente: especialista entrenado con fallos reales o
modelo mayor. Categoría 14 sigue 45. L-2026-167.

## 2026-12-21 — JSON anidado y docs: por qué falló el modo líneas

Con instrumentación se vio que el 7B devolvió JSON anidado (`new_content` con
otro objeto y otro rango), el archivo terminó con un bloque de docs `.txt`
(syntax error), y el reintento truncó el JSON. Además el localizador eligió un
`.txt` de documentación. Es formato/selección, no razonamiento. L-2026-168.

## 2026-12-23 — Una exclusión de lint que apuntaba a otra ruta

`ruff check .` quedó rojo con 6 errores (T201/W292 en `lai_rust/data/hello.py`,
B023 en `swebench/measure_localizer_hit.py`, C416 y SIM103 en tests) porque la
entrada de `exclude` decía `lai_rust/hello.py` mientras el archivo generado por
`lai auto` se escribía en `lai_rust/data/hello.py`. La política de excluir demos
dejó de aplicarse y ningún guardián comprobaba que las rutas de `exclude`
existieran; `make check` lo mostraba, pero el fallo pasó desapercibido hasta la
siguiente ejecución completa. Se corrigió el lint (exclusión de la ruta real,
`hit` fuera del bucle, `dict()` y retorno directo) y se documentó el
antes/después. Recomendación: validar que cada entrada concreta (sin glob) de
`exclude` coincida con un archivo o directorio real y fallar si no existe; una
exclusión que ya no coincide es una política silenciosamente desactivada.
L-2026-204.

## 2026-12-23 — El censo pre-registrado cambió: pre-registrar antes de medir

Al añadir `REQ-056..059`, `make check` falló porque el test del censo de
requisitos fijaba n=42 y el corpus real pasó a 46. El guardián funcionó, pero
actualizar el test después de ver el resultado habría sido un ajuste post-hoc:
el corpus y los umbrales debían pre-registrarse antes. Se escribió un addendum
(`DOCS/PREREGISTRO_REQUISITOS_REALES_N46_2026-12-23.md`) con H1–H11 derivadas y
la regla de no ajuste, y solo después se actualizó el test (n=46; 46/46
criterios y trazabilidad; `vago` 5/46 publicado como negativo documentado).
La misma revisión detectó que `conftest.py` y la configuración de pytest no
estaban protegidos como oráculo; se añadieron a `write_scope` con test de
regresión. L-2026-205.

## 2026-12-23 — Una rama de informe que solo corre tras 12 ciclos

La rama `collect_only`/`blocked` de `training_service.py` usaba
`train_metrics.get(...)` antes de inicializar `train_metrics` (definido solo en
la rama de entrenamiento). Habría fallado con `NameError` al llegar a 12 ciclos
sin aceptar. `ruff check .` no lo vio porque `scripts/` está excluido del lint y
la rama es condicional. Se extrajo `collect_only_payload(...)` como función pura
con test, y se añadió un test que demuestra que un ciclo sin entrenamiento
reporta `train=None` sin excepción. Recomendación: ejecutar las ramas
condicionales en tests, no solo compilar. L-2026-206.

## 2026-12-23 — Un borrado no tiene mtime

La puerta de oráculo de `auto` veía ediciones de `write_file`/`edit` y cambios
de mtime de `bash`/`run_command`, pero no `run_python` ni archivos borrados:
`changed_source_files` solo compara archivos que existen. Reescribir o eliminar
un test con `run_python`/shell podía dejar el suite verde sin que la puerta lo
detectara. Se añadió `tool_can_edit_files` (incluye `run_python`) y
`removed_files` (borrados se registran en `session_edited` y cuentan como
edición), con dos tests que fallaban antes. Lección: todo efecto de escritura
lateral debe tomar foto y el diff debe incluir borrados/renombrados; la lista en
memoria no sustituye comparar con un manifiesto base. L-2026-207.

## 2026-12-23 — Una puerta que solo avisa no verifica

`auto --verify` calculaba el parche con `git diff <base> HEAD` (ignoraba
ediciones sin commitear) y, ante diff vacío, falta de framework o fallo al
lanzar `verify-clean`, solo imprimía un aviso y terminaba con éxito. Se cambió a
parche contra el working tree y se extrajo `verify_gate_error(...)`: cualquier
imposibilidad de verificar rechaza con `exit 1`; un no-op sin ediciones sigue
permitido. Test de tabla con 5 casos. Lección: fail-closed significa que la
ausencia de verificación no es un aprobado; los untracked siguen fuera del
diff y se rechazan si hubo ediciones. L-2026-208.

## 2026-12-23 — Capacidad antes de gastar GPU

El ciclo 21 (LoRA solo capas 16–23) fue rechazado con id 3/32 frente a 13/32
(p=0,002). La causa no fue el azar: 2 932 736 parámetros entrenables frente a
8 798 208 del mejor (33 %) y train_loss 0,186 frente a 0,090. El servicio gastó
~40 min de GPU en una hipótesis condenada por capacidad. Se añadió
`--trainable-only` y un preflight en CPU: si la hipótesis baja del 50 % del
mejor, se registra `omitida_capacidad` y el ciclo sigue con la configuración
completa. El ciclo 22 omitió `attn_only` (2 162 688) y siguió entrenando en
GPU. L-2026-209.

## 2026-12-23 — Desafíos de IA: formato, olvido y límites del piloto

El banco de 9 desafíos de IA se validó 9/9 (stub falla, referencia pasa). La
primera evaluación con prompt crudo daba 0/3 en la base; al usar el chat
template del modelo instruct, la base subió a 2/3. Un LoRA entrenado con 6
ejemplos, lr 1e-4 y 3 épocas **degradó** la base a 0/3; con lr 2e-5 y 1 época
empató en 2/3, sin mejora. Lección: el formato de evaluación puede fabricar un
0/3; con datos minúsculos, lr bajo evita olvido; n=3 es PRELIMINAR y no se
eligen hiperparámetros mirando el test. L-2026-210.

## 2026-12-23 — Un adaptador con 3 pasos no es un fine-tune

El adaptador 1.5B empató con la base (3/3) y parecía “no aportar”. La
investigación mostró que solo hubo 3 pasos de optimización (6 ejemplos,
grad-accum 2, 1 época) y que la norma media de `lora_B` era 0,0031 frente a
0,0282 del adaptador agresivo: el adaptador era prácticamente la base. Además,
el test de 3 tareas estaba saturado (base 3/3). Lección: medir pasos, loss y
magnitud de `lora_B` antes de atribuir a capacidad; usar test no saturado y
≥30 pasos o más datos. L-2026-212.

## 2026-12-23 — Entrené, pero no mejoré (conocimiento LAI)

Se entrenó un LoRA 1.5B con 20 Q&A de LAI (200 pasos, loss 0,12). Evaluación
retenida: base **1/8**, adaptador **0/8**. El adaptador no instaló conocimiento y
degradó respuestas (VFE como “Very Early Detection”, EIG como “Eigenvector”).
No fue el scorer: las respuestas son factualmente erróneas. Lección: 20 ejemplos
no bastan para conocimiento factual; para el conocimiento del proyecto usar RAG
con citas y, si se insiste en fine-tuning, ≥200 Q&A verificados, validación y
control de olvido, con pre-registro. L-2026-213.

## 2026-12-23 — Ajustar hiperparámetros no sustituye datos

Se entrenó un 1.5B con receta ajustada (24 train/5 val, r16, lr 2e-5, early
stop) y adaptadores enfocados por dominio. En 9 tareas de IA + 12 preguntas LAI,
base, combinado, enfocado y 3B dieron exactamente **4/21**, con **0
discordancias**. El test no estaba saturado: los cuatro fallan lo mismo. La
especialización evitó el olvido, pero no añadió capacidad; el 3B tampoco mejoró.
Lección: con 24 ejemplos, el siguiente paso son más datos verificados y RAG con
citas, no otro barrido de hiperparámetros ni elegir checkpoint mirando el test.
L-2026-214.

## 2026-12-23 — La estrategia por familia sí crea capacidad

Con 24 ejemplos mezclados no hubo mejora (4/21). Se cambió a un currículo de
160 instancias de 4 familias (40 por familia) con especificación+ejemplo y
checks ocultos, y 40 instancias retenidas. El adaptador 1.5B pasó de **15/40 a
31/40** (McNemar p=0,00154): linear 0→10, relu 0→10, sgd 10→10, mlp 5→1. La
mejora es real dentro de las familias, no generalización a funciones nuevas; la
regresión de mlp muestra que hay que balancear/validar por familia. L-2026-215.

## 2026-12-23 — Aclarar rigor estadístico sin reescribir resultados

Las mediciones primarias tenían límites que podían leerse de más: H4 usaba un
criterio puntual pre-registrado y no un test formal de no-inferioridad; H2 y H3
no reportaban pares `b/c`; el servicio reportaba p-valores nominales sin nota de
multiplicidad y su snapshot 2/16 estaba desactualizado frente a `state.json`
(ciclo 30, `phase="error"`); el Roadmap mezclaba estado de implementación con
banda de nota; y RAPL figuraba como «resuelto» pese a que el test está
`#[ignore]` y depende de `powercap` legible. Lección: una aclaración documental
acotada puede corregir la lectura sin tocar reglas, pre-registros ni notas;
declarar el tipo de criterio, publicar `b/c` o decir que faltan, corregir
multiplicidad y distinguir estado vivo de snapshot histórico. L-2026-217.

## 2026-12-23 — Una cola vacía no es una hipótesis

Al agotarse las hipótesis, `next_hypothesis` devolvió `None` y el bloque de
preflight de capacidad siguió ejecutando `hypothesis.get`, provocando
`'NoneType' object has no attribute 'get'` cada hora y dejando el servicio en
`phase=error`. Se añadió `capacity_knobs_of(None) == set()` y un test; el
servicio debe declarar “sin hipótesis/revisión”, no seguir el bucle. L-2026-216.

## 2026-12-23 — Propagar el rigor a todas las etiquetas de estado

Tras la primera pasada de rigor quedaron etiquetas sobreafirmadas en el
tablero, el Roadmap, el índice y los planes: H4/H2 seguían como «confirmadas»,
los pilotos SWE 0/5 se presentaban como bloqueo pese a estar invalidados como
medición del modelo (binario obsoleto y bug de `working_dir`) y el ciclo 9
figuraba como «confirmado en L3b» sin distinguir que L1 falla, que el p-valor es
nominal y que no supera la multiplicidad de 18 ciclos. Lección: una aclaración
de rigor debe propagarse a todas las superficies de estado e índice en la misma
ronda, usar «criterio puntual/marginal pre-registrado» cuando no hay
no-inferioridad formal o `b/c`, marcar los pilotos invalidados como «sin
medición válida» y separar resultado nominal, resultado primario y
multiplicidad. Las notas no se cambian. L-2026-218.

## 2026-12-23 — Precisión de evaluación y checks: corregir antes de concluir

El adaptador QLoRA se entrenó sobre base 4-bit NF4 pero se evaluó con base
fp16: dio 15/40 → 31/40 con una falsa regresión de `mlp_forward` (5→1). Al
evaluar en 4-bit emparejado dio **14/40 → 40/40** (McNemar p=2,98e-8). Además
los checks usaban `zip(got, expected)` sin comprobar longitud; se reforzaron
(`isinstance(list)` + longitud exacta) y se re-midió con el mismo resultado.
L-2026-219.

## 2026-12-23 — Capacidad dentro de familias ≠ transferencia

En un test OOD nuevo (60 tareas), el adaptador pasó de 16/40 a **40/40** en las
4 familias entrenadas, incluso MLP con formas 3–5/3–5/1–3 nunca vistas; pero en
2 familias nuevas la base ganó **8/20 a 0/20** (`softmax` 8→0). La
especialización estrecha crea algoritmo dentro de lo entrenado y degrada
funciones no entrenadas; hay que ampliar el currículo y confirmar en OOD-B.
L-2026-220.

## 2026-12-23 — Ampliar el currículo corrige el olvido

El adaptador v1 (4 familias) olvidó `softmax` (8/10 → 0/10) y no aprendió
`layernorm` en OOD-A. Se amplió el currículo a 6 familias (240 train + 12 val,
formas amplias). Con `max_seq_len=384` se truncaban filas de `layernorm`; antes
de evaluar se subió a 512 (240/240, 0 truncadas). En OOD-B nuevo (60 tareas):

- base **24/60**, v1 **40/60**, v2 **60/60**;
- v2 vs v1 McNemar **p=1,91e-6**, v2 vs base **p=2,91e-11**;
- sin regresión en las 4 familias y `softmax`/`layernorm` 10/10.

Para conservar una función, incluirla en el currículo; confirmar en un test
nuevo (OOD-B), no en el que reveló el fallo. OOD-B saturado: siguiente OOD-C
más difícil y 3 semillas. L-2026-221.

## 2026-12-23 — La investigación de automejora necesita un registro, no buenas intenciones

Las hipótesis del servicio se agotaron y los experimentos vivían en documentos
sueltos. Se añadió `scripts/research_program.py`: prioriza brechas del tablero,
exige pre-registro antes de medir, mantiene un registro append-only y rechaza
resultados sin evidencia existente o cambios de nota sin estado `confirmed`.
`make research-check` entra en `make check`; 6 tests y 128 metarreglas en verde.
L-2026-223.


## 2026-12-23 — Etiquetas con fuente, estado vivo y multiplicidad pre-registrada

La misma evidencia aparecía con distinto estatus en varios documentos, los
snapshots del servicio se desincronizaban de `state.json`/`kpis.json` y la
corrección de multiplicidad del ciclo 9 era post-hoc. Se añadió una matriz JSON
de afirmaciones con estado cerrado y un checker que falla de verdad, un bloque
de estado vivo generado con control de deriva y un pre-registro de
multiplicidad para el bloque 31–42. Lección: si una etiqueta no tiene fuente,
`n`, criterio y estado verificable, no debe presentarse como confirmación. Las
notas no se cambian. L-2026-222.

## 2026-12-23 — La GPU no es exclusiva: Ollama puede romper el entrenamiento

Dos intentos de QLoRA 1.5B a 512 tokens fallaron por OOM porque Ollama cargó
`qwen2.5-coder:7b` (~5,1 GiB) durante el entrenamiento y dejó la GPU de 7,66 GiB
sin margen. El adaptador no se guardó y la evaluación quedó colgada; el `echo`
final devolvía exit 0 y ocultaba el fallo. Antes de entrenar: comprobar
`nvidia-smi`, parar `ollama serve` si no hay peticiones, usar
`PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True` y revisar `TRAIN_EXIT`/log.
No se evalúa un adaptador inexistente. L-2026-224.

## 2026-12-23 — El batch de evaluación también consume GPU

El QLoRA 1.5B a 512 tokens moría por OOM exactamente al final de la época 1:
el batch de entrenamiento era 1, pero `eval_strategy=epoch` usaba el batch de
evaluación por defecto (8), que necesitaba ~2,2 GiB extra. Se añadió
`--eval-batch-size` con default 1 y tests de parseo; se reintentó el
entrenamiento. No se confunde el batch de train con el de eval. L-2026-225.

## 2026-12-23 — Entrenamiento inicial en IA avanzada: 30/96 → 96/96

El entrenamiento inicial se movió de reparación genérica a un currículo de 12
familias de IA/Deep Learning (atención, cross-entropy, conv2d, pooling,
métricas, positional encoding y primitivas), con 480 train/48 val/96 test y
checks ocultos. El adaptador QLoRA 1.5B pasó de **30/96 a 96/96** (Δ+68,8 pp,
McNemar p=2,71e-20), sin regresión; la nota 13 subió **60→65**. El test quedó
saturado: el siguiente paso es OOD-C más difícil, 3 semillas y n≥30/familia, no
extrapolar a SWE. L-2026-226.

## 2026-12-23 — SWE: primero validez, después capacidad

La categoría 14 no sube por “haber probado andamiajes”: los pilotos 0/5 estaban
invalidados por binario obsoleto, glibc y `working_dir`. La estrategia congela
una puerta S0 (oráculo 1/1 + escritura real), un baseline pareado n=30 y una
intervención de localización code-only; solo con Δ≥10 pp y McNemar p<0,05 se
sube de 45 a 50. RP-2026-002. Un 0/30 válido mejora la validez, no la nota.
L-2026-227.

## 2026-12-24 — El formato no es capacidad SWE

S4 y S5a dieron 60/60 en sintético, pero en SWE real solo transfirieron formato.
S6 con módulos reales dio 0/20 base y 0/20 adaptador; el multi-tarea S5a+S6
(294 train) dio 0/10 y 0/10; el profesor 7B generó 0/10 trayectorias verdes.
Entrenar más el mismo 3B con los mismos datos no crea capacidad. Siguiente:
modelo local mayor entrenable (Coder-7B/14B) o trayectorias reales verificadas;
mantener 14 en 45 hasta Δ≥10 pp y McNemar p<0,05. L-2026-228.

## 2026-12-24 — Aplicabilidad del parche ≠ corrección semántica

Con el mismo Qwen2.5-3B 4-bit, el diff de una pasada resolvió 0/20 tareas
held-out y solo 11/20 se podían aplicar. Editando únicamente la función
objetivo con `ast`: 19/20 ediciones válidas y 3/20 resueltas (15 %,
McNemar p=0,25). Añadir 4 candidatos × 2 rondas con feedback del recuento de
tests no resolvió ninguna tarea nueva (1/10 en ambos brazos, 2,6× más
generaciones). Lección: medir por separado aplicabilidad (arnés) y corrección
( modelo/datos); el feedback de tests da progreso parcial, no resolución. La
siguiente variable debe ser entrenamiento con la misma granularidad, no más
muestreo. L-2026-229; RP-2026-006.

## 2026-12-24 — Con 37 filas no se puede separar "no aporta" de "no había datos"

Entrenar el 3B con pares función→función (37 filas, 2 épocas) dio 6/20 frente a
5/20 del base en held-out (McNemar p=1,0): H1 falsada en este piloto, pero la
potencia es mínima. Observación lateral: el mismo modelo con contexto compacto
(imports + función) resuelve 5/20 frente a 3/20 con el archivo completo
(p=0,625). Lección: antes de concluir que la granularidad no aporta, hay que dar
datos suficientes (Regla 18); y el tamaño/prompt del contexto es una variable
medible con 3B. L-2026-230; RP-2026-007.

## 2026-12-24 — Más datos de granularidad no superaron la puerta (n=20, no concluyente)

La ampliación pre-registrada a 202 train/22 val (9 módulos, 175 filas usadas)
llevó al adaptador de 6/20 a **8/20**, frente a **5/20** del base compacto:
+3 tareas (+15 pp), 4 ganancias y **1 regresión** (`bestof_metrics-001`),
McNemar p=0,375. La ganancia se concentró en `bestof_metrics` (3→6) y
`locate_hint` no cambió (2→2). No se alcanzó la puerta ≥11/20 con 0 regresiones:
la línea no se adopta, pero con n=20 el resultado es **no concluyente** (no
prueba ausencia de efecto). Lección: más datos del mismo tipo dan una mejora
pequeña y no protegen contra regresiones; medir siempre las tareas ya resueltas
y no encadenar fases sin superar la puerta. **Nota 14 sigue en 45.**
L-2026-231; RP-2026-008.

## 2026-12-24 — P2 no supera la puerta y la estrategia 14 se corrige

El retry greedy con feedback estructurado resolvió **7/20** frente a **5/20**
del `single` compacto (+2 tareas, McNemar p=0,5; 0 regresiones); la puerta
pre-registrada ≥8/20 no se cumplió. Además, comparaba un multi-turno con
acceso a tests contra un one-shot sin tests, así que confunde formato,
reintento y presupuesto de información. La refutación metodológica mostró
que a n=30 la puerta «Δ≥10 pp + McNemar p<0,05 + 0 regresiones» es inoperante:
con 0 regresiones exige b≥6, es decir **20 pp**; 10 pp necesita n≥60 en el
mejor caso. Se corrigen estrategia y criterios: potencia previa, paridad de
información/oráculo, prohibición de feedback de tests ocultos, decontaminación,
validez del oráculo (gold patch, estabilidad, entorno fijado), muestra congelada
y etiqueta honesta «no concluyente». **Nota 14 sigue en 45.** L-2026-232;
`DOCS/MEDICION_SWE_FEEDBACK_2026-12-24.md`; `DOCS/ESTRATEGIA_14_2026-12-24.md`.

## 2026-12-24 — El arnés también puede invalidar una medición (y la invalidó)

La campaña SWE n=30 previa compartía el slug de predicciones/meta/logs entre
brazos: el baseline tenía 30 parches vacíos y su meta fue sobrescrito por la
intervención Agentless. Además `run_eval.py` mostraba los nombres
`FAIL_TO_PASS` en el prompt y en `LAI_TEST_CMD`, violando el oráculo oculto.
Se corrige con `--run-name`/`artifact_slug`, `--no-oracle-hints` y
`.config.json` con SHA-256 del binario; 78 tests lo verifican. Los artefactos
antiguos se marcan inválidos, no como baseline 0/30. L-2026-233; RP-2026-011.

## 2026-12-24 — Coder-3B no superó a la base general en el cribado

Con el mismo arnés compacto y 20 tareas held-out, `Qwen2.5-Coder-3B-Instruct`
resolvió **4/20** frente a **5/20** de `Qwen2.5-3B-Instruct` (Δ−1 tarea,
McNemar p=1,0; 1 ganancia, 2 regresiones). La puerta pre-registrada ≥11/20 con
0 regresiones no se cumplió. No se cambia la base por el nombre de familia:
se conserva la base general para P3 y **la nota 14 sigue en 45**.
L-2026-234; RP-2026-010; `DOCS/MEDICION_SWE_CODER3B_2026-12-24.md`.

## 2026-12-24 — Un arnés que solo mira cambios sin commitear pierde el parche

`lai auto` confirma cada edición válida con `git commit`. El arnés SWE extraía
`git diff --cached` contra el `HEAD` nuevo, así que en `baseline_n30_v2` las
ediciones aparecían en el log pero el parche guardado era `0B`. La corrida se
detuvo y se marcó inválida; ahora se captura el commit base antes del agente y
se extrae `git diff --cached "$LAI_PATCH_BASE"`, cubierto con un test que
reproduce un commit interno. Los `no_patch` no se interpretan como incapacidad
del modelo. Se relanza `baseline_n30_v3` con binario congelado.
L-2026-235; `DOCS/PREREGISTRO_SWE_P3_BASELINE_2026-12-24.md` §6.

## 2026-12-24 — Documento externo: parámetros activados no son totales y cifra SWE no verificada

Un documento externo presentaba Qwen3-Coder-Next (verificado: **80B totales,
3B activados**, Apache-2.0) como modelo de 3B para GPU de consumo, y atribuía a
Nanbeige4.1-3B 30.5 en SWE-bench Verified; el paper arXiv completo y la ficha
HF primaria de Nanbeige no mencionan SWE-bench ni 30.5, y su `config.json` +
metadatos HF estiman ≈3.93B parámetros. Ninguno cumple ≤3B totales con
evidencia SWE verificada. Se documenta el triaje en
`DOCS/INVESTIGACION_SWE_SLM_2026-12-24.md` §7, no se adopta ningún modelo ni
dependencia y **la nota 14 sigue en 45**. L-2026-236; fuentes primarias
consultadas 2026-12-24.

## 2026-12-24 — S0: una instancia SWE-bench Verified no discrimina

La auditoría completa de las 30 instancias dio **29 válidas y 1 inválida**.
`django__django-10097` no puede usarse: el gold no resuelve (431/438
`FAIL_TO_PASS` pasan y 7 quedan en error), el no-op también deja 431/438 en
verde y las pruebas `URLValidator` que el gold corrige no están en
`FAIL_TO_PASS`. El veredicto global es **NO VÁLIDA para 30**. Se registra una
enmienda antes de evaluar las predicciones: muestra primaria de **29**
instancias S0-válidas, ambas ramas pareadas, y la puerta sigue exigiendo ≥6
ganancias netas y 0 regresiones (p=0,03125 a n=29). Evidencia:
`DOCS/MEDICION_S0_VALIDEZ_2026-12-24.md`; la categoría 14 sigue en 45.
L-2026-237.

## 2026-12-24 — P4: especialización real 3B negativa y control pareado

El piloto P4 entrenó Qwen2.5-3B con 328 parches gold reales del split `train`
(conan/celery/compose, repos disjuntos) y evaluó con Agentless block:
**0/29**. El control del **modelo base con el mismo andamiaje** también dio
**0/29**. El adaptador generó 20 parches frente a 18 del control, pero ninguno
resolvió: **0 ganancias y 0 regresiones**. La comparación inicial con el
baseline `lai auto` estaba confundida por el cambio de andamiaje; el control
la corrige. La especialización de 328 ejemplos no transfiere a estas 29 tareas
y **14 sigue en 45**. Siguiente vía: RAG de correcciones verificadas o más
datos/trayectorias reales, con pre-registro y control pareado.
L-2026-238; `DOCS/MEDICION_SWE_REAL_3B_2026-12-24.md`.

## 2026-12-24 — R1: recuperar contexto del mismo repo no mejora al 3B

R1 añadió fragmentos de otras funciones/archivos del mismo repositorio
(selección léxica `locate_hint`) al prompt de Agentless block. Resultado:
**0/29**, 11 parches y 18 vacíos, frente a 18 parches y 0 resueltas del
control. La recuperación offline era fuerte (`same_file@5` 0,973/0,751), pero
el contexto **no mejoró la corrección y redujo los parches**. R1 se ejecutó sin
pre-registro formal; se documenta como exploratorio y no mueve la nota 14.
L-2026-239; `DOCS/MEDICION_R1_SAME_REPO_2026-12-24.md`.

## 2026-12-24 — Errores propios en la calibración (L-2026-242..245)

Cuatro fallos míos, reconocidos y corregidos:

1. **Generalicé desde una referencia débil** (L-2026-242): afirmé que el
   protocolo de bloque era inalcanzable por el 0/5 de un router gratuito. El
   ancla real (`deepseek-v4.1-flash-fast`) **sí** resolvió con el mismo
   protocolo. Regla: medir el ancla declarada antes de juzgar dificultad.
2. **Leí 1/29 como capacidad** (L-2026-243) cuando **28/29** eran parches
   vacíos. Regla: sin tasa de vacías e infra, la corrida no es evidencia.
3. **Añadí un modo al motor y no al CLI** (L-2026-244): `--agentless-mode
   edits` falló por `argparse`. Regla: probar el comando completo.
4. **Gasté una ruta de pago con saldo mínimo** (L-2026-245): HTTP 402 en 19
   tareas que parecían fallos del modelo. Regla: verificar saldo y distinguir
   errores de proveedor.

La nota 14 **no subió** en ningún momento por estos errores: se corrigieron
antes de aceptar evidencia.

## 2026-12-24 — El andamiaje medía, no el modelo (L-2026-246/247)

- **28/29 vacías** con el ancla en Agentless `block` y `edits` (también con 1
  worker): el problema era el protocolo, no la concurrencia.
- Con un arnés agéntico, el mismo ancla resolvió **23/29**; al excluir tests del
  parche, **27/29**. El 3B local sigue en **0/29** con el arnés del proyecto.
- `apply_failed` no siempre es del modelo: los tests editados y un **salto de
  línea final** ausente producen "corrupt patch". Se reproduce con
  `git apply --check` dentro de la imagen antes de culpar al modelo.

## 2026-12-25 — T1a-E8: editar mejor no es resolver SWE (L-2026-248)

El LoRA T1a-E8, entrenado con 22 trayectorias verificadas y `assistant-only`,
subió el guardián local (L1 4/9→5/9, retenidos 0/8→3/8) pero obtuvo **0/6** en
Dev6 con **4/6** parches no vacíos. La mejora era de formato de edición y de una
familia de mutaciones, no de resolución de issues. Gate C falló, no se ejecutó
n=29 y la nota 14 sigue en **45**. Lección: no confundir `train_loss` ni el
banco de mutaciones con capacidad SWE; la puerta Dev6 es la que decide.
`DOCS/MEDICION_T1A_E8_2026-12-25.md`.

## 2026-12-25 — T1b: 6/6 parches, 0/6 resoluciones (L-2026-249)

T1b generó tres candidatos por tarea y los seleccionó con tests públicos, sin
oráculo oculto. Dev6: **6/6 parches, 0/6 resueltas**. `django-13417` resolvió
**2/2 F2P** pero rompió **27 P2P**: un casi-acierto que demuestra que el cuello
es la regresión, no solo la edición. La selección sin test oculto no basta; el
siguiente paso es usar el fallo público como feedback de reparación (T1c). La
nota 14 sigue en **45**. `DOCS/MEDICION_T1B_2026-12-25.md`.

## 2026-12-25 — T1c: el feedback público no basta (L-2026-250)

T1c añadió dos rondas de reparación usando el fallo de los tests públicos como
feedback. Dev6: **0/6 resueltas**, 5/6 parches. Sphinx y sympy aplicaron dos
rondas sin pasar F2P; `django-13417` perdió los 2/2 F2P que T1b había logrado.
Los tests públicos no sustituyen el test oculto del issue. No se corrigió a
mano ningún parche; todo se midió con el evaluador oficial. La nota 14 sigue en
**45**. `DOCS/MEDICION_T1C_2026-12-25.md`.

## 2026-12-25 — T1d: el self-test del 3B no selecciona (L-2026-251)

T1d generó un test desde el issue; reprodujo el fallo en 4 de 6 tareas, pero
ningún candidato de parche lo hizo pasar. Dev6: **0/6 resueltas**, 4/6 parches.
Un solo self-test del 3B es demasiado específico o incorrecto para usarlo como
oráculo. Se pre-registró T1e (consolidar 3 self-tests) como siguiente prueba;
si también falla, se cierra la línea. La nota 14 sigue en **45**.
`DOCS/MEDICION_T1D_2026-12-25.md`.

## 2026-12-25 — T1e: consolidar self-tests no arregla la señal (L-2026-252)

T1e generó 3 self-tests por tarea; los tres reprodujeron el fallo, pero ningún
candidato pasó ninguno. Dev6: **0/6 resueltas**, 5/6 parches. La cantidad de
self-tests no compensa su calidad ni sustituye el F2P oculto. Se cierra la línea
T1d/T1e y se pasa a cambiar de variable (modelo con entrenamiento SWE nativo).
La nota 14 sigue en **45**. `DOCS/MEDICION_T1E_2026-12-25.md`.

## 2026-12-27 — T2: mini-coder-1.7B con arnés propio (L-2026-253)

T2 usó `mini-coder-1.7b`, un modelo con 18,6 % publicado en SWE-bench Bash, con
un arnés bash propio de 20 pasos. Dev6: **0/6 resueltas**, 5/6 parches.
`django-13417` logró **2/2 F2P** pero rompió 25 P2P; el modelo dejó tests/repro
en el parche y tocó `pom.xml`. No se limpió ni corrigió nada a mano. El
resultado no refuta el model card: falta probar su arnés nativo mini-swe-agent
(T3). La nota 14 sigue en **45**. `DOCS/MEDICION_T2_MINI_CODER_2026-12-27.md`.

## 2026-12-27 — T3: el arnés nativo tampoco resuelve (L-2026-254)

T3 usó `mini-coder-1.7b` con mini-swe-agent nativo (100 pasos, dataset saneado).
Dev6: **0/6 resueltas**, 2/6 parches, 4 vacías, 0 infra; 26 min 29 s.
`django-13417` repitió **2/2 F2P** con P2P 0,911; `sympy-11618` no tocó F2P.
Ni el arnés propio (T2) ni el nativo (T3) convierten el acierto del test del
issue en una resolución. Se cierra la línea ≤3B probada; la nota 14 sigue en
**45**. `DOCS/MEDICION_T3_MINI_SWE_AGENT_2026-12-27.md`.

## 2026-12-28 — T4: pista determinista pasa Dev6, falla n=29 (L-2026-255)

T4 (`hint_search`) pasó Gate C en Dev6 con **2/6 resueltas** (`django-13417`,
`django-15814`) y 5/6 parches; sin embargo, en n=29 válidas resolvió **3/29**
(10,3 %; 2 por pista/guarda y 1 por fallback 3B), 22/29 parches, 7 vacías,
0 infra. Frente al baseline 0/29, McNemar exacto bilateral **p=0,25**: la
puerta exigía ≥6/29 y p<0,05, por lo que **no se cumple** y **la nota 14 sigue
en 45/100**. La validación pública solo cubrió Django; los demás repos usaron
fallback sin señal. Detalle: `DOCS/MEDICION_T4_HINT_SEARCH_2026-12-28.md`.

## 2026-12-28 — T4: desviaciones de pre-registro declaradas (L-2026-256)

El código final de T4 difirió del pre-registro en la forma de generar guardas,
la cobertura de validación pública (solo Django) y el criterio de fallback
(3B en vez de menor diff). Las diferencias se documentaron al cerrar la
corrida; no cambian el veredicto negativo (3/29 < 6/29). Lección: congelar
código y pre-registro juntos y declarar toda desviación de smoke/Dev6 antes de
lanzar n=29. Detalle: `DOCS/MEDICION_T4_HINT_SEARCH_2026-12-28.md` §4.
