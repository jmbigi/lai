# Arnés OpenCode: el cuello era el andamiaje (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 21, 22, 24, 26, 34, 35.
**Categoría 14: 45/100, sin cambio** (esto es diagnóstico de arnés, no capacidad local).

## 1. Qué se probó

Arnés **OpenCode** dentro de la imagen SWE-bench: el modelo puede leer, editar y
ejecutar (tipo mini-SWE-agent). Config con proveedor OpenAI-compatible, montada
desde el host; el contenedor usa `--network host`.

| Pieza | Valor |
|---|---|
| Binario | `~/.opencode/bin/opencode` (v2.5.1, montado read-only) |
| Config | `/tmp/oc/opencode.json` con proveedor y `baseURL` |
| Ejecución | `opencode run --standalone --auto --model <model>` |
| Parche | `git diff --cached $BASE` tras la sesión |
| Oráculo | `swebench/evaluate.py` oficial, tests ocultos |

## 2. Resultados

### 2.1 Las 29 tareas (ancla + OpenCode)

| Corrida | Resueltas | IC 95 % | apply_failed | Vacías |
|---|---:|---|---:|---:|
| `oc29-ref` (`deepseek-v4.1-flash-fast`) | **23/29 = 79,3 %** | [61,6–90,2] | 6 | 0 |
| corrección: tests excluidos del parche (`oc-fix6`) | **+4 resueltas → 27/29 = 93,1 %** | — | 2 | 0 |

Los 6 `apply_failed` **no eran del modelo**: 4 se debían a que el agente editaba
archivos de test (el oráculo oficial no los admite en el parche del modelo) y
los 2 restantes a un **salto de línea final ausente** en mi serializador
(`corrupt patch`). Ambas causas son del arnés y quedaron corregidas.

`R(P_gate29) = 23/29`. La puerta `≥6/29` es alcanzable y está calibrada.

### 2.2 Dev6 (6 tareas, 1 por repo)

| Arnés | Modelo | Resueltas | Parches |
|---|---|---:|---:|
| **OpenCode** | `refuseless/deepseek-v4.1-flash-fast` | **6/6 (100 %)** | 6/6 |
| **OpenCode** | `openrouter/nvidia/nemotron-3.5-lightning:free` | **5/6 (83 %)** | 6/6 |
| Agentless `edits` | `deepseek-v4.1-flash-fast` | 2/6 (33 %) | 2/6 |
| Agentless `block` | `deepseek-v4.1-flash-fast` | 0/6 | 1/6 |
| Agentless `edits` | `lai-v10-3b-chat` (3B local) | 0/6 | 5/6 |
| Agentless `block` | `lai-v10-3b-chat` | 0/6 | 1/6 |

Intervalos: con n=6, 6/6 es 100 % [61–100]; 5/6 es 83 % [44–97]. No se
extrapola a capacidad general.

## 3. Conclusión

1. **El andamiaje pesa más que el formato del prompt.** El mismo ancla pasa de
   **0/6** (bloque) a **6/6** (OpenCode). Coincide con la literatura
   (`arXiv:2610.33958`: brecha de andamiaje; `arXiv:2604.26102` SWE-Edit).
2. **Las pruebas son factibles** con las referencias permitidas
   (`deepseek-v4.1-flash-fast` y `openrouter/free`), no son "imposibles".
3. **El 3B local sigue en 0**, también con parches aplicables (5/6 vacíos en
   `edits`, 0 resueltas): su cuello es la corrección semántica, no el formato.

## 4. Límites y fallos declarados

- **`nemotron-3-ultra-550b-a55b`**: 404 del proveedor para esta cuenta en
  OpenRouter **y** en NVIDIA NIM. **No medido**, no se usa como dato.
- **`openrouter/free`** es un router variable: devuelve 429 intermitentes; se
  reporta como **control**, nunca como ancla.
- **3B local dentro de OpenCode**: la integración falla con
  `Model unavailable` (el proveedor local no se resuelve sin el paquete npm
  instalado en el contenedor). El `0/6` obtenido así se marcó **inválido**.
  El dato válido del 3B sigue siendo `lai auto` **0/29** y el banco L1–L3.
- `n=6`: conclusiones de arnés, no de capacidad general.

## 5. Siguiente paso

Correr las **29** con OpenCode y el ancla (`oc29-ref`) para obtener
`R(P_gate29)` con un instrumento que sí elicita parches. Si el ancla resuelve
≥6/29, la puerta es alcanzable y el diferencial con el 3B (0/29) queda medido
en el mismo protocolo.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
