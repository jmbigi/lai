# CAMBIOS_2026-12-14_GATE_SIN_FRAMEWORK

**Fecha:** 2026-12-14
**Reglas aplicables:** 6 (honestidad), 10, 15, 16, 17 · REQ-036, REQ-049
**Estado:** implementado y verificado; pendiente de commit

---

## Antes (medido, batería agéntica 2026-12-14)

`decide_auto` acepta con `edits_made>0 && syntax_ok && !tests_applicable`.
`validate_syntax` devuelve `Ok` para cualquier extensión sin validador
(.txt/.md/…), y no hay comprobación de contenido. Resultado medido:

- base crea `datos.md` con `print('Datos')` → aceptada.
- adaptado crea `saludo.txt` con «hello world» (pedido «hola mundo») → aceptada.

El mensaje «edición verificada y sintaxis validada» afirma más de lo que
se verificó (Regla 6). El oráculo correcto ya existe en el repo
(`contract.rs`: casos ejecutables derivados de la tarea) pero solo corre
cuando hay tests que pasan en el bucle, nunca como puerta final.

## Después (propuesto)

1. **Honestidad del veredicto final:** cuando `tests_applicable == false`
   y no se ejecutó contrato, el mensaje ya no dice «edición verificada»;
   dice que no hay oráculo de contenido y que la aceptación es solo de
   sintaxis/edición. Exit code sin cambio en esta fase (ver §3).
2. **Puerta por contenido exacto derivable:** si la tarea declara un
   contenido literal («containing exactly the word/phrase X», «exactly
   the number N», «exactly the line …»), se deriva una expectativa
   determinista y se comprueba el archivo destino editado: si no
   coincide, la corrida se rechaza con la razón exacta (y en el bucle,
   con retroalimentación al modelo para reintentar). Sin expectativa
   derivable, no se inventa ninguna: rige el punto 1.
3. **Contrato como puerta final cuando existe:** si `Contract` derivado
   de la tarea no está vacío y hay archivo destino, su fallo bloquea la
   aceptación igual que bloquea el bucle hoy (misma regla, sin segundo
   estándar de éxito).

Alcance deliberadamente mínimo: no se exige tests donde no hay framework
(eso rompería flujos legítimos), no se añade juez LLM, no se toca
`verify-clean` (puerta independiente ya existente con `--verify`).

## Archivos previstos

- `lai_rust/src/acceptance.rs` (campo/evidencia nueva + `decide_auto`)
- `lai_rust/src/commands.rs` (derivación de expectativa, comprobación
  final, mensajes, tests de integración en `process_global_state` o unit)
- Este documento, `DOCS/README.md`, `CHANGELOG.md`

## Verificación prevista (falsable)

- Tarea «exactly the word listo» con archivo «hello» → rechazo con razón.
- Misma tarea con archivo «listo» → aceptación (con mensaje honesto si
  no hay framework ni contrato).
- Tarea sin expectativa derivable → comportamiento anterior, sin rechazos
  nuevos inventados.
- Suite completa + reproducción real de los dos casos medidos (t2/t4).

## Añadido después (misma fecha): mensaje de `cmd_code`

`cmd_code` sin contrato imprimía «Validation passed» sin decir qué se
validó. Ahora dice explícitamente que solo se validó la sintaxis y que
no hay oráculo de comportamiento (Regla 6), igual que el gate de
`auto`. Sin cambios de flujo ni de aceptación.

## Verificación ejecutada (2026-12-14)

| Comando | Resultado |
|---|---|
| `exact_content_gate_refutes_wrong_content` | ok (incl. creación por shell fuera de `edited_file_paths`) |
| `auto_gate_accepts_only_with_edits_and_passing_tests` | ok (rechaza `Some(false)` en contenido y contrato) |
| `cargo test` + clippy -D warnings + fmt | verdes (ver entrega del commit) |
| Vivo: «exactly the phrase hola mundo» (qwen3:8b/Ollama) | ✅ «contenido/contrato verificado»; archivo correcto |

Bug encontrado durante la verificación y corregido: la primera versión
exigía el destino en `session_edited`, vacío para creaciones por `bash`
(`edited_file_paths` no las ve); ahora el destino esperado se incluye si
el archivo existe en el workspace. El mensaje sin oráculo ya no afirma
«verificado» donde solo hubo sintaxis (Regla 6).

## Referencias (Regla 17) — consultadas 2026-12-14, antes del cambio

1. **SWE-bench Evaluation Guide** (https://www.swebench.com/SWE-bench/guides/evaluation/):
   «Instances resolved: The patch made the required tests pass» —
   éxito = tests brillantes tras aplicar el parche, nunca la
   declaración del agente; parches vacíos se cuentan aparte.
2. **SWE-bench original** (https://www.swebench.com/original.html):
   FAIL_TO_PASS como señal primaria (tests que fallan antes y pasan
   después).
3. **Medición local propia** (batería agéntica 2026-12-14,
   `DOCS/MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md`): 5 aceptaciones
   con artefacto incorrecto entre ambos brazos — evidencia primaria
   del falso positivo en este repo.
4. Código interno: `acceptance.rs::decide_auto`,
   `commands.rs::validate_syntax`, `contract.rs` (oráculo existente).

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
