# Cambio: fusión de `origin/windows` en `main` y reconciliación de trabajo local

**Fecha:** 2026-12-30
**Alcance:** integración de rama + resolución de trabajo local sin commitear.
**Reglas:** 10 (antes/después), 12, 13, 17, 22, 24, 25, 34.

## Antes

- `main` = `5ff75b1`, alineado con `origin/main` (0 commits propios pendientes).
- `origin/windows` = `1ab606b`, **16 commits** que `main` no tenía y 0 al revés
  (es decir, descendiente directo: fast-forward, no hace falta commit de merge).
- Trabajo local **sin commitear** en 6 archivos modificados + 11 untracked,
  solapado parcialmente con la rama:
  - `swebench/data/registry.jsonl`: fila `t5-focus-n30-real` que `windows` no tenía.
  - `DOCS/REGISTRO_SWE.md`: generado para 63 corridas (62 en `windows`).
  - `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`: fila 14 en 6/30; el resto desactualizado.
  - `DOCS/PREREGISTRO_T6_13_2026-12-28.md`: §5.1–§5.6 con la corrida OOD-C ejecutada.
  - `.commandcode/taste/taste.md` (editado) y `lai_rust/.lai/memory.db` (modificado),
    ambos **eliminados** por `windows`.
  - `experiments/ai_curriculum/{generate_ood_c.py,ood_c_tasks.json}` untracked y
    **distintos** de los de `windows`.

## Después

- `main` = `1ab606b` + 1 commit de integración (fast-forward previo, sin merge commit).
- `origin/main` actualizado con `git push`.
- Los 4 archivos de trabajo local están reconciliados y commiteados; los artefactos
  de evidencia untracked quedan versionados (ver «Problemas resueltos»).

## Problemas resueltos durante la fusión

1. **Dos bancos OOD-C distintos (contradicción detectada).** La ejecución local
   del 2026-12-28 usó `prefix_sum`/`prefix_max`/`prefix_min`; la rama curó el
   2026-12-29 un banco nuevo `adam_step`/`clip_grad_norm`/`cosine_lr_schedule`
   con validación y tests. **Resolución:** prevalece el banco vigente de la rama
   (más completo: 1 MB, `--validate-all`, `tests/test_ood_c_bank.py` 5 passed) y la
   corrida previa se conserva como evidencia histórica en
   `DOCS/PREREGISTRO_T6_13_2026-12-28.md` §5.1, marcada explícitamente como **no**
   equivalente a la medición pre-registrada. No se borra ninguna medición (P0.1).
2. **Fila 14 del tablero divergente.** `windows` aportaba la validación de guardas
   (2026-12-29) y el trabajo local aportaba n=30. **Resolución:** fila fusionada con
   ambas mitades; nota 14 permanece en 78/100 en las dos versiones.
3. **Filas 12 y 13 desactualizadas localmente.** **Resolución:** se adopta la versión
   de la rama (incluye la medición H5 multilingüe 2026-12-19).
4. **`taste.md` y `memory.db` eliminados por la rama pero modificados localmente.**
   **Resolución:** se mantiene la eliminación del índice (intención de la rama) y el
   contenido/basedatos se conservan: respaldo en
   `/tmp/user/1000/opencode/backup-premerge-2026-12-30` y `memory.db` restaurado en
   disco sin trackear.
5. **Documento de registro desincronizado.** **Resolución:** regenerado con
   `python swebench/registry.py --doc` (Regla 13: nunca a mano).
6. **`experiments/swe_train_s6/teacher_verified.jsonl` vacío (0 bytes).** *Corrección
   de una afirmación errónea de esta misma sesión (P1.6).* Primero se interpretó como
   «artefacto sin contenido, no es evidencia». Verificado después: el archivo lo
   escribe `teacher_generate.py` **al final** del bucle (línea 77) y se escribió el
   2026-12-23 23:49:28, 3 ms antes que `train_s6b.jsonl`, que resultó **idéntico
   byte a byte** a `train.jsonl` (54 = 54 líneas). Es decir: `rows == []` → **0 parches
   del profesor verificados**, coherente con lo ya publicado en
   `DOCS/ENTREGA_2026-12-24.md:52` («profesor 7B 0/10») y
   `DOCS/PLAN_EFECTIVO_14_V2_2026-12-23.md:77` («0/10 trayectorias verificadas»).
   **Resolución:** se **commitea** como artefacto legible de un resultado negativo
   medido (precedente: `experiments/forgetting/cmmlu_control.jsonl`, trackeado y
   vacío); el 0 bytes *es* el resultado. No se borra (P0.3).

## Metodología (Regla 22)

- **Antes/después:** `main` sin los 16 commits → `main` con ellos + 4 archivos
  reconciliados + 9 artefactos de evidencia versionados.
- **Verificación ejecutada (salida real):**
  - `cargo fmt --check` → sin salida (OK).
  - `cargo check --all-targets` → `Finished dev profile ... in 48.50s`.
  - `cargo clippy --all-targets -- -D warnings` → `Finished dev profile ... in 36.65s`.
  - `cargo test` → todas las suites `test result: ok`, **852 passed / 0 failed**
    en la suite de librería, 0 pánicos.
  - `python3 -m pytest tests/test_ood_c_bank.py tests/test_t5_defect_guards.py -q`
    → **27 passed** en 8,26 s.
  - `python3 scripts/check_autonomy_scores.py` → `RESULTADO: OK`.
  - `python3 scripts/check_metarules.py` → `RESULTADO: OK (130 comprobaciones)`.
- **Criterio:** la fusión se acepta solo si el árbol combinado compila, pasa la
  suite y los dos verificadores deterministas; se cumplió.

## Investigación externa (Reglas 17 y 25)

No hay literatura externa aplicable: la operación es **integración de control de
versiones** (`git merge --ff-only`), no una técnica de IA. Se declara explícitamente
en lugar de citar fuentes inventadas (P0.2). La documentación oficial consultada
como referencia de procedimiento es el manual de Git (`git merge`, `git stash`),
verificable en `git --help merge`. No se añaden cifras externas presentadas como
resultados de lai (Regla 12). Cobertura geográfica global (Regla 25): **no aplica**
al tratarse de una operación local de repositorio; se declara la limitación.

## Evidencia (Regla 22 / P0.1)

- Artefactos versionados en este commit: `experiments/ai_curriculum/ood_c_subset.json`,
  `experiments/ai_curriculum/results/ood_c_{base,base_subset,adapter,adapter_subset}.json`,
  `experiments/swe_strategy/ood_c_instances_seed1.json`,
  `experiments/swe_train_s6/scoped_big_{train,val}.jsonl`.
- Respaldos previos (no destructivo): `/tmp/user/1000/opencode/backup-premerge-2026-12-30`
  (17 archivos) y `stash@{0}` (`trabajo local pre-merge origin/windows`).

## Límites declarados (Regla 24)

- No se ejecutó ninguna medición nueva en este cambio: **no sube ninguna nota** del
  tablero; la categoría 13 sigue en 65 y la 14 en 78.
- La medición pre-registrada del banco OOD-C vigente (entrenamiento + evaluación
  pareada) sigue **pendiente**, con las enmiendas §7–§9 declaradas antes de ejecutar.
- `git push` publica los 16 commits previos de la rama tal cual fueron integrados.

---

Assisted-by: opencode/mimo-v2.6-flash (xiaomi-token-plan-sgp)
Revisado-por: pendiente de firma del operador
