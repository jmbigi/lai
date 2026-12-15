# CAMBIOS_2026-12-14_GENERACION_VERIFICADA

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 10, 12, 15, 16, 17, 18
**Estado:** implementado y verificado en vivo; pre-registro:
`DOCS/PREREGISTRO_GENERACION_VERIFICADA_2026-12-14.md`

---

## Antes (medido en código)

`cmd_project` escribe el JSON del modelo tal cual y declara éxito sin
ejecutar sintaxis, tests ni contrato. Un proyecto sintácticamente roto
o con tests en rojo se entrega como «✅ Project generated».

## Después (implementado)

Tras escribir los archivos, `cmd_project` verifica con la maquinaria
existente: sintaxis por archivo fuente (`collect_syntax_failures` +
`validate_syntax`) y `run_tests(target)`. Si la sintaxis falla o los
tests fallan por el código generado, no se anuncia éxito (exit 1,
proyecto visible para inspección). Sin framework detectable, aviso
honesto de que no hay oráculo de comportamiento. `cmd_code`/`auto` no
cambian.

## Verificación ejecutada

- `syntax_failures_detect_broken_python_and_accept_valid` +
  `run_tests_on_generated_python_project_distinguishes_pass_fail` +
  `pythonpath_includes_project_dir`: ok (sintaxis rota detectada;
  proyecto válido pasa; test en rojo = `Failed`, nunca éxito; un
  proyecto anidado con imports locales pasa porque `PYTHONPATH` del
  hijo incluye su directorio canónico).
- Vivo (Ollama local, `qwen3:1.7b`): la salida no parseable se reporta
  como fallo de parseo sin escribir proyecto —comportamiento previo
  conservado—; la rama de verificación queda cubierta por los tests
  deterministas de arriba. Un intento de generación que sobreescribió
  `README.md` del repo por usar `--path` incorrecto se revirtió con
  `git checkout` y se documenta aquí como incidente: `cmd_project`
  escribe sin guardas de sobrescritura fuera del target declarado.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
