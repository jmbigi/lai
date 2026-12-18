# Medición: guarda de "nombre de herramienta como ruta" (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTIC_TOOLNAME_GUARD_2026-12-18.md`.
**Reglas:** 12, 18, 21, 22, 24, 26. **REQ-060.**
**Crudo:** `experiments/agentic_ab/runs/paired-toolguard-n32.json`.

---

## 1. Diagnóstico que motivó el cambio

De los 58 ensayos fallidos del A/B pareado (`paired-repair-n32`), **20 (34,5 %)**
usaban el nombre de una herramienta como ruta de archivo (`todo`, `todo.md`,
`time.py`). Ejemplo textual:

```
→ read_file ({"path":"todo"})
✗ Error: read_file .../todo: No such file or directory (os error 2)
→ edit ({"old_string":"todo","new_string":"3","path":"todo"})
```

## 2. Cambio implementado

`tool_name_as_path_hint` + `tool_name_path` en `commands.rs`: si el error es de
ruta inexistente y el basename coincide con un nombre de herramienta conocido
(`todo`, `read_file`, `edit`, `write_file`, …), se responde con:

- «eso es el NOMBRE DE UNA HERRAMIENTA, no un archivo»,
- lista de los archivos reales del workspace (solo los que existen),
- instrucción de usar la ruta que pide la tarea o `write_file` para crear.

Test `tool_name_as_path_detects_tool_confusion` (incluye que `time.py` **no**
dispara la guarda: es una traducción del nombre, otra clase de fallo).

## 3. Resultado del A/B pareado intra-corrida (n=32)

Mismo servidor y modelo, dos ensayos por tarea, orden alternado, única
diferencia `LAI_TOOL_NAME_GUARD`.

| Brazo | Éxito | Mutaciones válidas | Errores | s por éxito |
|---|---:|---|---:|---:|
| Control (`=0`) | **3/32** | 27/54 (50,0 %) | 73 | 96,7 |
| Tratamiento (`=1`) | **2/32** | 27/56 (48,2 %) | 76 | 144,9 |

- `base_only=1`, `adapted_only=0`: **McNemar p=1,0**.
- La guarda **no mejora** el éxito ni las mutaciones válidas; el coste por
  éxito empeora (96,7 → 144,9 s) aunque con 2-3 éxitos es ruido.
- La pista se añade al feedback del modelo (no se imprime en stdout), por lo
  que no se puede contar su activación desde los logs; se declara.

## 4. Veredicto

| Hipótesis | Resultado |
|---|---|
| H-G1: más tareas resueltas | **Falsada** (3 vs 2, 1 discordancia) |
| H-G2: sin más falsos positivos | Se cumple (0 en ambos) |
| H-G3: coste no empeora | No concluyente |

**Decisión:** la guarda queda **apagada por defecto** (`LAI_TOOL_NAME_GUARD=1`
para opt-in). Se conserva el código y el test porque documenta una clase de
fallo real y es reutilizable, pero sin evidencia no se cambia el comportamiento
por defecto (Regla 24).

**Nota 13 permanece en 45.**

## 5. Lo que este resultado sí enseña

- El fallo «herramienta como ruta» **no era la causa del éxito**: aunque se
  detecte y se explique, el 0,5B sigue sin cerrar tareas. El cuello está en la
  **corrección semántica** (escribir el contenido correcto), no en el nombre
  del archivo.
- Sumado a los resultados anteriores (presupuesto, extracto, canario), hay tres
  palancas de arnés descartadas con medición. La siguiente debe atacar la
  corrección: p. ej. **reparación determinista** que aplique el valor que el
  propio test declara (sin leer el oráculo oculto), o una **escalada local
  medida** a un modelo mayor.

## 6. Límites

- n=32, un modelo, un set; 1 discordancia ⇒ sin potencia.
- La guarda solo actúa tras un error; no previene el primer intento.
- No se probó el canario en esta corrida.

## 7. Reproducir

```bash
python3 scripts/agentic_ab.py --pair-order alternate \
  --base-url-base http://127.0.0.1:18081/v1 --model-base adapted-0.5b \
  --base-url-adapted http://127.0.0.1:18081/v1 --model-adapted adapted-0.5b \
  --base-env LAI_TOOL_NAME_GUARD=0 --adapted-env LAI_TOOL_NAME_GUARD=1 \
  --preflight 4 \
  --json-out experiments/agentic_ab/runs/paired-toolguard-n32.json \
  --logs-dir experiments/agentic_ab/runs/logs-paired-toolguard
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
