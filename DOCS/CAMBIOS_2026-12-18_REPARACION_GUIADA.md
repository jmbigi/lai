# CAMBIOS 2026-12-18 — Reparación guiada por el fallo real del test

**Fecha:** 2026-12-18
**Reglas:** 10, 12, 14, 15, 18, 21, 22, 24, 26 · **REQ-060** · Categoría 13
**Estado:** implementado y medido en dos sets; **nota 13 sin cambio (45)**

---

## 1. Problema (medido, no supuesto)

Tras descartar el presupuesto de iteraciones como palanca, quedaba la brecha
«mutación válida 47–67 % vs tarea resuelta 0–9 %». Al leer el bucle se encontró
una causa concreta:

> El mensaje de reparación decía «TESTS FAILED… read the failure», pero **no
> incluía la salida del test**. Un 0,5B no tenía señal para corregir y repetía
> la misma edición (comportamiento ya observado en los logs del canario).

## 2. Antes

- `commands.rs` enviaba solo la instrucción genérica tras un test en rojo.
- Sin tests que cubrieran el contenido del mensaje de reparación.
- Sin datos de si el modelo usaba el fallo real.

## 3. Después

`test_failure_excerpt(output, 1500)`:

- toma la **cola** de la salida (pytest pone el error al final),
- elimina secuencias ANSI,
- limita a 1 500 caracteres y 40 líneas (Regla 14),
- devuelve vacío si no hay salida (no inventa).

Se inserta en el mensaje de reparación como bloque delimitado con el texto
«This is the real test output (tail)». Dos tests nuevos que pueden fallar:
`test_failure_excerpt_sends_real_tail_without_ansi` y
`test_failure_excerpt_keeps_the_tail_not_the_banner` (12/12 en
`project_verification_tests`).

## 4. Medición (dos sets, mismo diseño)

| Set | Brazo | Antes | Después | Mutaciones válidas | s por éxito |
|---|---|---:|---:|---|---:|
| `tasks_v1` (32) | Base | 3/32 | 2/32 | 21,1 % → 14,1 % | 473 → 489 |
| `tasks_v1` (32) | v2 | 2/32 | **4/32** | 47,1 % → **57,1 %** | 373 → **182** |
| `canary_v1` (16) | Base | 0/16 | 0/16 | 17,2 % → 22,6 % | — |
| `canary_v1` (16) | v2 | 1/16 | **0/16** | 66,7 % → 50,0 % | — |

- En `tasks_v1`: `base_only=1`, `adapted_only=3`, McNemar p=0,625 ⇒ sin
  potencia.
- En el canario: 0 discordancias, p=1,0 ⇒ **el efecto no replica**.


### 4b. Confirmación pareada intra-corrida (misma corrida, mismo servidor)

| Brazo | Éxito | Mutaciones válidas | s por éxito |
|---|---:|---|---:|
| Control (`LAI_REPAIR_EXCERPT=0`) | 3/32 | 47,4 % | 150 |
| Tratamiento (`=1`) | 3/32 | 53,6 % | 107 |

**0 discordancias, McNemar p=1,0.** La mejora entre corridas era ruido. Decisión
final: el extracto queda **apagado por defecto**, opt-in con
`LAI_REPAIR_EXCERPT=1`. Ver
`DOCS/MEDICION_AGENTIC_REPARACION_PAREADO_2026-12-18.md`.

## 5. Interpretación honesta

- La hipótesis (H-R1) se cumple **solo en el set congelado** y **no replica** en
  familias nuevas. Puede ser ruido entre corridas o un efecto específico de las
  tareas de texto/archivo.
- H-R2 se cumple parcialmente (no rompe el formato; sube en v1, baja en el
  canario). H-R3 se cumple en v1 (373→182 s).
- **No se atribuye al extracto ninguna mejora de capacidad.** Se conserva el
  cambio porque aporta información real al modelo, no degrada de forma
  consistente y está cubierto por tests; se registra como «sin efecto
  demostrado».

## 6. Decisión

- **Nota 13 permanece en 45.**
- Siguiente paso: experimento **pareado dentro de la misma corrida** (mismo
  servidor y tarea, A/B con y sin extracto por par) para eliminar la varianza
  entre corridas, y solo entonces replicar con n≥51 si aparece señal.

## 7. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `cargo fmt` / `cargo test --lib project_verification_tests` | 12 passed (2 nuevos) |
| `cargo build --release` | OK, binario 2026-12-18 12:39 (SHA-256 `1e8d2efa…`) |
| `python3 scripts/agentic_ab.py` (v1, n=32) | base 2/32 vs v2 4/32; p=0,625 |
| `python3 scripts/agentic_ab.py --tasks canary_v1.json` | 0/16 vs 0/16; p=1,0 (no replica) |
| `python3 scripts/check_autonomy_scores.py` | OK |
| `python3 scripts/check_docs_index.py` | OK |
| `python3 scripts/check_metarules.py` | OK |

## 8. Límites

- Comparación entre corridas.
- Un modelo (0,5B), dos sets pequeños.
- El extracto incluye rutas del workspace (tests locales); acotado a 1 500
  caracteres y sin secretos.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
