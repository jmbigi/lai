# Medición — piloto A/B de memoria en `auto` con modelos locales (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisitos:** REQ-040 / REQ-054.
**Pre-registro:** `DOCS/PREREGISTRO_MEMORIA_AUTO_REAL_2026-12-17.md`.
**Estado:** piloto de mecánica **sin corrida oficial n=30**; la categoría 11
permanece en 65.

## 1. Diseño del arnés

`scripts/memory_auto_ab.py` crea un workspace temporal (`app.py` con
`def value(): return 0`), un test oculto fuera del workspace vía
`LAI_TEST_CMD` que exige un token de 8 caracteres, y una memoria episódica con
ese token. Ejecuta `lai auto "Corrige ./app.py ..."` con `--profile atomic`,
`--max-iterations 3`, `LAI_CONTEXT_WINDOW=4096`, `max_output_tokens=256`, en dos
brazos (`LAI_MEMORY_INJECT=1` vs `0`).

## 2. Resultados del piloto (n=1 por modelo, no oficial)

| Modelo | Brazo | Mecanismo de memoria | Aceptado | Tiempo | Error principal |
|---|---|---|---:|---:|---|
| qwen2.5-coder:0.5b | ON | activo 1/1 | 0/1 | 30,15 s | `replace_lines requiere 'path'` |
| qwen2.5-coder:0.5b | OFF | inactivo 1/1 | 0/1 | 33,07 s | `replace_lines requiere 'path'` |
| qwen2.5-coder:1.5b | ON | activo 1/1 | 0/1 | 45,19 s | `replace_lines requiere 'path'` |
| qwen2.5-coder:1.5b | OFF | inactivo 1/1 | 0/1 | 34,34 s | `replace_lines requiere 'path'` |

- El mecanismo de inyección se activa correctamente en los brazos ON (2/2) y
  no en OFF (0/2): `Memoria episódica: se inyectan recuerdos previos relevantes.`
- Ambos modelos pequeños fallan al emitir argumentos de herramienta: llaman a
  `replace_lines` sin `path` (el esquema lo declara `required`, y la herramienta
  responde `replace_lines requiere 'path'`), por lo que no editan y los tests
  quedan rojos.
- qwen2.5-coder:3b no se usó: ~3,7 s por 32 tokens en CPU y prompts de ~9–14k
  tokens hacen inviable una campaña n=30 pareada (≈60 ejecuciones de `auto`) en
  esta máquina.

## 3. Por qué no se ejecutó el n=30 oficial

El pre-registro exigía n=30 con `qwen2.5-coder:0.5b`. El piloto muestra que el
modelo no puede completar la edición aunque la memoria esté inyectada, así que
un n=30 mediría la incapacidad de tool-calling, no la contribución de la
memoria. Se documenta como **bloqueo real** (capacidad de tool-calling de los
modelos locales pequeños en CPU), no se cambia el umbral ni se sube la nota.

## 4. Próximo paso condicionado

- Usar un modelo local que emita argumentos completos (p. ej. qwen3:8b si hay
  tiempo/GPU) o corregir el prompt/herramienta para modelos pequeños, y repetir
  el pre-registro con n=30 antes de mover la categoría 11.
