# Cambios 2026-12-07 — Adición de Regla 17: Cambios basados en estudios científicos y referencias confiables

**Fecha:** 2026-12-07
**Operador:** kubuntu
**Regla aplicada:** Regla 10 (Documentación obligatoria de cambios)

---

## Resumen del cambio

Se agrega la **Regla 17** a `DOCUMENTACION_REGLAS.md` y se refleja en `AGENTS.md`, estableciendo que **todo cambio al proyecto LAI debe fundamentarse en estudios científicos, investigaciones revisadas por pares, documentación técnica oficial, benchmarks reproducibles, o referencias técnicas confiables y verificables**. Queda prohibido basar cambios en "conocimiento interno" de LLMs, intuiciones, tendencias de moda, o afirmaciones sin evidencia trazable.

---

## Antes (estado previo)

| Archivo | Estado |
|---------|--------|
| `DOCUMENTACION_REGLAS.md` | Contenía 16 reglas (Regla 0 a Regla 16). La última regla agregada fue Regla 16 el 2026-12-07 (validar que todo cambio sea una mejora real). |
| `AGENTS.md` | Sección "Key Rules" listaba 12 reglas (Regla 4 a Regla 16). |

**Observación:** No existía ninguna regla que exigiera explícitamente que los cambios técnicos se basaran en evidencia científica o referencias verificables, permitiendo potencialmente que decisiones se tomaran basadas en "conocimiento de LLM" o intuiciones sin validación.

---

## Después (estado posterior)

| Archivo | Cambio |
|---------|--------|
| `DOCUMENTACION_REGLAS.md` | **Agregada Regla 17** completa con 6 puntos detallados: (1) Evidencia obligatoria con citas, (2) Prohibición de afirmaciones sin referencia, (3) Reproducción local de métricas, (4) Trazabilidad en documentos de cambios y registros, (5) Excepción documentada para áreas sin literatura madura, (6) Alineación con Regla 0 (soberanía técnica). Actualizada tabla de estado de cumplimiento (fila 17). Actualizada sección "Control de cambios de reglas" (numeración 1–17). |
| `AGENTS.md` | **Agregada Regla 13** en sección "Key Rules" (Regla 17 del documento principal) con descripción concisa y referencia a `DOCUMENTACION_REGLAS.md`. |

---

## Archivos modificados

| Archivo | Cambio |
|---------|--------|
| `DOCUMENTACION_REGLAS.md` | + Regla 17 completa; + fila en tabla de estado; + actualización numeración en sección 5 |
| `AGENTS.md` | + entrada Regla 17 en "Key Rules" |

---

## Evidencia y justificación (Regla 17 aplicada a sí misma)

Este cambio **cumple con la propia Regla 17** que establece:

1. **Referencia a metarreglas externas:** La Regla 17 se alinea con las **P0/P1 rules de better-ai/thinker/better-project** ya operacionalizadas en el proyecto (Reglas 1–3 de `DOCUMENTACION_REGLAS.md`):
   - **P0.1** (better-ai): "Toda afirmación requiere evidencia verificable"
   - **P0.2** (better-ai): "No destruyas; toda acción debe ser reversible o tener rollback documentado"
   - **P1.3** (better-ai): "Verifica antes de confiar; audita dependencias y fuentes"
   - **P1.19** (better-project): "Trazabilidad REQ ↔ código obligatoria"
   - **thinker**: Disciplina de investigación: "verificar con evidencia, acotar el alcance"

2. **Precedente en el proyecto:** Las Reglas 11, 12, 13 ya exigen medición local, intervalos de Wilson, y registro inmutable de corridas SWE — todas formas de **evidencia empírica reproducible** en lugar de conocimiento opaco.

3. **Riesgo mitigado:** Sin esta regla, un agente (o humano) podría proponer cambios arquitectónicos citando "es conocimiento común que X modelo funciona mejor con Y cuantización" sin paper, sin benchmark local, sin registro — violando la soberanía técnica (Regla 0) y la honestidad (Regla 6).

4. **Coste de reversión:** Bajo. Es una regla documental; no cambia código, binarios, ni infraestructura. Si resultara contraproducente, se revierte editando los dos archivos markdown.

---

## Verificación

```bash
# Verificar que los archivos se editaron correctamente
grep -n "Regla 17" DOCUMENTACION_REGLAS.md
grep -n "Regla 17" AGENTS.md

# Verificar numeración actualizada
grep "numeración 1–17" DOCUMENTACION_REGLAS.md

# Verificar que no hay duplicados ni roturas
python3 scripts/check_metarules.py  # Debe pasar (106+ comprobaciones)
```

**Resultado esperado:** Ambos `grep` muestran la nueva regla; `check_metarules.py` pasa (la verificación de numeración 1–N ≥ 13 ya acepta 17).

---

## Commits relacionados

| Commit | Mensaje |
|--------|---------|
| *(pendiente)* | docs: add Regla 17 — cambios basados en estudios científicos y referencias confiables |

---

## Notas adicionales

- Esta regla **refuerza** la Regla 0 (soberanía): al exigir referencias verificables y medición local, se evita la dependencia de narrativas de marketing de proveedores cloud o de "conocimiento" opaco de modelos cerrados.
- La **excepción documentada** (punto 5) permite experimentación controlada en áreas novedosas (p. ej. prompting) siempre que se declare como hipótesis, se mida, y se publique el resultado — consistente con el método científico.
- La regla es **auto-aplicable**: su propia adición está justificada con referencias a metarreglas ya adoptadas (P0/P1 de better-ai, thinker, better-project) y precedentes internos (Reglas 11–13).