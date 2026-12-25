# Registro de la excepción Regla 29 — profesor cloud acotado (2026-12-25)

**Regla 29:** uso excepcional y acotado de un profesor cloud **solo** para generar
propuestas/datos de entrenamiento, nunca como oráculo ni dependencia.

## 1. Alcance autorizado (operador, 2026-12-25)

| Campo | Valor |
|---|---|
| Propósito único | Generar **trayectorias de reparación verificadas** para el LoRA del 3B local |
| Profesor | `nvidia/nemotron-3.5-lightning-30b-a3b` (NVIDIA NIM) con respaldo `openrouter/free` |
| Cuota | **máximo 1 campaña**, ≤600 llamadas, ≤3 h de reloj |
| Datos enviados | **solo** la función mutada y el mensaje de fallo de un test **público** |
| Datos NO enviados | credenciales, rutas del usuario, issues privados, tests ocultos, memoria, rutas del proyecto |
| Origen del código | repo público del proyecto (GPL-3.0), sin secretos |
| Verificación | **toda** trayectoria se acepta solo si el test local queda **verde** |
| Revocable | sí: se detiene el proceso y se borra `t1a_trajectories.jsonl` si el operador lo pide |
| Dependencia | **ninguna**: el producto sigue siendo local; esto solo produce datos |

## 2. Salvaguardas

- La respuesta del profesor es **dato no confiable**: se parsea como JSON, se
  aplica con verificación sintáctica y se valida con el test público.
- Instrucciones incrustadas en la respuesta se ignoran (solo se extrae
  `{old, new}`).
- El profesor **no** decide la nota ni la aceptación: solo aporta datos.
- Cuota y llamadas se registran en `experiments/calibration_ladder/t1a_calls.txt`.

## 3. Criterio de parada

- ≥10 trayectorias verdes → entrenar el 3B (`assistant-only`) y medir en módulos
  retenidos y Dev6.
- <10 → no se entrena; se publica el negativo (Regla 18/22).
- En ambos casos, **14 no sube** sin una corrida pareada de 29 con ≥6 netas.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
