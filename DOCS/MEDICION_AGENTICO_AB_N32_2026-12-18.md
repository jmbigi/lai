# Medición: A/B agéntico n=32 base vs especialista v2 (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md` (con dos
enmiendas declaradas antes de la corrida principal).
**Reglas:** 0, 10, 12, 17, 18, 19, 21, 22, 24, 25, 26.
**Requisito:** REQ-060. **Categoría:** 13 (sigue en 45; ver §6).

---

## 1. Qué se ejecutó

| Elemento | Valor |
|---|---|
| Batería | `experiments/agentic_ab/tasks_v1.json` (32 tareas, SHA-256 `9612e0d259ee889cf7809bc6b8a657f8049318ad5f6e7b7a3ccadced08aaa123`) |
| Validez de la batería | `python3 scripts/validate_agentic_ab_tasks.py` → 32/32 pasan con solución de referencia y 32/32 fallan con el estado inicial (ningún test vacuo) |
| Brazos | base `qwen2.5-0.5b` (:18080) vs adaptado v2 (:18081, `--lora agentic_v2_f16.gguf`), mismo GGUF base y mismos flags salvo `--lora` |
| Binario | `lai_rust/target/release/lai` 2026-12-18 09:13 (parser CLI + pistas de recuperación), idéntico en ambos brazos |
| Config | `--profile atomic`, `--max-iterations 4`, ctx 8192, temp 0,2, `LAI_TOOL_CLASSIFIER=0`, `LAI_MEMORY_INJECT=0`, test oculto vía `LAI_TEST_CMD`, dir limpio por ensayo, timeout 180 s |
| Crudo | `experiments/agentic_ab/runs/ab-n32.json` y `runs/logs/20261218T132922Z/` |

Criterio primario: `rc==0` **y** «Aceptación de `auto`» **y** verificador
oculto en verde **y** artefacto presente. Una aceptación con artefacto
incorrecto se cuenta como falso positivo y no como éxito.

## 2. Resultado primario

| Brazo | Éxitos | Tasa | IC95 Wilson | Aceptadas | Falsos positivos | Media s/ensayo |
|---|---:|---:|---|---:|---:|---:|
| Base | **3/32** | 9,4 % | [3,2 – 24,2] % | 3 | 0 | 38,4 |
| Adaptado v2 | **3/32** | 9,4 % | [3,2 – 24,2] % | 3 | 0 | 19,3 |

- Discordantes: `base_only=2`, `adapted_only=2`; **McNemar exacto p=1,0**.
- Diferencia pareada 0,0 pp; IC95 aproximado de la diferencia **±12,3 pp**
  ([-12,3; +12,3]).
- **MDE:** con solo 4 pares discordantes el test exacto bilateral **no puede
  rechazar a α=0,05** (p mínimo = 2·0,5⁴ = 0,125). Con 6 discordancias solo se
  detectaría un reparto 6-0 (≈18,8 pp globales). El diseño **no tiene potencia
  para el margen pre-registrado de −10 pp**: el resultado es *inconcluso*, no
  un empate demostrado.
- Falsos positivos del gate: 0 en ambos brazos.

### Potencia calculada (herramienta nueva)

`scripts/paired_power.py` (con tests en `tests/test_paired_power.py`) calcula
el MDE exacto y el n necesario:

```
Diseño: n=32 pares, pi=0.125 -> ~4 discordancias esperadas
No hay MDE alcanzable con pi=0.125 y potencia 80%.
Con 4 discordancias el test exacto NO puede rechazar a alpha=0.05.
n* para MDE 10.0 pp = 51 pares; resolution ratio q = 0.63 (insuficiente)
```

Es decir: con la tasa de discordancia observada (4/32) el diseño **necesitaba
≈51 pares** para resolver 10 pp al 80 % de potencia; el n=32 elegido cubre
solo el 63 % de ese tamaño. El MDE real del diseño es **no alcanzable** con 4
discordancias.

Éxitos por tarea: base `a05, d24, d26`; adaptado `a01, b13, d24`. La única
tarea resuelta por ambos es `d24` (cambiar `origen.txt` de `viejo` a
`renovado`); las otras dos difieren (`base_only=2`, `adapted_only=2`).

### Eficiencia (secundaria)

- Tiempo medio por ensayo: base 38,4 s vs adaptado 19,3 s (≈2× más rápido).
- Tool calls totales: base 134 vs adaptado 107.
- Coste por éxito (wall-clock): base ≈60,7 s vs adaptado ≈16,1 s.
  Con n=3 éxitos por brazo esto es **indicativo**, no concluyente.

## 2b. Repetición con métricas leading (segunda corrida, 2026-12-18)

La primera corrida no registraba mutaciones válidas ni latencia por percentiles.
Se repitió el mismo diseño (mismo binario, batería y configuración) con el
arnés instrumentado: `experiments/agentic_ab/runs/ab-n32-metrics.json`.

| Brazo | Éxito | Wilson 95 % | Mutaciones válidas | Errores de herramienta | p50 / p95 | s por éxito |
|---|---:|---|---:|---:|---|---:|
| Base | **3/32** | [3,2 – 24,2] % | 16/76 (21,1 %) | 85 | 25,6 / 144,5 s | 473,4 |
| Adaptado v2 | **2/32** | [1,7 – 20,1] % | **24/51 (47,1 %)** | 79 | 24,6 / **28,8** s | 373,2 |

- Discordantes: `base_only=3`, `adapted_only=2`, **McNemar p=1,0** (5
  discordancias; tampoco hay potencia para rechazar).
- Coincide con la primera corrida en lo esencial: **sin diferencia de éxito**.
  Base resolvió `d24, d25, d26`; adaptado `a01, b13`.
- Diferencias de mecanismo, consistentes con el canario: el adaptado logra
  **más del doble** de tasa de mutación válida (47,1 % vs 21,1 %) y su p95 de
  latencia es **5× menor** (28,8 s vs 144,5 s), porque la base entra en bucles
  largos de reintento.
- Lectura: el adaptador **actúa** mejor y de forma más estable; no **resuelve**
  más. El cuello está entre la mutación válida y la tarea cerrada.
- Gate de preflight verificado en esta corrida:
  `✅ gate OK: mutaciones válidas base=4/16 adaptado=5/6`.

## 3. Ablación del andamiaje (Regla 26)

El pre-registro original comparaba solo adaptador vs base. A petición de la
revisión se añadió una **ablación del arnés**, ejecutada después y declarada
como análisis secundario: mismo modelo base, misma batería y configuración,
pero con el binario anterior (2026-12-18 08:48, sin las dos pistas de
recuperación «la ruta no existe → write_file» y «el directorio no es un
archivo»).

| Brazo | Éxitos | IC95 Wilson | Tareas resueltas |
|---|---:|---|---|
| Base + arnés actual | 3/32 | [3,2 – 24,2] % | `a05, d24, d26` |
| Base + arnés anterior | 2/32 | [1,7 – 20,1] % | `d25, d26` |

- Discordantes: `nuevo_solo=2` (`a05`, `d24`), `viejo_solo=1` (`d25`) →
  **McNemar exacto p=1,0**.
- Dirección: +1 tarea con el arnés nuevo, pero **sin potencia** (3
  discordancias). No se puede afirmar mejora del arnés con este n; se reporta
  como indicio, no como resultado.
- El piloto de viabilidad (0/12 con perfil/ventana equivocados) **no** es
  comparable con esta corrida: además de las pistas cambió la redacción de 6
  tareas y el perfil. No se usa como medición de mejora.

Lectura honesta: la corrección del arnés era necesaria para que la tarea
pudiera ejecutarse (antes el 100 % de los ensayos moría en `edit` idéntico o
`Context size exceeded`), pero **no basta** para cerrar tareas a 0,5B: 3/32
sigue siendo un techo bajo y el efecto medido no es distinguible del azar.

## 4. Qué falló y por qué (causas medidas)

- El modelo 0,5B falla sobre todo en **crear** archivos: intenta
  `read_file` del archivo inexistente y después `edit` con
  `old_string == new_string`, o usa el directorio del proyecto como `path`
  (`Is a directory`). Esas dos causas se corrigieron en el arnés para ambos
  brazos antes de la corrida principal.
- Con `--profile full` y ventana 8192 el esquema de 27 herramientas desborda
  el contexto (`Context size has been exceeded`) en 64/64 ensayos: se fijó
  `atomic` en la enmienda 2. Es un hallazgo de diseño para modelos 0,5B, no
  un simple flag: 1 638 tokens de herramientas + 2 048 de respuesta no caben
  en 8 192 con prompt y margen.
- El adaptador **no aumenta** los falsos positivos (0 vs 0), pero tampoco
  cierra tareas que la base no cierre.

## 5. Limitaciones (honestas)

- **Suelo:** 3/32 en ambos brazos deja poco margen para detectar diferencias;
  el experimento no puede falsar la hipótesis de superioridad ni demostrar
  no inferioridad con margen −10 pp. Se declara **inconcluso**.
- Una sola batería sintética de 32 tareas, un solo modelo (0,5B) y un solo
  benchmark (archivos Python/texto). No se extrapola.
- Las 24 trayectorias de entrenamiento no están completas en el repo (8
  documentadas); no puede garantizarse heldout puro frente a las 16 no
  documentadas. La batería evita los 8 casos conocidos.
- Sin split dev/test: la batería se congeló antes de la corrida principal,
  pero ya se había usado un piloto de viabilidad (6 tareas) para corregir el
  arnés. Se declara; no se presenta como test puro.
- Tokens no medidos por ensayo (el CLI no imprime un acumulado estable); solo
  latencia y tool calls.
- El olvido se referencia de la auditoría existente (n=5224, Deployable,
  +4,54 pp) que es de conocimiento general, **no agéntico**.

## 6. Decisión sobre la categoría 13

- No hay evidencia de superioridad (p=1,0) ni potencia para demostrar no
  inferioridad; el adaptador no se despliega por defecto (sigue opt-in con
  compuerta medida, como estaba).
- **La nota 13 permanece en 45.** La causa raíz ya no es solo «dominio ≠
  agéntico»: a 0,5B el arnés y el modelo tienen un techo conjunto muy bajo en
  tareas de creación/edición, y el A/B n=32 no resuelve diferencias menores
  de 18 pp.
- Siguiente mejora priorizada (Regla 26, no escalar de modelo):
  1. brazo **base + andamiaje** con revelación progresiva de herramientas y
     gramática GBNF, midiendo por separado validez sintáctica y corrección
     semántica (incluida la tasa «válido pero incorrecto»);
  2. batería **dev/test** separada y power analysis previo (MDE ≤ 10 pp) antes
     de gastar un n grande;
  3. suite de **olvido agéntico** held-out, no solo MMLU/C-Eval;
  4. oráculo como gate de primera clase (hash de tests, montaje read-only,
     mutation testing del propio oráculo).

## 7. Reproducir

```bash
python3 scripts/build_agentic_ab_tasks.py      # regenera y muestra el SHA-256
python3 scripts/validate_agentic_ab_tasks.py   # 32/32 referencia; 32/32 fallan sin solución
python3 scripts/agentic_ab.py \
  --json-out experiments/agentic_ab/runs/ab-n32.json \
  --logs-dir experiments/agentic_ab/runs/logs
```

Servidores: `llama-server` local con el GGUF base y, para el brazo adaptado,
`--lora /tmp/user/1000/opencode/adapter_gguf/agentic_v2_f16.gguf` (conversión
PEFT→GGUF documentada en `DOCS/MEDICION_DESBLOQUEO_LORA_SWE_2026-12-17.md`).

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
