# Pre-registro: corrida SWE Tema 10 con binario actual (2026-12-14)

**Regla 18.** Antes de ejecutar. **Reglas:** 12 (Wilson, denominador),
13 (registro inmutable), 17 (fuentes), 18 (equidad).

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Contexto medido

- Registro actual: 13 corridas; la única n≥30 de un modelo capaz es
  `qwen3-8b-n62-editproto` 7/62 y el histórico 8/62 (12,9 % PRELIMINAR
  según la tabla del roadmap). El binario `swebench/bin/lai` es del
  2026-12-11: **anterior** a los arreglos de esta sesión (gate de
  contenido/firma, parser multilínea, routing).
- Coste medido del piloto (2026-11-26): hasta ~1500-2700 s/instancia en
  CPU con un 7B. Un n=30 completo excede una sesión; se pre-registra
  por tanto un tramo honesto y registrado como PRELIMINAR.

## 2. Hipótesis y predicciones

**H1:** con el binario actual (post-arreglos), `lai` attempta las 5
instancias del piloto sin fallos de infraestructura y produce
`report.json` evaluable por el harness oficial en al menos 4/5.

| Métrica | Predicción | Falsación |
|---|---|---|
| Instancias evaluables (report.json) | ≥4/5 | ≤2/5 (infraestructura rota) |
| Resueltas | se reporta tal cual (sin umbral: n=5 es exploratorio) | — |
| Registro Regla 13 | fila completa con contexto, o ninguna fila si hay error de infra | fila parcial/inventada |

## 3. Protocolo

1. Reconstruir `swebench/bin/lai` desde el HEAD actual
   (`build_lai_for_swebench.sh`) y verificar su hash.
2. Ollama con `qwen2.5-coder:7b` (default del piloto, ya local).
3. `./swebench/run_pilot.sh` con `RUN_ID` nuevo fechado, timeout por
   instancia sin recortar en silencio (2700 s default; si el entorno
   no lo permite se declara).
4. Registrar con `swebench/registry.py` solo si hay corridas completas
   evaluables; en caso contrario, documentar el fallo de infraestructura
   separado del fallo del modelo (Regla 12).
5. Estimación con `lai swe-estimate` / `swebench/estimate.py`:
   denominador explícito + Wilson 95 % + etiqueta PRELIMINAR.

## 4. Referencias

- SWE-bench harness docs (swebench.com): evaluación en Docker,
  `report.json` por instancia, resolved = tests requeridos en verde.
- Wilson (1927) IC para proporciones con n pequeño.
- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` Tema 10 (n≥30, Regla 13).
