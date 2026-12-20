# Pre-registro: confirmación externa de candidatos del servicio en L1 (2026-12-20)

**Estado:** congelado antes de evaluar el ciclo 3. **Reglas:** 12, 18, 22, 24,
30. **Categoría 13.**

---

## 1. Motivo

El ciclo 2 del servicio fue aceptado con guardianes que usaban familias
CANARY2 (las de L2) y “confirmó” en L2 (+13,5 pp); L1, el control limpio, dio
+2,1 pp (p=0,754). Era **selección sobre el test**, no generalización
(L-2026-159). Para no repetir el error, todo candidato aceptado por el servicio
se confirma en **L1**, que no se usa para aceptar ni para entrenar.

## 2. Protocolo

- **Sujeto:** el candidato aceptado por el servicio en su ciclo (adaptador
  promovido) frente al **mejor inmediatamente anterior** (el que reemplaza).
- **Test:** `canary_L1.json` (96 tareas, familias CANARY y 5 estilos de
  enunciado distintos de entrenamiento). No se usa para aceptar.
- **Backend:** mismo servidor para ambos brazos (Ollama GPU, q4 + LoRA),
  brazos en pasadas separadas y emparejados por tarea.
- **Primario:** McNemar exacto sobre las 96 tareas; Δ en pp; Wilson 95 %;
  bootstrap agrupado por familia (32 conglomerados).
- **Criterio de confirmación:** **p<0,05 a favor y Δ≥+5 pp**. Si no, el
  candidato queda como **no confirmado** (evidencia interna del servicio), y no
  se usa para subir notas ni para afirmar transferencia.
- **Sin reutilización silenciosa:** cada confirmación consume L1; se declara
  cuántas veces se ha usado y se evita convertir L1 en un conjunto de
  entrenamiento por selección.

## 3. Qué NO se hará

- No se confirma en L2 (ya usado y susceptible de selección por familia).
- No se sube la nota 13 solo porque el guardián interno mejore.
- No se cambia el criterio después de ver el resultado del ciclo 3.
- No se presenta un resultado negativo como positivo: si L1 no confirma, se
  publica tal cual.

## 4. Aplicación retroactiva

El candidato del ciclo 2 **no cumple** este criterio (L1 +2,1 pp, p=0,754):
queda como no confirmado. El ciclo 3 se evaluará con este protocolo **después**
de que el servicio decida; el pre-registro es anterior a ese resultado.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).