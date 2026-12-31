# Medición — baseline SWE real ≤3B n=30 (2026-12-24)

**Reglas:** 12, 13, 15, 17, 18, 22, 24, 26.
**Categoría:** 14 (la nota **no** sube con esta medición).
**Run:** `baseline-n30-v3-20261224T133850Z`.
**Pregunta:** con el arnés corregido, sin pistas del oráculo, ¿cuántas de las
30 tareas reales resuelve `lai auto` con `lai-v10-3b-chat`?

## 1. Protocolo

- Modelo: `lai-v10-3b-chat:latest` (Qwen2.5-3B + QLoRA v10, 4-bit, local).
- Binario: `/home/kubuntu/models/lai_swe_bin/lai`, SHA-256
  `9f43db47c4bbbf46128eda8b7269acabf6d0b7b85babbc92fb396e51d5306de0`.
- `--no-oracle-hints`; sin `FAIL_TO_PASS`/`PASS_TO_PASS` en prompt ni en
  `LAI_TEST_CMD`; `--max-iterations 5`; `--timeout 600`; perfil `full`;
  `LAI_AUTO_TESTS=0`; `LAI_SWEBENCH_INSTALL_BWRAP=0`.
- Muestra congelada de 30 instancias (5 repos × 6); evaluación con el script
  oficial del dataset, contenedor con red `none`.
- S0: 29/30 válidas. `django__django-10097` inválida y excluida del análisis
  primario (`DOCS/MEDICION_S0_VALIDEZ_2026-12-24.md`).

## 2. Resultado

| Métrica | 30 intentos | 29 S0-válidas |
|---|---:|---:|
| Intentos | 30 | 29 |
| Parches no vacíos | 19 | 18 |
| Parches vacíos | 11 | 11 |
| Errores de infraestructura | 0 | 0 |
| Evaluadas | 19 | 18 |
| **Resueltas** | **0** | **0** |
| Tasa extremo a extremo | 0/30 = 0 % | 0/29 = 0 % |
| Cota superior 95 % (regla del tres) | ≈3/30 = 10,0 % | **≈3/29 = 10,3 %** |
| Wilson 95 % | [0 – 11,4 %] | **[0 – 11,7 %]** |

La instancia inválida se conserva en el reporte de 30 pero no se cuenta como
resuelta ni en el denominador primario.

## 3. Diagnóstico de los 18 parches válidos

- **Todos** fallan al menos un `FAIL_TO_PASS`: 0/18 resueltas; 24 fallos F2P
  acumulados.
- **9/18** tocan el mismo archivo que el parche gold; **9/18** apuntan a otro
  archivo. La localización es un cuello parcial, no el único.
- **11/18** fallan algún F2P sin romper ningún `P2P`; **7/18** rompen además
  algún `PASS_TO_PASS` (regresiones).
- Varios parches son sintácticamente aplicables y tocan el archivo correcto,
  pero no corrigen la causa: el fallo es **semántico**, no de formato.
- Parches vacíos (11): `explored_without_edit` 6, `finished_without_edit` 3,
  `tool_edit_not_found` 2. Son fallos del agente/herramienta, no del oráculo;
  se reportan separados y no se convierten en 0 % de capacidad.
- `django__django-10097` se excluye: su F2P está contaminado (el no-op deja
  431/438 en verde) y el gold no resuelve.

## 4. Decisión

El baseline válido es **0/29**, dentro de la predicción pre-registrada de
0–2/30. No hay señal de capacidad que permita planificar una intervención
pareada con posibilidad realista de alcanzar la puerta (≥6 ganancias netas y 0
regresiones). Por tanto:

- **No se inicia la intervención** ni se encadena otra fase sin una base con
  señal.
- Se publica la cota superior: con 0/29, el límite observado es ≈10,3 %
  (regla del tres) y Wilson 95 % [0–11,7 %].
- **La categoría 14 sigue en 45/100.** Un resultado 0 no prueba ausencia
  absoluta de capacidad; sí muestra que este modelo/arnés no resuelve esta
  muestra y que la puerta actual no es alcanzable con este baseline.
- Para subir 14 hace falta una mejora real de capacidad local (por ejemplo,
  especialización 3B verificada con datos de entrenamiento, o un cambio de
  modelo local ≤3B medido pareado), no un reencuadre del mismo 0.

## 5. Investigación aplicada y límites

La evidencia primaria sigue apuntando a localizar → reparar → verificar y a
reutilizar feedback de ejecución (FLAMES, PSearch, Agentless, RepairAgent),
pero el feedback del oráculo oculto **no puede mostrarse** al agente en esta
medición. La búsqueda adicional 2026-12-24 encontró que las políticas de
redibujo/reparación con verificación local mejoran en algunos bancos pero no
alcanzan significación tras corrección múltiple y que los modelos usados
superan 3B; no se adoptan como resultados propios.

Límites: un modelo, una corrida, 4-bit, un host; no se excluye memorización
paramétrica (arXiv:2506.12286); n=29 es el denominador válido, no 30; la
auditoría S0 no demuestra ausencia de falsos positivos semánticos.

## 6. Evidencia

- `swebench/data/evaluation/baseline-n30-v3-20261224T133850Z/report.{json,md}`
- `swebench/data/predictions/baseline_n30_v3.{jsonl,meta.json,config.json}`
- `experiments/swe_strategy/runs/baseline_n30_v3.*`
- `DOCS/MEDICION_S0_VALIDEZ_2026-12-24.md`
- `swebench/data/validity/s0-validity-full-20261224/report.{json,md}`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
