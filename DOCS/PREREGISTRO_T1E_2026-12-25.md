# Pre-registro — T1e: consolidación de varios self-tests (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Se activa solo si T1d no supera su puerta.

## 1. Pregunta

¿Consolidar **varios self-tests independientes** generados desde el issue y
ordenar los candidatos por cuántos pasan mejora la selección de T1d, que usa un
solo self-test, y alcanza ≥2/6 en Dev6 sin tests ocultos?

## 2. Motivación

CodeFuse-Agent (2026) midió en SWE-bench Verified que un solo rollout con
self-tests tiene **35,7 % de falsa confianza**; consolidar tests de varias
trayectorias y ordenar parches por pass-rate fue su palanca de selección. T1d
usa un solo self-test; T1e aplica la consolidación con recursos locales.

## 3. Implementación congelada

- `edits_multi` con `LAI_AGENTLESS_SELFTEST=aggregate`.
- Generar **3 self-tests** desde el issue con seeds/temperaturas distintas
  (`7/0.2`, `8/0.5`, `9/0.8`).
- Descartar los que no fallen antes del parche (`status != 1`) o no compilen.
- Para cada uno de los 3 candidatos de T1b:
  - ejecutar cada self-test conservado;
  - puntuar por número de self-tests que pasa, luego por tests públicos y por
    menor diff;
  - seleccionar el mejor.
- Si no se conserva ningún self-test, usar el fallback T1b y declararlo.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, gold ni tests ocultos.
- No se editan tests del repo; los self-tests viven en `/tmp` y no forman parte
  del parche. No se corrige a mano ningún parche.

## 4. Muestra y puerta

- Dev6 congelado, 6 instancias, modelo `lai-t1a-e8-3b:latest`.
- Arnés: `run_eval.py --agentless --agentless-mode edits_multi
  --no-oracle-hints --env LAI_AGENTLESS_SELFTEST=aggregate`.
- **Gate C-T1e:** ≥2/6 resueltas y ≥4/6 parches.
- Si pasa: n=29, ≥6/29 netas, 0 regresiones, McNemar p<0,05.
- Si falla: se cierra; **14 sigue en 45**.

## 5. Límites

- Los self-tests pueden ser incorrectos aunque fallen antes del parche.
- El coste de 3 self-tests × 3 candidatos × 6 tareas puede ser alto; se acota
  con timeout de 75 s por ejecución.
- Dev6 es un cribado; no confirma capacidad.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
