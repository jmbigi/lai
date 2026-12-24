# Estrategia 14: el arnés es `lai`, no OpenCode (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 21, 22, 24, 26, 34, 35.
**Decisión del operador:** el arnés de evaluación del proyecto es **`lai`**.
`opencode` solo se usa como **referencia externa** (techo de dificultad).

## 1. Por qué

- La misión es soberanía local (Regla 0): el agente que resuelve debe ser `lai`.
- Un arnés externo que resuelve 23–28/29 demuestra que **las tareas son factibles**,
  pero **no** es una capacidad del proyecto.
- La nota 14 mide la capacidad del **pipeline propio**; hoy `lai auto` = **0/29**.

## 2. Evidencia comparada (mismas tareas, mismo oráculo)

### 2.0 Aislamiento arnés vs modelo (Dev6, `lai auto`)

| Arnés | Modelo | Dev6 | Lectura |
|---|---|---:|---|
| **`lai auto` (10 iter)** | **`deepseek-v4.1-flash-fast`** | **5/6 (83 %)** | **el arnés de lai funciona** |
| `lai auto` (5–8 iter) | `lai-v10-3b-chat` | 0/6 | el cuello es el **modelo** |
| `opencode` | `deepseek-v4.1-flash-fast` | 6/6 | techo de referencia |

Con el mismo arnés del proyecto, un modelo fuerte resuelve **5 de 6**; el 3B
resuelve **0**. Por tanto el cuello no es la arquitectura del bucle `auto`,
sino la capacidad del modelo local y la señal que se le da.

### 2.1 Comparación en las 29 (referencia)

| Arnés | Modelo | Resueltas | Rol |
|---|---|---:|---|
| `opencode` (agéntico, 40 turnos) | `deepseek-v4.1-flash-fast` | **23/29** (28/29 con fix de tests) | **techo de referencia** |
| `lai auto` (agéntico, 5–8 iter) | `lai-v10-3b-chat` | **0/29** | **pipeline del proyecto** |
| Agentless bloque | `lai-v10-3b-chat` | 0/29 (18 vacías) | arnés de una pasada |
| Agentless `edits` | `lai-v10-3b-chat` | 0/6 (5/6 parches) | arnés de edición mínima |

## 3. Qué hace ganar a OpenCode (y hay que llevar a `lai`)

1. **Herramientas reales y muchos turnos**: leer, editar, ejecutar y volver a
   intentar. `lai auto` ya las tiene, pero con menos iteraciones y sin bucle de
   verificación efectivo.
2. **No tocar tests**: el agente que edita tests rompe la aplicación del parche
   (6/29 `apply_failed`, resueltos 4 al excluirlos). `lai` debe **rechazar**
   ediciones en `tests/`, `test_*.py`, `*_test.py`.
3. **Señal de ejecución**: OpenCode corre comandos y ve el error. El oráculo
   oculto no se puede usar, pero **los tests públicos del repo sí**: hay que
   dejar que `lai` los ejecute y use la salida.
4. **Reintento ante respuesta vacía o formato inválido** (ya añadido en
   agentless; falta en el bucle `auto`).

## 4. Plan (granular, con puerta de parada)

| # | Cambio en `lai` | Criterio | Tiempo |
|---|---|---|---|
| L1 | Guardarraíl: rechazar escrituras en tests (política + test) | 100 % de intentos de test bloqueados | 30–45 min |
| L2 | Bucle de verificación con tests públicos del repo (sin oráculo) | Dev6: ≥1/6 | 45–60 min |
| L3 | Presupuesto por etapas: localizar → reproducir → editar → verificar | Dev6: ≥2/6 | 1–2 h |
| L4 | Solo si L3 pasa: 29 pareadas | ≥6/29, 0 regresiones, p<0,05 | 45–55 min |

**Puerta:** si L3 no llega a 2/6, se para y 14 sigue en 45. No se corre 29 sin
señal (Regla 34: gradualidad y parada).

## 5. Lo que NO se hace

- No se presenta el resultado de `opencode` como capacidad de lai.
- No se usa `opencode` como dependencia del producto (Regla 0).
- No se relaja el oráculo ni se tocan tests para "aprobar".
- No se sube la nota sin medición pareada del pipeline propio.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
