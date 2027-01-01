---
id: REQ-048
titulo: Auditoría de olvido obligatoria antes de desplegar adaptadores
estado: Implementado
prioridad: P0
version: 1.0
fecha_creacion: 2026-12-09
responsable: Operador de lai
---

# REQ-048 — Auditoría de olvido obligatoria antes de desplegar adaptadores

## Contexto

`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §2.4 y
`DOCS/VERIFICACION_REFERENCIAS_2026-12-09.md` §2. Zhang et al. (2026,
`arXiv:2611.37140`) documentan que seis adaptadores QLoRA encadenados con r=8 y
batch efectivo 1 pierden −2,43 a −3,75 pp en 1.359 preguntas objetivas no
contaminadas, y que un juez LLM de 144 ítems enmascara la mejora real. lai no
tiene hoy ningún mecanismo que detecte ese olvido.

## Requisito

lai debe negarse a marcar como desplegable un adaptador entrenado localmente si
no existe una auditoría de olvido ejecutada sobre un conjunto de control fijo,
con comparación emparejada base vs adaptado y prueba de McNemar exacta.

## Criterios de aceptación

- [x] `lai_rust/src/forgetting_audit.rs`: `audit`, `mcnemar_exact`, `mde_pp`,
      `items_needed_for_pp`, `AuditReport`, `AuditVerdict`; 10 tests.
- [x] El runner compara base y adaptado sobre el **mismo** conjunto, ítem a ítem
      (ids duplicados se descartan y se reportan), y emite McNemar exacto,
      delta en pp y el MDE de este n.
- [x] Si el conjunto tiene <1.000 ítems, el informe lo declara y avisa de que
      solo detecta olvido severo.
- [x] Un adaptador con pérdida >1 pp en el control se marca `Rejected` y la CLI
      sale con código 2.
- [x] El veredicto no usa ningún juez LLM; el informe lo declara.
- [x] Tests que fallan de verdad: pérdida grande → rechazo; n=144 → baja
      potencia; ids duplicados; entrada vacía → `Inconclusive` (nunca éxito).
- [x] Cableado al registro: `SpecialistRegistry::register_trained` rechaza un
      adaptador cuyo veredicto no sea `Deployable`, y `lai specialist register`
      exige `--forgetting-audit` para QLoRA/LoRA (sale con código 2).
- [x] Conjunto de control creado, validado y congelado: 400 ítems,
      SHA-256 `bbf69e7d…`, manifiesto en
      `experiments/forgetting/control.jsonl.manifest.json`
      (`lai forgetting-baseline`, 9 tests).
- [x] Ejecución de punta a punta contra un modelo local
      (`lai forgetting-run`), con **control nulo** medido: 10 % de ítems cambian
      entre dos corridas del mismo modelo con temperature=0.
- [x] Umbral corregido: `--null-control` eleva el umbral efectivo al ruido
      medido, para no rechazar por ruido. Ver `DOCS/MEDICION_OLVIDO_2026-12-09.md`.
- [x] Potencia a escala: `experiments/forgetting/control_combined.jsonl` con
      **5.224 ítems de conocimiento real** (MMLU+C-Eval, commit `a9e1395`,
      2026-12-11), SHA-256 `86be8e88…`, MDE **1,94 pp** ≤ 2,5 (≈3.136
      necesarios alcanzados). Verificado con `lai forgetting-baseline
      --write-manifest` (2026-12-31) y usado en dos auditorías Deployable
      (`peft-toolcall` +5,34 pp, `peft-agentic-v2` +4,54 pp). Ver
      `DOCS/MEDICION_OLVIDO_PEFT_TOOLCALL_2026-12-14.md`.
- [ ] Suite agéntica de olvido: el control actual es general (MMLU/C-Eval);
      falta un conjunto de tareas agénticas propias (tool calling/agentes lai)
      para auditar olvido en el dominio de despliegue. `cmmlu_control.jsonl`
      sigue vacío (negativo registrado).

## Trazabilidad

- `lai_rust/src/forgetting_audit.rs` — `audit`, `mcnemar_exact`, `mde_pp`,
  `items_needed_for_pp` (REQ-048).
- `lai_rust/src/commands.rs` — `cmd_forgetting_audit` (REQ-048).
- `lai_rust/src/main.rs` — `Commands::ForgettingAudit` (`lai forgetting-audit`).
- `lai_rust/src/forgetting_control.rs` — `parse_and_validate`, `content_hash`,
  `prompt_for`, `extract_answer` (REQ-048).
- `lai_rust/src/specialist.rs` — `SpecialistRegistry::register_trained`,
  `ForgettingAuditSummary`, `load_audit_report` (REQ-048, cableado).
- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` — Fase 0.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-09 | Revisión de `lai_rust/src/` (antes) | No existía auditoría de olvido (solo la mención de `training_pipeline.rs:9`). |
| 2026-12-09 | `cargo test --lib forgetting_audit` | 14 tests pasan. |
| 2026-12-09 | `lai forgetting-audit` con 1200 ítems y 36 daños | −3,00 pp, McNemar p≈0, RECHAZADO, exit 2. |
| 2026-12-09 | `lai forgetting-audit` con 144 ítems sin discordantes | MDE 11,7 pp; INCONCLUYENTE, exit 3 (no declara éxito). |
| 2026-12-09 | `lai specialist register … QLoRA` sin auditoría | Error explícito, exit 2. |
| 2026-12-09 | `lai specialist register … --forgetting-audit` con informe rechazado | Error con motivo y métricas, exit 2. |
| 2026-12-09 | `lai forgetting-baseline experiments/forgetting/control.jsonl` | 400 ítems, SHA-256 `bbf69e7d…`, MDE 7,0 pp, manifiesto escrito. |
| 2026-12-09 | `lai forgetting-run … --base qwen2.5:1.5b --adapted qwen2.5:1.5b --limit 40` ×2 | −5,00 pp y 0,00 pp con el **mismo** modelo: 4/40 ítems (10 %) discrepan. |
| 2026-12-09 | `lai forgetting-audit … --null-control …` | Umbral elevado a 5,0 pp; el falso rechazo desaparece. |

## Notas

- Depende de una decisión previa sobre el tamaño del conjunto (coste de
  inferencia por ítem × 2 modelos).
- Sin este requisito, REQ-053 no debe ejecutarse: el riesgo es desplegar un
  adaptador dañino sin saberlo.
- Fuente del umbral de 1 pp: `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §1.2. Es un
  umbral de política, no un resultado medido.
- **Corrección derivada del cálculo:** con 1.000 ítems el MDE es ≈4,0 pp, no
  2–3 pp. Para detectar 2,5 pp hacen falta **≈3.136** ítems, y para 1 pp,
  ≈19.600 (`items_needed_for_pp`). El roadmap decía «≥1.000 para 2–3 pp»: era
  optimista y queda corregido.
- La aproximación de `mde_pp` es conservadora (varianza máxima 0,25). Para datos
  emparejados reales el MDE puede ser menor si la tasa de discordancia es baja.
