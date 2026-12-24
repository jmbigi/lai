# Medición — entrenamiento con granularidad de función (2026-12-24)

**Reglas:** 12, 15, 17, 18, 21, 22, 24, 26, 28. **Categoría:** 14 (componente;
**la nota no cambia**). **Pre-registro:** `DOCS/PREREGISTRO_SWE_GRANULARIDAD_2026-12-24.md`
(con Enmienda 1: contexto compacto, escrita antes de ver resultados del adaptador).

## 1. Datos construidos

- Mutaciones AST en módulos reales con tests (`estimate.py`, `compare.py`,
  `registry.py`), conservadas solo si el test falla y la referencia vuelve a
  verde. Split por módulo: entrenamiento en esos 3, evaluación en
  `bestof_metrics` y `locate_hint`.
- **40 train / 4 val** generados; **0 filas inválidas** (cada `completion`
  parsea y define la función del issue).
- Tokens totales por fila: mediana 870, máximo 2242 → **37/40 usadas** con
  `max_seq_len` 1024 (3 omitidas y contabilizadas).
- Prompt de entrenamiento **idéntico** al de inferencia (`build_prompt`), con
  contexto compacto: imports/constantes + función objetivo (157–623 tokens,
  mediana 424 en las 20 tareas de evaluación).

## 2. Entrenamiento

- Qwen2.5-3B-Instruct, QLoRA NF4 r16/α32, lr 2e-5, 2 épocas, seed 42,
  `max_seq_len` 1024, eval batch 1. 83 s.
- `train_loss` **0,113**; `eval_loss` 0,230 → **0,227** (solo 2 filas de
  validación: dato débil, no se usa como criterio).

## 3. Resultado (n=20 held-out, mismo arnés y mismo prompt)

| Brazo | Pass@1 | Wilson 95 % |
|---|---:|---|
| Base, contexto compacto | **5/20** (25 %) | [0,112; 0,469] |
| Adaptador de granularidad | **6/20** (30 %) | [0,145; 0,519] |

- Δ = **+1 tarea (+5 pp)**.
- Discordancias: adaptador 2, base 1 → **McNemar p=1,0**.
- Criterio pre-registrado: ≥6 tareas más y 0 regresiones → **no se cumple**.
- Se pierde `bestof_metrics-001` (base lo resolvía) y se ganan
  `bestof_metrics-006` y `locate_hint-002`.
- Los fallos restantes siguen a **1–4 tests** de distancia; ninguno se convirtió
  por el adaptador.

## 4. Hallazgo secundario: el contexto importa

| Base, mismo 3B | Pass@1 | Wilson 95 % |
|---|---:|---|
| Archivo completo | 3/20 | [0,052; 0,360] |
| **Contexto compacto** | **5/20** | [0,112; 0,469] |

- Discordancias: compacto 3, completo 1 → McNemar **p=0,625** (no significativo,
  n=20). Se reporta como observación, **no** como mejora demostrada.
- Interpretación plausible: con 3B, 1.700 tokens de archivo añaden ruido sin
  información útil para la función; el contexto mínimo (imports + función)
  reduce la superficie de atención. No se afirma causalidad con este n.

## 5. Decisión

- **H1 falsada en este piloto.** La granularidad de los datos, con 37 filas y 2
  épocas, no mejora la corrección semántica del 3B.
- **La nota 14 sigue en 45.** No hay SWE real n≥30, ni Δ≥10 pp con p<0,05.
- No se repite el patrón de presentar un componente como capacidad SWE.
- El arnés AST y el contexto compacto se conservan porque son reproducibles y
  no dependen del adaptador.

## 6. Límites

- n=20 (PRELIMINAR) y 37 filas de entrenamiento: potencia muy baja; un efecto
  real menor que ~15 pp sería indistinguible.
- Suite pública como feedback/oráculo; no es PASS_TO_PASS/FAIL_TO_PASS oculto.
- Un solo seed, un solo modelo, tres módulos de entrenamiento.

## 7. Siguiente paso (sin modelos mayores, una variable)

1. Aumentar datos **verificados** de la misma granularidad (≥200 filas) antes de
   repetir el entrenamiento; con 37 filas no se puede separar "no aporta" de
   "no había datos" (Regla 18).
2. Alternativa con más señal: reutilizar las **propuestas cercanas** del propio
   3B (1–3 tests fallando) como pares de corrección, filtradas por tests.
3. Mantener el criterio: SWE real n≥30, Δ≥10 pp, McNemar p<0,05 y oráculo
   íntegro antes de tocar la nota.

## 8. Artefactos

- `experiments/swe_train_s6/scoped_dataset_{train,val}.jsonl` (40/4).
- `experiments/swe_train_s6/adapter_scoped/` (adaptador, no versionado por
  tamaño).
- `experiments/swe_train_s6/results/compact_{base,adapter}_{s6b,s6c}.json`.
- `experiments/swe_train_s6/generate.py --scoped-out` y
  `swebench/scoped_repair.py --context compact`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
