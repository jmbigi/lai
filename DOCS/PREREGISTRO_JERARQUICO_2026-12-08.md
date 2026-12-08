# Pre-registro: ¿la planificación jerárquica ayuda? (2026-12-08)

**Regla 18.** Este documento se escribe **antes** de ejecutar el experimento
definitivo. Su función es impedir que, al ver los datos, se reinterprete el
criterio a favor de la hipótesis favorita. Si el resultado contradice la
predicción, se publica igual.

**Autor:** agente (DeepSeek V4.1 Flash Fast). **Revisión humana:** pendiente.
**Estado:** pre-registrado; experimento aún no ejecutado.

---

## 1. Hipótesis

La planificación jerárquica (`LAI_STRUCTURED_PLANNING=1`: generar SPEC + DAG de
pasos, ejecutarlos y verificar cada uno) **mejora la tasa de resolución en tareas
multi-paso**, y **no aporta en tareas de un solo archivo**.

Predicción direccional concreta:

| Régimen | Predicción | Racional |
|---|---|---|
| Tareas de 1 archivo, 0 dependencias | `jerarquico` ≈ `clasico` | No hay nada que descomponer; solo añade coste |
| Tareas multi-archivo / multi-paso | `jerarquico` > `clasico` | La descomposición reduce el error por paso acumulado |

**Criterio de falsación:** si en el régimen multi-paso `jerarquico` no supera a
`clasico` con el `n` derivado y McNemar pareado, **la hipótesis se rechaza** y
se documenta el resultado negativo.

---

## 2. Problemas del experimento anterior (por qué no valía como veredicto)

Verificado en código y en las tareas (`2026-12-08`):

| # | Problema | Evidencia |
|---|---|---|
| 1 | Las 5 tareas son de un solo archivo | `scripts/tasks_compare/*/setup` tiene 0–5 archivos; todas crean/editan **un** fichero |
| 2 | Presupuesto de iteraciones compartido | `commands.rs:1493-1503`: `max_iterations` se pasa como `total` al plan; planificar consume del mismo fondo que reparar |
| 3 | Timeout idéntico (1200 s) con ~2× más llamadas | medición: jerárquico 785–871 s vs clásico 122–236 s en las tareas que resuelve |
| 4 | Fallback no registrado | `commands.rs:1840`: si el plan no alcanza `Completed`, cae al bucle clásico; esas corridas **no** miden la variante |
| 5 | Criterio de éxito más estricto | el plan exige `Completed`; el bucle clásico se mide solo con `verify.sh` |

**Conclusión:** el resultado previo (clásico 53,3 % vs jerárquico 26,7 %,
intervalos de Wilson solapados 30,1–75,2 % y 11,7–54,6 %) **no refuta la
hipótesis**. Mide el mecanismo fuera de su régimen, con menos recursos y sin
saber cuántas corridas lo ejecutaron.

---

## 3. Diseño del experimento definitivo

### 3.1 Tareas (régimen válido)

- **Conjunto A (control):** las 5 tareas actuales de un archivo. Se espera
  **sin diferencia**. Sirve para confirmar que el mecanismo no estorba.
- **Conjunto B (régimen del mecanismo):** 5 tareas nuevas **multi-archivo**:
  - añadir un endpoint que reutilice un modelo existente y actualizar sus tests;
  - extraer una función de un módulo a otro y actualizar importadores;
  - corregir un bug que cruza dos módulos (firma y llamada);
  - añadir validación a un módulo y propagarla a dos consumidores;
  - refactorizar una clase usada por tres archivos manteniendo los tests.

Cada tarea: `task.txt`, `setup/` con varios archivos y `verify.sh` ejecutable.

### 3.2 Recursos equitativos

- Presupuesto **separado**: `--plan-budget` (planificación) y `--repair-budget`
  (reparación) independientes, de modo que el plan no consuma la reparación.
- Timeout **por variante**: 1200 s clásico, 2400 s jerárquico (2× llamadas).
- Se reporta **éxito por minuto**, además de la tasa bruta.

### 3.3 Mecanismo verificado

- Cada corrida registra `plan_executed: true|false` y `plan_fallback_reason`.
- Las corridas con fallback se excluyen del brazo `jerarquico` y se reportan
  aparte como «jerárquico con fallback».

### 3.4 Muestra y estadística

- `n` derivado de la sd medida en el régimen nuevo (no se reutiliza la sd del
  régimen de un archivo, que puede diferir).
- McNemar exacto pareado; IC de Wilson; α = 0.05, potencia 0.8.
- Si la sd nueva es ≈ 20 pp y mde = 20 pp → n ≈ 8–11 por brazo.

---

## 4. Qué se publicará

1. Tasa por variante **y por régimen** (A y B), con IC.
2. Coste: tiempo medio, tiempo por éxito, tokens de entrada.
3. Fracción de corridas con fallback.
4. McNemar pareado con su p.
5. Veredicto explícito: **validada / no validada / inconclusa**, y en los dos
   últimos casos, qué haría falta.

No se publicará una cifra sin su `n` y su intervalo (Regla 12).

---

## 5. Compromiso anti-sesgo

- Este documento no se edita después de ver los resultados; las desviaciones se
  anotan en una sección aparte «Desviaciones del pre-registro».
- Se buscará activamente **validar** la hipótesis (dar la mejor oportunidad),
  pero el criterio de falsación no se mueve.
- Si el resultado es negativo, se documenta con el mismo detalle que uno
  positivo (Regla 18.5).

---

## 6. Referencias (verificadas; externas, no reproducidas por LAI)

- Nosek, Ebersole, DeHaven & Mellor (2018). *The preregistration revolution*.
  PNAS. DOI 10.1073/pnas.1708274114 — verificado vía Crossref 2026-12-08.
- Simmons, Nelson & Simonsohn (2011). *False-Positive Psychology*. Psychological
  Science. DOI 10.1177/0956797611417632 — verificado vía Crossref 2026-12-08.
- Fisher (1935). *The Design of Experiments* — control de confusores.

Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)
