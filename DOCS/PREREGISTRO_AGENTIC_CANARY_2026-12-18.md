# Pre-registro: canario de generalización n=16 (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 17, 18, 19, 21, 22, 24, 25, 26.
**Requisito:** REQ-060. **Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar la corrida del canario.

---

## 1. Por qué un canario

La revisión del plan señaló que **un solo set congelado no generaliza**: las 32
tareas de `tasks_v1.json` ya se usaron en un piloto para corregir el arnés y sus
familias son cinco patrones muy repetidos. Medir solo ahí confunde
«especialización» con «ajuste al set».

Este canario usa **familias que no aparecen** en `tasks_v1.json`:

| v1 (set congelado) | canario |
|---|---|
| crear texto exacto | añadir línea / quitar línea |
| crear función | añadir función a módulo existente |
| corregir función | corregir operador / off-by-one / método / acceso a dict |
| editar texto | cambiar argumento por defecto |
| multilínea / JSON | clase con método / dos funciones / línea CSV / recursión con caso base |

Fue creado **después** del entrenamiento del adaptador v2 (14 dic). No puede
garantizar ausencia de solapamiento con el preentrenamiento del modelo base, y
eso se declara; sí garantiza que **no** es el set con el que se ajustó el arnés
ni el adaptador de esta campaña.

## 2. Hipótesis

- **H-C1:** en familias nuevas, el adaptador v2 **no** supera a la base
  (replicar el resultado del set congelado: sin diferencia detectable).
- **H-C2 (mecanismo):** ambos brazos siguen produciendo **mutaciones válidas**
  (indicador leading) aunque el éxito de tarea sea bajo; si un brazo es 0 en
  mutaciones válidas, el gate de preflight aborta.

Predicción previa: empate con tasas bajas (≤ 25 %), coherente con el techo
conjunto medido. Si el adaptador gana de forma grande en familias nuevas, sería
evidencia **a favor** de generalización (y habría que revisar la nota 13 con
esa evidencia, no con la del set congelado).

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Batería | `experiments/agentic_ab/canary_v1.json`, **16 tareas**, SHA-256 `b937c112…` |
| Validez | `python3 scripts/validate_agentic_ab_tasks.py --canary` → 16/16 referencia OK, 16/16 fallan sin solución |
| Brazos | base (:18080) vs adaptado v2 (:18081), mismo GGUF/binario/config que el A/B principal |
| Comando | `lai auto "<tarea>" --max-iterations 4 --profile atomic`, ctx 8192, temp 0,2 |
| Gate | `--preflight 3`: si en 3 pares ningún brazo logra una mutación válida, se aborta (código 3) |
| n | 16 pares |
| Criterio | idéntico al principal: aceptación + artefacto + verificador oculto |
| Secundarias | mutaciones válidas, errores de herramienta, latencia p50/p95, segundos por éxito |

## 4. Regla de decisión

1. Si H-C1 se cumple con n=16 → el canario **no** cambia la nota; se documenta
   como evidencia de que el techo no es específico del set congelado.
2. Si el adaptador gana con McNemar p<0,05 en el canario → se reporta como
   hallazgo positivo y se exige replicación antes de desplegar.
3. Si el gate aborta → se publica el motivo (arnés/endpoint o mecanismo muerto)
   y no se cuenta como evidencia de capacidad.
4. n=16 < 30 ⇒ **PRELIMINAR** (Regla 12), nunca se presenta como concluyente.

## 5. Referencias

Toolformer (arXiv:2302.04761), Agentless (arXiv:2407.01489), FrugalGPT
(arXiv:2305.05176), Qwen2.5 (arXiv:2412.15115) y el catálogo
`DOCS/FUENTES_GLOBALES_2026-12-17.md`. Las cifras externas son contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.
Inferencia 100 % local.
