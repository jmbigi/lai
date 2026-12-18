# Pre-registro: A/B pareado intra-corrida de la reparación guiada (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 14, 18, 21, 22, 24, 26.
**Requisito:** REQ-060. **Categoría:** 13 (y evidencia para 6).
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Problema del diseño anterior

La reparación guiada (incluir la salida real del test) subió el adaptado de
2/32 a 4/32 en `tasks_v1`, pero **no replicó** en el canario (0/16 vs 0/16).
La comparación era **entre corridas**, con dos fuentes de varianza que no se
pueden separar:

1. el servidor (caché KV, estado de slots, deriva de temperatura),
2. la corrida (orden de tareas, carga de la máquina).

## 2. Diseño nuevo: pareado intra-corrida

Un **único** servidor y modelo, y por cada tarea se ejecutan **dos ensayos
consecutivos** que solo difieren en una variable de entorno:

| Brazo | Env | Significado |
|---|---|---|
| `base` (control) | `LAI_REPAIR_EXCERPT=0` | mensaje de reparación genérico (comportamiento anterior) |
| `adapted` (tratamiento) | `LAI_REPAIR_EXCERPT=1` | mensaje con la salida real del test |

- Servidor: `http://127.0.0.1:18081/v1`, modelo `adapted-0.5b` (el mismo para
  ambos brazos), perfil `atomic`, ctx 8192, temp 0,2, 4 iteraciones.
- Orden **alternado** por índice de par (`--pair-order alternate`): par par =
  control→tratamiento, par impar = tratamiento→control, para que el KV cache
  caliente no favorezca siempre al mismo brazo.
- Directorio limpio y verificador oculto por ensayo, como siempre.
- `--preflight 4`.

Esto elimina la varianza de servidor entre brazos (mismo proceso) y la de
caché (orden alternado).

## 3. Hipótesis y decisión

- **H-P1:** el tratamiento resuelve más tareas que el control (McNemar exacto).
- **H-P2:** la tasa de mutaciones válidas no baja con el extracto.
- **H-P3:** el coste por éxito no empeora.

Regla de decisión congelada:

1. **n=32 pareado.** Si `adapted_only > base_only` con McNemar p<0,05 →
   replicar con **n≥51** en el mismo diseño (potencia para 10 pp según
   `scripts/paired_power.py`).
2. Replicación n≥51 con p<0,05 en la misma dirección → se documenta como
   mejora de arnés **replicada** y se actualiza la evidencia de la fila
   correspondiente (6/13) con el número, sin tocar el despliegue por defecto.
3. Si n=32 no muestra señal (p≥0,05) → se publica negativo y **no** se replica
   con más n: no se gasta cómputo en perseguir ruido.
4. Si la dirección es negativa → se documenta y se retira el extracto del
   camino por defecto (dejarlo tras la variable, apagado).

## 4. Límites

- Un modelo (0,5B) y un set (32 tareas). El pareado controla varianza de
  servidor, no la generalización: si hay señal, la replicación n≥51 usa el
  mismo set y se declara que sigue siendo un set sintético.
- El canario no se repite en esta corrida por coste; queda como siguiente
  comprobación si hay señal.

## 5. Referencias

Reflexion (arXiv:2303.11366), Agentless (arXiv:2407.01489), SWE-agent/ACI
(arXiv:2405.15793). Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
