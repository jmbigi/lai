---
id: REQ-005
titulo: Revisión de solo lectura con subagentes
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-005 — Revisión de solo lectura con subagentes

## Contexto

better-ai exige separar la ejecución de la revisión y usar agentes de solo
lectura para auditoría y code review. Un revisor que puede editar el código que
revisa no es un revisor independiente.

## Requisito

lai debe ofrecer subagentes `security-auditor` y `code-reviewer` en modo
`solo lectura`, sin permiso de edición ni de ejecución arbitraria, que reporten
hallazgos con severidad y `archivo:línea`.

## Criterios de aceptación

- [x] Ambos agentes tienen `mode: subagent`.
- [x] Ambos tienen `edit * deny` y `subagent * deny`.
- [x] El shell permitido se limita a `git status/diff/log/show/ls-files`.
- [x] El cuerpo del prompt exige evidencia y prohíbe inventar líneas.
- [x] Los agentes referencian `REQ-005`.

## Trazabilidad

- `.opencode/agents/security-auditor.md` (`REQ-005`).
- `.opencode/agents/code-reviewer.md` (`REQ-005`).
- `DOCS/REGLAS_METAPROYECTOS.md` — P1.9, P1.15, P1.37.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-03 | `python scripts/check_metarules.py` | OK: ambos agentes son `mode: subagent`, con `edit * deny`, `shell * deny`, `subagent * deny` y referencia `REQ-005`. |

## Notas

La revisión humana sigue siendo obligatoria (P1.15); estos agentes producen un
informe, no una aprobación.
