# Servicio de especialización por entrenamiento (Regla 30)

**Vigente desde:** 2026-12-20. **Reglas:** 0, 15, 18, 19, 22, 24, 26, 27, 28,
30, 31. **Pre-registro:** `DOCS/PREREGISTRO_SERVICIO_ESPECIALIZACION_2026-12-20.md`.

---

## 1. Qué es

Un **controlador local persistente** que especializa modelos pequeños de forma
incremental mientras hay GPU:

```
datos verificados (flywheel + fallos reales)
        ↓
entrenamiento LoRA acotado (2 épocas, GPU)
        ↓
candidato vs mejor actual en guardián congelado (32 + 32 tareas)
        ↓
¿mejora sin regresión?  ── no → se archiva el candidato, se conserva el mejor
        ↓ sí
promoción atómica + manifiesto SHA-256 + informe + KPI
```

No edita el tablero de notas ni declara capacidades. L1/L2 **no** se usan para
aceptar candidatos: siguen siendo tests confirmatorios externos.

## 2. Arranque y control

```bash
make training-service-start     # proceso de usuario (sin systemd)
make training-service-status
make training-service-kpis
make training-service-once      # un ciclo (útil para depurar)
make training-service-stop
```

El servicio espera si otro entrenamiento/evaluación está en curso o si la GPU
libre es menor que `--gpu-min-mb` (4,5 GB por defecto). Nunca mata procesos
ajenos.

## 3. Archivos

| Ruta | Contenido |
|---|---|
| `experiments/especializacion/service/state.json` | fase, ciclo, mejor actual, contadores |
| `.../dataset.jsonl` | dataset acumulado (dedup por SHA-256 de prompt+completion) |
| `.../guard_id.json`, `guard_style.json` | guardián congelado (32 + 32) |
| `.../guard_manifest.json` | SHA-256 y validación 32/32 + 32/32 |
| `.../candidates/` | candidatos (safetensors + GGUF), incluidos los rechazados |
| `.../best/cycle_N/` | adaptador promovido + `current_best.json` |
| `.../reports/<hora>.md` | informes por ciclo y heartbeat horario |
| `.../registry.jsonl` | registro append-only de ciclos |
| `.../kpis.json` | aceptación, rechazo, errores, filas, último aceptado |

## 4. Criterio de aceptación (congelado)

Un candidato se acepta **solo** si:

- `éxitos(guard_id) ≥ mejor` **y**
- `éxitos(guard_style) ≥ mejor` **y**
- mejora estricta en al menos uno de los dos.

Empates y regresiones se rechazan. El McNemar se reporta como información; con
n=32 no decide. Tras 12 ciclos sin aceptar, el servicio pasa a **solo
recolección** y pide revisión humana.

## 5. Anti-excusas (Regla 31)

Cada fallo pasa por `scripts/unblocker.py`:

- **OOM** → reintento con QLoRA 4-bit (documentado).
- **Timeout/endpoint** → espera y reintento acotado.
- **Artefacto faltante** → restaurar desde best/history; si no, escalar con la
  ruta exacta.
- **Estancamiento** → recolección + revisión, sin forzar promociones.

Un «no se puede» sin al menos dos intentos locales y una ruta de **minería de
conocimiento/innovación** (lecciones, mediciones previas, fuente primaria,
hipótesis pre-registrada y variante nueva) se rechaza:

```bash
python3 scripts/unblocker.py --claim "no se puede entrenar el 3B"
python3 scripts/unblocker.py --claim "no se puede entrenar el 3B" \
  --attempts "fp16 dio OOM" \
  --attempts "minería: probé QLoRA 4-bit, verificado"
```

## 6. KPIs

`make training-service-kpis` (o `kpis.json`) reporta:

- ciclos, aceptados, rechazados y tasa de aceptación;
- errores y ciclos estancados;
- filas del dataset (crecimiento por hora);
- último ciclo aceptado.

Los KPIs son descriptivos: no sustituyen la revisión humana ni una afirmación de
capacidad (Reglas 21 y 24).

## 7. Limitaciones declaradas

- El dataset inicial deduplica a **910 filas únicas** (v10 usó 996 filas en
  crudo con duplicados). Se documenta; el baseline del servicio es el adaptador
  v10 seed42 medido en el guardián, no una comparación directa con la nota 13.
- La GPU es compartida con otras sesiones; el servicio espera y puede ir lento.
  Los tiempos se reportan, no se maquillan.
- Sin GPU no entrena: espera y lo declara (Regla 30). No se simula.
- No hay arranque automático al reiniciar: requiere decisión del operador
  (P0.5). `make training-service-start` es un proceso de usuario.
- La aceptación es de **no-regresión** en el guardián; no demuestra SWE ni
  transferencia a familias nuevas.

## 8. Verificación

- `tests/test_training_service.py` (6) y `tests/test_unblocker.py` (6):
  decisión, dedup, escritura atómica, guardián, diagnóstico, anti-excusa,
  KPIs.
- `python3 scripts/build_service_guard.py` valida 32/32 referencia y 32/32 roto
  por set y comprueba que las familias no se solapan con L1/L2.
- `make unblocker-check` verifica que una excusa sin evidencia se rechaza.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.
## 9. Ciclo de investigación e innovación (Regla 31 integrada)

Cada ciclo del servicio incorpora minería de conocimiento e innovación
(`scripts/research_miner.py`), no solo entrenamiento:

1. **Mina** las fuentes locales: `.docs/lessons/2026.yaml` (149 lecciones),
   `DOCS/MEDICION_*`, ADRs y el registro del servicio.
2. **Elige una hipótesis** pendiente con **una sola variable** a cambiar
   (proporción de recuperación, lr, estilos o épocas), con predicción y
   falsación explícitas y fuente citada.
3. **Pre-registra** antes de medir en
   `service/knowledge_preregistry/<hipótesis>.md` (con SHA-256), y lo anota en
   `state.json`.
4. Aplica el cambio en el ciclo del servicio y **evalúa** en el guardián
   congelado con el mismo criterio de aceptación.
5. **Registra el resultado** en `service/knowledge.jsonl`: `a_favor` o
   `en_contra`, con las métricas y el McNemar. Una hipótesis sin resultado
   queda como pendiente; nunca como validada.

Así el servicio aprende de lo que el proyecto ya sabe (lecciones y mediciones),
prueba una variante nueva por ciclo y deja un libro de conocimiento auditable.
Los resultados negativos se publican igual (Regla 18) y no se tocan las notas
del tablero (Regla 21).

```bash
python3 scripts/research_miner.py --mine      # qué se ha minado y qué queda
python3 scripts/research_miner.py --propose   # siguiente hipótesis
python3 scripts/research_miner.py --ledger    # resultados a favor/en contra
```

Limitación: las hipótesis son recetas locales y acotadas, no una búsqueda
exhaustiva; si el guardián no discrimina (n=32), un resultado «en contra» no
prueba que la idea sea mala, solo que no superó la no-regresión con esta
potencia. Se declara.

## 10. Investigación sostenida y robustez (2026-12-20, segunda iteración)

- **Olas de hipótesis.** El libro de recetas tiene 8 hipótesis base y 2 olas de
  ajuste (14 en total). Al agotarse una ola, la siguiente cambia el régimen de
  los mismos ejes; cuando se agotan todas, `next_hypothesis` devuelve `None` y
  el servicio no inventa: pide revisión humana.
- **Knobs aplicables de verdad.** `max_recovery`, `max_new`, `lr`, `epochs`,
  `rank`, `max_seq_len` y `dropout` se aplican al candidato; una hipótesis sin
  knob aplicable no se ofrece.
- **Base persistente.** El adaptador inicial (v10 seed42) se copia a
  `service/baseline/` con SHA-256; el servicio ya no depende de `/tmp` para
  sobrevivir a reinicios.
- **Recuperación incremental.** `recovery_flywheel.py` escribe cada fila
  verificada al JSONL con `flush` y dedup por SHA-256; una interrupción ya no
  pierde las filas anteriores.
- **Evidencia minada.** `research_miner.mine_evidence()` extrae líneas con
  `p=`, `McNemar` o `IC95` de las mediciones recientes y las incluye en la
  minería del ciclo.

## 11. Guardián OOD y decisión endurecida (2026-12-20)

Auditoría del guardián: `guard_id`/`guard_style` usan familias del banco de
entrenamiento, así que no detectaban pérdida de generalización. Se añadió
`guard_ood.json` (32 tareas de familias **CANARY2**, nunca entrenadas, con los
5 estilos de L1), validado 32/32 referencia y 32/32 roto y disjunto de
FLYWHEEL.

La aceptación ahora exige mejora estricta **y** no-regresión en los **tres**
guardianes (`id`, `style`, `ood`). El OOD no afirma transferencia: es un
control de no-regresión. Enmienda registrada en el pre-registro antes del
primer ciclo.

## 12. Cuarto guardián: familia OOD con estilo visto

`guard_style` y `guard_ood` dieron 0/32 en el baseline, así que no podían
detectar regresiones. Se añadió `guard_family.json` (32 tareas de CANARY2 con
los 8 estilos de entrenamiento), validado 32/32+32/32 y disjunto de FLYWHEEL.
La aceptación exige no-regresión en los **cuatro** guardianes y mejora
estricta en al menos uno. El baseline se migra automáticamente midiendo el
mejor actual en los cuatro.

Revisado-por: operador (2026-12-20).

## 13. Política de aceptación v2 (desde el ciclo 3)

El ciclo 2 (v1) aceptó con familia +5 (p=0,125) e id +2 (p=0,77): ruido con
n=32. Desde el ciclo 3 se exige no-regresión en los cuatro guardianes **y**
(p<0,05 en alguno **o** mejora ≥+6 en uno), comparando contra la base medida en
la misma corrida. El ciclo 2 no se usa para claims; se confirma en L2.

## 14. Calibración de la política con validación externa

El servicio registra en `service/calibration.jsonl` (por ciclo) el guardián
base/candidato, los p-valores y la decisión. `scripts/calibrate_service.py`
cruza ese registro con el resultado externo (L1/L2) y reporta el **acuerdo de
dirección** guardián↔externo. Con el ciclo 2: family +5 → externo +13,5 pp
(acuerdo); id +2 también subió, pero `style`/`ood` dieron 0 y no discriminan.

Con 1 ciclo no se concluye: la calibración sirve para decidir, tras varios
ciclos, si v2 (p<0,05 o +6) bloquea señal real. No se relaja la política por un
caso; se ajusta con datos acumulados.

## 15. Guardián multi-banco y aceptación v3 (ciclo 7)

Se añadió `guard_family_b.json` (CANARY5, 32 tareas, disjunto de todos los
bancos) junto a `guard_family` (CANARY3). La aceptación v3 exige no-regresión en
los cinco guardianes y evidencia (p<0,05 o +6) en **al menos dos** de ellos.
Motivo: el ciclo 2 mejoró CANARY3 pero no CANARY4 en L3b; un guardián de una
sola familia no basta. El coste es una evaluación más por ciclo.

## 16. Entrenamiento incremental desde el mejor (2026-12-21)

`train_lora.py --resume-adapter` carga un `PeftModel` existente y sigue
entrenando (LoRA standalone, misma base). Verificado con 1 paso real desde el
candidato del ciclo 9. El servicio lo expone como hipótesis `resume_best` con
predicción/falsación, y al promover copia `adapter_config.json` para que el
mejor pueda reanudarse. Sirve para el objetivo de mejora gradual sin partir de
cero en cada ciclo.

## 17. Rigor estadístico y estado vivo (2026-12-23)

### 17.1 Multiplicidad (sin cambiar la política v3)

La política de aceptación v3 y sus umbrales **no se modifican
retroactivamente**. La confirmación externa del ciclo 9 reportó `p=0,0129`
en L3b y `p=0,0037` en el combinado L1+L3b, ambos **nominales** (el combinado
era exploratorio/post-hoc). Considerando 18 ciclos acumulados, una corrección
de Bonferroni da `α = 0,05/18 ≈ 0,00278`; ninguno de los dos valores nominales
la supera. Por tanto, la evidencia del ciclo 9 es significativa nominalmente,
no tras esa corrección de multiplicidad; cualquier estrategia nueva
(replicación independiente, gasto alfa jerárquico o corrección explícita)
debe pre-registrarse antes de medir y no aplicarse hacia atrás.

### 17.2 Estado vivo (snapshot local, 2026-12-23)

- `experiments/especializacion/service/state.json` (actualizado
  `2026-12-23T11:22:56Z`): `phase="error"`, `mode="train"`, `cycle=30`,
  `accepted=2`, `rejected=19`, `stagnant_cycles=3`, `best` en ciclo 9,
  `wait_reason=null`, `last_error="'NoneType' object has no attribute 'get'"`.
  El estado no está entrenando ni promoviendo en este snapshot.
- `registry.jsonl`: los ciclos 27, 28, 29 y 30 registran el mismo error
  `'NoneType' object has no attribute 'get'` (`type="error"`).
- `kpis.json` (generado `2026-12-23T12:00:43Z`): `cycles=21`, `accepted=2`,
  `rejected=19`, `errors=7`, `acceptance_rate=0.095`, `dataset_rows=1603`,
  `last_accepted_cycle=9`. Es un resumen distinto del estado vivo (21 ciclos
  contados frente a `cycle=30`); se documenta la discrepancia sin atribuir
  causalidad no verificada.
- El cambio histórico `CAMBIOS_2026-12-23_REVISION_SERVICIO_ENTRENAMIENTO.md`
  conserva el snapshot 2 aceptados/16 rechazados del ciclo 24 como registro
  de esa fecha; no se reescribe.
- Los KPIs son descriptivos y no demuestran capacidad (Reglas 21 y 24). El
  servicio no edita el tablero de 20 notas.
