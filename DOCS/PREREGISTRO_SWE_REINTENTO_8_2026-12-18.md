# Pre-registro: reintento SWE de las 8 instancias 0/8 con qwen2.5-coder:7b (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 13, 14, 18, 21, 22, 24, 26.
**Requisito:** REQ-061. **Categoría:** 14.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Contexto medido

El piloto `piloto-20261214-postfix` (registro Regla 13) dio **0/8** con
`qwen2.5-coder:7b`: los 8 parches fueron vacíos, con motivos
`explored_without_edit`, `tool_edit_not_found`, `truncated_output`.

Desde entonces el binario cambió de forma directamente relacionada con esos
motivos:

| Cambio | Commit | Relación con el fallo |
|---|---|---|
| Parser CLI/posicional de tool calls | `6427b3a` | «No tool call emitted» cuando el modelo emite `replace_lines archivo 1 1 "..."` |
| Pista de directorio como archivo | `05838bd` | `Is a directory` en bucle |
| Pista de ruta inexistente → `write_file` | `05838bd` | repetir `edit` sobre archivo inexistente |
| Regla 26 + parser | `6427b3a` | mismo |

Y con el arnés agéntico, `qwen2.5-coder:7b` resolvió **31/32** en tareas de
archivo, así que el modelo **sí** puede editar con este binario.

## 2. Hipótesis

- **H-S1:** con el binario actual, al menos **1 de las 8** instancias produce un
  parche no vacío (antes 0/8).
- **H-S2:** al menos **1 de las 8** queda `evaluated` (no solo `patched`).
- **H-S3:** si hay resueltas, se reportan con denominador 8 y se etiqueta
  PRELIMINAR (n<30).

Predicción honesta: H-S1 y H-S2 plausibles (el modelo edita); H-S3 poco
probable (8 instancias SWE reales son mucho más difíciles que las tareas
sintéticas, y el 7b resolvió 0/62 en su momento con otro binario).

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Instancias | exactamente las 8 del piloto anterior (`django__django-12209`, `pytest-dev__pytest-5809`, `scikit-learn__scikit-learn-14141`, `astropy__astropy-12907`, `astropy__astropy-13033`, `astropy__astropy-13236`, `sphinx-doc__sphinx-8595`, `sympy__sympy-20916`) |
| Modelo | `qwen2.5-coder:7b` en Ollama local (`127.0.0.1:11434`) |
| Binario | `swebench/bin/lai` **recompilado** de este árbol (glibc 2.35) |
| Config | perfil `full`, `--max-iterations 10`, contexto 16384, timeout 1800 s por instancia, `--network host`, `LAI_AUTO_TESTS=0` |
| Evaluación | `swebench/evaluate.py` oficial, `--timeout 1800`, `--network none` |
| Registro | fila nueva en `registry.jsonl`; la anterior **no** se sobrescribe (muestra distinta de harness) |
| Comparación | contra `piloto-20261214-postfix` (mismas 8 instancias, binario anterior) |

## 4. Regla de decisión

1. Si H-S1/H-S2 se cumplen → se documenta el desbloqueo del arnés (con la
   advertencia de que no es una mejora de resolución hasta que haya resueltas).
2. Si hay ≥1 resuelta → se reporta 1/8 = 12,5 % [≈1,6–45,0] % PRELIMINAR, sin
   extrapolar, y se registra igual.
3. Si sigue 0/8 y 0 parches → se publica negativo: el cuello es el modelo en
   SWE real, no el parser; siguiente paso = modelo mayor local registrado o
   intervención de localización, no más arnés.
4. Cualquier fallo de infraestructura (Docker/imagen/red) se cuenta aparte.

## 5. Límites

- n=8, PRELIMINAR; cero resueltas se publica como cota superior ≈3/8 = 37,5 %
  (regla de tres), nunca como 0 %.
- Muestra por disponibilidad (imágenes ya construidas), no aleatoria.
- Un solo modelo y un solo binario.

## 6. Referencias

SWE-bench (arXiv:2310.06770), SWE-agent/ACI (arXiv:2405.15793), Multi-SWE-bench
(arXiv:2504.02605), SWE-Bench Illusion (arXiv:2506.12286, contexto de
contaminación). Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
