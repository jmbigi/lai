# Servicio de especialización — ciclo 2 y confirmación externa (2026-12-20)

**Reglas:** 12, 18, 22, 24, 30, 31. **Categoría 13.** **Estado:** ciclo 2
aceptado (v1) y confirmado en L2; L1 en curso.

---

## 1. Ciclo 2 (hipótesis `more_recovery`)

- Datos: **985 filas** en el dataset del servicio (984 usadas; **1 omitida por
  truncado**); recuperación real + flywheel nuevos.
- Entrenamiento: LoRA r16; el primer intento **falló por OOM** de GPU (otro
  proceso ocupaba 5,26 GB) y el servicio **reintentó en QLoRA 4-bit** hasta
  terminar (loss 0,125; 608 s).
- Guardianes (misma corrida): id 9→11 (+2), family 3→8 (+5), style 0→0,
  ood 0→0. Decisión **v1**: aceptado por mejora estricta sin regresión.
- La evidencia del guardián era **débil** (McNemar p=0,77 y p=0,125): se
  declaró aceptado pero **sin claims**, pendiente de confirmación externa.

## 2. Confirmación externa en L2 (96 tareas, familias y estilos no vistos)

Comparación pareada **v10 seed42 vs candidato del ciclo 2**, mismo backend
(Ollama GPU, q4 + LoRA), brazos en pasadas separadas:

| Brazo | Éxito | Wilson 95 % |
|---|---:|---|
| v10 (base) | **11/96 · 11,5 %** | [6,5 – 19,4] |
| candidato ciclo 2 | **24/96 · 25,0 %** | [17,4 – 34,5] |

- **Δ = +13,5 pp**, McNemar exacto **p=0,0106**; bootstrap por familia
  **IC95 [+4,2, +24,0]**; **10 familias** con éxito solo del candidato.
- 0 falsos positivos; 0 timeouts en la comparación.
- El candidato **no entrenó con L2** (el servicio usa su propio dataset y
  guardián); L2 es test externo. Aun así, L2 ya se usó antes para v10, así que
  esta confirmación es **pareada y exploratoria** hasta que L1 (estilos
  distintos) cierre.

## 3. Qué aprende el servicio

- El **guardián `family`** (familias CANARY2 + estilos vistos) fue el único que
  se movió (+5) y **predijo** la mejora externa en L2 (+13,5 pp). El guardián
  `id` (+2) no; `style`/`ood` (0/0) no discriminaron.
- La política v2 (p<0,05 o +6) habría **rechazado** el ciclo 2; la
  confirmación L2 muestra que el +5 de `family` era señal, no solo ruido. Se
  mantiene v2 por prudencia y se revisará con varios ciclos: una política útil
  debe separar señal de ruido sin bloquear mejoras reales.
- El reintento QLoRA ante OOM funcionó y quedó registrado.

## 4. Qué NO se afirma

- No se sube la nota 13 por este ciclo: es **un** candidato, una semilla, y L2
  ya se había usado. Se necesita un pre-registro nuevo con L1 y/o un set
  independiente (L3) y decisión con la regla congelada.
- No es capacidad SWE (categoría 14 sigue 45).
- El ciclo 2 se aceptó con la regla v1; la confirmación es **post-hoc** y se
  publica como tal.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).

## 5. L1 y lectura correcta (corrección importante)

La confirmación en L1 (familias y estilos distintos) dio:

| Brazo | Éxito | Wilson 95 % |
|---|---:|---|
| v10 | **10/96 · 10,4 %** | [5,8 – 18,1] |
| candidato ciclo 2 | **12/96 · 12,5 %** | [7,3 – 20,6] |

- **Δ = +2,1 pp, McNemar p=0,754**: no significativo.
- Combinado L1+L2: 21/192 → 36/192, +7,8 pp, p=0,0135, IC95 [+1,6, +14,1],
  pero **heterogéneo** (L2 +13,5; L1 +2,1).

**El guardián `family` usaba familias CANARY2, que son las familias de L2.**
Aceptar por ese guardián y luego “confirmar” en L2 es **selección sobre el
mismo test**: el +13,5 pp de L2 no demuestra generalización. L1, que es el
control limpio, no muestra mejora significativa. Por tanto:

- **No se sube la nota 13** por este ciclo.
- El resultado L2 se conserva como evidencia **interna/seleccionada**, no como
  confirmación externa.
- Se sustituyen los guardianes `ood`/`family` por **CANARY3** (16 familias
  nuevas, disjuntas de FLYWHEEL, CANARY y CANARY2) y se corrigen las semillas
  (el guardián usaba 20261221, la misma que el flywheel del ciclo 1; el chequeo
  anti-fuga detectó 9 tareas filtradas).
