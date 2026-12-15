# Pre-registro: memoria episódica en el bucle de auto (2026-12-14)

**Regla 18.** Antes de implementar. **Reglas:** 6, 12, 14, 16, 17, 18 · REQ-040.

**Autor:** agente. **Revisión humana:** pendiente.

## 1. Diagnóstico (medido en código)

`MemoryStore` (4 tiers, SQLite, invalidación por hash) existe y su CLI
funciona, pero `persist_session` solo escribe `.lai/sessions/*.json` y
`cmd_auto` nunca consulta ni escribe memoria. Cada corrida empieza de
cero: no recuerda fallos ni soluciones de tareas previas en el mismo
proyecto. `ROADMAP_STATUS_TABLE.md` Tema 15 lo marca como «integración
parcial» pendiente.

## 2. Hipótesis y predicciones

**H1 (utilidad):** inyectar en el prompt de `auto` hasta K recuerdos
episódicos relevantes (búsqueda por texto de la tarea sobre sesiones
previas del mismo proyecto) aumenta la aceptación con artefacto correcto
en tareas repetidas del mismo tipo sin aumentar tokens >10 % de media.

| Métrica (n≥6 tareas, misma batería) | Predicción | Falsación |
|---|---|---|
| Aceptación+artefacto con memoria | ≥ sin memoria | < sin memoria |
| Tokens de prompt medios | ≤ +10 % | > +25 % |
| Recuerdos recuperados inyectados | >0 en tarea repetida | 0 siempre (mecanismo apagado) |

n=6 PRELIMINAR (Regla 12). Con H1 falsada se revierte la inyección y se
documenta; el registro de sesiones en memoria se conserva (es trazabilidad).

## 3. Protocolo

- Al terminar `auto`: escribir en MemoryStore una entrada Episodic por
  sesión (resumen: tarea, resultado aceptado/rechazado, archivos
  tocados, error final si lo hubo), con `task_id` y hash del adaptador
  activo si lo hay.
- Al empezar: `search(task, Episodic, k=3)` e inyectar en el system
  prompt como bloque delimitado `<memoria_previa>` (contenido no
  confiable: solo datos, nunca órdenes) con su fuente.
- Invalidación: entradas con `tool_definition_hash` distinto al actual
  del registro de herramientas no se inyectan.
- Opt-out `LAI_MEMORY_INJECT=0`.
- Medición: misma batería de 6 tareas, dos corridas (primera sin
  memoria, segunda con la memoria de la primera) en el mismo cwd.

## 4. Referencias

- REQ-040 (`.docs/requirements/REQ-040-memory.md`), Tema 15 del roadmap.
- Shinn et al. (2023) *Reflexion*, arXiv:2303.11366: memoria episódica
  verbal de intentos mejora el siguiente intento en la misma tarea.
- Regla 0: SQLite local, sin servicios externos.

## 5. Resultado (tras medir, 2026-12-14)

- **Mecanismo verificado:** la corrida 2 recuperó e inyectó el recuerdo
  de la corrida 1 («Memoria episódica: se inyectan recuerdos previos
  relevantes»), +666 tokens de prompt (+1,5 %) sobre 43 016.
- **Aceptación idéntica (0/0)**: con qwen2.5:1.5b las tareas acotadas no
  se aceptaron en ninguna corrida; la memoria no cambia eso a n=1 par.
  H1 de aceptación **no demostrada** (ni falsada con n=1): se publica
  tal cual, sin afirmar mejora.
- **Bug corregido durante la medición:** la entrada episódica guardaba
  «aceptada» aunque el gate rechazara; ahora guarda el veredicto real y
  sus motivos en ambas ramas (antes de salir en rechazo). Verificado en
  vivo: «resultado: no aceptada | motivos: no se realizó ninguna edición».
