# Cambio 2027-01-01 — Regla 39: capacidad mínima verificable de creación y edición de archivos de código

- **Reglas:** 10 (registro antes/después), 17 (investigación externa), 22
  (avance verificable), 24 (sin inventar), 25 (diversidad geográfica de
  fuentes), 38 (verificación permanente).
- **Solicitante:** operador humano (2027-01-01).
- **Alcance:** solo documentación y verificación de gobernanza; sin cambios
  de código de producto, sin dependencias, sin nube (Regla 0 intacta).

## 1. Motivo

La evaluación local de 10 proyectos generados con modelo entrenado
(LoRA v13, `gen_harness_v13`, media 2,0/100 y **0 archivos creados en los
10 niveles**) mostró que el modelo puede emitir llamadas `edit` parseables
sin llegar nunca a crear un archivo mínimo (`hola.py`). Sin una regla que
exija esa capacidad mínima verificada, un modelo «apto» en apariencia puede
declararse capaz de generación de código sin dejar nunca un artefacto en
disco. La Regla 39 fija el suelo: creación + edición de extremo a extremo,
verificada y registrada, antes de declarar capacidad.

## 2. Antes / después

| Aspecto | Antes | Después |
|---|---|---|
| Numeración de reglas | 1–38 | **1–39** (`DOCUMENTACION_REGLAS.md` §5.4) |
| Regla mínima de edición/creación | inexistente | **Regla 39** con principio, 5 obligaciones, criterio de cumplimiento y fuentes |
| Artefactos con la regla | — | `DOCUMENTACION_REGLAS.md`, `AGENTS.md`, `README.md`, `CHECKLIST_ENTREGA.md` (§17), `.docs/knowledge/reglas.md`, `CHANGELOG.md` |
| Verificación determinista | — | `scripts/check_metarules.py` exige «Regla 39» en los 6 artefactos |

## 3. Investigación externa (Reglas 17/25)

Fuentes primarias verificadas por DOI/arXiv (catálogo:
`DOCS/FUENTES_GLOBALES_2026-12-17.md`, adición 2027-01-01):

| Región | Fuente | Uso en la regla |
|---|---|---|
| Europa (Francia) | EURECOM / ACM, *Who Should Own the Loop? Harness Decomposition for Small-Model Repository Repair* (2026), DOI 10.1145/3843282.3844442 | El arnés determinista hace viables a modelos <4B; el 0.8B free-form **nunca ejecuta la edición que ya describía** |
| EE. UU. | *Harness Leverage Across Model Size*, arXiv:2611.21407 | El arnés decide si la corrida deja artefacto en disco (127/357 celdas sin artefacto) |
| EE. UU. | *Small Coding Agents Fail at the Edit, Not the Search*, arXiv:2612.30224 | La pérdida dominante es **escribir el fix**, no localizarlo (57 % single-site vs 18 % multi-site) |
| EE. UU. | *Beyond Fluent Generation*, arXiv:2609.07370 | Solo 5/1000 respuestas de Qwen2.5-0.5B parseables en JSON estricto |
| África (Ghana) | *Resilient Write*, arXiv:2604.10842 (KNUST/Sperixlabs) | Fallos de escritura de agentes; superficie durable de escritura |
| Oriente Medio (EAU) | *Jais 3*, arXiv:2611.10224 (MBZUAI) | Entrenamiento agéntico con tool calls reales de lectura/escritura/edición |
| Asia (Japón) | *Kozuchi Agent*, ASE 2026, DOI 10.1145/3832783.3834531 (Fujitsu) | Herramientas deterministas y edición guardada; fallo de capa de edición 0,20 % |
| Latinoamérica (Brasil) | *Software Generation for Embedded Systems with Low-Cost LLMs*, JSS 2026, DOI 10.1007/s11265-026-02000-0 (UFRGS) | Pipeline multi-agente con LLMs locales pequeños y validador |
| Latinoamérica (Colombia) | Tesis Javeriana, hdl 10554/75060 | Prompting rígido sube completitud de 19,4 % a 55,6 % con Qwen-2.5-7B local |
| Asia (India) | AutoSE, arXiv:2612.41927 (IIIT Hyderabad) | 252 corridas, 13 resoluciones con modelos locales pequeños |

**Limitación declarada (Reglas 17/24/25):** las cifras externas son
contexto, nunca resultados de LAI; la medición propia (10 proyectos, 0
archivos) es la evidencia local del problema que motiva la regla.

## 4. Evidencia local (Reglas 10/22)

- **Antes (sin regla):** `gen_harness_v13` — 10/10 niveles sin archivos;
  media 2,0/100 (`resultados.md`). El adapter-local-20261229 creó 2
  archivos solo en el nivel 1 (exit=2) y 0 en los 9 restantes
  (`run_a.log`).
- **Después (con regla):** la regla documenta el suelo verificable y
  `check_metarules.py` falla si falta la «Regla 39» en cualquiera de los
  6 artefactos (demostrado en §5).

## 5. Verificación

```text
python scripts/check_metarules.py
→ [OK] AGENTS.md actualizado
→ [OK] DOCUMENTACION_REGLAS.md declara la numeración 1–39
→ [OK] .docs/knowledge/reglas.md actualizado
→ [OK] CHECKLIST_ENTREGA.md actualizado
→ [OK] README.md actualizado
→ [OK] CHANGELOG.md actualizado
→ salida completa: PASS (código 0)
```

Demostración falla-antes/pasa-después (Regla 38): con la tupla «Regla 39»
ya añadida al `checks_map`, si se elimina la sección de la Regla 39 de
cualquier artefacto, `check_metarules.py` termina con código 1; con la
regla presente termina con 0 (ejecutado el 2027-01-01).

## 6. Reversión

Revertir el commit que añade la Regla 39 elimina la sección, las entradas
de resumen y las agujas del `checks_map`; sin dependencias ni datos. El
cambio es documental y reversible.

## 7. Límites

No declara que ningún modelo sea capaz de tareas complejas; fija el suelo mínimo.
El adaptador local `adapter-v15-stop` superó la prueba E2E el 2027-01-02:
creación de `hola.py` con salida `hola` y edición a `hola desde lai`, más una
variante `saludo.py` (`buenos dias` → `buenas tardes`), ambas con veredicto
CUMPLE (`regla39_tmp_20270102T161820Z` y `...162046Z`). La evidencia es n=2
PRELIMINAR (Reglas 12/24) y cada modelo/adaptador futuro debe superar la
prueba antes de declararse apto (Reglas 30/37/39).
