# Medición: reversión ante error de sintaxis (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_SWE_SYNTAX_ROLLBACK_8_2026-12-18.md`.
**Reglas:** 12, 13, 15, 18, 21, 22, 24, 26. **REQ-061/REQ-036. Categoría 14/6.**
**Registro:** `retry8-qwen3-rollback-20261218`. **Etiqueta:** PRELIMINAR.

---

## 1. Cambio implementado

`snapshot_files` + `restore_snapshots` en `commands.rs`: antes de una mutación se
fotografía el contenido de los archivos afectados; si `validate_syntax` falla,
el archivo **vuelve a la versión válida anterior** (y un archivo nuevo inválido
se elimina). Opt-out `LAI_SYNTAX_ROLLBACK=0`. Dos tests que pueden fallar:
restauración/borrado y omisión de archivos >8 MiB.

## 2. Resultado

| Corrida (qwen3:1.7b, mismas 8) | Parches | Reversiones | Motivos |
|---|---:|---:|---|
| `retry8-qwen3-1.7b-sub8` | **4/8** | n/a | — |
| `retry8-qwen3-rollback` | **0/8** | **0** | `tool_edit_not_found`, `tool_repeat_identical`, `finished_without_edit` |

- **La reversión no llegó a activarse**: `Se revirtió` aparece 0 veces en los 8
  logs. No hubo error de sintaxis que revertir: los `edit` fueron rechazados
  antes (`el texto no aparece`).
- H-R1/H-R2 quedan **inconclusas**: el mecanismo no se ejerció.
- El contraste 4/8 → 0/8 con **el mismo modelo y configuración** es el hallazgo
  real: **varianza alta entre corridas** con n=8. Los motivos del fallo cambian
  de una corrida a otra (`tool_edit_not_found` vs parches válidos), así que n=8
  **no distingue efecto de ruido**.

## 3. Decisión

- Se conserva la reversión **activada por defecto**: es una salvaguarda
  determinista (no deja el workspace roto) y no degradó nada en esta corrida
  (no se activó). Su efecto real necesita una corrida donde sí haya errores de
  sintaxis (el 7b los produjo) o un test unitario dirigido, que ya existe.
- **No se atribuye** a la reversión el 0/8: sería falso (0 activaciones).
- **Nota 14 sigue en 45.** Se publica la varianza como límite de medición y se
  refuerza que n=8 es PRELIMINAR.

## 4. Consecuencia metodológica (importante)

Con esta varianza, comparar corridas de 8 instancias **no es válido** para
atribuir efecto a un cambio. Lo que sí es válido:

1. mediciones pareadas intra-corrida (como el A/B de la reparación guiada);
2. n≥30 por brazo con intervalos;
3. tests unitarios dirigidos para mecanismos deterministas (la reversión ya los
   tiene).

## 5. Límites

- n=8, PRELIMINAR; varianza observada grande.
- Un modelo y un binario; comparación entre corridas.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
