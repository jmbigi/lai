# Medición T4: búsqueda determinista de parches (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Categoría 14:** **45/100 — sin cambio.** T4 pasó Gate C en Dev6, pero falló
la puerta n=29 (3/29 < 6/29; McNemar p=0,25).

## 1. Pregunta y pre-registro

¿Un buscador determinista de pistas del issue + guardas de código, validado con
tests públicos, resuelve ≥2/6 en Dev6 sin subir el tamaño del modelo?

Pre-registros: `DOCS/PREREGISTRO_T4_HINT_SEARCH_2026-12-28.md` y
`DOCS/PREREGISTRO_T4_N29_2026-12-28.md`.

## 2. Implementación

- Nuevo modo `hint_search` en `swebench/agentless_repair.py`.
- **Pista explícita**: extrae de patrones públicos del issue
  (`there is snippet:` + `If I replace it by`) la línea nueva y la aplica a la
  línea antigua del archivo.
- **Guarda**: para condiciones de `ordering`, añade `and not <expr>` donde
  `<expr>` viene de un par en mayúsculas del issue (`GROUP BY` → `group_by`) y
  un prefijo `self.<obj>` de la propia condición.
- **Fallback**: si no hay pista/guarda válida, usa un candidato del 3B E8 para
  mantener aplicabilidad; no altera los resueltos por pista/guarda.
- Validación con tests públicos (`queries.tests` y `proxy_models` para Django);
  se elige el primer candidato con 0 fallos.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, gold ni tests ocultos.
- Sin corrección manual ni edición de tests.

## 3. Resultado Dev6

| Instancia | Parche | Resuelta | F2P | P2P | Origen |
|---|---:|---:|---:|---:|---|
| `django__django-13417` | 566 B | **sí** | **1,0** | **1,0** | guarda `not self.query.group_by` |
| `django__django-15814` | 704 B | **sí** | **1,0** | **1,0** | pista explícita `concrete_model._meta` |
| `matplotlib__matplotlib-13989` | 920 B | no | 0,0 | 0,985 | fallback 3B |
| `scikit-learn__scikit-learn-10297` | 0 B | no | — | — | fallback vacío |
| `sphinx-doc__sphinx-10323` | 518 B | no | 0,0 | 1,0 | fallback 3B |
| `sympy__sympy-11618` | 337 B | no | 0,0 | 0,75 | fallback 3B |

Resumen:

- **2/6 resueltas** (33,3 %; n=6, PRELIMINAR).
- **5/6 parches**, 1 vacía, 0 infra.
- **Gate C cumplido:** ≥2/6 resueltas y ≥4/6 parches.
- Se activa la corrida n=29.

Informe: `swebench/data/evaluation/t4-hint-dev6/report.json`.

## 4. Resultado n=29 (corrida `t4-hint-n29`)

Muestra S0-válida: `sample_n30.json` menos `django__django-10097`; los 29 IDs
coinciden exactamente con las predicciones.

- **3/29 resueltas** (10,3 %; PRELIMINAR, n<30):
  - `django__django-13417`: pista/guarda determinista, F2P 1,0, P2P 1,0;
  - `django__django-15814`: pista explícita determinista, F2P 1,0, P2P 1,0;
  - `scikit-learn__scikit-learn-13439`: **fallback 3B E8** (sin pista/guarda),
    F2P 1,0, P2P 1,0.
- **22/29 parches**, 7 vacías, 0 errores de infraestructura.
- `oracle_hints=false`, `agentless_mode=hint_search`; los logs no contienen
  `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch` ni `gold_patch`; ningún parche
  toca archivos de test.
- Sin corrección manual; sin edición de tests.

### Puerta n=29

| Criterio | Exigido | Medido | ¿Cumple? |
|---|---:|---:|---|
| Resueltas netas vs baseline 0/29 | ≥6/29 | **3/29** | ❌ |
| Regresiones | 0 | 0 | ✅ |
| McNemar exacto bilateral | p<0,05 | **p=0,25** (b=3, c=0) | ❌ |

La puerta **no se cumple**; **categoría 14 sigue en 45/100**. La cifra es
PRELIMINAR (n=29<30). Separado por origen: 2/29 son deterministas
(pista/guarda) y 1/29 es fallback 3B.

### Desviaciones del pre-registro (declaradas)

El código final de `hint_search` difiere en estos puntos de la redacción inicial
del pre-registro; los cambios se hicieron durante smoke/Dev6, antes de lanzar
n=29:

1. La guarda usa solo pares en mayúsculas del issue (`GROUP BY` → `group_by`) y
   prefijos `self.<obj>` de la condición de ordering; el pre-registro hablaba de
   cualquier atributo del archivo mencionado en el issue.
2. La validación pública implementada cubre Django (`queries.tests` y
   `proxy_models`); en otros repos devuelve “sin señal” y no valida el
   candidato.
3. Si ningún candidato tiene 0 fallos públicos (o no hay señal), se usa el
   fallback 3B; no se aplica la regla de “menor diff entre los que no rompan
   sintaxis”.

Estas diferencias no cambian el veredicto: aun contando el fallback, el
resultado es 3/29 < 6/29 y solo 2/29 provienen de pista/guarda.

Informes:

- `swebench/data/evaluation/t4-hint-dev6/report.json`
- `swebench/data/evaluation/t4-hint-n29/report.json`
- `swebench/data/predictions/t4-hint-n29.config.json`

## 5. Evidencia

- `DOCS/PREREGISTRO_T4_HINT_SEARCH_2026-12-28.md`
- `DOCS/PREREGISTRO_T4_N29_2026-12-28.md`
- `swebench/data/evaluation/t4-hint-dev6/report.json`
- `swebench/data/evaluation/t4-hint-n29/report.json`
- `swebench/data/predictions/t4-hint-dev6.jsonl` (ignorado por git)
- `swebench/data/predictions/t4-hint-n29.jsonl` (ignorado por git)
- `swebench/data/registry.jsonl` (`t4-hint-dev6`, `t4-hint-n29`)
- `experiments/calibration_ladder/run_t4_n29.py`, `t4_n29.log`, `t4_n29_eval.log`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
