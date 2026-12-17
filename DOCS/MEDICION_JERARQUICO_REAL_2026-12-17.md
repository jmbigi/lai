# Medición — corrida jerárquica real con modelo local (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisitos:** REQ-008 / REQ-010 / REQ-011.
**Pre-registros:** `DOCS/PREREGISTRO_JERARQUICO_REAL_2026-12-17.md` (v1),
`DOCS/PREREGISTRO_JERARQUICO_REAL_V2_2026-12-17.md` (v2).
**Script:** `scripts/hierarchy_real_run.py`.

## 1. v1 — fallo de configuración del arnés (no del mecanismo)

- Modelo: `qwen2.5-coder:3b` local (CPU, Ollama 127.0.0.1:11434).
- Configuración v1: `context_window=4096`, `max_output_tokens=256`, timeout 540 s.
- Resultado: **timeout 540 s, exit -9, tests rojos, sin `PLAN_STATUS:` ni
  `Ejecutando el árbol jerárquico`**. La salida mostró:
  `Routing de SPEC fallo: No hay modelo capaz para task_class=planning,
  constraint=OpenEnded, riesgo=medium, tokens=2304 (local_only=true)`, porque
  `auto` pedía una respuesta de 1024 tokens y el registro del arnés declaraba
  `max_output_tokens=256`. La jerarquía no llegó a activarse y se cayó al bucle
  clásico. Se documenta como fallo de arnés y se corrige en v2.

## 2. v2 — segundo fallo de configuración del arnés

- Cambios de arnés v2: `max_output_tokens=1024`, `context_window=8192`, timeout
  900 s. Mismo fixture, tarea, modelo y flags.
- Al revisar `planner.rs` se comprobó que las peticiones de SPEC y PLAN piden
  `estimated_completion_tokens: 2048`; `capable_profiles` exige
  `max_output_tokens >= estimated_completion_tokens`, por lo que 1024 tampoco
  permitía rutar y v2 habría caído al bucle clásico. Se detuvo temprano como
  fallo de arnés (mecanismo no probado); una prueba plana mostró además que 3b
  tarda ~40 s por iteración en CPU.

## 3. v3 — presupuesto de salida 2048: rutado y árbol activados

- Pre-registro: `DOCS/PREREGISTRO_JERARQUICO_REAL_V3_2026-12-17.md`.
- `max_output_tokens=2048` (cumple el presupuesto de SPEC/PLAN),
  `context_window=8192`, timeout 900 s; mismo fixture, tarea y flags.
- **Salida real:** `Routing SPEC: qwen2.5-coder:3b` y
  `Routing PLAN: qwen2.5-coder:3b`; `SPEC.md`, `PLAN.json` y `PLAN_TREE.json`
  generados (10 nodos, profundidad 2, 5 hojas);
  `🌳 Ejecutando el árbol jerárquico (subagentes por hoja)...` activado.
- **Resultado:** a los **285,86 s** (medidos hasta la terminación controlada
  del proceso `lai`; no agotó el timeout de 900 s) el árbol seguía sin
  completar: solo había escrito un archivo placeholder
  `path/to/your/file.rs`, `app.py` seguía sin cambios, los tests estaban rojos
  y no había línea `PLAN_STATUS:`. Con ~40 s por iteración de 3b en CPU y 5
  hojas, completar la corrida excede ampliamente el presupuesto práctico de
  900 s.
- **Conclusión:** la ruta jerárquica real se activa con un modelo local, pero
  no completa en el presupuesto de CPU probado; **la categoría 16 permanece en
  75** (no se cumple la condición de corrida real exitosa). Bloqueo declarado:
  latencia de 3B en CPU sin GPU para múltiples hojas/subagentes; el modelo
  además alucinó una ruta de ejemplo (`path/to/your/file.rs`) en la primera
  hoja.

## 4. Reproducción

```bash
python scripts/hierarchy_real_run.py --model qwen2.5-coder:3b --timeout 900
```

JSON de la v3 en el scratchpad de la sesión (`hierarchy_real_v3.json`):
`exit_code=-1`, `elapsed_s=285.86`, `tests_ok=false`,
`hierarchy_mechanism=false` (activado pero sin `PLAN_STATUS:`), `accepted=false`.
