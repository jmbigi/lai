# Rebuild de llama.cpp para entrenamiento (P0.5, autorizado) — 2026-12-09

**Propósito:** desbloquear F2 (entrenamiento real) sin romper el llama.cpp que
ya funciona.
**Reglas:** P0.3 (no destruir), P0.5 (tocar el entorno solo con autorización
explícita), P1.9 (aislamiento), P1.28 (verificar destino antes de escribir).

---

## 1. Qué se hizo y qué NO

| Acción | Estado |
|---|---|
| Build **nuevo** en `~/llama.cpp/build-train` | ✅ hecho |
| `~/llama.cpp/build` (el que usa el día a día) | ✅ intacto |
| `~/.local/bin/llama-*` | ✅ intacto |
| `sudo`, `apt`, instalación de paquetes | ❌ no se usó |
| Sobrescribir binarios existentes | ❌ no se hizo |

El binario nuevo se invoca por ruta explícita
(`LAI_FINETUNE_BIN=$HOME/llama.cpp/build-train/bin/llama-finetune`), así que
cualquier otro flujo sigue usando el de siempre.

## 2. Configuración del build

```bash
cmake -B build-train \
  -DCMAKE_BUILD_TYPE=Release \
  -DLLAMA_BUILD_TESTS=ON \
  -DLLAMA_BUILD_EXAMPLES=ON \
  -DGGML_OPENMP=ON \
  -DGGML_CUDA=OFF \
  -DLLAMA_CURL=OFF \
  -DGGML_NATIVE=ON
cmake --build build-train -j 14 --target llama-finetune llama-quantize llama-server
```

Resultado: los tres binarios compilan sin errores. `llama-server` del build nuevo
carga y sirve modelos (verificado por HTTP).

## 3. Resultado sobre el bloqueo (el dato importante)

El rebuild **no** arregló el fallo de entrenamiento. Con `ggml-backend.cpp:1711`
fuera del control de la configuración de build, la causa real estaba en la
documentación del propio upstream:

> «So far finetuning is technically functional (for **FP32 models** and limited
> hardware setups) but the code is very much WIP.»
> — `llama.cpp/examples/training/README.md`

Los GGUF disponibles estaban **cuantizados**, y el entrenador exige pesos FP32.
Por eso el grafo de entrenamiento no encontraba backend para una operación
(`GGML_ASSERT(*cur_backend_id != -1)`): no era OpenMP ni CUDA.

## 4. Qué se probó después

1. `llama-quantize --allow-requantize <blob> q15-f16.gguf F16` — **funciona**
   (934,69 MiB → 2.944,68 MiB; 9,1 s). Ojo: de-cuantizar no recupera calidad
   perdida; solo cambia el tipo de almacenamiento.
2. `lai specialist train` sobre el F16 con `LAI_FINETUNE_BIN` apuntando al build
   nuevo — arranca y entrena (ver `DOCS/ESTADO_ENTRENAMIENTO_2026-12-09.md`).

## 5. Cómo revertir

```bash
# El build nuevo es un directorio aislado: basta con no volver a usarlo.
rm -r ~/llama.cpp/build-train    # requiere confirmación (P0.3)
```

Nada del sistema depende de él. El `build/` original y `~/.local/bin` siguen
siendo los que usa el resto del entorno.

## 6. Estado de la autorización

La reconstrucción se hizo con autorización explícita del operador en esta sesión
(«Reconstruir llama.cpp con entrenamiento y backend válido»), dentro de su
directorio personal y sin `sudo`. No se modificó ningún paquete del sistema.

## 7. Pendiente

- Medir si el entrenamiento FP32 de 1,5B cabe en 15 GB de RAM sin OOM y cuánto
  tarda (en curso al escribir esto).
- Si no cabe, el siguiente paso es un modelo menor (el 725M local no carga) o
  `gradient checkpointing`, que `llama-finetune` no expone: habría que usar otro
  entrenador y eso es otra decisión.