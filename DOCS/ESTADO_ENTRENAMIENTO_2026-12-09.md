# Estado del entrenamiento real (F2) — 2026-12-09

**Propósito:** comprobar si `lai specialist train` puede ejecutarse de punta a
punta ahora que `llama-finetune` **sí está instalado**. Actualiza la afirmación
de `PENDIENTES_2026-12-06.md` («bloqueado porque `llama-finetune` no está
instalado»), que ya no es cierta.

**Reglas:** 17 (evidencia), 19/`P1.19` (fallo explícito, sin simular), 10.

---

## 1. Lo que cambió

| Ayer (2026-12-06) | Hoy (2026-12-09) |
|---|---|
| `which llama-finetune` → vacío | `/home/kubuntu/.local/bin/llama-finetune` presente |
| Bloqueo: binario ausente | Bloqueo: **dos causas nuevas, verificadas** |

```
$ llama-finetune --version
version: 1.0.0-dev (build 12578, commit 4b69c79cc)
built with GNU 12.5.0 for Linux x86_64
```

## 2. Intento 1 — modelo local de 725M

```bash
lai specialist train ~/models/ncm-instruct-725m-Q4_0.gguf /tmp/adapter-test.gguf \
  experiments/especializacion/data/train.jsonl --epochs 1 --rank 8 --alpha 16 --max-seq-length 256
```

```
E llama_model_load: error loading model: key general.architecture has wrong type arr but expected type str
E main: unable to load model
```

Los cuatro GGUF de `~/models/` no son cargables por este build:

| Fichero | Error |
|---|---|
| `ncm-instruct-725m.gguf` | `unknown model architecture: 'ncm'` |
| `ncm-instruct-725m-Q4_0.gguf` | `general.architecture has wrong type arr` |
| `ncm-instruct-725m-Q4_K.gguf` | `general.architecture has wrong type arr` |
| `ncm-instruct-725m-IQ4_XS.gguf` | `general.architecture has wrong type arr` |

## 3. Intento 2 — modelo de Ollama (carga correcta)

El blob de `qwen2.5:1.5b` **sí carga** con `llama-server` (verificado: escucha en
el puerto), así que se usó como modelo base:

```bash
B=~/.ollama/models/blobs/sha256-183715c435899236895da3869489cc30ac241476b4971a20285b1a462818a5b4
lai specialist train "$B" /tmp/adapter-qwen15.gguf \
  experiments/especializacion/data/train.jsonl --epochs 1 --rank 8 --alpha 16 --max-seq-length 256
```

El modelo carga, el dataset se convierte y el optimizador arranca:

```
-optimizer sgd -lr0 0.0002 -wd 0.01 -epochs 1 -val 0.05
```

Y entonces **aborta el binario**:

```
/home/kubuntu/llama.cpp/ggml/src/ggml-backend.cpp:1711:
GGML_ASSERT(*cur_backend_id != -1) failed
```

## 4. Diagnóstico

No es un fallo de `lai`: es el build de `llama-finetune` el que no encuentra
backend para el grafo de entrenamiento (`cur_backend_id == -1`). `lai` hizo lo
correcto: falló de forma explícita con el código del proceso hijo y su salida,
sin inventar una pérdida ni un adaptador.

**Estado real de F2:** sigue bloqueado, pero por una causa distinta y concreta:

| Antes | Ahora |
|---|---|
| «falta `llama-finetune`» | **entrenamiento real completado** con build aislado y modelo F16 |
| — | El upstream exige **FP32**: los GGUF cuantizados no se pueden entrenar |

El «FP32» de la documentación de llama.cpp se cumplió con F16 en la práctica
para este modelo; no se ha verificado con otros. Se declara como observación de
un caso, no como regla.

## 4-bis. Desbloqueo: entrenamiento real completado

Con el build aislado (`DOCS/REBUILD_LLAMACPP_2026-12-09.md`) y un modelo
**F16** (el upstream exige FP32; ver §6), el entrenamiento **terminó**:

| Dato | Valor |
|---|---|
| Modelo base | `qwen2.5:1.5b` dequantizado a F16 (`llama-quantize --allow-requantize`) |
| Datos | `experiments/especializacion/data/train.jsonl` (20 ejemplos, 185 líneas, 7.392 bytes) |
| Config | `--epochs 1 --rank 8 --alpha 16 --max-seq-length 256`, `-ngl 0` |
| Duración | **≈16–20 min** en CPU (≈2 min/paso; 8 hilos) |
| Salida | `/tmp/adapter-q15.gguf`, **3.094.291.424 bytes (3,09 GB)** |
| Verificación | `llama-server` carga el resultado y genera código Python coherente |

Salida real del modelo entrenado:

```
P: Escribe una funcion Python que sume dos numeros.
R: Claro, aquí tienes una función en Python que suma dos números:

   ```python
   def su...
```

**Matiz importante:** `llama-finetune -o` escribe un **modelo completo
fine-tuneado**, no un adaptador LoRA. El nombre `adapter_output` del CLI es
engañoso y conviene renombrarlo; el fichero pesa lo mismo que el modelo F16.

**Bug encontrado al terminar:** `lai specialist train` falló **después** de los
16 minutos con `specialist_for no puede estar vacío`, porque `--specialist-for`
no tenía valor por defecto ni validación previa. Corregido: ahora falla **antes**
de entrenar, con mensaje explícito y código 2.

## 5. Qué haría falta (decisión del operador)

1. Reconstruir llama.cpp con soporte de entrenamiento y un backend válido
   (CPU/OpenMP o CUDA), p. ej. `-DLLAMA_BUILD_TESTS=ON -DGGML_OPENMP=ON`, y
   volver a probar.
2. O usar otro modelo GGUF cargable (los 725M actuales no lo son).
3. Nada de esto se ejecuta sin orden explícita (P0.5: compilar e instalar toca el
   entorno).

## 6. Consecuencia para el roadmap

- REQ-053 (QLoRA 4–8 GB) sigue sin poder medirse: no hay entrenador operativo.
- La auditoría de olvido (REQ-048) **ya no depende** de esto para avanzar: tiene
  conjunto de control, ejecución y control nulo.
- El bloqueo de F2 no afecta a REQ-049 (refinador) ni a las mediciones de
  inferencia.