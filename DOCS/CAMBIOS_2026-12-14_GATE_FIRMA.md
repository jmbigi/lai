# CAMBIOS_2026-12-14_GATE_FIRMA

**Fecha:** 2026-12-14
**Reglas aplicables:** 6 (honestidad), 10, 15, 16, 17 · REQ-036
**Estado:** implementado y verificado; pendiente de commit

---

## Antes (medido)

En la batería n=20, t12 pedía «una función saluda()» y el artefacto
contenía solo `print('hola')`: el gate lo aceptó. Causa: la puerta de
contenido solo cubre contenido literal completo («exactly …»); para
tareas de firma no deriva ninguna expectativa y `validate_syntax`
solo comprueba sintaxis. Es el mismo falso positivo ya corregido para
texto, trasladado a código: pasar el chequeo superficial ≠ cumplir la
especificación (la literatura lo mide en SWE-Gate: 221/644 parches que
pasan tests funcionales incumplen restricciones de aceptación).

## Después (propuesto, mínimo)

1. **Expectativa de firma derivable:** si la tarea nombra inequívocamente
   una función requerida («una función NOMBRE(args)», «a function
   NOMBRE(...)») y un único archivo destino `.py`, se deriva
   `(archivo, nombre)`. Sin formulación inequívoca no se inventa.
2. **Evidencia nueva en la puerta:** `signature_ok: Option<bool>` en
   `AutoEvidence`; `Some(false)` bloquea con razón explícita de firma
   ausente. La comprobación busca una definición real de esa función en
   el archivo (línea `def NOMBRE(` a nivel superior o como método),
   no una mera mención en un string/comentario: se exige patrón de
   definición anclado a inicio de línea (con indentación permitida).
3. **Sin expectativa:** `None`, comportamiento anterior y mensaje
   honesto ya existente. Nada cambia para tareas sin firma derivable.

Alcance deliberado: no se evalúa el cuerpo de la función (eso es el
contrato ejecutable, que ya corre como puerta cuando existe); solo la
existencia de la definición pedida, que es lo que el falso positivo
violó.

## Archivos previstos

- `lai_rust/src/commands.rs` (derivación + verificación + tests)
- `lai_rust/src/acceptance.rs` (campo, decisión, tests)
- Este documento, índice, changelog

## Verificación ejecutada (2026-12-14)

| Comando | Resultado |
|---|---|
| `signature_gate_refutes_missing_function` | ok (ausente refuta; mención en string no cuenta; presente acepta) |
| `auto_gate_accepts_only_with_edits_and_passing_tests` | ok (`signature_ok=Some(false)` bloquea) |
| Vivo: «función saluda()» con base 0.5B | ⛔ rechazada por el gate (antes: aceptada con `print('hola')`) |
| Suite/clippy/fmt/gobernanza | ver entrega del commit |

## Referencias (Regla 17) — consultadas 2026-12-14, antes del cambio

1. He et al. (2026) *SWE-Gate*, arXiv:2609.04167: pasar tests
   funcionales no basta; hacen falta restricciones de aceptación
   comprobables por separado (221/644 incumplen restricciones).
2. SWE-bench evaluation guide (swebench.com): «resolved» = tests
   requeridos en verde tras aplicar el parche, nunca la declaración.
3. Medición local propia: batería n=20 del 2026-12-14, caso t12
   (`DOCS/MEDICION_DESPLIEGUE_V2_2026-12-14.md`).

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
