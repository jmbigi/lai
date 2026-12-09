#!/usr/bin/env bash
# Ejecuta el experimento de especialización DESPUÉS de liberar la GPU.
#
# Secuencia (pre-registro: DOCS/PREREGISTRO_ESPECIALIZACION_2026-12-08.md):
#   1. sintetizar datos verificados del Conjunto A (usa qwen3:8b en Ollama),
#   2. entrenar LoRA en CPU + cuantizar + validar (llama-finetune),
#   3. servir el especialista y qwen2.5:0.5b con llama-server (mismo contexto),
#   4. evaluar los tres brazos sobre el Conjunto B (held-out).
#
# Guardas: aborta si hay una medición en curso, si Ollama no responde o si falta
# un binario. No usa sudo ni toca el sistema.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

BIN="${LAI_BIN:-$ROOT/lai_rust/target/release/lai}"
REPEATS="${REPEATS:-3}"
TIMEOUT="${TIMEOUT:-180}"
PORT="${SPECIALIST_PORT:-8083}"
QWEN_PORT="${QWEN_PORT:-8084}"
LLAMA_BIN_DIR="${LLAMA_BIN_DIR:-/home/kubuntu/llama.cpp/build/bin}"
SYNTH_TIMEOUT="${SYNTH_TIMEOUT:-21600}"   # 6 h
TRAIN_TIMEOUT="${TRAIN_TIMEOUT:-21600}"   # 6 h
EVAL_TIMEOUT="${EVAL_TIMEOUT:-32400}"     # 9 h
# Contexto mínimo para code generation (Qwen2.5 native 32k; 4096 suficiente para tareas)
CTX="${CTX:-4096}"

export PATH="$LLAMA_BIN_DIR:$PATH"
export LAI_FINETUNE_BIN="${LAI_FINETUNE_BIN:-$LLAMA_BIN_DIR/llama-finetune}"
export LAI_LLAMA_SERVER_BIN="${LAI_LLAMA_SERVER_BIN:-$LLAMA_BIN_DIR/llama-server}"
export LAI_TEMPERATURE="${LAI_TEMPERATURE:-0.2}"

fail() { echo "✗ $*" >&2; exit 1; }

[[ -x "$BIN" ]] || fail "falta el binario de lai: $BIN (cargo build --release)"
[[ -x "$LAI_FINETUNE_BIN" ]] || fail "falta llama-finetune: $LAI_FINETUNE_BIN"
[[ -x "$LAI_LLAMA_SERVER_BIN" ]] || fail "falta llama-server: $LAI_LLAMA_SERVER_BIN"

# Verificar modelo base qwen2.5-0.5b existe
BASE_MODEL="$ROOT/models/qwen2.5-0.5b-fp32.gguf"
[[ -f "$BASE_MODEL" ]] || fail "falta modelo base qwen2.5-0.5b: $BASE_MODEL"

# Regla 18.2: no competir por CPU/GPU con una medición en curso.
if pgrep -f "measure_variance.py" >/dev/null 2>&1; then
    fail "hay una medición en curso (measure_variance.py). Espera a que termine."
fi

if ! curl -sf --max-time 5 http://127.0.0.1:11434/v1/models >/dev/null; then
    fail "Ollama no responde en 127.0.0.1:11434; la síntesis necesita el modelo local."
fi

# Lock: evita dos ejecuciones simultáneas (watcher + lanzamiento manual).
LOCK="$ROOT/experiments/especializacion/.run.lock"
exec 9>"$LOCK"
flock -n 9 || fail "ya hay una ejecución del experimento en curso (lock: $LOCK)"

TS="$(date +%Y%m%d-%H%M%S)"
LOG="$ROOT/experiments/especializacion/logs/$TS"
mkdir -p "$LOG"

TRAIN_TASKS="$ROOT/experiments/especializacion/tasks.jsonl"
EVAL_TASKS="$ROOT/experiments/especializacion/heldout/tasks.jsonl"
DATA_DIR="$ROOT/experiments/especializacion/data"
ADAPTER="$ROOT/experiments/especializacion/especialista-$TS.gguf"
QUANT="$ROOT/experiments/especializacion/especialista-$TS-q4.gguf"

echo "== Contexto ==" | tee "$LOG/context.txt"
{
    echo "fecha: $TS"
    echo "binario: $BIN"
    echo "sha256: $(sha256sum "$BIN" | cut -d' ' -f1)"
    echo "commit: $(git rev-parse HEAD 2>/dev/null || echo 'sin git')"
    echo "temperatura: $LAI_TEMPERATURE"
    echo "repeticiones: $REPEATS"
    echo "timeout_s: $TIMEOUT"
    echo "contexto: $CTX"
    echo "conjunto A (entrenamiento): $TRAIN_TASKS"
    echo "conjunto B (evaluación): $EVAL_TASKS"
} | tee -a "$LOG/context.txt"

# 1) Síntesis de datos verificados (rejection sampling). Requiere GPU/Ollama.
if [[ -s "$DATA_DIR/train.jsonl" && -s "$DATA_DIR/manifest.json" ]]; then
    echo "↷ dataset completo ya existe ($DATA_DIR); se reutiliza" | tee -a "$LOG/synthesize.log"
else
    echo "== 1/4 Sintetizando datos (qwen3:8b) ==" | tee "$LOG/synthesize.log"
    timeout "$SYNTH_TIMEOUT" "$BIN" specialist synthesize "$TRAIN_TASKS" "$DATA_DIR" \
        --model qwen3:8b --candidates 4 --decompose 2>&1 | tee -a "$LOG/synthesize.log"
fi
[[ -s "$DATA_DIR/train.jsonl" && -s "$DATA_DIR/manifest.json" ]] \
    || fail "la síntesis no produjo un dataset completo (train.jsonl + manifest.json); revisa $LOG/synthesize.log"

# 2) Entrenamiento LoRA en CPU + cuantización + validación (n=3, PRELIMINAR).
echo "== 2/4 Entrenando y cuantizando ==" | tee "$LOG/pipeline.log"
timeout "$TRAIN_TIMEOUT" "$BIN" specialist pipeline "$BASE_MODEL" "$DATA_DIR/train.jsonl" \
    "$ADAPTER" "$QUANT" --epochs 1 --rank 8 --specialist-for CodeEdit \
    2>&1 | tee -a "$LOG/pipeline.log"
[[ -s "$QUANT" ]] || fail "el pipeline no generó el modelo cuantizado: $QUANT"

# 3) Servir el especialista (CPU) en un puerto local.
echo "== 3/4 Sirviendo el especialista en :$PORT ==" | tee "$LOG/serve.log"
"$LAI_LLAMA_SERVER_BIN" -m "$QUANT" --port "$PORT" -c "$CTX" -ngl 0 \
    > "$LOG/server.log" 2>&1 &
SERVER_PID=$!

# 3b) Servir qwen2.5:0.5b localmente (equidad: mismo contexto, misma CPU)
echo "== 3b/4 Sirviendo qwen2.5:0.5b en :$QWEN_PORT ==" | tee "$LOG/serve_qwen.log"
"$LAI_LLAMA_SERVER_BIN" -m "$BASE_MODEL" --port "$QWEN_PORT" -c "$CTX" -ngl 0 \
    > "$LOG/server_qwen.log" 2>&1 &
QWEN_PID=$!
cleanup() { kill "$SERVER_PID" "$QWEN_PID" 2>/dev/null || true; }
trap cleanup EXIT

# Esperar ambos servidores
for port_name in "$PORT:especialista" "$QWEN_PORT:qwen2.5"; do
    port="${port_name%%:*}"
    name="${port_name##*:}"
    for _ in $(seq 1 120); do
        if curl -sf --max-time 2 "http://127.0.0.1:$port/health" >/dev/null; then
            echo "  ✓ $name listo en :$port" | tee -a "$LOG/serve.log"
            break
        fi
        sleep 1
    done
    curl -sf --max-time 2 "http://127.0.0.1:$port/health" >/dev/null \
        || fail "llama-server $name no respondió en :$port (ver $LOG/serve_${name}.log)"
done

# 4) Evaluar los tres brazos sobre el Conjunto B (equidad: mismo timeout, mismo contexto).
# Timeout 600s para dar oportunidad justa a 8B (pre-registro §3.2: 2400s jerárquico).
EVAL_TIMEOUT_PER_TASK="${EVAL_TIMEOUT_PER_TASK:-600}"
echo "== 4/4 Evaluando sobre el conjunto held-out ==" | tee "$LOG/evaluate.log"
timeout "$EVAL_TIMEOUT" python3 experiments/especializacion/evaluate.py \
    --tasks "$EVAL_TASKS" \
    --model qwen3:8b --model qwen2.5:0.5b --model especialista \
    --model-base-url "qwen2.5:0.5b=http://127.0.0.1:$QWEN_PORT/v1" \
    --model-base-url "especialista=http://127.0.0.1:$PORT/v1" \
    --binary "$BIN" --repeat "$REPEATS" --timeout "$EVAL_TIMEOUT_PER_TASK" --hidden \
    --out experiments/especializacion/heldout/resultados.md \
    --json experiments/especializacion/heldout/resultados.json \
    2>&1 | tee -a "$LOG/evaluate.log"

echo
echo "✓ Terminado. Informe: experiments/especializacion/heldout/resultados.md"
echo "  Logs: $LOG"
