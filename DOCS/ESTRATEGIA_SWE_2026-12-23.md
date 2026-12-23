# Estrategia para mejorar la categoría 14 — Calidad de resolución SWE (2026-12-23)

**Reglas:** 12, 13, 17, 18, 21, 22, 24, 28, 31.
**Requisitos:** REQ-054 (tablero), REQ-060/REQ-062 (desafíos IA).
**Estado:** estrategia y pre-registro congelados; **sin medición nueva**. La nota
14 sigue en **45** hasta que exista una mejora pareada válida.

---

## 1. Diagnóstico medido

- Mejor referencia local válida: **qwen3-8b 8/62 = 12,9 %** [6,7–23,4]
  (`DOCS/REGISTRO_SWE.md`).
- qwen3:1.7b: **1/30 = 3,3 %** [0,6–16,7].
- Los pilotos de `qwen2.5-coder:7b`, v10-0.5B y v10-3B dieron **0/5**, pero
  quedaron **invalidados como medición del modelo** por:
  1. binario obsoleto en `swebench/bin/lai`;
  2. `GLIBC_2.39` del host contra glibc 2.35 del contenedor;
  3. `write_file`/`edit`/`replace_lines` ignoraban `working_dir` (el agente
     reportaba éxito y el archivo no cambiaba).
- Con el binario correcto y `working_dir` arreglado, el agente **sí escribe**,
  pero los andamiajes probados fallan en:
  - reproducir el `old_string` exacto (`edit_not_found`, similitud ~76 %);
  - generar un diff/bloque que compile y apunte al archivo correcto;
  - localizar código y no documentación (el localizador eligió `.txt`);
  - parsear JSON anidado/truncado en `--agentless-mode lines`.
- Conclusión: el cuello no es solo el tamaño del modelo; es **medición válida +
  producción de un parche localizado y correcto**.

## 2. Principios de la estrategia

1. **Validez antes de capacidad:** si el oráculo, el binario o el `working_dir`
   fallan, el resultado no se atribuye al modelo.
2. **Una variable por experimento**, con pre-registro y falsación.
3. **Misma muestra pareada** para baseline e intervención; temperatura 0;
   tests congelados; SHA-256 del oráculo.
4. **Registro obligatorio** de cada corrida en `swebench/data/registry.jsonl`
   (Regla 13); nada de borrar negativos.
5. **Sin cloud, API keys ni datos personales** (Regla 0).
6. **No reutilizar** el test que reveló un fallo para confirmar la mejora;
   usar una muestra held-out distinta.

## 3. Etapas

### S0 — Puerta de validez (n=1 oráculo + n=5 smoke)

**Estado 2026-12-23:** oráculo **1/1 resolved** (`s0-oracle-20261223`, 12,1 s,
0 errores de infraestructura); `working_dir_tests` **2/2** en host; binario
compilado en Ubuntu 22.04 (glibc 2.35) y probado dentro de imagen SWE-bench:
`lai 0.1.0`, SHA-256
`82ebd553dfcc9dec83576f4f67c96e52ef07d5cff2cf953d5b13a760c92ad390`.
**Pendiente para cerrar S0:** smoke de agente n=5 con escritura real dentro del
contenedor; S1 no se ejecuta hasta cerrarlo.

- Compilar `lai` dentro de Ubuntu 22.04 con
  `./swebench/build_lai_for_swebench.sh` (glibc 2.35).
- Medir con `LAI_SWEBENCH_BIN` explícito, nunca con un binario hardcodeado.
- Verificar `working_dir` con un test de escritura real dentro del contenedor.
- Aplicar el **parche oráculo** a 1 instancia: el harness debe evaluarlo como
  resuelto. Si el oráculo no pasa, **se detiene** y no se mide ningún modelo.
- Smoke de 5 instancias con qwen3-8b; registrar tasa e invalidaciones.
- **Criterio de salida:** 0 fallos de infraestructura, oráculo 1/1, agente
  escribe y el harness detecta el cambio.

### S1 — Baseline n=30

- Muestra pre-registrada de **SWE-bench Verified**: 5 repos × 6 instancias = 30,
  IDs y SHA-256 congelados antes de ejecutar.
- qwen3-8b Q4_K_M, `--profile full`, ctx 16384/32768, máx. 10–15 iteraciones,
  timeout medido, temperatura 0.
- Métricas: resueltas, Wilson 95 %, tiempo/instancia, timeouts, errores de
  herramienta y falsos positivos del oráculo.
- Registrar la corrida y publicar aunque sea 0/30 (Regla 12: PRELIMINAR si
  n<30 por celda; aquí n=30 es el mínimo, no una confirmación).

### S2 — Localización code-only + edición guiada

- Intervención de **una variable**: `--locate-hint` con localizador restringido
  a código (excluir docs; ya medido: hit@1 20,7 %, hit@8 60,3 % al excluir docs).
- Misma muestra de 30, mismo binario y modelo; comparación pareada.
- Si el modelo sigue sin reproducir `old_string`, S2b probará
  `--replace-lines`/`--agentless-mode lines` con parser robusto, como
  intervención separada (no se mezcla con S2).

### S3 — Reparación guiada por verificador

- Bucle determinista: ejecutar tests → capturar fallo → reintentar con el error
  → `patch_refiner` (rechaza parches que tocan tests, fuera de alcance o
  inconsistentes) → rollback SHA-256 si empeora.
- Best-of-N acotado (p. ej. N=3) con presupuesto de tiempo medido; se compara
  contra S2 con la misma muestra.
- Se registra coste por éxito, no solo tasa.

### S4 — Especialización de edición (solo si S2/S3 dan señal)

- Usar fallos reales (`edit_not_found`, `old_string` desviado, diff inválido)
  como datos de recuperación y entrenar un adaptador local de edición/parche
  (Regla 30), con guardián congelado y rollback.
- Alternativa local: qwen3-8b o un 14B local con presupuesto medido; en 8 GB el
  14B se offloadea y el coste se dispara, así que solo con medición.

### S5 — Confirmación

- Si S2/S3 mejora, repetir en **30 instancias held-out distintas** (o n=60) y
  con 3 semillas cuando el coste lo permita.
- Registrar McNemar, Wilson, por repo y coste; actualizar la nota solo con el
  criterio pre-registrado.

## 4. Criterios de nota (honestos)

| Nota | Condición |
|---:|---|
| 45 → 50 | Medición pareada n≥30 válida + intervención con **Δ≥10 pp** y McNemar p<0,05; oráculo íntegro; registro completo |
| 50 → 55 | Réplica en muestra held-out n≥30 o 3 semillas; sin regresión |
| 55 → 60 | n≥60/multi-repo, coste medido y límites documentados |
| ≥65 | No se plantea sin benchmark más amplio y validación externa; el 8 GB y un modelo local siguen siendo límites |

Un 0/30 válido **no sube la nota**: mejora la validez, no la capacidad.

## 5. Muestra y potencia

- n=30 pareado; con ~20 % de discordancia esperada, el McNemar exacto Detecta
  ~10 pp solo si hay ≥6 discordancias a favor (p<0,05). Si la discordancia real
  es menor, S5 amplía a 60.
- La muestra se fija antes de ver resultados; no se cambian instancias por
  conveniencia.
- Se reportan IC95 Wilson y McNemar exacto; un resultado no significativo se
  publica como negativo.

## 6. Riesgos y mitigaciones

| Riesgo | Mitigación |
|---|---|
| Binario obsoleto | `LAI_SWEBENCH_BIN` + build en contenedor + hash en el registro |
| glibc incompatible | build dentro de Ubuntu 22.04 |
| `working_dir` ignorado | test de escritura real antes de S0 |
| Tests manipulados | oráculo congelado, SHA-256, `verify_clean`/`test_manifest` |
| Timeouts | separar timeout de fallo; reportar tasa de invalidación |
| Sobreajuste a 30 tareas | held-out distinto en S5 |
| Modelo alucina parches | `patch_refiner`, diff/JSON estricto, rollback |
| 8 GB GPU | qwen3-8b; 14B solo con coste medido |

## 7. Comandos de la primera corrida

```bash
# 1) binario compatible con el contenedor
./swebench/build_lai_for_swebench.sh

# 2) aplicar el oráculo a 1 instancia (puerta de validez)
python3 swebench/make_oracle_predictions.py --help
python3 swebench/run_eval.py --instance django__django-12209 \
  --model qwen3-8b --max-iterations 10 --timeout 2700 --force
python3 swebench/evaluate.py --predictions swebench/data/predictions/qwen3-8b.jsonl \
  --run-id s0-oracle-20261223 --force

# 3) baseline n=30 (muestra pre-registrada)
python3 swebench/run_eval.py --limit 30 --model qwen3-8b \
  --max-iterations 10 --timeout 2700 --keep-going
python3 swebench/evaluate.py --predictions swebench/data/predictions/qwen3-8b.jsonl \
  --run-id s1-baseline-n30-20261223 --force
python3 swebench/estimate.py --run-id s1-baseline-n30-20261223
python3 swebench/registry.py --register s1-baseline-n30-20261223 \
  --profile full --notes "S1 baseline pre-registrado"
```

La muestra exacta de 30 IDs está fijada en
`experiments/swe_strategy/sample_n30.json` (5 repos × 6, SHA-256 de instancias
`9777d5c17639903b4bab5bb239524793ea23bd601d0ef48239863b56d92ec228`) antes de
S1; no se ejecuta S1 hasta que S0 pase.

El binario se compila con:

```bash
SWEBENCH_BIN_DIR=/home/kubuntu/models/lai_swe_bin ./swebench/build_lai_for_swebench.sh
export LAI_SWEBENCH_BIN=/home/kubuntu/models/lai_swe_bin/lai
```

(el script acepta `SWEBENCH_BIN_DIR` para no escribir sobre el binario de root).

## 8. Relación con la investigación del proyecto

- Pre-registro: `DOCS/PREREGISTRO_SWE_2026-12-23.md`.
- Registro del programa: **RP-2026-002** (categoría 14).
- Cada resultado se añade a `swebench/data/registry.jsonl` y al registro de
  investigación; la nota solo cambia con decisión humana y evidencia.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
