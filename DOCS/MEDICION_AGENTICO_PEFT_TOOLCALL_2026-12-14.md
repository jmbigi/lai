# Medición: agéntico base vs adaptado PEFT tool-call (2026-12-14)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTICO_PEFT_2026-12-14.md`.
**Reglas:** 6, 12, 17, 18, 19 · REQ-013, REQ-048.

---

## 1. Qué se hizo

`lai auto` completo (perfil full, 3 iteraciones) contra dos
`llama-server --jinja -c 8192`: base 0.5B (`:18080`) vs base+adaptador
vía `--lora-adapter` (`:18081`). 6 tareas acotadas, directorio limpio
por tarea. Éxito = aceptación del gate **y** artefacto correcto.
Evidencia: `experiments/forgetting/runs/peft-toolcall-agentic-ab.log`.

## 2. Resultado

| Tarea | Base | Adaptado |
|---|---|---|
| t1 nota.txt «listo» | ✅ aceptada, artefacto ✅ | ✅ aceptada, artefacto ✅ |
| t2 saludo.txt «hola mundo» | ✅ aceptada, artefacto ✅ | ⚠️ aceptada, artefacto ❌ («hello world») |
| t3 suma.py | ❌ exit 1 | ⚠️ aceptada, artefacto ❌ |
| t4 datos.md «# Datos» | ⚠️ aceptada, artefacto ❌ (`print('Datos')`) | ⚠️ aceptada, artefacto ❌ |
| t5 contador.txt «42» | ✅ aceptada, artefacto ✅ | ✅ aceptada, artefacto ✅ |
| t6 eco.py | ✅ aceptada, artefacto ✅ | ⚠️ aceptada, artefacto ❌ |
| **Aceptadas+artefacto** | **4/6** | **2/6** |
| Tokens totales | 187 990 | 187 422 |

## 3. Veredicto: H1 FALSADA

El adaptado rinde **peor** que su base en el bucle agéntico completo
(2/6 vs 4/6) pese a ganar en clasificación de tools (F1 0,988) y no
olvidar (+5,34 pp). Crear el artefacto *incorrecto o vacío* con gate
complaciente en 4/6 corridas del adaptado es exactamente el fallo que
el pre-registro manda publicar: **ningún despliegue**.

Lectura honesta adicional: el gate de `auto` aceptó artefactos
incorrectos en ambos brazos en varias tareas (t4 base, t2/t3/t4/t6
adaptado). Eso es una debilidad del gate para tareas de contenido
exacto sin tests que lo verificarlo — queda registrado como deuda
de verificación, no se oculta tras el veredicto.

Además: `--lora-adapter` se pasó como flag de `auto`; el campo viaja al
servidor en el payload, pero el adaptador ya estaba cargado por flags
del servidor (`--lora`). La comparación sigue siendo válida (único
cambio = adaptador servido), pero el mecanismo de hot-swap por payload
**no** quedó ejercitado de forma aislada.

## 4. Decisión

- Cero cambios de despliegue: sin `measured:true`, sin routing, sin
  default nuevo. El registro `peft-toolcall-0.5b` permanece como
  especialista registrado con REQ-048 Deployable y dominio ganado,
  **no** como modelo agéntico desplegado.
- La especialización en formato ≠ capacidad agéntica: entrenar para
  emitir tool calls no enseña a cerrar tareas.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
