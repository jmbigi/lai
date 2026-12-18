# Pre-registro: presupuesto de iteraciones (test-time compute) n=32 (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 17, 18, 19, 21, 22, 24, 25, 26.
**Requisito:** REQ-060. **Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Motivación medida (no opinada)

Los dos A/B anteriores dejan una brecha concreta y medida:

| Corrida | Brazo | Mutaciones válidas | Tareas resueltas |
|---|---|---:|---:|
| set congelado n=32 | base | 16/76 (21,1 %) | 3/32 |
| set congelado n=32 | v2 | 24/51 (47,1 %) | 2/32 |
| canario n=16 | base | 5/29 (17,2 %) | 0/16 |
| canario n=16 | v2 | 18/27 (66,7 %) | 1/16 |

Es decir: **el 47–67 % de las mutaciones del adaptado son válidas, pero solo
0–9 % de las tareas se cierran**. El cuello no está en emitir la edición, sino
en **iterar sobre el fallo**. Con `--max-iterations 4` el bucle apenas tiene
turnos para leer el error del test, corregir y volver a verificar.

La crítica de diseño experimental lo señala como eje propio: la **asignación
adaptativa de cómputo en inferencia** es una palanca reconocida para modelos
pequeños (Snell et al., arXiv:2408.03314; FrugalGPT, arXiv:2305.05176). Antes de
invertir en infraestructura adaptativa, hay que medir el efecto **bruto** de
dar más presupuesto.

## 2. Hipótesis

- **H-T1:** con 8 iteraciones (el doble), la tasa de tarea resuelta **sube**
  respecto a 4 iteraciones en al menos un brazo.
- **H-T2 (coste):** el coste por tarea resuelta **no** empeora más de 2×; si
  duplicar el presupuesto no convierte mutaciones válidas en tareas, el
  presupuesto no es la palanca y se descarta.
- **H-T3:** los errores de herramienta por ensayo no crecen proporcionalmente
  (si crecen, el modelo entra en bucles y el presupuesto se quema).

Predicción previa: subida modesta en el brazo adaptado (tiene más mutaciones
válidas que reparar) y nula o negativa en la base (sus 21 % de mutaciones
válidas dejan poco que reparar). Si no hay subida en ninguno, H-T1 se falsa y
se documenta que el 0,5B falla por **corrección**, no por presupuesto.

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Batería | `experiments/agentic_ab/tasks_v1.json` (32 tareas, SHA-256 `9612e0d2…`), la misma de la corrida de referencia |
| Brazos | base `:18080` vs v2 `:18081`, mismo binario, mismo perfil `atomic`, ctx 8192, temp 0,2 |
| **Tratamiento** | `--max-iterations 8` |
| **Referencia** | `--max-iterations 4` ya medido (`ab-n32-metrics.json`, 3/32 vs 2/32) |
| Comparación | entre corridas, misma batería y binario; **se declara** que no es pareado a nivel de ensayo |
| Gate | `--preflight 4` |
| n | 32 pares |
| Criterio | idéntico: aceptación + artefacto + verificador oculto |
| Secundarias | mutaciones válidas, errores, p50/p95, segundos por éxito |
| Control de deriva | mismo binario (SHA-256 en el JSON) y servidores ya en marcha |

## 4. Regla de decisión

1. Si H-T1 y H-T2 se cumplen → el presupuesto es una palanca real; se
   documenta con números y se propone asignación adaptativa (gastar más solo
   cuando hay una mutación válida y el test falla).
2. Si H-T1 se falsa → se publica negativo: el 0,5B no falla por falta de
   turnos; el siguiente paso es corrección/reparación guiada, no más cómputo.
3. En ambos casos **la nota 13 no sube** con esta sola corrida: es una variable
   de arnés medida, no una mejora de especialización.

## 5. Límites declarados

- Comparación entre corridas (no pareada por ensayo): hay varianza de servidor
  y de caché KV entre corridas. Se mitiga con el mismo binario, misma batería
  y ejecución contigua; no se elimina.
- Un solo modelo y un solo set; el canario no se repite aquí por coste.
- No se mide energía; el recurso es wall-clock.

## 6. Referencias

Snell et al., *Scaling LLM Test-Time Compute Optimally* (arXiv:2408.03314);
FrugalGPT (arXiv:2305.05176); Reflexion (arXiv:2303.11366); Agentless
(arXiv:2407.01489). Cobertura global en `DOCS/FUENTES_GLOBALES_2026-12-17.md`.
Las cifras externas son contexto, no resultados de lai.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
