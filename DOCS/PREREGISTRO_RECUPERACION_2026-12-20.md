# Pre-registro: ablación de recuperación real (fail → fix, 2026-12-20)

**Estado:** congelado **antes** de generar los datos de recuperación ni entrenar
v11. **Reglas:** 12, 15, 18, 19, 22, 24, 28. **REQ-013/REQ-060. Categoría 13.**

---

## 1. Pregunta

En v10 la ablación de recuperación no se pudo hacer porque el profesor local
**no produjo errores reales** que capturar (acertaba a la primera). Ahora el
**alumno** sí falla en tareas reales. ¿Añadir ejemplos de «fallo real del alumno
→ corrección verificada del profesor local» mejora al alumno en OOD?

No se inventan fallos: se capturan las transcripciones reales de v10 y solo
entran las correcciones que pasan el test oculto.

## 2. Diseño

| Elemento | Valor |
|---|---|
| Tareas de recuperación | **60** del banco `FLYWHEEL` (familias ya vistas en entrenamiento, **disjuntas de L2**), seed 20261220 |
| Alumno que falla | v10 seed 42 (`:18082`) |
| Profesor corrector | `qwen2.5-coder:7b` local (Ollama) |
| Filtro | solo correcciones que pasan el test oculto (`HIDDEN_OK`) |
| Filas de recuperación | una por corrección verificada, **máximo 60** |
| Dataset v11 | 996 filas de v10 + filas de recuperación |
| Entrenamiento | idéntico a v10 (LoRA r16, α32, lr 5e-5, 4 épocas, early stop, seed 42) |
| Evaluación | `canary_L2` (96 tareas), arnés idéntico |
| Comparación primaria | **v11 vs v10** pareado por tarea (brazo base = v10, brazo adaptado = v11) |

La única variable es **añadir datos de recuperación**; mismo modelo base,
mismos hiperparámetros, mismo test.

## 3. Formato del ejemplo de recuperación

```
Usuario: <enunciado de la tarea>

Tu intento anterior falló con esta salida del test:
<salida real del test que falló>

Corrige la implementación y escribe el archivo de nuevo.

Asistente: <llamada de herramienta verificada del profesor>
```

**Limitación declarada:** el entrenamiento usa un turno (prompt→llamada), así
que el fallo se aplana en el mensaje de usuario; en inferencia el fallo aparece
como resultado de herramienta. El desajuste de formato puede reducir la
transferencia y se reportará, no se ocultará.

## 4. Resultado primario y regla de decisión (congelada)

Primario: Δ = éxito(v11) − éxito(v10) en L2 (96 pares), McNemar exacto, Wilson
95 % por brazo y bootstrap agrupado por familia (32 conglomerados).

Potencia: con n=96 y discordancia esperada q≈10 %, MDE ≈ **9,4 pp** al 80 %.

1. **«La recuperación aporta»**: Δ > 0, p < 0,05 y Δ ≥ 10 pp.
2. **«No concluyente»**: p ≥ 0,05, o 0 < Δ < 10 pp → se publica sin subir nota.
3. **«No aporta»**: Δ ≤ 0 → resultado negativo publicado; no se retira v10.
4. Si el profesor no logra corregir ningún fallo real, se declara **bloqueado**
   con la evidencia (n.º de fallos capturados y verificados) y no se entrena.

## 5. Qué NO se afirmará

- No se usa L1/L2 para generar recuperación (contaminación); se verifica que las
  familias del banco de recuperación son disjuntas de L2.
- Un resultado positivo no demuestra SWE ni generalización a otros dominios.
- No se declara que la recuperación sustituya a más datos o a un modelo mayor.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.
