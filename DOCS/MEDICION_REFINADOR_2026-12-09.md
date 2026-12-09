# Medición: refinador determinista sobre un parche real de `auto` (R3) — 2026-12-09

**Propósito:** comprobar si el refinador (REQ-049) reduce de verdad un parche
generado por el modelo, no un diff sintético.
**Reglas:** 12 (n declarado), 17 (evidencia), 19 (sin extrapolar de n=1).

---

## 1. Cómo se obtuvo el parche

Con `auto` funcionando (tras el fix del perfil `bash` de la otra sesión) y
`qwen2.5-coder:7b` en `llama-server --jinja`:

```bash
lai auto "Añade a stats.py una funcion llamada resta(a, b) que devuelva a - b,
          con docstring. No toques test_stats.py" \
  --max-iterations 6 --profile bash --verify
```

El modelo produjo un parche de **28 cambios** (+26 / −2) que:

- borró la función `promedio` que ya existía,
- duplicó el docstring cuatro veces,
- dejó una indentación inválida (`IndentationError`).

## 2. Qué hizo el refinador

```
Antes:   1 archivo(s), 1 hunk(s), +26 / -2 (28 cambios)
Después: 1 archivo(s), 1 hunk(s), +26 / -2 (28 cambios)
Reducción de cambios totales: 0.0 %
Veredicto: ACEPTABLE para verificación (no significa correcto: ...)
```

**No redujo nada.** El parche está dentro de `--scope`, no toca `tests/`, no
tiene hunks vacíos, duplicados ni inconsistentes: no hay nada que el refinador
determinista deba filtrar.

## 3. Qué hizo el resto del sistema

`auto` **sí** lo rechazó:

```
⚠ Syntax validation failed after shell edit:
  stats.py: IndentationError: unexpected indent (stats.py, line 20)
⛔ estancamiento: el mismo fallo (infra:timeout) con el mismo parche
⛔ Verificación: Blocked — Blocked: Level 1 (syntax)
```

## 4. Conclusión honesta

- El refinador **no es un corrector**: filtra alcance y pruebas, no juzga
  calidad. Sobre un parche real dentro de alcance, su reducción es **0 %**.
- La verbosidad y el borrado de código existente **no** se arreglan con
  filtros deterministas; para eso está RECAP (un modelo), que el ADR-0010 fija
  como entrenamiento local.
- La división de trabajo funciona: refinador → verificación → bloqueo. El
  parche malo no llegó a aceptarse.
- **n=1.** No se generaliza; hace falta una muestra de parches de `auto` para
  saber qué fracción viola alcance o toca pruebas.

## 5. Bug real encontrado en el camino (y corregido)

Antes de esto, `auto` sobre un proyecto Python sin `pyproject.toml` decía:

```
✓ syntax — No syntax checker available for project type
✓ unit_tests — No test runner available for project type
✅ Verificación: All in-scope verifications passed
```

Es decir, **declaraba éxito sin verificar nada**. Causa:
`verification_engine` detectaba Python solo por manifiesto. Corregido con
`has_python_project` (manifiesto **o** cualquier `.py`, con profundidad
acotada y sin mirar dentro de `venv/`). Verificado después:

```
✓ syntax — Syntax check passed (compileall)
✗ unit_tests — 1/2 tests passed (50.0%)
⛔ Verificación: Blocked — Blocked: Level 4 (unit_tests)
```

Esto era un falso positivo de verificación, el peor tipo de fallo para un
proyecto que presume de orquestación determinista.
