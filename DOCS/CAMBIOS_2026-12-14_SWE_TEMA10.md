# CAMBIOS_2026-12-14_SWE_TEMA10

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 10, 12, 13, 17, 18 · Tema 10 del Roadmap grande
**Estado:** ejecutado (0/8 PRELIMINAR, registrado); pre-registro:
`DOCS/PREREGISTRO_SWE_TEMA10_2026-12-14.md`

---

## Antes

- `swebench/bin/lai` del 2026-12-11, anterior a los arreglos de gate,
  parser y routing de esta sesión.
- Registro con 13 corridas; ninguna medición no-PRELIMINAR por
  configuración salvo el n=62 histórico de qwen3-8b.

## Después (ejecutado)

1. Binario SWE reconstruido desde HEAD (`a3c996df…`, glibc 2.35).
2. Piloto oficial 5 instancias con `qwen2.5-coder:7b`: **0 parches en
   las 5** (logs: placeholders `<path-to-file>`/`<required>` en bucle,
   agente sale en ~20 s). Evaluación oficial: 8 instancias en el
   predictions file (3 previas en timeout + 5 nuevas), todas
   `empty_patch`, 0 evaluables, 0 errores de infraestructura.
3. Registro Regla 13 corregido en `run_pilot.sh` (flags vacíos ya no
   rompen `--context`) y fila `piloto-20261214-postfix` registrada:
   **0/8 = 0,0 % [0,0–32,4 %] PRELIMINAR** (cota superior ≈37,5 % por
   regla de tres; NO es «0 % de capacidad»).
4. Causa honesta: régimen conocido del 7B-coder sin tool calling nativo
   frente al catálogo completo (ya documentado en `MODELOS_LOCALES.md`:
   devuelve JSON en texto). El binario nuevo no cambió ese régimen.

## Verificación ejecutada (2026-12-14)

- `build_lai_for_swebench.sh` OK (22 MB, `lai 0.1.0`, glibc 2.35).
- `run_pilot.sh` completo con evaluación oficial y estimación Wilson.
- `registry.py --register` exit 0 tras el fix de flags vacíos;
  `bash -n run_pilot.sh` OK.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
