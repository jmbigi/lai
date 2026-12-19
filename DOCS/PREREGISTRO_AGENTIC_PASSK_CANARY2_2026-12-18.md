# Pre-registro: pass@k con verificador en el canario v2 (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 14, 17, 18, 21, 22, 24, 26.
**REQ-060 / REQ-053. Categoría:** 13 (calidad real, no nota).
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Problema real medido

En el canario v2, base y adaptado resolvieron **0/16** tareas (pass@1). El
adaptador mejora la fiabilidad de acción (51,2 % vs 30,0 % de mutaciones
válidas) pero no cierra tareas. La pregunta de calidad es:

> ¿Puede un **verificador** convertir varios intentos en una tarea resuelta
> (pass@k), aunque cada intento aislado falle?

Base externa verificada para esta hipótesis:

| Referencia | arXiv | Fecha |
|---|---|---|
| Large Language Monkeys: Scaling Inference Compute with Repeated Sampling | 2407.21787 | 2024-07-31 |
| Self-Consistency Improves CoT Reasoning | 2203.11171 | 2022-03-21 |
| Scaling LLM Test-Time Compute Optimally | 2408.03314 | 2024-08-06 |

Las cifras externas son contexto; aquí se mide en local.

## 2. Hipótesis

- **H-B1:** con k=3 intentos independientes y selección por verificador (el
  test oculto), la tasa de tarea resuelta **sube** respecto de k=1 en al menos
  un brazo.
- **H-B2:** el adaptado obtiene más pass@3 que la base (mecanismo ya medido).
- **H-B3:** el coste por éxito (wall-clock) sigue siendo menor que el de un
  modelo mayor (7b) en la misma batería.

Predicción: con pass@1 ≈ 0–6 %, pass@3 podría quedar en 10–20 % si los fallos
son independientes; si no sube, el verificador no rescata y se publica negativo.

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Batería | `canary_v2.json` (16 tareas, SHA-256 `8a40ccb0…`) |
| Brazos | base `:18080` y adaptado v2 `:18081` |
| Intentos | k=3 por tarea y brazo (1 ya ejecutado + 2 nuevos) |
| Aislamiento | directorio limpio y verificador oculto por intento (mismo arnés) |
| Config | `atomic`, 4 iteraciones, ctx 8192, temp 0,2 |
| Selección | **pass@k**: éxito si **cualquiera** de los k intentos pasa el verificador (equivale a best-of-k con oráculo perfecto) |
| Estadística | pass@1 y pass@3 por brazo con Wilson 95 %; diferencia pareada por tarea (McNemar) |
| n | 16 tareas × 3 intentos × 2 brazos = 96 ensayos |
| Registro | JSON con todos los intentos |

## 4. Regla de decisión (congelada)

1. Si H-B1 se cumple (pass@3 > pass@1 y, si hay discordancias, McNemar p<0,05)
   → se documenta como palanca real de calidad y se propone cablearla como
   `--best-of N` opt-in en el producto (con el verificador que el usuario
   tenga).
2. Si pass@3 sube pero sin significación (n=16) → se publica como indicio y se
   planifica n mayor; **no** se cambia el producto a ciegas.
3. Si no sube → el verificador no rescata estos fallos (son deterministas en su
   mayoría) y se publica negativo.
4. La nota 13 **no** cambia por esta corrida: mide una técnica de inferencia,
   no la especialización del adaptador.

## 5. Límites

- El verificador es el test oculto del arnés: es un **oráculo perfecto**. En
  producción el verificador es la suite del usuario, que puede ser incompleta;
  se declara.
- pass@k con selección por test no es lo mismo que best-of-N con un verificador
  imperfecto.
- n=16 tareas; PRELIMINAR.

## 6. Referencias

Las tres de la tabla + Agentless (arXiv:2407.01489). Catálogo global:
`DOCS/FUENTES_GLOBALES_2026-12-17.md`.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
