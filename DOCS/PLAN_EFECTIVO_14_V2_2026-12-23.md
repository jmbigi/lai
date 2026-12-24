# Plan efectivo v2 para 14 — tras el negativo S6 (2026-12-23)

**Reglas:** Primera, 12, 15, 17, 18, 21, 22, 24, 26, 28.
**Requisitos:** REQ-013/060/062.
**Objetivo:** mejorar 14 con modelos locales **entrenados**, sin inflar la nota.

## 1. Qué falló (evidencia)

- S6 piloto: 54 train/6 val/20 held-out reales; G0 20/20 válido, pero base
  **0/20** y adaptador **0/20** (McNemar p=1,0). Diffs truncados, hunk que no
  aplica o semántica errónea.
- S4/S5a: 60/60 sintético, pero en SWE real solo transfirió **formato**.
- SWE real n=30 baseline: **0/30**.
- Conclusión: **un 3B entrenado con 53 ejemplos sintéticos no crea capacidad
  SWE**. El cuello es capacidad semántica + datos reales verificados + feedback
  de tests, no más prompts.

## 2. Pivote inteligente: profesor local + destilación

En vez de entrenar el 3B desde datos inventados:

1. **Profesor local fuerte:** `qwen2.5-coder:7b` (ya instalado en Ollama) o
   `qwen3-8b`; no se usa cloud.
2. **Tareas reales:** módulos/repos con tests (S6) y una muestra SWE real.
3. **Feedback de tests:** el profesor recibe el fallo, corrige y se reintenta
   (máx. 2); solo trayectorias **verificadas** entran.
4. **Destilación:** entrenar un **3B QLoRA** con esas trayectorias verdes
   (maestro 7B local → alumno 3B), que es lo que luego se despliega.
5. **Evaluación:** held-out real y, si mejora, SWE real n=30.

Esto respeta Regla 26 (modelo pequeño inteligente) y Regla 0 (local-only).

## 3. Fases y puertas

| Fase | Trabajo | Tiempo | Puerta |
|---|---|---|---|
| **F0** | Cerrar S6 piloto como negativo; congelar baseline 0/30 | 10 min | evidencia registrada |
| **F1 Techo** | 10 tareas reales con profesor 7B + feedback de tests | 30–60 min | ≥2/10 resueltas; si 0, parar y mantener 45 |
| **F2 Datos** | 100–200 trayectorias verificadas en train (módulos reales) | 2–4 h | ≥80% aplican y pasan tests |
| **F3 Destilación** | QLoRA 3B sobre trayectorias verdes; 2 épocas | 30–60 min | eval_loss baja y held-out mejora |
| **F4 Held-out** | 60 tareas reales held-out; base vs alumno | 30 min | Δ≥10 pp, McNemar p<0,05 |
| **F5 SWE real** | n=30, baseline 0/30 vs alumno/arnés | 1–2 h | ≥6/30 resueltas, p<0,05, oráculo íntegro |

**Regla de parada:** si F1 da 0/10 o F4 no mejora, **14 se queda en 45** y se
publica el negativo. No se gasta tiempo en tuning cosmético.

## 4. Por qué este plan es realista

- No asume que un 3B solo aprenda SWE con 53 ejemplos.
- Usa un profesor local ya disponible para generar **datos correctos**.
- Solo entrena con trayectorias que pasan tests (rejection sampling).
- Mantiene el objetivo de desplegar un modelo pequeño, pero con datos de
  calidad.
- Si el 7B local tampoco resuelve, el bloqueo es de capacidad/entorno y se
  declara; no se culpa al prompt.

## 5. Presupuesto honesto

- F1 es ejecutable en **~1 hora**.
- F2–F5 requieren **4–8 horas** y varias sesiones; no caben en 3 horas si se
  hace bien.
- Si el operador exige 3 horas, el entregable realista es **F0+F1** y una
  decisión go/no-go, no una nota inflada.

## 6. Próximo paso inmediato

1. Ejecutar F1: 10 tareas reales con `qwen2.5-coder:7b` + feedback de tests.
2. Registrar resueltas, parches aplicables y fallos.
3. Si ≥2/10, construir F2; si 0/10, cerrar 14 en 45 con evidencia.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana

## 7. Resultado F1/F2 (2026-12-24)

- F1 con `qwen2.5-coder:7b`: **1/10 resuelta** (django-13417).
- F2 profesor 7B sobre 10 tareas S6: **0/10 trayectorias verificadas**.
- Entrenamiento multi-tarea S5a+S6 (294/30): **base 0/10, adaptador 0/10** (p=1,0).
- **14 sigue en 45.** Se cierra el ciclo 3B; el siguiente salto requiere un
  modelo local mayor entrenable o trayectorias reales verificadas.
