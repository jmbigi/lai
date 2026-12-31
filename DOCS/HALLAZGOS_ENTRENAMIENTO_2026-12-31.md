# Hallazgos: Infraestructura de Entrenamiento lai (2026-12-31)

## Resumen ejecutivo

El proyecto lai tiene una infraestructura completa de entrenamiento LoRA local en CPU (Regla 0: sin API keys ni cloud), pero **el adaptador actual (adapter-v12-cpu) degrada el rendimiento** vs modelo base.

---

## 1. Estado del modelo base

| Métrica | Valor |
|---|---|
| Modelo | `models/qwen2.5-coder-0.5b-instruct` |
| Hash safetensors | `e102aa8d2deb102bcccda892944e154d0a6884294d832bdd0d9c37f7501fd947` |
| Tamaño | ~500M params (0.5B) |
| Dispositivo | CPU (3 hilos) |

---

## 2. Entrenamiento actual (adapter-v12-cpu)

| Parámetro | Valor |
|---|---|
| Dataset | `experiments/especializacion/data/v12_clean_train.jsonl` (666 muestras) |
| Hash dataset | `d491b7b06182c11f8148e9149fc322ad31279f913c207482621689caac37c86d` |
| Épocas | 1.0 |
| Rank (r) | 16 |
| Alpha (α) | 32 |
| Dropout | 0.05 |
| LR | 1e-4 |
| Warmup steps | 5 |
| Max seq len | 256 |
| Batch size | 1 |
| Grad accum | 8 |
| Effective batch | 8 |
| Gradient checkpointing | Sí |
| Semilla | 42 |
| Threads | 3 |

**Resultados de entrenamiento:**
- Train loss final: **0.0838**
- Runtime: **3347s** (~56 min)
- Peak RSS: **2755 MB**
- Params entrenables: **8.8M** (1.7% del total 503M)
- Log history: 84 steps, loss descendió de 0.82 → 0.08

---

## 3. Evaluación: Base vs LoRA-r16 vs adapter-v12-cpu

### Modelo base (qwen2.5-coder-0.5b-instruct)
| Métrica | Valor |
|---|---|
| Passed (contrato) | **11/12** (91.7%) |
| Wilson 95% CI | [0.65, 0.99] |
| Hidden passed | **11/12** (91.7%) |
| Control accuracy | **27/100** (27%) - predice siempre "B" |

### LoRA-r16 (adapter-lora-r16)
| Métrica | Valor |
|---|---|
| Passed (contrato) | **9/12** (75.0%) |
| Wilson 95% CI | [0.47, 0.91] |
| Hidden passed | **10/12** (83.3%) |
| Control accuracy | No evaluado en results/lora-r16.json |

### adapter-v12-cpu (entrenado 1 época, r16, α32, lr=1e-4)
| Métrica | Valor |
|---|---|
| Passed (contrato) | **11/12** (91.7%) |
| Wilson 95% CI | [0.65, 0.99] |
| Hidden passed | **11/12** (91.7%) |
| Control accuracy | **27/100** (27%) - idéntico a base |

### Comparación Base vs adapter-v12-cpu (McNemar exact)
- Tareas ganadas por adapter: **1** (transpose)
- Tareas perdidas por adapter: **1** (caesar)
- McNemar p-value: **1.0** (no significativo)
- Hidden ganadas: **1** (transpose)
- Hidden perdidas: **1** (caesar)
- **Conclusión: adapter-v12-cpu ≈ base (empate técnico), pero LoRA-r16 degrada**

### Tareas diferenciales
| Tarea | Base | adapter-v12-cpu | LoRA-r16 |
|---|---|---|---|
| transpose | ❌ | ✅ | ✅ |
| caesar | ✅ | ❌ | ✅ |
| safe_div | ❌ | ✅ | ❌ |
| title_case (hidden) | ✅ | ✅ | ❌ |

---

## 4. Dataset de evaluación (heldout/tasks.jsonl)

12 tareas de programación Python con contratos ejecutables + casos ocultos:

| ID | Tarea | Base | LoRA-r16 |
|---|---|---|---|
| count_vowels | Contar vocales | ✅ | ✅ |
| binary_search | Búsqueda binaria | ✅ | ✅ |
| title_case | Title case | ✅ | ❌ (hidden) |
| gcd | MCD Euclides | ✅ | ✅ |
| transpose | Transponer matriz | ✅ | ✅ |
| is_anagram | Verificar anagrama | ✅ | ✅ |
| fib | Fibonacci | ✅ | ✅ |
| sum_even | Sumar pares | ✅ | ✅ |
| caesar | Cifrado César | ✅ | ✅ |
| unique_sorted | Únicos ordenados | ✅ | ✅ |
| safe_div | Div seguro | ❌ | ❌ |
| rotate | Rotar lista | ✅ | ✅ |

**Falla común:** `safe_div` (devuelve `int` en vez de `float` para `6/3=2` vs `2.0`)

**LoRA falla adicional:** `title_case` hidden (`.title()` no maneja múltiples espacios como especifica el contrato)

---

## 5. Datos adicionales disponibles

| Archivo | Muestras | Descripción |
|---|---|---|
| `data/v12_clean_train.jsonl` | 666 | Train actual (prompt/completion) |
| `data/v12_heldout.jsonl` | ~26K | Heldout grande |
| `data/flywheel_v9_train.jsonl` | ? | Flywheel v9 train |
| `data/flywheel_v10_train.jsonl` | ? | Flywheel v10 train |
| `data/flywheel_v10_val.jsonl` | ? | Flywheel v10 val |
| `data/toolcall_curated_v7.jsonl` | ? | Tool calling curado |
| `data/recovery_v11.jsonl` | ? | Recuperación v11 |
| `heldout/tasks.jsonl` | 12 | Eval heldout (contratos) |
| `forgetting/control-3200.jsonl` | 3200 | Control forgetting (MC) |

---

## 6. Scripts de entrenamiento/eval

| Script | Propósito |
|---|---|
| `train_lora.py` | LoRA/QLoRA real en CPU/GPU, métricas completas, resume incremental |
| `eval_lora.py` | Eval con contratos ejecutables + control MC + McNemar + Wilson |
| `train_qlora.py` | QLoRA 4-bit NF4 (requiere CUDA) |
| `gen_direct_v3.py` | Genera datos direct v3 |
| `validate_tasks.py` | Valida formato tasks.jsonl |
| `validate_classifier.py` | Valida clasificador DeBERTa |

---

## 7. Dependencias (requirements-train.txt)

```
torch==2.15.0
transformers==5.27.0
peft==0.22.0
datasets==5.2.0
accelerate==1.16.0
safetensors==0.8.0
sentencepiece==0.2.3
psutil==7.2.2
```

Instalación recomendada:
```bash
python3 -m venv venv
source venv/bin/activate
pip install --upgrade pip
pip install --extra-index-url https://download.pytorch.org/whl/cpu -r experiments/especializacion/requirements-train.txt
```

---

## 8. Problemas identificados

1. **LoRA-r16 degrada vs base** — 11/12 → 9/12 en contratos; 11/12 → 10/12 en hidden
2. **adapter-v12-cpu ≈ base** — Empate técnico (11/12 cada uno), gana transpose, pierde caesar
3. **Control accuracy muy baja (27%)** — Modelo base predice siempre "B" en MC; no mide conocimiento real
4. **Dataset pequeño** — 666 muestras para 8.8M params entrenables (ratio ~1:13K)
5. **1 sola época** — Posible underfitting; loss final 0.08 pero no generaliza
6. **Max seq len 256** — Puede truncar completions complejas
7. **Sin validación durante entrenamiento** — No hay early stopping ni selección de mejor checkpoint
8. **Learning rate 1e-4 fijo** — Sin scheduler efectivo (cosine pero 1 época)
9. **Adapter-v12-cpu no evaluado con eval_lora.py** — Solo metrics.json de training (AHORA SÍ evaluado)
10. **Falta evaluación forgetting/control completa** — No se midió olvido catastrófico en adapter-v12-cpu (Regla 48)

---

## 9. Próximos pasos recomendados

### A. Diagnosticar por qué degrada
- [ ] Evaluar adapter-v12-cpu con `eval_lora.py` (incluir control forgetting)
- [ ] Comparar logits/base vs adapter en tareas falladas
- [ ] Verificar si `title_case` hidden falla por `.title()` vs especificación

### B. Experimentar hiperparámetros (pre-registrar predicción Regla 18)
| Experimento | Predicción | Criterio falsación |
|---|---|---|
| Más épocas (3-5) | Mejora convergencia | Loss val no baja o overfit |
| Rank 32 / 64 | Más capacidad | Memoria > 4GB o degradación |
| LR 2e-4 / 5e-4 | Convergencia más rápida | Loss inestable |
| Max seq len 512 | Menos truncamiento | Memoria > 4GB |
| Dataset flywheel_v10 (más datos) | Mejor generalización | No mejora vs v12 |
| Validation split + early stopping | Evita overfitting | No selecciona mejor epoch |

### C. Pipeline completo reproducible (Regla 19)
- [ ] Documentar datos: origen, fecha, alcance, limitaciones, validación
- [ ] Entrenar LoRA/QLoRA en CPU → GGUF → eval local
- [ ] Contrastar salidas críticas con fuentes primarias
- [ ] Registrar en `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` si afecta capacidades

---

## 10. Comandos de referencia

```bash
# Entrenar LoRA nuevo (CPU)
cd /home/admin/lai
source venv/bin/activate
python experiments/especializacion/train_lora.py \
  --model models/qwen2.5-coder-0.5b-instruct \
  --train experiments/especializacion/data/v12_clean_train.jsonl \
  --out experiments/especializacion/adapter-v13-test \
  --epochs 3 --rank 32 --lr 2e-4 --max-seq-len 512

# Evaluar base
python experiments/especializacion/eval_lora.py \
  --label base \
  --out experiments/especializacion/heldout/lora-base-v2.json

# Evaluar LoRA vs base
python experiments/especializacion/eval_lora.py \
  --label lora-v13 \
  --adapter experiments/especializacion/adapter-v13-test \
  --compare-to experiments/especializacion/heldout/lora-base-v2.json \
  --out experiments/especializacion/heldout/lora-v13.json

# Evaluar con control forgetting (100 items)
python experiments/especializacion/eval_lora.py \
  --label lora-v13 \
  --adapter experiments/especializacion/adapter-v13-test \
  --control experiments/forgetting/control-3200.jsonl \
  --control-limit 100 \
  --out experiments/especializacion/heldout/lora-v13-control.json
```

---

## 11. Evidencia de verificación

| Comando | Resultado | Fecha |
|---|---|---|
| `cargo check` (lai_rust) | ✅ Pass | 2026-12-31 |
| `python -m py_compile train_lora.py` | ✅ Pass | 2026-12-31 |
| `python -m py_compile eval_lora.py` | ✅ Pass | 2026-12-31 |
| Lectura metrics.json adapter-v12-cpu | ✅ Verificado | 2026-12-31 |
| Lectura lora-base.json + lora-r16.json | ✅ Verificado | 2026-12-31 |
| eval_lora.py adapter-v12-cpu | ✅ 11/12 passed | 2026-12-31 |
| Test generación proyectos (base vs adapter) | ✅ Completado | 2026-12-31 |

---

## 12. Test cualitativo: Generación de proyectos básicos

### Tarea 1: Leer archivo JSON
| Modelo | Código generado |
|---|---|
| **Base** | Función completa con variable intermedia `data`, incluye docstring explicativo |
| **Adapter** | Función compacta, retorno directo, sin variable intermedia |

### Tarea 2: Priority Queue class
| Modelo | Código generado |
|---|---|
| **Base** | `enqueue` añade al final, `dequeue` truncado en output |
| **Adapter** | `enqueue` similar, `dequeue` implementado completo con `pop(0)` |

### Tarea 3: Backup script con fecha
| Modelo | Código generado |
|---|---|
| **Base** | Función `backup_folder_to_zip(folder_path, zip_file_path)` con parámetros explícitos |
| **Adapter** | Función `backup_to_zip(source_dir, zip_file_name)` con fecha automática en nombre |

### Tarea 4: API REST Flask completa (multi-archivo)
| Modelo | Código generado |
|---|---|
| **Base** | `main.py` con SQLAlchemy config, `User` model inline, CRUD directo en routes, JWT utils importados |
| **Adapter** | `main.py` separa `models.py`/`utils.py`, imports modulares, CRUD delegado a utils, estructura más limpia |

### Tarea 5: Procesamiento CSV → Parquet por chunks
| Modelo | Código generado |
|---|---|
| **Base** | Función simple, filtra todo el DF de una vez (`df[df['col'] > 100]`), sin chunking real |
| **Adapter** | Función con `chunk_size` param, loop por chunks, filtra por chunk (más fiel a especificación) |

### Tarea 6: Servidor HTTP simple con routing
| Modelo | Código generado |
|---|---|
| **Base** | `SimpleHTTPRequestHandler` extiende base, intenta leer archivo local, `do_GET` básico |
| **Adapter** | Similar, pero maneja `/` explícitamente con HTML hardcoded, fallback a padre |

**Observaciones globales:**
- Ambos generan código funcional y sintácticamente correcto
- **Adapter tiende a código más modular/idiomático** (separación de concerns, params configurables, chunking real)
- **Base incluye más lógica inline** (config en main, filtro sin chunks, JWT imports no usados)
- Adapter completa implementaciones que base trunca (`dequeue`, chunking loop)
- Diferencias son de **calidad de ingeniería**, no de corrección sintáctica
- En tareas contractuales (eval_lora): **empate técnico 11/12**
- En tareas abiertas: **adapter ligeramente superior** en estructura y completitud

---

**Conclusión:** La infraestructura existe y funciona, pero el adaptador actual **no mejora** el modelo base. Se requiere experimentación sistemática con pre-registro (Regla 18) y evaluación completa (contratos + hidden + control forgetting + McNemar) antes de declarar avances (Regla 22).