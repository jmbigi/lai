# Requisitos de lai

Este directorio es la fuente de verdad de los requisitos del proyecto
(better-project, P1.24/P1.25). Cada requisito vive en un archivo
`REQ-XXX-<slug>.md` con frontmatter YAML y criterios de aceptación medibles.

## Esquema mínimo

```yaml
---
id: REQ-XXX
titulo: Título corto
estado: Borrador | Aprobado | Implementado | Deprecado
prioridad: P0 | P1 | P2
version: 1.0
fecha_creacion: YYYY-MM-DD
responsable: nombre o rol
---
```

## Reglas

1. Un requisito se crea **antes** de implementar la funcionalidad.
2. El código que lo implementa lleva un comentario `REQ-XXX` (o `# REQ-XXX`).
3. No se commitea código que referencie un requisito `Deprecado`.
4. Los criterios de aceptación deben ser verificables (comando, salida, test).
5. Los cambios de alcance se registran en el requisito y en el documento de
   cambios (Regla 10).
6. La verificación automática está en `scripts/check_metarules.py`.

## Índice

| ID | Título | Estado | Prioridad |
|---|---|---|---|
| REQ-001 | Soberanía local y ausencia de dependencias cloud | Aprobado | P0 |
| REQ-002 | AutoMode con tool calling nativo y bucle determinista | Aprobado | P1 |
| REQ-003 | Trazabilidad requisito ↔ código | Aprobado | P1 |
| REQ-004 | Guardarraíles deterministas y sandbox fail-closed | Aprobado | P0 |
| REQ-005 | Revisión de solo lectura (security-auditor/code-reviewer) | Aprobado | P1 |
| REQ-006 | Verificación automática de metarreglas | Aprobado | P1 |
| REQ-007 | Routing de modelos por capacidad y sostenibilidad | Aprobado | P1 |
| REQ-008 | Planificación jerárquica determinista | Aprobado | P1 |
| REQ-009 | Descomposición semántica automática de nodos Required/DepthLimit | Aprobado | P1 |
| REQ-010 | Ejecución de subagentes LLM por nodo hoja con budget, checkpoint y rollback | Aprobado | P1 |
| REQ-011 | Agregación semántica de resultados de subagentes en nodos padre | Aprobado | P1 |
| REQ-012 | Medición real de tiempo/tokens/energía por modelo/clase | Aprobado | P1 |
| REQ-013 | Especialistas locales (LoRA/QLoRA, cuantización, validadores) | Aprobado | P1 |
| REQ-014 | Routing adaptativo basado en fallos observados | Aprobado | P1 |
| REQ-015 | Entrenamiento LoRA/QLoRA en CPU con candle-rs | Aprobado | P1 |
| REQ-016 | Cuantización AWQ/GPTQ post-entrenamiento | Aprobado | P1 |
| REQ-017 | Pipeline CLI completo specialist train/quantize/validate en CPU | Aprobado | P1 |

## Plantilla

Copia `PLANTILLA.md` y renómbralo a `REQ-XXX-<slug>.md`.
