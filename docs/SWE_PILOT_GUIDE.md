# Guía: Piloto SWE-bench (Evaluación, NO Entrenamiento)

## Prerrequisitos

```bash
# 1. Docker funcionando
docker ps

# 2. Ollama con modelos
ollama pull qwen2.5-coder:7b
ollama pull qwen2.5-coder:3b
ollama pull qwen2.5-coder:1.5b

# 3. Compilar binario para SWE (glibc 2.35 compatible)
cd /home/kubuntu/lai
./swebench/build_lai_for_swebench.sh

# 4. Verificar binario
./swebench/bin/lai --version
```

## Ejecución del Piloto (5 instancias, n=30)

```bash
# Opción 1: Script automático (5 instancias, evalúa al final)
MODEL=qwen2.5-coder:7b ./swebench/run_pilot.sh

# Opción 2: Modelo pequeño para hardware limitado
MODEL=qwen2.5-coder:3b MAX_ITER=6 TIMEOUT=1800 ./swebench/run_pilot.sh

# Opción 3: Solo 3 instancias rápidas
INSTANCES=("django__django-12209" "pytest-dev__pytest-5809" "scikit-learn__scikit-learn-14141")
for iid in "${INSTANCES[@]}"; do
  python swebench/run_eval.py --instance "$iid" --model qwen2.5-coder:7b --max-iterations 6 --timeout 1800
done
```

## Configuración recomendada para gama baja (8-16GB RAM)

```bash
# Modelo 3B: más rápido, menos memoria
MODEL=qwen2.5-coder:3b-q4 MAX_ITER=8 TIMEOUT=1200 ./swebench/run_pilot.sh

# Modelo 1.5B: ultra-rápido, solo tareas simples
MODEL=qwen2.5-coder:1.5b-q4 MAX_ITER=5 TIMEOUT=900 ./swebench/run_pilot.sh
```

## Métricas a registrar (Regla 12)

Tras la evaluación:
```bash
# Generar reporte y estimación
python swebench/estimate.py --run-id <RUN_ID> --extrapolate

# Ver registro histórico
python swebench/registry.py --progress qwen2.5-coder
```

## Métricas clave a reportar

| Métrica | Descripción |
|---------|-------------|
| `resueltas/intentadas` | Tasa end-to-end |
| `resueltas/evaluables` | Excluye parches vacíos |
| Wilson 95% CI | Intervalo de confianza |
| `n` | Tamaño de muestra |
| `preliminar` | true si n < 30 |

## Regla 18 aplicada

- **Régimen válido**: mismo hardware, mismo timeout, mismo prompt
- **Recursos equitativos**: mismo `MAX_ITER` y `TIMEOUT` por modelo
- **Mecanismo verificado**: log de qué pasos ejecutó el agente
- **Pre-registro**: documentar hipótesis antes de correr
- **Falsación honesta**: publicar resultado aunque sea 0%

---

## Próximos pasos (sin training)

1. **Speculative decoding**: probar `--draft-model`
2. **KV cache quantization**: probar `--kv-cache-type q8_0`
3. **Prompt reordering**: medir cache hit rate A/B
