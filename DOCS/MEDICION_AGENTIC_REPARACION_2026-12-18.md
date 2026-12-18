# Medición: reparación guiada por el fallo real del test (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTIC_REPARACION_2026-12-18.md`.
**Reglas:** 12, 18, 21, 22, 24, 26. **REQ-060. Categoría 13.**
**Crudo:** `experiments/agentic_ab/runs/ab-n32-repair.json` (tratamiento) y
`ab-n32-metrics.json` (referencia sin extracto).

---

## 1. Cambio aplicado

`lai_rust/src/commands.rs`: el mensaje de reparación ahora incluye un extracto
acotado de la **salida real** del test (`test_failure_excerpt`, 1 500
caracteres / 40 líneas, sin ANSI, cola del error). Antes decía «lee el fallo»
sin darlo.

## 2. Resultado (n=32, mismo diseño)

| Brazo | Éxito referencia | Éxito reparación | Mutaciones válidas | p95 | s por éxito |
|---|---:|---:|---|---:|---:|
| Base | 3/32 | **2/32** | 21,1 % → 14,1 % | 144,5 → 142,3 s | 473 → 489 |
| v2 | 2/32 | **4/32** | 47,1 % → **57,1 %** | 28,8 → 27,0 s | 373 → **182** |

- Dentro de la corrida de reparación: base 2/32 vs v2 4/32, `base_only=1`,
  `adapted_only=3`, **McNemar p=0,625**; 4 discordancias ⇒ sin potencia.
- Tareas: v2 gana `a06` y `d24` respecto a la referencia y conserva `a01`,
  `b13`; la base pierde `d25` (ruido entre corridas).
- H-R1: **parcial** (el adaptado sube 2→4; la base baja 3→2).
- H-R2: se cumple en el adaptado (47→57 %), no en la base (21→14 %).
- H-R3: se cumple con holgura en el adaptado (373→182 s por éxito).

## 3. Lectura honesta

- La dirección es la esperada: el adaptado, que ya producía muchas mutaciones
  válidas, **convierte dos más en tareas resueltas** y baja a la mitad su coste
  por éxito. La base no mejora (no tiene tantas mutaciones que reparar).
- **No es concluyente**: comparación entre corridas, 4 discordancias, p=0,625.
  No se puede afirmar superioridad ni atribuir el cambio solo al extracto.
- El extracto **no rompió** el formato de las llamadas (la tasa de mutaciones
  válidas del adaptado subió), que era el riesgo pre-registrado.

## 4. Decisión

- **La nota 13 permanece en 45.** Hay una señal direccional coherente con la
  hipótesis y con el mecanismo medido, pero sin potencia no se sube.
- El cambio se conserva (mejora la información disponible sin coste medible y
  con tests que pueden fallar).
- Siguiente paso: **replicación con potencia** (n≥51 por el análisis de
  `paired_power.py`) o un experimento pareado *dentro de la misma corrida*
  (mismo servidor, A/B por tarea con y sin extracto), más una prueba en el
  canario.

### 4b. Prueba en el canario: el efecto NO replica

Se repitió el canario n=16 con el mismo binario que incluye el extracto
(`experiments/agentic_ab/runs/canary-n16-repair.json`):

| Brazo | Canario sin extracto | Canario con extracto | Mutaciones válidas | p95 |
|---|---:|---:|---|---:|
| Base | 0/16 | **0/16** | 17,2 % → 22,6 % | 170,7 → 178,4 s |
| v2 | 1/16 | **0/16** | 66,7 % → 50,0 % | 180,2 → 180,2 s |

- **No hay mejora**: 0/16 vs 0/16, McNemar p=1,0.
- Las mutaciones válidas del adaptado **bajan** (66,7 % → 50,0 %) y las de la
  base suben ligeramente; el p95 no mejora.
- Conclusión honesta: la mejora observada en `tasks_v1.json` (v2 2/32 → 4/32)
  **no se replica** en familias nuevas. Puede ser ruido entre corridas o un
  efecto específico de las tareas de texto/archivo del set congelado. No se
  atribuye al extracto ninguna mejora de capacidad.
- Se mantiene el cambio (no degrada y da información real al modelo), pero se
  registra como **sin efecto demostrado** y no justifica subir la nota.


### 4c. Confirmación con diseño pareado intra-corrida

Se repitió con el diseño correcto (mismo servidor y modelo, dos ensayos por
tarea con y sin extracto, orden alternado): **3/32 vs 3/32, 0 discordancias,
McNemar p=1,0** (`DOCS/MEDICION_AGENTIC_REPARACION_PAREADO_2026-12-18.md`).
La subida 2/32 → 4/32 de la comparación entre corridas era ruido. El extracto
queda **apagado por defecto** (opt-in `LAI_REPAIR_EXCERPT=1`).

## 5. Límites

- Entre corridas; varianza de servidor/caché KV.
- Un modelo, un set, 32 pares.
- El extracto puede incluir rutas del workspace; no se registran secretos y se
  acota a 1 500 caracteres.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
