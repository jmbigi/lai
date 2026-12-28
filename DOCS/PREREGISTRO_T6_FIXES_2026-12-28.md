# Pre-registro T6: Re-ejecucion T5 Focus n=29 con guardas (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 24, 34, 35.

**Categoría 14:** 78/100 — objetivo: mantener o superar 78/100, idealmente 80+.

## 1. Pregunta y pre-registro

¿La estrategia T5 Focus (`t5_focus`) con las nuevas guardas deterministas
(implementadas en `swebench/agentless_repair.py`), sobre la muestra congelada
n=29 (baseline **0/29**), resuelve ≥6/29 instancias S0-válidas frente al
baseline, con 0 regresiones y McNemar exacto bilateral p<0,05?

Predicción (preregistrada antes de ejecutar): ≥6/29 resueltas, 0 regresiones,
McNemar p<0,05. Si se logran ≥7/29 sin regresiones, la categoría 14 puede subir
a 80+ (CI Wilson estrecha).

Pre-registro: `DOCS/PREREGISTRO_T6_FIXES_2026-12-28.md` (este documento) y
`DOCS/PREREGISTRO_T6_DEFECTS_2026-12-28.md`.

## 2. Ejecución

1. Correr `swebench/run_eval.py` con configuración `agentless-t5-focus` sobre
   `experiments/swe_strategy/sample_n30.json` (29 instancias congeladas).
2. Guardas deterministas filtran candidatos con:
   - `xy.copy()` (mpl-26466),
   - `fill_value = np.nan` / `fill_value = 0` en `_initial_imputation` (sk-25232),
   - `self._len` sin `__len__` (sk-13439).
3. Evaluar con `swebench/evaluate.py`.
4. Registrar fila `t5-focus-n29-v2` en `swebench/data/registry.jsonl`.
5. Regenerar `DOCS/REGISTRO_SWE.md` con `python3 swebench/registry.py --doc`.
6. Actualizar `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` si n resueltas >= 7 y CI
   justifica >=80.

## 3. Criterios de éxito y parada

- Éxito: ≥6/29 resueltas, 0 regresiones, McNemar p<0,05 (puerta n=29 cumple).
- Parada: si tras la ejecucion completa n=29 se obtienen <6/29 o hay
  regresiones, se detiene y se declara; no se fuerza una subida de nota sin
  evidencia.
- Gradualidad (Regla 34): opcional; el operador decidió corrida completa (29
  instancias).

## 4. Evidencia

- `swebench/data/registry.jsonl`: fila `t5-focus-n29` actualizada.
- `DOCS/REGISTRO_SWE.md`: fila regenerada via --doc.
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`: fila 14 actualizada si aplica.

Assisted-by: OpenCode (agente autonomo)
Revisado-por: pendiente de revision humana