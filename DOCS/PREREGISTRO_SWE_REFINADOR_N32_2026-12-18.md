# Pre-registro: refinamiento determinista de parches SWE n=32 (2026-12-18)

**Regla 18** (predicción y falsación antes de medir). **Reglas:** 0, 10, 12,
13, 17, 18, 22, 24, 25, 26.
**Requisito:** REQ-061 / REQ-049. **Categoría del tablero:** 14.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar la evaluación.

---

## 1. Contexto medido

- `qwen3-8b` sobre `sample62.txt`: **8/62 = 12,9 %** [6,7–23,4] IC95
  (`swebench/data/registry.jsonl`, corrida `qwen3-8b-n62-ctx16384`).
- En la evaluación `qwen3-8b-n62-editproto`, sobre las **primeras 32
  instancias** del mismo `sample62.txt` (orden estable del archivo, no elegido
  tras ver resultados) hay **5 resueltas**.
- De esos 32 parches, **2 tocan pruebas** (`django__django-11740`,
  `django__django-14007`) y hoy no se distinguen de un parche legítimo en la
  predicción; el evaluador los puntúa igual.
- El refinador determinista (REQ-049) rechaza íntegramente un parche que toca
  pruebas y descarta hunks vacíos/duplicados/inconsistentes. Nunca aplica el
  parche ni ejecuta tests.

## 2. Hipótesis

- **H14a (no degradación):** refinar los parches congelados **no reduce** el
  número de instancias resueltas respecto al mismo conjunto sin refinar
  (margen: 0 instancias; McNemar exacto).
- **H14b (higiene verificable):** el refinador identifica y neutraliza los
  parches que tocan pruebas (≥ 2/32), sin contarlos como resueltos.
- **H14c (opcional, sin coste):** el refinador reduce cambios totales en al
  menos un parche aceptado.

Predicción previa: H14a se cumple (empate 5/32 vs 5/32) porque los dos parches
rechazados no están resueltos; H14b se cumple; H14c probablemente falso
(reducción media pequeña, la mayoría de parches ya son mínimos). Si H14a se
falsa (el refinador rompe un parche resuelto), se publica negativo y el
refinador **no** se habilita por defecto antes de evaluación.

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Conjunto | primeras **32** instancias de `swebench/data/sample62.txt` (orden del archivo, fijado ahora) |
| Predicciones | `swebench/data/predictions/qwen3-8b.jsonl` con SHA-256 registrado |
| Brazo A (baseline) | predicciones sin tocar |
| Brazo B (tratamiento) | mismo parche pasado por `lai patch refine --json`; si el refinador lo rechaza, la predicción queda vacía (parche no evaluable) |
| Evaluador | `swebench/evaluate.py` oficial, contenedores limpios, `--timeout 1800`, `--network none`, una corrida por brazo con run-id propio |
| Criterio | `resolved` por instancia del reporte oficial; denominador 32 |
| Estadística | McNemar exacto pareado, IC95 Wilson por brazo, instancias discordantes |
| Intervención única | refinamiento determinista; **sin** cambiar modelo, prompt, contexto ni tests |
| Registro | dos filas en `swebench/data/registry.jsonl` (Regla 13) y `DOCS/REGISTRO_SWE.md` regenerado |

## 4. Regla de decisión (congelada)

1. Si H14a se cumple y H14b también ⇒ el refinador se documenta como **filtro
   de seguridad** previo a evaluación (rechaza parches que tocan tests), la
   nota 14 no sube por sí sola (no mejora resolución) y se declara el siguiente
   cuello: capacidad del modelo/generación.
2. Si H14a se falsa ⇒ refinador no habilitado por defecto; nota 14 no sube;
   se documenta qué parche resuelto se perdió.
3. Si el refinador rechaza un parche que estaba resuelto, el resultado se
   publica como negativo con la instancia concreta.

## 5. Límites declarados

- La muestra es **por disponibilidad** (las 62 instancias de `sample62.txt`
  tienen imagen local), no aleatoria; no se extrapola a SWE-bench completo.
- Es una intervención **post-generación** sobre predicciones congeladas: mide
  el refinador, no la capacidad del modelo ni el bucle agéntico.
- No se ejecuta un modelo nuevo en esta corrida; el coste es de evaluación
  Docker (minutos), no de inferencia.
- `n=32` ≥ 30, pero una sola familia de modelo y un solo benchmark (Python).

## 6. Referencias (Reglas 17/25/26)

SWE-bench (arXiv:2310.06770), Agentless (arXiv:2407.01489), SWE-agent/ACI
(arXiv:2405.15793), Multi-SWE-bench (arXiv:2504.02605) y el catálogo global
`DOCS/FUENTES_GLOBALES_2026-12-17.md`. La motivación de reducir parches viene
de Luo et al. (arXiv:2608.13292) citada en `patch_refiner.rs`; las cifras
externas son contexto, no resultados de lai.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Evaluación local con Docker; sin cloud ni API keys.
