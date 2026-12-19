# Pre-registro: especializar Qwen2.5-Coder-1.5B (≤3B) (2026-12-18)

> **DESCARTADO (2026-12-19).** El operador indicó que el proyecto debe usar
> **modelos más livianos, no más pesados**. Este pre-registro se conserva como
> registro de la decisión y **no se ejecutó**; los pesos parciales descargados se
> movieron a un directorio temporal y no se usan.

**Regla 18.** **Reglas:** 0, 10, 12, 14, 17, 18, 19, 21, 22, 24, 26.
**REQ-013 / REQ-060. Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de entrenar y medir.

---

## 1. Por qué 1.5B y no más 0,5B

Evidencia acumulada en este repositorio:

| Base | `tasks_v1` | canario v1 | ¿Especializable? |
|---|---:|---:|---|
| 0,5B | 3/32 | 1/16 | no: techo de capacidad |
| **1.7B** | **28/32** | **12/16** | sí (cierra tareas) |
| 7b | 31/32 | 14/16 | sí, pero 8 GB VRAM |

Y los adaptadores sobre 0,5B (v2 fiabilidad de acción; v3 contenido) **no
cerraron tareas**. Conclusión medida: especializar sobre una base que ya cierra.

`Qwen2.5-Coder-1.5B-Instruct` (Apache-2.0, 1.5B ≤3B) es un candidato local que
cumple Regla 19 y cabe con holgura en la GPU para LoRA.

## 2. Hipótesis

- **H-S1 (principal):** un LoRA sobre 1.5B **cierra más tareas** que el mismo
  1.5B sin adaptador en `tasks_v1` (n=32) y no empeora en `canary_v2` (n=16).
- **H-S2:** no degrada la fiabilidad de acción (mutaciones válidas).
- **H-S3:** no empeora el coste (s/éxito) de forma desproporcionada.

Predicción honesta: con 1.5B el margen es mayor que con 0,5B; si el adaptador
aprende el contenido exacto (dataset v3 + tool-call), puede superar a su base.
Si no, se publica negativo y la nota 13 no sube.

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Base | `Qwen2.5-Coder-1.5B-Instruct` (HF, Apache-2.0), descargado a `models/hf/` |
| Datos | 1 204 ejemplos: 664 tool-call + 540 contenido exacto (mismo dataset de v3) |
| Método | LoRA r16/α32, lr 5e-5, 3 épocas, GPU, semilla 42, max_seq_len 512 |
| Serving | GGUF base q4_k_m + `--lora` del adaptador, puerto 18083 |
| Brazos | base 1.5B (:18083 sin LoRA) vs adaptado 1.5B (:18084 con LoRA) |
| Baterías | `tasks_v1` (32) y `canary_v2` (16) |
| Config del arnés | `atomic`, 4 iteraciones, ctx 8192, temp 0,2, `--preflight 4` |
| Comparación | pareada por tarea; McNemar exacto |
| n | 32 + 16 pares |

## 4. Regla de decisión

1. Si H-S1 se cumple en `tasks_v1` con McNemar p<0,05 y no empeora en el canario
   → **subir nota 13 a 55** (mejora de capacidad medida sobre una base ≤3B),
   documentando n y límites.
2. Si mejora solo de forma direccional (p≥0,05) → mantener 50 y publicar el
   indicio; planificar n mayor.
3. Si no mejora o empeora → publicar negativo; la nota no sube. Si el adaptador
   degrada el formato, no se despliega.
4. Cualquier resultado con n<30 se etiqueta PRELIMINAR.

## 5. Límites

- Una receta de entrenamiento (no se hace búsqueda de hiperparámetros).
- Datos de plantilla; el contenido exacto cubre 5 familias.
- Medición en CPU/GPU local; el 1.5B en GPU puede diferir de un despliegue CPU.
- La conversión HF→GGUF y LoRA→GGUF ya está validada (2026-12-17).

## 6. Referencias

Distilling Step-by-Step (arXiv:2305.02301), MiniCPM (arXiv:2404.06395), Qwen2.5
(arXiv:2412.15115), Regla 19 (≤3B). Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y entrenamiento 100 % locales.
