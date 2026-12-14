# Pre-registro: generación verificada de proyectos (2026-12-14)

**Regla 18.** Antes de implementar. **Reglas:** 6, 10, 12, 15, 16, 17, 18.

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Diagnóstico (medido en código)

`cmd_project` genera un JSON de archivos, los escribe tal cual y declara
«✅ Project generated» sin ejecutar **nada**: ni sintaxis por archivo, ni
tests del proyecto generado, ni contrato. Un proyecto roto se entrega
como éxito. Contraste: `cmd_code` y `auto` sí verifican (sintaxis →
contrato/tests → reintento con feedback; gate final honesto).

## 2. Hipótesis y predicciones

**H1:** añadir verificación post-generación reutilizando la maquinaria
existente (`validate_syntax` por archivo fuente + `run_tests` sobre el
directorio generado) y no declarar éxito si la verificación falla por
causa atribuible al código generado convierte falsos éxitos en
rechazos honestos, sin romper proyectos válidos.

| Métrica | Predicción | Falsación |
|---|---|---|
| Proyecto con error de sintaxis inyectado | rechazado (exit≠0, sin ✅) | se acepta igual |
| Proyecto válido mínimo (py con tests verdes) | aceptado | rechazado |
| Sin framework detectable | aviso honesto «sin oráculo», sintaxis sí verificada | ✅ mudo |

## 3. Protocolo

1. Tras escribir archivos: validar sintaxis de cada fuente conocida
   (py/rs/js/ts/go vía `validate_syntax` existente).
2. `run_tests(target)`: Passed → ✅ con tests; Failed → ❌ exit 1 con
   salida resumida (el proyecto queda en disco para inspección, pero
   nunca se anuncia como éxito); NoFramework → aviso honesto.
3. Tests falsables con directorios temporales (sintaxis rota rechaza;
   proyecto mínimo válido acepta) sin red ni modelos.

## 4. Resultado (tras medir)

- H1 cumplida en los tres casos falsables (tests deterministas verdes).
- Vivo con `qwen3:1.7b`: salida no parseable → fallo de parseo honesto
  sin escribir proyecto (sin cambios); incidente de sobrescritura de
  `README.md` por `--path` incorrecto, revertido y documentado en el
  documento de cambio.
- Sin framework detectable: aviso honesto, sintaxis sí verificada.

## 5. Referencias

- SWE-bench harness (swebench.com/guides/evaluation): resuelto = tests
  requeridos en verde tras aplicar el parche; vacío/error se cuentan
  aparte y nunca como éxito.
- Ray & Goyal (2026) arXiv:2607.14167 (VeriHarness): el feedback
  estructurado con ubicación, valor observado y alternativas admisibles
  sube el éxito terminal (14/50→36/50 y 8/50→29/50 en su estudio) —
  criterios de aceptación externos controlan el bucle, no el modelo.
- Wu et al. (2026) arXiv:2607.17641: verify-repair con parada robusta;
  aceptar sin verificar infla la validez aparente.
- Código interno: `cmd_code` (generate→validate→contract→retry),
  `run_tests`, `validate_syntax` en `commands.rs`.
