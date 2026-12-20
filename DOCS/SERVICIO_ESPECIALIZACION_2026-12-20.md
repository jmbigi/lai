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