# Pre-registro L3: confirmación independiente del candidato del servicio (2026-12-20)

**Estado:** congelado antes de construir/evaluar L3. **Reglas:** 12, 17, 18, 22,
24, 30. **Categoría 13.**

---

## 1. Motivo

El ciclo 2 del servicio mejoró L2 (+13,5 pp, p=0,0106) pero **no L1**
(+2,1 pp, p=0,754). El guardián `family` usaba familias CANARY2 (las de L2),
así que la “confirmación” era selección sobre el mismo test. L3 es un test
**independiente** para decidir si el candidato generaliza o si el efecto era
de esas familias.

## 2. Conjunto L3 (congelado)

- **16 familias nuevas (CANARY4)**, disjuntas de FLYWHEEL (entrenamiento),
  CANARY (L1), CANARY2 (L2) y CANARY3 (guardianes del servicio).
- **96 tareas** = 16 familias × 6 variantes, con los **5 estilos de L1**.
- Validación obligatoria: 96/96 solución de referencia pasa (`HIDDEN_OK`) y
  96/96 versión rota falla. SHA-256 en el manifiesto.
- L3 **no** se usa para entrenar, aceptar candidatos ni ajustar hiperparámetros.

## 3. Comparación

- **Sujeto:** candidato del ciclo 2 del servicio frente a **v10 seed42** (el
  modelo que reemplazó), mismo backend (Ollama GPU, q4 + LoRA), brazos en
  pasadas separadas y emparejados por tarea.
- **Primario:** McNemar exacto sobre 96 pares; Δ en pp; Wilson 95 %; bootstrap
  agrupado por familia (16 conglomerados).
- **Confirmación:** **p<0,05 a favor y Δ≥+5 pp**. Si no, el candidato queda
  **no confirmado** y no se usa para subir notas.
- **Secundario:** familias con éxito solo-candidato, falsos positivos, timeouts.

## 4. Qué NO se afirmará

- No se declara capacidad SWE (categoría 14 sigue 45).
- No se sube la nota 13 sin esta confirmación (o una equivalente pre-registrada).
- Un resultado negativo se publica tal cual; no se reintenta L3 con ajustes
  post-hoc.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).