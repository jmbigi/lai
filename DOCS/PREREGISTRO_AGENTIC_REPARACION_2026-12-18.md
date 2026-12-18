# Pre-registro: reparación guiada por el fallo real del test (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 17, 18, 19, 21, 22, 24, 26.
**Requisito:** REQ-060. **Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Motivación medida

El presupuesto de iteraciones se falsó como palanca (4 vs 8: base 4/32, v2
2/32; más errores). La brecha sigue siendo: **mutaciones válidas 47–67 % vs
tareas resueltas 0–9 %**. Al revisar el bucle se encontró una causa concreta y
corregible:

> El mensaje de reparación decía «TESTS FAILED… read the failure», pero **no
> incluía la salida real del test**. Un modelo de 0,5B no tenía la señal
> concreta y repetía la misma edición.

Esto es «reparación guiada por verificador»: usar el fallo real como
instrucción. Es determinista, barato y no cambia el modelo.

## 2. Cambio exacto (una variable)

`test_failure_excerpt(output, 1500)` en `lai_rust/src/commands.rs`:

- toma la **cola** de la salida (pytest pone el error al final),
- quita secuencias ANSI,
- limita a 1 500 caracteres y 40 líneas (Regla 14),
- si la salida está vacía, no añade bloque (no inventa).

Se inserta en el mensaje de reparación del bucle principal. Tests:
`test_failure_excerpt_sends_real_tail_without_ansi` y
`test_failure_excerpt_keeps_the_tail_not_the_banner`.

## 3. Hipótesis

- **H-R1:** con la salida real, al menos un brazo resuelve **más** tareas que
  en la corrida de referencia (mismo binario sin extracto).
- **H-R2:** la tasa de mutaciones válidas **no baja** (el extracto no debe
  romper el formato de las llamadas).
- **H-R3:** el coste por éxito no empeora más del 50 %.

Predicción: subida pequeña en el adaptado (tiene 25 mutaciones válidas que
reparar) y nula en la base. Si no hay subida, la salida del test no basta y el
paso siguiente es reparación determinista dirigida (no prompting).

## 4. Diseño congelado

| Elemento | Valor |
|---|---|
| Batería | `tasks_v1.json` (32), misma que la referencia |
| Brazos | base `:18080` vs v2 `:18081`, perfil `atomic`, ctx 8192, temp 0,2, **4 iteraciones** |
| Tratamiento | binario 2026-12-18 12:39 con `test_failure_excerpt` (SHA-256 en el JSON) |
| Referencia | `ab-n32-metrics.json` (mismo binario **sin** extracto) |
| Comparación | entre corridas; se declara no pareada a nivel de ensayo |
| Gate | `--preflight 4` |
| n | 32 pares |
| Criterio | aceptación + artefacto + verificador oculto |

## 5. Regla de decisión

1. Si H-R1 se cumple y H-R2 también → la reparación guiada es una palanca real;
   se documenta con números y se mantiene.
2. Si H-R1 se falsa → se publica negativo: con 0,5B, dar el fallo no basta;
   siguiente paso = reparación determinista (aplicar el valor esperado que el
   test declara) o escalada local medida.
3. La nota 13 **no sube** por esta corrida: es una mejora de arnés, no de
   especialización.

## 6. Límites

- Comparación entre corridas (varianza de servidor/caché KV), mitigada por
  misma batería, servidores y ejecución contigua.
- El extracto puede contener rutas del workspace; no contiene secretos (tests
  locales) y se acota a 1 500 caracteres.
- Un solo modelo y un solo set.

## 7. Referencias

Reflexion (arXiv:2303.11366), Agentless (arXiv:2407.01489), SWE-agent/ACI
(arXiv:2405.15793), Snell et al. (arXiv:2408.03314). Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
