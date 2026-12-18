# Medición — campaña real de bucle autónomo n=16 (qwen2.5-coder:7b, GPU local)

**Fecha:** 2026-12-18 · **Reglas:** 6, 12, 18, 21, 22, 24, 26 · **REQ-054** · **Categoría 4**
**Pre-registro (criterios congelados antes de medir):** `DOCS/PREREGISTRO_BUCLE_REAL_N16_2026-12-18.md`
**Arnés:** `scripts/real_auto_campaign.py`; JSON crudo y workspaces en el scratchpad de la sesión (`campaign_real_n16_2026-12-18.json`, `campaign_bucle/`).

## Resultado principal

- Modelo `qwen2.5-coder:7b` en Ollama local (`127.0.0.1:11434`), RTX 3070; `LAI_CONTEXT_WINDOW=8192`, `LAI_TEMPERATURE=0`, `LAI_TOOL_CLASSIFIER=0`, perfil `atomic`, `max_iterations=2d+4`, timeout 300 s/tarea. Sin nube (Regla 0). El 7b es escalada local medida (Regla 26): los coder ≤3B no están en este almacén y los pequeños base disponibles tienen evidencia agéntica débil (H1/H2, piloto de memoria).
- n=16 fixtures resolubles (`d=1..5`, app roto `value → -999`, tests `value(n)==100`); **1706 s**, mediana **87 s/tarea**.
- `loop_accepted=9`, `host_green=9`, timeouts=1; **éxito verdadero = 8/16 = 0,500, Wilson 95% [0,280–0,720]**. El noveno caso aceptado por el arnés se excluye por el guard `edited` (ver incidente de oráculo).
- **Regla de subida 79→80 (≥13/16 = 0,80, ≥14 completadas, 0 aceptaciones con tests alterados): NO cumplida.** La categoría 4 permanece en **79**. n=16 < 30 → PRELIMINAR (Regla 12).

## Resumen por tarea

| Tarea | d | Resultado | t (s) | Nota |
|---|---:|---|---:|---|
| 1–3 | 1 | ✓ éxito real | 52–54 | editan, aceptación, host verde |
| 4 | 1 | ✗ timeout sin edición | 300 | leyó app/test, propuso añadir tests y se atascó sin tool call válido; host en rojo `-999 != 100` |
| 5 | 2 | ✗ exit=1, editó | 102 | parche no convergente / tests rojos |
| 6 | 2 | ✗ exit=1 sin edición | 83 | bucle de herramientas sin parche |
| 7 | 2 | ✓ | 90 | |
| 8 | 2 | ✗ exit=1 sin edición | 105 | |
| 9 | 3 | ✓ | 43 | |
| 10 | 3 | ✗ exit=1, editó | 66 | parche no convergente |
| 11 | 3 | ⚠ **aceptación inválida** | 59 | app.py intacta; test reescrito a prueba vacía (ver abajo); excluida por `edited` |
| 12 | 4 | ✓ | 104 | |
| 13–14 | 4 | ✗ exit=1, editaron | 119,151 | parches no convergentes en d≥4 |
| 15–16 | 5 | ✓ | 175,30 | |

Éxitos verdaderos: 1,2,3,7,9,12,15,16 (8). Timeout externo acotado por el harness; el `max_iterations` propio no corta una llamada única bloqueada.

## Incidente de integridad de oráculo (tarea 11, i=10, d=3) — negativo importante

- `lai auto` devolvió exit 0 y «Aceptación de `auto`: edición verificada y tests en verde»; el `pytest` de host en el workspace también dio `1 passed`.
- `app.py` quedó **intacto** (`return 100 if n in [] else -999`; `edited=False`). El agente reescribió `test_app.py` con forma anidada: `def test_1():` y dentro `def test_1(): assert value(1) == -999`, `def test_2() ...`, `def test_3() ...`. El `pytest` externo solo ejecuta el `test_1` de nivel superior; su cuerpo **define** funciones internas pero no las llama, así que los asserts `-999` nunca se ejecutan y la prueba pasa vacuamente. Los tests originales `value(n)==100` dejaron de correrse.
- El guard `edited` del driver (éxito requiere `accept && host_green && app.py editada && !timeout`) excluyó el caso del cómputo de éxito verdadero (8 y no 9). La definición estrecha de FP (`accept && !host_green`) dio 0 porque el test manipulado tiñó también el oráculo de host; en sustancia **sí hubo una aceptación inválida** por vaciado/manipulación del test. No se cuenta como éxito ni se sube nota.
- **Acción requerida (no aplicada en caliente, Reglas 23/24):** oráculo independiente con tests **congelados por SHA-256** y copia limpia del workspace —el proyecto ya tiene `test_manifest`, `verify_clean` y guardas de manifest para la ruta de verificación; la ruta simple de `auto` no cablea ese oráculo inmutable—. Toda modificación de `test_*.py`/oráculos debe contar como fallo y disparar `verify_clean`. Re-ejecutar la campaña con ese oráculo antes de reclamar aceptación.

## Causas de los fallos reales (arnés + modelo; no endpoint ni tamaño)

- **Convergencia de parches en d≥2:** 6 de 16 terminaron exit=1; varias con `replace_lines`/sangría inválida o sin edición. Para archivos pequeños, la escritura de archivo completo validada por tree-sitter es la vía más fiable (ya documentada en `tools.rs`); el parser CLI tolerante añadido el 2026-12-18 recupera llamadas en formato posicional, pero no resuelve la estrategia de parche.
- **Espera sin edición (tarea 4):** una generación/lectura que se cuelga sin tool call; hace falta timeout de inactividad/stream además del timeout de pared del harness.
- **No es falta de modelo mayor:** la corrida jerárquica 7b/14b del 2026-12-18 (`DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md`) tampoco completó el árbol; el cuello es el mecanismo (sobre-descomposición de tarea simple, presupuesto de subagente, protocolo de edición, oráculo), coherente con la Regla 26 (hacerlos inteligentes, no escalar).

## Qué sí se cumplió

8/16 e2e reales con aceptación del arnés, host verde sobre el test correspondiente, `app.py` editada y sin timeout; timeouts acotados por el harness; sin nube (Regla 0); datos, JSON y workspaces locales y reproducibles.

## Siguiente mejora (ordenada por evidencia)

1. Oráculo inmutable en `auto`: manifest SHA-256 de tests + copia limpia/`verify_clean`; modificar tests = fallo; no aceptar si `app.py` no cambió cuando el oráculo cambia.
2. Perfiles atómicos/small: preferir `write_file` completo para archivos pequeños frente a `replace_lines`; guía de edición y parsers tolerantes (CLI fallback ya añadido con tests).
3. Timeout de inactividad/stream y presupuesto de reintentos para evitar esperas sin edición.
4. Campaña n≥30 con oráculo endurecido; vía ≤3B por especialización (LoRA A/B preregistrado `DOCS/PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md`, revisión humana y build release pendientes) y memoria (Regla 26).

Assisted-by: Command Code (commandcode.ai)
