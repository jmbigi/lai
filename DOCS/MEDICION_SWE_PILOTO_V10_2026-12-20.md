# Piloto SWE-bench de v10 en el arnés real (2026-12-20)

**Reglas:** 0, 12, 13, 15, 24. **Categoría 14.** **REQ-013.**
**Crudos:** `swebench/data/predictions/v10-0.5b.jsonl`,
`swebench/data/evaluation/piloto-v10-20261220/report.json`,
`swebench/data/registry.jsonl` (fila `piloto-v10-20261220`).

---

## 1. Qué se hizo

Primer intento de conectar la especialización (v10, 0,5B, LoRA) con **SWE-bench
Verified** de verdad, no con bancos sintéticos. 5 instancias del piloto oficial
(django, pytest, scikit-learn, sphinx, sympy), imágenes Docker ya presentes,
`--network host` para que el contenedor alcance `127.0.0.1:18082`, 8 iteraciones
`lai auto` por instancia, binario `swebench/bin/lai` recompilado hoy en
`ubuntu:22.04`.

## 2. Resultado real

| Instancia | Estado | Parche |
|---|---|---|
| django__django-12209 | empty_patch | 0 B |
| pytest-dev__pytest-5809 | empty_patch | 0 B |
| scikit-learn__scikit-learn-14141 | empty_patch | 0 B |
| sphinx-doc__sphinx-8595 | empty_patch | 0 B |
| sympy__sympy-20916 | empty_patch | 0 B |

**0/5 resueltas · 0/5 con parche** · 0 errores de infraestructura.
Wilson 95 % (Regla 12): **0 % [0,0 % – 43,4 %]**, condición **PRELIMINAR**
(n=5 < 30). Se publica como **cota superior**, no como 0 %.

## 3. Por qué falla (mecanismo observado, no inferido)

El log del agente (`swebench/data/logs/v10-0.5b/django__django-12209.log`)
muestra el patrón en las 5: el modelo produce **análisis en prosa** (BUG /
FILES / ROOT_CAUSE / FIX_APPROACH) y **no emite ninguna llamada de herramienta
de escritura**. El arnés cierra con:

```
⛔ `auto` NO puede declararse exitoso:
   - no se realizó ninguna edición
   - los tests no pasaron o no se ejecutaron
```

No es un fallo de infraestructura (`rc=0`, sin timeouts, imágenes OK): es el
límite conocido de un 0,5B para **localizar y editar** en repositorios reales de
miles de ficheros. Los bancos L1/L2 miden operaciones simples de un fichero;
SWE exige planificación sobre un repo grande, y ahí la transferencia no llega.

## 4. Qué significa para la nota 14

**No cambia (45).** Este piloto no aporta puntuación: confirma con evidencia
propia que resolver SWE Verified sigue fuera del alcance del 0,5B. Registrado
como resultado negativo honesto, no oculto.

## 5. Consecuencia para la nota 13

Refuerza la lectura de la documentación v10: el efecto de +10,9 pp es real **en
el banco sintético de una operación**, no una capacidad SWE. La nota 13 (60) no
se toca.

## 6. Siguiente paso si se quiere mover la 14

No subir la nota por este piloto. Para moverla haría falta: (a) un modelo mayor
local (7B/14B) con presupuesto de contexto suficiente, (b) un andamiaje de
localización más fuerte (`lai locate` ya existe) y (c) una muestra ≥ 30 con
Wilson. Nada de eso está hecho; se declara.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.
