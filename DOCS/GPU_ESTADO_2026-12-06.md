# GPU del equipo: estado y qué implica para modelos pequeños

**Fecha:** 2026-12-06 · **Ámbito:** diagnóstico de solo lectura.

## 1. Hardware

| Componente | Modelo | Estado |
|---|---|---|
| GPU discreta | NVIDIA GA104M — **RTX 3070 Mobile / Max-Q** (8 GB) | presente, **no usable por CUDA ahora** |
| GPU integrada | AMD Cezanne (Radeon Vega) | visible por Vulkan |
| CPU | 16 hilos | es la que se está usando |

## 2. Por qué Ollama usa CPU

```text
$ nvidia-smi
Failed to initialize NVML: Driver/library version mismatch
NVML library version: 580.196
```

Diagnóstico exacto:

| Pieza | Versión |
|---|---|
| Módulo del kernel **cargado** (`/proc/driver/nvidia/version`) | **580.178.04** |
| Módulo **compilado en disco** (`modinfo nvidia`) | **580.196.07** |
| Librerías (`libnvidia-ml.so.580.196.07`) | **580.196.07** |

El paquete se actualizó (`nvidia-dkms-580-open 580.196.07`) y DKMS compiló el
módulo nuevo, pero el kernel sigue ejecutando el anterior hasta que se recarga.
Hasta entonces `libnvidia-ml` (196) y el driver (178) no coinciden y toda la
pila CUDA falla. Vulkan ve solo la iGPU AMD porque el ICD de NVIDIA depende del
mismo driver.

**No se ha tocado nada del sistema** (P0.5 prohíbe actualizar el SO o módulos
sin orden explícita del operador).

## 3. Cómo se arregla (requiere decisión del operador)

Cualquiera de estas dos, ambas con reinicio o recarga de módulos:

```bash
# Opción A: recargar el módulo (requiere root y cerrar sesión gráfica)
sudo modprobe -r nvidia_uvm nvidia_drm nvidia_modeset nvidia && sudo modprobe nvidia

# Opción B: reiniciar el equipo (el módulo 580.196.07 ya está en disco)
```

No se ejecuta aquí: `sudo` está prohibido por P0.5 y una recarga del módulo
gráfico puede tumbar la sesión.

## 4. Qué cambia si se arregla

Medido en este equipo **sin GPU** (Ollama en CPU, carga liberada):

| Modelo | Velocidad observada |
|---|---|
| `qwen3:1.7b` | ≈ 2.9 tok/s |
| `qwen3:8b` | ≈ 0.5 tok/s (con carga) |

Con la RTX 3070 funcionando, un modelo de 1–8B cuantizado pasa a decenas de
tok/s. Eso reduce el coste de las campañas, no cambia el método.

## 5. Por qué el objetivo (modelos pequeños y especializados) no depende de esto

La estrategia del proyecto es **especializar modelos pequeños**, y eso tiene dos
consecuencias que hacen la GPU prescindible:

1. **Entrenamiento LoRA en CPU es viable para modelos de 725M–1B.** El
   `llama-finetune` de llama.cpp corre con `-ngl 0`. Un especialista de 725M se
   entrena en minutos, no horas.
2. **La inferencia de un especialista pequeño es barata incluso en CPU.** Un
   modelo de 725M–1.7B a 3 tok/s sigue siendo usable para tareas acotadas con
   contrato, que es justo el caso de uso.

La GPU acelera la **búsqueda** (generar muchos candidatos para filtrar por
contrato) y las campañas de evaluación. No es lo que decide si el método
funciona.

## 6. Lo que se está haciendo en su lugar

- `llama-finetune` compilado **en espacio de usuario** (`llama.cpp/build-cpu`,
  `GGML_CUDA=OFF`), sin instalar nada en el sistema ni usar `sudo`.
- Modelo base pequeño ya disponible: `ncm-instruct-725m.gguf` (GGUF v3, F16,
  1.48 GB), adecuado para LoRA en CPU.
- Dataset de entrenamiento **verificado por contrato** ya generado
  (`train.jsonl`, 6 muestras, 18/18 casos de contrato y 8/8 ocultos).

Con eso, F2 (entrenamiento real) deja de estar bloqueado por software y pasa a
depender solo de tiempo de CPU.

## 7. Resumen

| Pregunta | Respuesta |
|---|---|
| ¿Hay GPU? | Sí, RTX 3070 Mobile 8 GB |
| ¿Se está usando? | No: módulo del kernel desactualizado (178 vs 196) |
| ¿Se puede arreglar? | Sí, recargando el módulo o reiniciando; requiere al operador |
| ¿Bloquea el objetivo? | No: los especialistas pequeños se entrenan y ejecutan en CPU |
| ¿Para qué sirve la GPU? | Acelerar generación de candidatos y campañas de evaluación |
