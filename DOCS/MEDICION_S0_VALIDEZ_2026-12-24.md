# Medición S0 — validez del oráculo SWE en la muestra n=30 (2026-12-24)

**Reglas:** 12, 15, 17, 18, 22, 24, 26.
**Categoría:** 14 (la nota **no** se modifica con esta medición).
**Run:** `s0-validity-full-20261224`.
**Pregunta:** ¿la muestra congelada de 30 instancias se puede usar para medir
capacidad SWE, o alguna instancia tiene un oráculo que no discrimina?

## 1. Método

`python3 swebench/validity_audit.py --run-id s0-validity-full-20261224 \
  --timeout 600 --network none`

Por instancia se comprueba:

- el parche **gold** resuelve en dos ejecuciones independientes;
- un parche **no-op** no resuelve y deja los `FAIL_TO_PASS` sin éxito;
- el parche gold y el `test_patch` no tocan los mismos archivos;
- la muestra congelada coincide con su SHA-256;
- la imagen Docker queda identificada por ID/digest.

La auditoría no mide la capacidad del agente. Informe completo:
`swebench/data/validity/s0-validity-full-20261224/report.{json,md}`.

## 2. Resultado

- SHA-256 de instancias: `9777d5c17639903b4bab5bb239524793ea23bd601d0ef48239863b56d92ec228` (OK).
- Instancias auditadas: **30**.
- Válidas: **29**.
- Inválidas: **1** (`django__django-10097`).
- Duración total: **2080,6 s** (la instancia inválida consumió 911,6 s).
- Veredicto global: **NO VÁLIDA** para usar las 30 como muestra confirmatoria.

### 2.1 Detalle de la instancia inválida

`django__django-10097` falla tres comprobaciones:

| Comprobación | Resultado |
|---|---|
| Gold resuelve | **No** (431/438 `FAIL_TO_PASS` en verde; 7 en error) |
| Gold repetible | **No** |
| No-op no resuelve | **No**: el no-op también deja 431/438 `FAIL_TO_PASS` en verde |
| Patch/test disjuntos | Sí |
| Muestra congelada | Sí |

Los 7 errores son de `auth_tests.test_templates.AuthTemplateTests`
(`TemplateDoesNotExist: registration/password_change_done.html`) y ocurren
tanto con gold como con no-op. El parche gold sí cambia 6 pruebas
`test_URLValidator_raises_error_352..357` de `FAILED` a `PASSED`, pero esas
pruebas **no están en la lista `FAIL_TO_PASS`** de la instancia. Por tanto, ni
siquiera el parche correcto puede resolverla con el oráculo oficial descargado.

## 3. Consecuencia y enmienda de muestra

La muestra primaria para la comparación pareada se redefine a las **29
instancias S0-válidas**; `django__django-10097` se excluye de ambos brazos y se
reporta aparte. La regla de exclusión se basa **solo** en la auditoría S0, no
en el resultado del modelo.

- Las predicciones del baseline se estaban generando en paralelo cuando se
  conoció este resultado, pero **no se inspeccionó ninguna evaluación de
  resolución** antes de fijar esta enmienda.
- La muestra completa de 30 se conserva como artefacto secundario; el análisis
  primario usa 29.
- La puerta estadística no cambia en términos de pares discordantes: a n=29,
  McNemar exacto bilateral con `b=6, c=0` da p=0,03125; se sigue exigiendo
  **≥6 ganancias netas y 0 regresiones** para p<0,05.
- Si el baseline resuelve 0/29, se publica la cota superior de regla del tres
  (≈3/29) y se declara el límite de factibilidad; no se inventa una mejora.

## 4. Límites

- S0 verifica integridad, repetibilidad, no-op y separación patch/test; no
  demuestra ausencia de falsos positivos semánticos.
- Una sola ejecución por condición (gold sí se repite dos veces), un host y
  las imágenes del dataset oficial.
- La instancia inválida no se repara con un subconjunto de tests elegido a
  mano: eso sería cambiar el oráculo después de ver los resultados.

## 5. Estado

- Baseline n=30: en ejecución; se analizará sobre las 29 válidas.
- Intervención: no iniciada; requiere baseline válido y señal previa.
- **Categoría 14: 45/100, sin cambio.**

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
