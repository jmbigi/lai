# Pre-registro — P2: feedback estructurado de tests tras reintento (2026-12-24)

**Reglas:** 12, 15, 17, 18, 21, 22, 24, 26, 28. **Categoría:** 14 (componente;
**la nota no cambia**). **Restricción:** mismo modelo local
`Qwen2.5-3B-Instruct` 4-bit, sin adaptador, sin modelos mayores ni cloud.

## 1. Contexto medido (todo local, mismas 20 tareas held-out)

- `single` con contexto compacto: **5/20** (25 %, Wilson [0,112; 0,469]).
- Adaptador de granularidad ampliado (175 filas): **8/20** (40 %, McNemar
  p=0,375; negativo y no adoptado como mejora de 14).
- `search` 4 candidatos × 2 rondas con feedback crudo (n=10, contexto completo):
  **1/10**, igual que 1 propuesta; el feedback mejoró el progreso parcial en una
  tarea pero no la resolución.
- Diagnóstico: la edición AST ya aplica 19/20; los fallos restantes son
  semánticos a **1–4 tests**. El feedback crudo de pytest (recorte de 1.200
  caracteres) no aísla el test que falla ni el esperado/obtenido.

## 2. Hipótesis

H1: un **reintento greedy** después de un fallo, con un resumen
**estructurado** del fallo de tests (nombre del test, línea de aserción y
esperado/obtenido), resuelve más tareas que `single` con el mismo modelo y
contexto.

H0: no mejora; el 3B no aprovecha el feedback estructurado en un reintento.

## 3. Diseño congelado

- Modelo y arnés: `Qwen2.5-3B-Instruct` 4-bit, sin adaptador, `max_new_tokens`
  400, contexto **compacto**, edición AST de la función objetivo.
- Tareas: las mismas 20 held-out (`heldout_s6b.jsonl` + `heldout_s6c.jsonl`).
- Secuencia por tarea (modo `retry --feedback structured`):
  1. Primera propuesta **greedy** idéntica a `single` (1 muestra, sin sampling).
     Si pasa tests, se detiene (misma resolución que `single`, sin regresión
     posible).
  2. Si falla, se ejecuta `pytest -q` y se construye un resumen estructurado
     determinista (hasta 3 casos): tests fallidos y, por caso, líneas `>` de
     aserción, líneas `E` de error/esperado/obtenido y archivo:línea; máximo
     ~1.100 caracteres.
  3. Segunda propuesta greedy sobre el mejor parche parcial con ese resumen
     estructurado como feedback; se evalúa con el oráculo real. Una sola
     ronda de reintento.
- Control pareado: `single` base compacto **5/20** (mismos archivos, mismo
  oráculo, mismo generador; `results/compact_base_s6b.json` y
  `compact_base_s6c.json`). La primera propuesta de este brazo es idéntica a
  `single`; las tareas ya resueltas por `single` no pueden perderse.
- Métrica primaria: pass@1 sobre 20 tareas; se reportan ganancias, regresiones,
  Wilson 95 %, McNemar exacto y por familia.
- Si se supera la puerta, control mecanístico: misma secuencia con feedback
  **crudo** (1 giro greedy extra, sin estructura) en las mismas 20 tareas, para
  separar el efecto de la estructura del efecto del reintento.

## 4. Criterio de decisión

- **Puerta de componente:** ≥3 tareas más que `single` (≥8/20) y 0 regresiones
  → se adopta como componente y se reporta; si además se hizo el control,
  atribuir la ganancia solo si supera al feedback crudo.
- **Negativo:** <3 tareas más (≤7/20); se publica y no se adopta.
- **La nota 14 sigue en 45** en cualquier caso: no hay SWE real n≥30,
  Δ≥10 pp, McNemar p<0,05 ni oráculo oculto íntegro.

## 5. Sesgos y límites declarados

- n=20 → PRELIMINAR (Regla 12); Wilson amplio y sin potencia para efectos
  pequeños.
- Un modelo, un seed, dos familias held-out; el oráculo es la suite pública del
  repositorio, no PASS_TO_PASS/FAIL_TO_PASS oculto de SWE-bench.
- El primero y el segundo intento comparten modelo; cualquier mejora no prueba
  capacidad SWE real.
- Si el resumen estructurado se trunca en fallos con 99 tests, se registra el
  recorte; no se ajusta el parser después de ver resultados.

## 6. Fuentes primarias de referencia

- FLAMES (Le-Cong, Le, Murray; ICSE 2026; arXiv:2410.16655): feedback de tests
  para guiar la búsqueda con modelos pequeños.
- PSearch (Hu, Shang, Sun, Zhang; ASE 2026; arXiv:2507.01827): reutilizar el
  mejor parche parcial como estado de la siguiente ronda.
- Ficha propia: `DOCS/INVESTIGACION_SWE_SLM_2026-12-24.md` y evidencia local
  `DOCS/MEDICION_SWE_BUSQUEDA_2026-12-24.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
