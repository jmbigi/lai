# Registro de la excepción Regla 29 — profesor cloud acotado (2026-12-25)

**Regla 29:** uso excepcional y acotado de un profesor cloud **solo** para generar
propuestas/datos de entrenamiento, nunca como oráculo ni dependencia.

## 1. Alcance autorizado (operador, 2026-12-25)

| Campo | Valor |
|---|---|
| Propósito único | Generar **trayectorias de reparación verificadas** para el LoRA del 3B local |
| Profesor | `qwen/qwen4-35b-a3b` (NVIDIA NIM, `enable_thinking:false`); se probaron antes `nvidia/nemotron-3.5-lightning-30b-a3b` y `openrouter/free` como respaldo |
| Cuota | **máximo 1 campaña**, ≤600 llamadas, ≤3 h de reloj |
| Datos enviados | nombre de archivo público del repo, **función mutada** (código público GPL-3.0), fragmento del **test público** del repo (≤2500 caracteres) y cola del fallo del test (≤600 caracteres) |
| Datos NO enviados | credenciales, rutas del usuario, issues privados, tests ocultos (FAIL_TO_PASS/PASS_TO_PASS), parche gold, memoria, `sessions/` ni datos personales |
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

## 4. Ejecución real (2026-12-25)

- **Llamadas registradas (cosecha final):** 30 llamadas al profesor
  `qwen/qwen4-35b-a3b` con 0 vacías y 0 errores; 67 sitios evaluados y
  **22 trayectorias verificadas** (test público verde), split 14 train / 8 val.
- **Sondeos previos** (antes de fijar el prompt y desactivar thinking):
  ~100–150 llamadas estimadas, algunas con respuesta vacía; el total de la
  campaña queda por debajo de ≤600. Se declaró el profesor realmente usado y
  el dato adicional enviado (fragmento del test público), ambos dentro del
  alcance autorizado de código público del repo.
- **Limpieza del sondeo:** los primeros 30 sitios con thinking activo dieron
  `content` vacío (`finish_reason=length`); no se usó ninguna de esas salidas.
- **Verificación:** las 22 trayectorias pasan su test público en copia local
  temporal; las respuestas del profesor se tratan como dato no confiable
  (solo se extrae `{old,new}` y se valida sintaxis + test).
- **Resultado del uso (cierre):** con las 22 trayectorias se entrenó T1a-E8
  (`assistant-only`, 16 pasos). Guardián de capacidad superado (L1 5/9,
  retenidos 3/8, train 8/14), pero Dev6 dio **0/6 resueltas y 4/6 parches**;
  Gate C falló y **no se ejecutó n=29**. El profesor se retira; no queda
  dependencia ni uso operativo. Evidencia: `DOCS/MEDICION_T1A_E8_2026-12-25.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
