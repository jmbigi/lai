# Evaluación de la revisión externa: qué se acepta, qué no y qué se midió

Registro según **Regla 10** y **Regla 6/7** (honestidad y exactitud).
Fecha: 2026-11-30.

Se recibió una revisión externa con 30 propuestas y una segunda revisión que
matizaba varias. Este documento separa **lo verificable**, **lo verificable y ya
implementado**, **lo que no se puede verificar** y **lo que se midió en este
equipo**. No se incorpora ninguna afirmación como hecho sin evidencia local.

---

## 1. Lo que se acepta (y ya estaba implementado)

| Punto de la revisión | Estado en el proyecto |
|---|---|
| Mantener 7/62 como baseline inmutable | ✅ `swebench/data/registry.jsonl` (Regla 13); cada mejora es una fila nueva |
| Distinguir parches generados / aplicables / resueltos | ✅ `estimate.py` informa intentadas, evaluables y resueltas por separado |
| Publicar por repositorio + bootstrap por clusters | ✅ `estimate.py` (ICC, efecto de diseño, bootstrap) |
| La extrapolación a 500 es orientativa | ✅ Se etiqueta como extrapolación declarada, nunca como medición |
| `p = 0,688` no demuestra equivalencia | ✅ Ya estaba escrito en `BENCHMARKS.md`: «no significativo ≠ iguales» |
| Comparación pareada (McNemar) al comparar modelos | ✅ **Implementado hoy** en `swebench/compare.py` |
| Prioridad nº1: protocolo de edición | ✅ **Implementado hoy** (`replace_lines` + `read_file numbered`) |
| KV cache cuantizada | ✅ **Implementado y medido hoy** (`LAI_KV_CACHE_TYPE`) |

## 2. Lo que se acepta como hipótesis abierta (no como resultado)

- «Una arquitectura estructurada con herramientas deterministas mejora más que
  subir de modelo»: es exactamente la hipótesis del proyecto. **No está
  demostrada** ni aquí ni en los trabajos citados para un 8B.
- «El refinamiento de la especificación del problema puede rendir más que más
  iteraciones»: plausible y barato de probar. **No medido en este equipo.**
- «Los MoE que compiten en SWE-bench no caben en 8 GB»: correcto en principio
  (todos los expertos deben residir en memoria), pero **no verificado con
  ninguno de los modelos citados** porque no están descargados.

## 3. Lo que NO se acepta como hecho

Por **Regla 7 (exactitud 99 %)**: no se incorpora ninguna cifra ni nombre de
modelo que no se haya podido verificar en este equipo.

| Afirmación de la revisión | Motivo para no incorporarla |
|---|---|
| «Qwopus3.5-4B-Coder: ToolCall 100/100, BugFind 71/100, MTP 1.4–2.2×» | No verificable aquí: no está descargado, no hay fuente comprobada. **No se cita como dato del proyecto.** |
| «Kozuchi Agent: 374/500 con Qwen3.5-27B» | No verificable aquí. Además la propia revisión admite que no extrapola a 8B. |
| «TrajSpec: 41 % → 71 % Pass@1» | No verificable aquí. La idea (refinar el enunciado del bug) se acepta como hipótesis; la cifra, no. |
| «Qwen3-Coder-Next: 80B MoE, 3B activos, >70 % SWE-bench, 19 GB en Q4» | No verificable aquí; no está descargado. |
| «q4_0 en KV: +7,6 % de perplejidad» | **No se mide perplejidad en este proyecto.** Se midió VRAM y velocidad (abajo); la cifra de perplejidad no se reproduce ni se cita. |

**Consecuencia práctica:** ninguna de esas cifras entra en `BENCHMARKS.md` ni en
el registro. Si se quieren usar, hay que descargar el modelo, correr las mismas
62 instancias y registrarlo (Regla 12 y 13).

---

## 4. Lo medido hoy en este equipo

### 4.1 `replace_lines`: protocolo de edición determinista

**ANTES:** `read_file` no mostraba números de línea, así que el modelo no podía
razonar por rangos y dependía de copiar texto exacto. De los 17 parches vacíos
del 2026-11-29, **16** eran `edit` mal formulado (`edit_not_found` 6,
`repeat_identical` 5, `already_applied` 4, más 1 truncado).

**DESPUÉS**

- `read_file(..., numbered: true)` prefija cada línea con su número 1-based.
- `replace_lines(path, start_line, end_line, new_content)` reemplaza un rango
  inclusivo **sin exigir copiar texto existente**; `end_line = start_line - 1`
  inserta; contenido vacío borra; rango fuera del archivo es error explícito
  (nunca ajuste silencioso); guarda de manifiestos; devuelve el resultado
  numerado para que el modelo verifique.
- El prompt del agente indica leer numerado y usar `replace_lines` como vía
  principal.

**Verificación cualitativa en una instancia real** (`astropy-14995`, que antes
falló 6 veces con `edit`): con el nuevo protocolo hizo **6 `replace_lines` y
ninguna falló** (`✓ Done` en las seis), frente a 6 errores de `edit` antes.

### 4.2 Caché KV cuantizada: el doble de contexto a la misma velocidad

Medido con `scripts/bench-llama-config.sh`, una variable a la vez (Regla 11),
Qwen3-8B-Q4_K_M, RTX 3070 Laptop 8 GB, 240–260 tokens generados:

| KV cache | Contexto que entra | Generación | Prompt | VRAM |
|---|---:|---:|---:|---:|
| f16 (por defecto) | 16 384 | 73.3 t/s | 550 t/s | 7 069 MiB |
| **q8_0** | **32 768** | 72.0 t/s | 630 t/s | 7 301 MiB |
| **q4_0** | **32 768** | 71.5 t/s | 620 t/s | **6 149 MiB** |

**Lectura:** cuantizar la caché KV no cuesta velocidad medible (≈2 %) y **duplica
el contexto que cabe en 8 GB**. Con `q4_0` además sobran ~1 GB de VRAM.

**Lo que NO se midió:** la calidad. No se calcula perplejidad en este proyecto.
La prueba honesta es la corrida SWE-bench con KV `q8_0` y 32 768 de contexto,
que está en curso; hasta que termine, la afirmación es «cabe más contexto a la
misma velocidad», no «resuelve más».

### 4.3 McNemar: comparación pareada

**ANTES:** `compare.py` comparaba proporciones como si fueran independientes,
ignorando que ambas corridas usan las mismas instancias.

**DESPUÉS:** añade el test de McNemar sobre los pares discordantes (exacto
binomial con menos de 25 pares, chi-cuadrado con corrección por encima).

Ejemplo real (`-n62-clean` vs `-n62-ctx16384`):

```
compartidas: 62 · solo A: 2 · solo B: 3 · ambas: 5
p = 1.000 (exacto binomial) → NO significativa al 5 %
```

Esto es más informativo que el `p = 0.688` de proporciones: dice **en cuántas
instancias concretas** difieren (2 frente a 3) y evita presentar una diferencia
de tasas como si fuera una diferencia de capacidad.

---

## 4.4 Resultado de la corrida con el nuevo protocolo

Corrida `qwen3-8b-n62-editproto` (62 instancias, `replace_lines`, KV `q8_0`,
contexto 32 768):

| Métrica | `-clean` | `-editproto` |
|---|---:|---:|
| Parches vacíos | 17 | **10** |
| Parches producidos | 45 | **52** |
| Errores de edición | 16 | **3** |
| Resueltas | 7 | **7** |
| McNemar | — | **p = 1.000** |

**El diagnóstico de la revisión era correcto y ahora está medido:** al corregir
la edición, el fallo de herramienta desaparece (16 → 3), pero **la resolución no
cambia**. El cuello pasa a ser la **corrección semántica** del parche.

Esto cierra la prioridad nº1 como *resuelta y sin efecto sobre la tasa*: era
necesaria (sin ella no se puede medir lo demás) pero no suficiente.

## 5. Priorización revisada (solo lo ejecutable en 8 GB)

| Prioridad | Intervención | Estado |
|---:|---|---|
| 1 | Edición determinista (`replace_lines`) | ✅ implementado, medido: errores 16→3, resolución sin cambio |
| 2 | Comparación pareada (McNemar) | ✅ implementado |
| 3 | KV `q8_0` + contexto real | ✅ medido (VRAM/velocidad); calidad en curso |
| 4 | Refinar el enunciado del bug antes de editar | ❌ no implementado (idea aceptada, cifras ajenas no) |
| 5 | Segundo modelo denso 7B con las mismas 62 | ❌ requiere descargar ~4.7 GB |
| 6 | Agentless / planificación estructurada | ❌ no implementado |

---

## 6. Lo que NO se ha probado (Regla 6)

- **Calidad con KV cuantizada.** Solo VRAM y velocidad.
- **Efecto de `replace_lines` en la tasa de resolución.** ✅ Medido: 7/62 antes
  y después (McNemar p = 1.000). Elimina errores de herramienta, no mejora la
  resolución.
- **Cualquier modelo citado en la revisión.** Ninguno está descargado.
- **Perplejidad.** No se mide en este proyecto.
