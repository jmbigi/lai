# Pre-registro L1: ¿transferencia semántica o adaptación al estilo? (2026-12-19)

**Regla 18.** **Reglas:** 12, 15, 18, 21, 22, 24, 26, 27, 28. **Categoría:** 13.
**Estado:** escrito antes de ejecutar.

---

## 1. Confundidor detectado (medido)

En `canary_v3` (96 tareas), v9 resolvió **7 tareas y todas eran la variante v1**
(`c05v1, c07v1, c08v1, c14v1, c24v1, c25v1, c29v1`). La variante v1 usa
exactamente el estilo del flywheel:

```
Crea {file}.py con una función {op}(x) que devuelva {desc}
```

Por tanto el resultado **no distingue** dos explicaciones:

- **H-sem:** el alumno transfiere la operación a familias nuevas.
- **H-lex:** el alumno reconoce el **estilo del enunciado** y emite la plantilla
  de solución que aprendió (adaptación superficial).

## 2. Control

`canary_L1.json`: las **mismas 96 tareas** (mismo contenido, mismo verificador,
misma solución de referencia) con **5 estilos de enunciado nunca usados** ni en
el flywheel ni en `canary_v3`:

- «En {file}.py define {op} que, dado x, entregue {desc}»
- «Necesito una función {op}(x) en {file}.py; debe retornar {desc}»
- «Añade {op} a {file}.py: recibe x y su resultado es {desc}»
- «En el archivo {file}.py, escribe una función {op} cuya salida sea {desc}»
- «Función requerida en {file}.py: {op}(x) -> {desc}»

Validez: `validate_agentic_ab_tasks.py --l1` → 96/96 referencia, 96/96 fallan sin
solución.

## 3. Hipótesis y regla de decisión (congelada)

| Hipótesis | Predicción |
|---|---|
| **H-lex** (adaptación superficial) | v9 cae a ~0 en L1 (o mucho menos que 7/96) |
| **H-sem** (transferencia real) | v9 mantiene o supera 7/96 en L1 |

Decisión:

1. Si v9 mantiene ≥3/96 en L1 con McNemar p<0,05 frente a base → **transferencia
   semántica**; entonces la nota 13 puede subir a 60 (con n y límites).
2. Si v9 cae a 0–1/96 en L1 mientras tenía 7/96 en v3 → **la mejora era de
   estilo de prompt**; la nota 13 **baja a 50** y se publica el hallazgo.
   Este es un resultado importante: evita vender como capacidad lo que es
   adaptación superficial.
3. Si queda en 2/96 con IC amplio → mantener 55 y declarar inconcluso.

## 4. Diseño

| Elemento | Valor |
|---|---|
| Benchmark | `canary_L1.json` (96 tareas, SHA-256 `e672a049…`) |
| Brazos | base `:18080` vs v9 `:18082` |
| Config | `atomic`, 4 iteraciones, ctx 8192, temp 0,2, `--preflight 4` |
| Primaria | éxito completo; comparación contra 7/96 de `canary_v3` |
| Secundarias | mutaciones válidas, p95 |

## 5. Límites

- Cambiar solo la redacción mide sensibilidad léxica; no separa al 100 %
  semántica de estilo (un modelo podría fallar por longitud del prompt).
- n=96 tareas (32 familias × 3 estilos nuevos).
- Una semilla de entrenamiento.

## 6. Referencias

COGS (Kim & Linzen 2020, DOI 10.18653/v1/2020.emnlp-main.731) para separar ID de
generalización composicional; Deng et al. 2024 (DOI 10.18653/v1/2024.naacl-long.482)
sobre contaminación/estilo. Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente.
