# Cambio 2026-12-23 — Regla Primera: prioridad de objeto (IA, agentes, arneses)

**Reglas:** 1–3 (metarreglas), 10, 17, 22, 24. **Tipo:** gobernanza de primer
nivel. **Estado:** implementada y verificable con `check_metarules.py`.

## 1. Decisión del operador

Se establece como **primera prioridad oficial de lai** que el proyecto debe
**saber, investigar y entrenar**, antes que cualquier otra actividad, sobre
inteligencia artificial, agentes, arneses (harnesses) y temas directamente
relacionados. El conocimiento y la mejora de la IA local son el objeto
principal; el resto de capacidades se justifican por su contribución a ese
objeto o a su aplicación local verificable.

## 2. Antes

- `DOCUMENTACION_REGLAS.md` abría con la misión y la Regla 0, pero no declaraba
  explícitamente el **objeto y la prioridad de conocimiento/investigación/
  entrenamiento**.
- `AGENTS.md` y `.docs/knowledge/reglas.md` resumían Regla 0 y las reglas
  operativas, sin una regla de prioridad de objeto.
- Un cambio podía justificarse como “mejora” sin evaluar si contribuía al
  conocimiento de IA/agentes/arneses.

## 3. Después

- `DOCUMENTACION_REGLAS.md`: nueva sección **“Regla Primera — Prioridad de
  objeto”** antes de la misión, con obligaciones (saber, investigar, entrenar,
  aplicar), precedencia y verificación.
- `AGENTS.md`: sección de prioridad y primera entrada de *Key Rules*.
- `.docs/knowledge/reglas.md`: resumen versionado.
- `scripts/check_metarules.py`: exige “Regla Primera” en los tres documentos y
  las palabras “agentes”/“arneses” en el conocimiento versionado. Si alguien
  borra la regla, `make metarules` falla.

## 4. Precedencia (explícita)

- La Regla Primera define **el objeto y la prioridad**; no deroga la Regla 0.
- Ninguna investigación o entrenamiento puede introducir dependencia
  obligatoria de cloud, API keys, cuentas externas o software propietario.
- Si una actividad de IA choca con la Regla 0, prevalece la Regla 0 sobre la
  dependencia; la Regla Primera sigue fijando el objeto.
- El resto de conflictos se resuelven con la jerarquía de
  `DOCS/REGLAS_METAPROYECTOS.md` (seguridad > legalidad > privacidad > control
  humano > exactitud > eficiencia).

## 5. Investigación externa (Regla 17)

La regla no inventa una prioridad: se apoya en que el **arnés y la evaluación**
determinan lo que un agente puede demostrar, no solo el modelo.

- SWE-bench, *The Harness*: el entorno, la aplicación del parche y la ejecución
  de tests determinan la evaluación <https://www.swebench.com/SWE-bench/reference/harness/>.
- Xia et al. (2024), *Agentless: Demystifying LLM-based Software Engineering
  Agents*, arXiv:2407.01489 — la arquitectura del agente/arnés explica gran
  parte del rendimiento.
- Yao et al. (2022), *ReAct: Synergizing Reasoning and Acting in Language
  Models*, arXiv:2210.03629 — el bucle razonar-actuar es una palanca de agente.
- Feng, McDonald & Zhang (2025), *Levels of Autonomy for AI Agents*,
  arXiv:2506.12469 — la autonomía y el rol humano son decisiones de diseño.
- Aplicación local: `scripts/agentic_ab.py` (A/B pareado), 
  `lai_rust/tests/planning_ab_battery.rs` (jerarquía), 
  `scripts/training_service.py` (especialización local) y
  `DOCS/ESTRATEGIAS_ESPECIALIZACION_2026-12-23.md`.

## 6. Verificación

| Comando | Resultado |
|---|---|
| `python3 scripts/check_metarules.py` | OK; exige Regla Primera en los tres documentos |
| `make check` | EXIT 0 (incluye metarreglas, docs, autonomía, Rust y Python) |
| `git diff --check` | sin errores de espacio |
| `python3 scripts/progress_review.py --check` | VEREDICTO: CUMPLE |

## 7. Riesgos y límites

- La regla es de **prioridad de objeto**, no una autorización para ignorar la
  Regla 0 ni las reglas de seguridad/evidencia.
- No renumera las reglas existentes (evita romper referencias `Regla N` en
  código, REQ, ADR y documentos). “Primera” expresa precedencia de objeto, no
  un nuevo número correlativo.
- La verificación es textual (presencia de la regla y conceptos); la calidad de
  la investigación/entrenamiento sigue midiéndose con las Reglas 17/18/22/30.
- No cambia el tablero de 20 categorías (Regla 21); es gobernanza.

## 8. Coste de reversión

Bajo: revertir los cuatro archivos restaura el estado anterior; no hay
migraciones, datos ni API. El coste de no revertir es que el objeto del
proyecto queda declarado y verificable.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
