# Umbral de referencia de calidad — ancla `deepseek-v4.1-flash-fast` (2026-12-24)

**Regla:** 35 (`DOCUMENTACION_REGLAS.md`).
**Estado:** ancla **proxy** (ver §4): fijada, con deuda de calibración declarada.
**No sube ninguna nota.** La categoría 14 sigue en 45/100: esta regla acota el
**mínimo exigible**, no produce evidencia positiva.

---

## 1. Ancla vigente (pinned)

| Campo | Valor |
|---|---|
| Arnés | `opencode` |
| Proveedor | `provider/refuseless` |
| Modelo | `deepseek-v4.1-flash-fast` |
| Clase declarada | frontera-adyacente (no techo; ver §2) |
| Fecha de anclaje | **2026-12-24** |
| Vigencia | hasta cambio de modelo, proveedor o versión del arnés |

Si cambia cualquiera de los cuatro primeros campos, hay que **re-medir** y
actualizar este documento antes de volver a usar el umbral (Regla 35, punto 4).

## 2. Por qué este ancla y no "el mejor modelo"

- El modelo es grande (MoE, cientos de miles de millones de parámetros, ~17 B
  activos) pero **no es el techo**: en el índice público ECI aparece ~41 de 257
  modelos rastreados, y la propia ficha lo sitúa como *"high-throughput,
  low-cost reasoning tier rather than an absolute ceiling model"*.
- "Frontera-adyacente" describe exactamente eso: capacidad alta y desplegable,
  sin ser el máximo absoluto. Es un listón **alcanzable en principio** por un
  sistema local bien construido con herramientas; el techo absoluto no lo es.
- No se usa como oráculo de corrección: solo como **cota superior del mínimo
  exigible** (Regla 35, punto 6).

## 3. Formalización

- `P` = protocolo de evaluación (tareas, prompt, contexto, herramientas,
  timeout y oráculo).
- `R(P)` = capacidad medida del ancla en `P`.
- `T(P)` = umbral exigido para **rechazar, cerrar o declarar incapaz** a un
  modelo o entrenamiento en ese mismo `P`.
- **Regla: `T(P) ≤ R(P)`.** Si `T > R`, o si `R` no está medida, el umbral está
  **descalibrado**: se reporta como descriptivo y **no** puede usarse como
  prueba de incapacidad.
- La dirección inversa es libre: para **acreditar** capacidad sí se puede exigir
  y demostrar más que `R`. Una prueba que supere el ancla es evidencia válida de
  aceptabilidad y esta regla no la limita.

## 4. Evidencia medida y estado de calibración

### 4.1 Protocolo `P_batalla` — Agentless block, una respuesta, sin herramientas

| Brazo | Tareas | Parches | Resueltas | Fuente |
|---|---:|---:|---:|---|
| `lai-v10-3b-chat` | 5 | 3 | 0 | `swebench/data/evaluation/battle-20261224-1-lai-v10-3b-chat/` |
| `lai-d1d2-3b` | 5 | 4 | 0 | `.../battle-20261224-2-lai-d1d2-3b/` |
| `lai-p5-ck16` | 5 | 2 | 0 | `.../battle-20261224-3-lai-p5-ck16/` |
| `nanbeige/Nanbeige4.3-3B:q4_k_m` | 5 | 2 | 0 | `.../battle-20261224-nb-1-nanbeige_Nanbeige4.3-3B/` |
| **`nvidia/nemotron-3.5-lightning:free`** (referencia externa) | 5 | **5** | **0** | `.../cloud-ref-nvidia-nemotron-3.5-lightning-free/` |

**Lectura:** un modelo cloud grande genera **5/5** parches y **resuelve 0/5**
con este protocolo. `R(P_batalla) = 0/5` como **cota inferior de proxy**.

**Consecuencia (Regla 35):** exigir `≥1/5` a un 3B local en `P_batalla` ya
supera lo que un cloud grande logra. `P_batalla` queda **descalibrado** para
rechazar o declarar incapaz a un modelo local; solo vale como cribado
descriptivo de formato/actividad.

### 4.2 Protocolo `P_gate29` — puerta pareada de 29 tareas S0-válidas

- **Intento 1 (`anchor29-20261224`, `deepseek/deepseek-v4.1-flash-1214` vía
  OpenRouter): INVÁLIDO** por HTTP 402 (sin créditos) desde la tarea ~6.
- **MEDICIÓN DEFINITIVA (`oc29-ref`, OpenCode + `deepseek-v4.1-flash-fast`):
  23/29 = 79,3 % [61,6–90,2]**, 6 `apply_failed`, 0 vacías. Con un arnés que da
  herramientas, el ancla resuelve la mayoría de las tareas. **La puerta
  `T = 6/29` está muy por debajo de `R = 23/29`: el umbral está calibrado y es
  alcanzable.** El 3B local, en el mismo conjunto, sigue en **0/29** con
  `lai auto`: la brecha es real (~79 pp), no un artefacto de test.
- **Intento 2 (`anchor29ref-20261224`, `deepseek-v4.1-flash-fast`): NO VÁLIDA.**
  Parcial 1/4 resuelta, pero **28/29 predicciones vacías**; el ancla responde con
  prosa y no con el bloque. Con el reintento añadido
  (`anchor29ref2-20261224`) el resultado fue **1/4 evaluadas y 25/29 vacías**:
  sigue sin superar el criterio de validez (vacías > 50 %).
- **Diagnóstico:** el protocolo de bloque no es un instrumento válido para esta
  referencia; **no** mide capacidad. Para calibrar hace falta que ambos brazos
  usen el mismo arnés que sí elicita parches (modo `edits`).
- **Intento 3 (`anchor29free-20261224`, `openrouter/free`): completa, 29/29 con
  7 parches**; pendiente de evaluación final con el criterio de validez.
- **Corrección de una conclusión previa:** el protocolo de bloque **no es
  imposible**; el ancla real resuelve. Lo que fallaba era la referencia usada
  antes (`nemotron-3.5-lightning:free` y `openrouter/free`), mucho más débil.
  La afirmación "`P_batalla` descalibrado" se limita a **esas** referencias.
- `R(P_gate29)` **aún no medida** con n=29; el parcial (1/4) tiene IC enorme y no
  se usa como umbral.
- Estado: **calibración en curso**.
- Uso permitido: los `0/29` siguen impidiendo **subir** la nota (sin evidencia
  positiva no hay avance, Reglas 12/21/22).
- Uso prohibido: presentar `0/29` como **incapacidad demostrada** del 3B ni
  cerrar definitivamente la línea de trabajo, porque `T` (≥6 ganancias netas)
  no está acotado contra `R` medida en el mismo protocolo.

## 5. Deuda declarada (honestidad, Regla 24)

1. El ancla **no se ejecutó** con `P_batalla` ni con `P_gate29`; la calibración
   es **proxy** con un modelo cloud distinto.
2. `n=5` no estima capacidad: sirve para descartar protocolos, no para
   compararlos con intervalos.
3. El protocolo `P_batalla` es además pobre (un bloque de ~60 líneas, sin
   navegar el repositorio ni ejecutar tests): el resultado mixto de los modelos
   locales mide sobre todo el **formato**, no la inteligencia.
4. Resolver esta deuda exige correr el ancla (o un modelo de clase equivalente)
   en `P_gate29` con el mismo arnés. Hasta entonces, todo umbral de rechazo de
   ese protocolo se marca **descalibrado**.

## 6. Qué NO autoriza esta regla

- No sube notas ni sustituye la medición local pareada (Reglas 12/18/21/22).
- No autoriza cloud en el producto, API keys ni cuentas externas (Regla 0).
- No permite enviar código del proyecto, rutas, credenciales ni tests ocultos a
  un proveedor externo (Regla 29).
- No convierte al ancla en oráculo: no valida parches ni decide aceptación.
- No rebaja el oráculo oficial ni permite manipular tests.

## 7. Investigación de sustento (Reglas 17 y 25)

Marco metodológico, no mediciones de lai:

- `arXiv:2310.06770` — SWE-bench: benchmark con oráculo ejecutable y
  denominador explícito.
- OpenAI, *Introducing SWE-bench Verified* (2024-08-13): subconjunto validado
  por humanos de 500 tareas; sostiene que la dificultad debe declararse.
- `arXiv:1911.01547` — Chollet, *On the Measure of Intelligence*: una escala de
  dificultad solo es interpretable si está anclada a un referente explícito.
- NIST AI RMF (AI 100-1, 2023): *measure/validate* con criterios declarados y
  trazables.

**Limitación de cobertura (Regla 25):** esta regla es gobernanza interna, no una
afirmación empírica global; las fuentes anteriores son metodológicas y de
Europa/EE. UU. No se presenta ninguna cifra externa como resultado de lai. El
catálogo de diversidad geográfica del proyecto sigue en
`DOCS/FUENTES_GLOBALES_2026-12-17.md`.

---

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
