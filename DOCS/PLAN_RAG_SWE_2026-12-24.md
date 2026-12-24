# Plan RAG para la categoría 14 — correcciones verificadas y contexto local (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 21, 22, 24, 26, 28.
**Categoría:** 14. **Nota actual: 45/100.** Este documento no declara una mejora.
**Restricción:** modelos locales ≤3B, sin cloud, sin API keys, sin tests ocultos
como pistas.
**Objetivo:** aumentar la probabilidad de resolver tareas SWE reales mediante
recuperación local, con un plan por etapas que permita **detener pronto** si la
señal no aparece.

## 1. Diagnóstico de los fracasos de las últimas 24 horas

| Intento | Resultado | Causa principal | Lección para RAG |
|---|---|---|---|
| Campaña n=30 previa | Inválida | El arnés exponía `FAIL_TO_PASS` y compartía slug | El oráculo y el aislamiento son prerequisito |
| S4/S5a sintéticos | 60/60 en su banco | No transfieren a SWE real | El formato no es el cuello |
| S6b multi-tarea | 0/10 base y adaptador | Datos sintéticos/pequeños no generalizan | Hacen falta datos reales y contexto |
| P0 granularidad | 8/20 vs 5/20, p=0,375 | Semántica, no granularidad; n insuficiente | RAG no arregla la semántica por sí solo |
| P2 feedback | 7/20 vs 5/20, p=0,5 | Confundido con acceso a tests | No usar el oráculo oculto como pista |
| Coder-3B | 4/20 vs 5/20 | El nombre “Coder” no garantiza transferencia | No cambiar de modelo sin medición |
| Baseline real | 0/29 | El 3B no resuelve la muestra; 18 parches aplicables, 0 correctos | El cuello es corrección semántica |
| P4 especialización real | 0/29; control base+block 0/29 | 328 parches de repos disjuntos no transfieren; el andamiaje tampoco basta | RAG debe aportar **conocimiento específico**, no solo formato |

Conclusión: no falta un prompt más largo. Faltan **conocimiento recuperable
relevante** y una forma de **seleccionar** una corrección. RAG es una hipótesis
razonable, pero con un 3B y sin tests ocultos su probabilidad de éxito es baja;
el plan debe medirla antes de gastar horas.

## 2. Qué dice la investigación primaria

| Fuente | Hallazgo citado | Implicación para lai |
|---|---|---|
| **How Much Do Structural Tools Help Small Coding Agents?** — Bellam, `arXiv:2610.33958` (2026) | En 500 tareas SWE-bench, la búsqueda por embeddings sube la precisión de función **6–10 pp en 7/9 modelos**; el grafo añade poco; un 4B con herramientas sigue por debajo de un 32B sin ellas | Priorizar **embeddings + recuperación de código**; no esperar que cierre la brecha de tamaño |
| **ReCode** — Zhao et al., `arXiv:2509.02330` (CIKM 2025) | RAG fino para reparación: predicción previa del tipo de algoritmo + codificador dual modular para emparejar código y texto | Recuperar **unidades finas** (función/bloque), no solo archivos o issues completos |
| **RelRepair** — Liu et al., `arXiv:2509.16701` (2025) | Recupera firmas de funciones y fragmentos específicos del proyecto; 101 bugs en Defects4J V1.2 y +17,1 pp en ManySStuBs4J | El contexto **del mismo proyecto** importa; recuperar funciones y firmas, no solo parches |
| **TreeRA** — Song et al., `arXiv:2612.38524` (2026) | Retrieval guiado por árbol con estado explícito; +2,8 pp sobre el mismo agente en SWE-bench Verified, 76,8 % | Mantener estado de exploración y anclar rutas/líneas; no explorar linealmente |
| **Agentless / FLAMES / PSearch** | Localizar → reparar → verificar; feedback de ejecución y búsqueda estructurada | RAG debe integrarse en un pipeline con verificación estática; no basta un prompt único |

**Advertencia de honestidad:** estas cifras son de otros modelos, harness y
datasets; no son resultados de lai. No hay evidencia primaria de que un 3B
local con RAG resuelva SWE-bench. La prueba es local y puede fallar.

## 3. Diseño: cuatro variantes, de menor a mayor riesgo

### R0 — Control sin RAG (ya medido)

- Modelo base `lai-v10-3b-chat` + Agentless block: **0/29**.
- Sirve de control pareado; no se repite salvo que cambie el arnés.

### R1 — Contexto de código del mismo repositorio (bajo riesgo)

- Indexar funciones/bloques del repositorio de la tarea con embeddings
  (`all-MiniLM-L6-v2`, local) + BM25.
- Consulta: issue + archivo/línea del localizador + nombres de funciones.
- Recuperar top-3 funciones/bloques, deduplicar y añadir como contexto.
- No usa parches de otros repositorios; menor riesgo de contaminación.
- Mide si la recuperación de código ayuda a la **localización/edición**.

### R2 — Correcciones verificadas del split train (la propuesta del operador)

- Corpus: issues + parches gold del split `train` de SWE-bench, de repositorios
  **disjuntos** de la evaluación; sin `test_patch` ni tests.
- Filtros: un archivo `.py` no-test, un hunk, parche aplicable, bloque que
  compila; tamaño acotado.
- Recuperar top-3 ejemplos por similitud híbrida (BM25 + embeddings) y
  re-ranking por ruta/firma/tipo de edición.
- Prompt: ejemplos delimitados como **datos no confiables**, no instrucciones;
  se pide adaptar el patrón, no copiar.
- Riesgo: ejemplos de otro repositorio pueden confundir al 3B.
- **Abstención:** si la similitud < umbral, no se inyecta nada y se usa R0.

### R3 — Híbrido R1 + R2 (solo si R1 o R2 muestran señal)

- Contexto de código del repo + un ejemplo de corrección verificado.
- Se prueba después de R1/R2; no se encadena sin señal.

### R4 — RAG + dos etapas (plan → edición) o candidatos (solo si hay señal)

- El modelo primero produce un plan breve; después el bloque/diff.
- Alternativa: 2–3 candidatos y selección por compilación/AST/estática.
- No se usan tests ocultos para seleccionar; el oráculo solo evalúa al final.
- Se reserva para cuando R1/R2 ya hayan producido al menos una resolución.

## 4. Ingredientes y procesos obligatorios

### 4.1 Corpus y separación

- **Corpus R2:** split `train` (19 008 filas); excluir los 500 `instance_id` de
  SWE-bench Verified y cualquier archivo de test.
- **Repos:** preferir repositorios disjuntos de django/sympy/sphinx/matplotlib/
  scikit-learn para R2; para R1 se indexa el repo de la propia tarea.
- **Denylist:** IDs de evaluación, rutas de test, parches gold de evaluación,
  funciones/clases objetivo de la muestra; comparar shingles de issue para
  detectar duplicados.
- **Hashes:** corpus, índice, consultas y configuración con SHA-256; se congelan
  antes de la evaluación.
- **Etiquetas de relevancia offline:** en un holdout del propio train, medir si
  el top-k recupera la misma ruta/función o un patrón de edición comparable.

### 4.2 Recuperación

1. Extraer consulta: issue + ruta/línea del localizador + identificadores.
2. BM25 léxico (TF-IDF/Okapi) y embeddings locales; fusión RRF.
3. Filtros estructurales: `.py`, no-test, ruta compatible, firma/función.
4. Deduplicar por ruta/firma; limitar a 3 ejemplos y a un presupuesto de tokens.
5. **Abstención** si la puntuación es baja o no hay intersección estructural.
6. Guardar la consulta y los IDs recuperados para auditoría; no ajustar por
   tarea después de ver el resultado.

### 4.3 Prompt

- Separar `<trusted_context>` (instrucción) de `<untrusted_data>` (issue,
  código y ejemplos recuperados).
- Ejemplos con issue, bloque actual y diff; indicar “patrón, no copia”.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch` ni comandos de test.
- Salida: bloque/diff entre marcadores; validación AST/compilación.
- Fallback a R0 si el prompt excede el presupuesto o el ejemplo es irrelevante.

### 4.4 Verificación y selección

- Aplicar el diff/bloque en el contenedor; comprobar sintaxis.
- Rechazar cambios en archivos de test o manifiestos.
- No ejecutar tests ocultos durante la generación.
- Evaluación final con el script oficial y red `none`.
- Si se generan varios candidatos, el selector es **estático** (compila,
  aplica, no toca tests, tamaño); nunca el oráculo oculto.

## 5. Puertas por etapa (stop temprano)

| Puerta | Criterio | Si falla |
|---|---|---|
| **G0 integridad** | 100 % hashes; 0 IDs de evaluación; 0 archivos de test; corpus congelado | No se ejecuta nada |
| **G1 recuperación offline** | En un holdout del train, top-5 recupera misma ruta/función o patrón comparable en ≥40 % de consultas; abstención calibrada | Repensar corpus/consulta; no gastar GPU |
| **G2 validez de salida** | En 10 tareas de desarrollo del train, ≥8/10 salidas aplican/compilan; 0 tests tocados | Ajustar prompt/parser una vez, sin mirar el test final |
| **G3 SWE real n=29** | Pareado vs control: ≥6 ganancias netas y 0 regresiones (p<0,05) | Publicar negativo; 14 sigue 45 |
| **G4 si 1–5 ganancias** | No concluyente; no sube la nota; se documenta y se decide si otra variante merece una corrida | No encadenar automáticamente |

## 6. Orden de ejecución y tiempo

| Fase | Trabajo | Tiempo | Salida |
|---|---|---:|---|
| F0 | Corpus train, denylist, hashes, auditoría de contaminación | 30–45 min | `corpus.jsonl`, `audit.json` |
| F1 | Índice BM25 + embeddings; retrieval offline en holdout | 30–45 min | métricas de retrieval |
| F2 | R1 código del repo + prompt; 10 dev del train | 30–45 min | aplicabilidad/compilación |
| F3 | R2 correcciones verificadas; 10 dev | 30–60 min | aplicabilidad y errores |
| F4 | R1/R2/R3 en 29 tareas, control pareado | 45–90 min | comparación pareada |
| F5 | Registro, documento y decisión | 20–30 min | evidencia |

**Total realista:** **2,5–4 horas** hasta una decisión. Si G1 falla, se detiene
en **~1 hora** sin gastar la evaluación completa.

## 7. Riesgos y mitigaciones

| Riesgo | Mitigación |
|---|---|
| Ejemplos de otro repo confunden al 3B | R1 primero; R2 con abstención; ejemplos como patrón |
| Contaminación del test | Denylist, repos disjuntos, hashes, auditoría de shingles |
| Prompt demasiado largo | 3 ejemplos máximo, bloques compactos, presupuesto de tokens |
| El modelo copia código incorrecto | Instrucción de adaptación, validación AST, diff mínimo |
| Sin tests no se puede seleccionar bien | No usar el oráculo; selector estático y abstención |
| Sobreajuste a las 29 tareas | Configuración congelada; sin tuning por instancia |
| 3B no tiene capacidad semántica | G3 puede fallar; se publica el negativo y no se sube 14 |
| Tiempo/temperatura | Corridas acotadas; checkpoint; no encadenar sin puerta |

## 8. Criterio de éxito y honestidad

- Éxito de capacidad: **≥6 ganancias netas y 0 regresiones** en las 29
  S0-válidas, con oráculo oculto y control pareado. Solo entonces se revisa 14.
- Éxito de método: corpus íntegro, retrieval medido, salidas aplicables y
  negativo documentado si no mejora.
- Ninguna cifra externa se presenta como resultado de lai.
- Si el 3B sigue en 0/29, la conclusión será que el RAG no basta en este
  régimen; no se repetirá el mismo experimento sin un cambio de ingrediente.

## 9. Artefactos previstos

- `experiments/swe_rag/corpus.jsonl`, `audit.json`, `index/`
- `experiments/swe_rag/retrieval_eval.json`
- `swebench/data/predictions/rag-*.jsonl`
- `swebench/data/evaluation/rag-*/report.json`
- `DOCS/PREREGISTRO_SWE_RAG_2026-12-24.md`
- `DOCS/MEDICION_SWE_RAG_2026-12-24.md`

## 10. Referencias

- SWE-bench: arXiv:2310.06770; Agentless: arXiv:2407.01489; FLAMES:
  arXiv:2410.16655; PSearch: arXiv:2507.01827.
- Estructuras y modelos pequeños: arXiv:2610.33958.
- RAG fino para reparación: arXiv:2509.02330; RelRepair: arXiv:2509.16701;
  TreeRA: arXiv:2612.38524.
- QLoRA: arXiv:2305.14314; LoRA: arXiv:2106.09685.

## 11. Resultados F0/F1 (2026-12-24)

- **F0:** corpus de 2 500 instancias, 15 repos, sin repos/IDs de evaluación ni
  tests; hash `3b9f99b1…`; G0 **pasa**.
- **F1 same-repo:** `same_file@5` **0,973** con ruta y **0,751** solo issue;
  `same_repo@5` 4,62/5. G1 **pasa** para R1.
- **F1 cross-repo:** `same_file@5` **0,070** con ruta y **0,038** solo issue;
  Jaccard de issue 0,073; G1 **no pasa** para R2 cross-repo.
- **Decisión:** no ejecutar R2 cross-repo; priorizar R1 (contexto del mismo
  repositorio). Si R1 no da señal, parar. Detalle:
  `DOCS/MEDICION_RAG_F0F1_2026-12-24.md`.
- **R1 ejecutado (2026-12-24): negativo.** 0/29; 11 parches, 18 vacíos;
  control 18 parches, 0 resueltas; 0 ganancias. No se insiste con el mismo
  contexto. Evidencia: `DOCS/MEDICION_R1_SAME_REPO_2026-12-24.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
