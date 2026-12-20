# Pre-registro: servicio de especialización por entrenamiento (2026-12-20)

**Estado:** congelado antes de arrancar el servicio.
**Regla nueva:** 30 (`DOCUMENTACION_REGLAS.md`). **Reglas aplicadas:** 0, 12,
15, 16, 17, 18, 19, 22, 23, 24, 25, 26, 27, 28, 29.

---

## 1. Propósito

Si hay GPU local, el proyecto mantiene un **servicio de especialización por
entrenamiento** para desarrollo, activo y local, que avanza de forma
**incremental y gradual**: acumula datos verificados, entrena candidatos
pequeños, los evalúa contra el mejor actual y **solo promueve si no hay
regresión**. Da prioridad a inteligencia (datos y verificación, no tamaño),
investigación (pre-registro y fuentes) y especialización (LoRA + flywheel +
recuperación de fallos reales).

No es un generador de claims: el servicio **no** edita el tablero de notas ni
declara capacidades. Solo produce evidencia reproducible y un mejor adaptador
local, o lo rechaza.

## 2. Conjunto guardián (congelado)

| Set | Tareas | Familias | Estilos | SHA-256 |
|---|---:|---|---|---|
| `guard_id.json` | 32 | FLYWHEEL (vistas) | 8 de entrenamiento | en `guard_manifest.json` |
| `guard_style.json` | 32 | FLYWHEEL (vistas) | 5 de L1 (estilo OOD) | en `guard_manifest.json` |

- Validación: 32/32 solución de referencia pasa y 32/32 rota falla, por set.
- Las familias del guardián **no** se solapan con L1 ni L2 (comprobado en el
  generador con `assert`).
- **L1 y L2 no se usan** para aceptar candidatos: siguen siendo tests
  confirmatorios externos. El guardián mide no-regresión, no transferencia.

## 3. Ciclo (cada ~1 hora, acotado)

1. **Espera de recursos**: GPU libre (≥ 4,5 GB) y sin otro entrenamiento/eval
   local en curso (`train_lora.py`, `recovery_flywheel.py`, `data_flywheel.py`,
   `agentic_ab.py`). Si no, escribe heartbeat y espera.
2. **Datos** (máximo 40 filas nuevas por ciclo):
   - hasta 24 ejemplos verificados del flywheel con semilla del ciclo;
   - hasta 16 ejemplos de recuperación real (fallo del mejor actual → corrección
     verificada del profesor local), sobre familias de entrenamiento.
   - Deduplicación por SHA-256 de `prompt+completion` contra todo el dataset.
3. **Entrenamiento** acotado: LoRA r16, 2 épocas, seed del ciclo, GPU, timeout
   máximo 45 min. Dataset acumulado (nunca se borra; solo crece con dedup).
4. **Conversión** del adaptador a GGUF.
5. **Evaluación pareada** del candidato contra el mejor actual en
   `guard_id` (32) y `guard_style` (32), con el mismo arnés y backend GPU.
6. **Decisión (congelada)**:
   - **Aceptar** si `cand_id ≥ best_id` **y** `cand_style ≥ best_style` **y**
     (`cand_id > best_id` **o** `cand_style > best_style`).
   - **Rechazar** en cualquier otro caso (incluidos empates): se conserva el
     mejor actual y el candidato queda archivado con su informe.
   - El McNemar se reporta como información; con n=32 no decide.
7. **Promoción atómica** del adaptador aceptado (copia + manifiesto SHA-256 +
   puntero `current_best.json`); el anterior queda en `history/`.
8. **Informe** en `reports/<hora>.md` y fila en `registry.jsonl`. Si un ciclo
   dura más de una hora, se escribe un heartbeat con la fase y el progreso.

## 4. Límites y seguridad

- **Local-only** (Regla 0): profesor Ollama local, entrenamiento e inferencia
  locales; ninguna llamada cloud.
- **Consumo acotado** (P0.19): 2 épocas, 40 filas nuevas, 45 min de
  entrenamiento, 90 min por ciclo; el servicio se detiene solo con `--stop`.
- **No destructivo**: no borra datasets ni modelos aceptados; los candidatos
  rechazados se archivan.
- **Fallo cerrado**: si falta GPU, el dataset o el guardián, no entrena; escribe
  el error y espera. Si el entrenamiento o la evaluación fallan, rechaza el
  candidato y conserva el mejor.
- **Sin systemd/cron sin permiso** (P0.5): se arranca como proceso de usuario
  (`make training-service-start`); el arranque al reiniciar requiere decisión
  explícita del operador.
- **Revisión humana**: ninguna afirmación de capacidad se publica sin revisión;
  la nota 13/14 no la cambia el servicio.

## 5. Investigación que lo sustenta (Reglas 17 y 25)

- Hu et al., *LoRA: Low-Rank Adaptation of Large Language Models*,
  arXiv:2106.09685 — adaptación de bajo rango con pesos congelados.
- Singh et al., *Reinventing Chain-of-Thought… / rejection sampling con
  verificador*, arXiv:2305.02301 — solo trayectorias verificadas entran al
  entrenamiento.
- Kirkpatrick et al., *Overcoming catastrophic forgetting in neural networks*,
  PNAS 2017 — necesidad de control de olvido; el guardián es ese control.
- Qwen2.5 Technical Report, arXiv:2412.15115 (Asia) — familia base local.
- Hoffmann et al., arXiv:2203.15556 — rendimientos decrecientes: no se espera
  que más ciclos den mejoras ilimitadas; por eso el servicio es gradual y
  puede declarar estancamiento.

**Limitación declarada:** no se encontró literatura primaria específica de
África/Latinoamérica sobre servicios de especialización incremental; se declara
en vez de inventar citas.

## 6. Criterio de estancamiento

Si tras **12 ciclos** no se acepta ningún candidato, el servicio escribe un
informe de estancamiento y pasa a modo de solo recolección de datos (sin
entrenar) hasta revisión humana. No se fuerza la promoción de un candidato peor.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.
## 7. Enmienda (2026-12-20, antes de ejecutar el primer ciclo)

Al auditar el guardián se detectó un sesgo: `guard_id` y `guard_style` usan
familias del **banco de entrenamiento** y estilos de entrenamiento/L1, así que
un adaptador podría mejorar ahí y perder generalización sin que el servicio lo
viera. Se añade un tercer guardián:

| Set | Tareas | Familias | Estilos |
|---|---:|---|---|
| `guard_ood.json` | 32 | **CANARY2 (no entrenadas)** | 5 de L1 |

Validado 32/32 referencia y 32/32 roto; comprobado que no se solapa con
FLYWHEEL. La regla de aceptación pasa a exigir, además de la mejora estricta:

- `cand_ood ≥ best_ood` (**sin regresión fuera de distribución**).

No se cambia ninguna otra condición ni el criterio de la sección 3; esta
enmienda es anterior al primer ciclo y solo **endurece** la aceptación. El
guardián OOD no se usa para afirmar transferencia (eso sigue siendo L1/L2 con
pre-registro): solo como control de no-regresión del servicio.

## 8. Segunda enmienda (2026-12-20, tras medir el baseline y antes del ciclo 2)

El baseline del servicio reveló que `guard_style` y `guard_ood` daban **0/32**
con v10: no pueden detectar regresiones (no se puede bajar de 0). Se añade un
cuarto guardián:

| Set | Tareas | Familias | Estilos |
|---|---:|---|---|
| `guard_family.json` | 32 | **CANARY2 (no entrenadas)** | 8 de entrenamiento |

Validado 32/32 referencia y 32/32 roto, disjunto de FLYWHEEL. Al ser familia
OOD con estilo visto, discrimina mejor que el doble OOD. La aceptación exige
ahora no-regresión en `id`, `style`, `ood` y `family`, y mejora estricta en al
menos uno. El baseline existente se migra midiendo el mejor actual en los
cuatro guardianes. Esta enmienda solo endurece la aceptación y se registra
antes del ciclo 2.

Revisado-por: operador (2026-12-20).

## 9. Enmienda v2 de aceptación (2026-12-20, antes del ciclo 3)

El ciclo 2 fue aceptado bajo la regla v1 (mejora estricta sin regresión):
familia 3→8 (+5, McNemar p=0,125) e id 9→11 (+2, p=0,77). Es una mejora
**débil y no significativa** con n=32; el guardián de 32 tareas tiene ruido.
Para no promover ruido, desde el ciclo 3:

- la comparación usa la **base medida en la misma corrida** (no métricas
  guardadas de otra corrida);
- se exige no-regresión en `id/style/ood/family` **y** al menos una de:
  McNemar **p<0,05** en algún guardián, o una mejora **≥ +6** en un guardián
  (con n=32, +6 es el umbral de p≈0,03 si todas las discordancias van a favor);
- empates y mejoras menores se rechazan.

El ciclo 2 se conserva como aceptado v1 y **no se usa para afirmar capacidad**;
su confirmación externa en L2 se publica aparte, con o sin acuerdo. Esta
enmienda solo endurece la aceptación y se registra antes del ciclo 3.

## 10. Enmienda: guardianes disjuntos de L1/L2 (2026-12-20)

Auditoría del ciclo 2: `guard_ood`/`guard_family` usaban familias **CANARY2**,
que son las de L2. Aceptar por ese guardián y confirmar en L2 es selección
sobre el mismo test; L1 (familias distintas) no mostró mejora significativa
(+2,1 pp, p=0,754). Se corrige:

- nuevo banco **CANARY3** (16 familias) disjunto de FLYWHEEL, CANARY (L1) y
  CANARY2 (L2); `guard_ood` y `guard_family` usan CANARY3;
- semillas del guardián cambiadas (20261231/32): la anterior (20261221)
  colisionaba con el flywheel del ciclo 1 y el chequeo anti-fuga encontró 9
  tareas del guardián dentro del dataset;
- el chequeo anti-fuga falla cerrado y se ejecuta al construir el guardián.

El resultado L2 del ciclo 2 queda como evidencia **interna/seleccionada**, no
como confirmación de transferencia. No se usa para subir notas.

## 11. Enmienda v3: guardián multi-banco (2026-12-20, antes del ciclo 7)

El ciclo 2 mejoró `guard_family` (CANARY3) pero **no** CANARY4 en L3b: un
guardián de una sola familia se sobreajusta (L-2026-161). Se añade un **segundo
banco de familias** (CANARY5, 16 familias disjuntas de todo) como
`guard_family_b` (32 tareas con estilos de entrenamiento).

Desde el ciclo 7, la aceptación **v3** exige:

- no-regresión en `id`, `style`, `ood`, `family` y `family_b`;
- **evidencia en al menos 2 guardianes distintos**, donde evidencia =
  McNemar p<0,05 a favor **o** mejora ≥+6 tareas;
- empates y evidencia en un solo banco se rechazan.

Esto reduce la promoción de candidatos que solo mejoran una familia. No cambia
los tests externos (L1/L3b) ni autoriza claims: la confirmación externa sigue
siendo necesaria para subir notas.
