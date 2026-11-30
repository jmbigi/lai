#!/usr/bin/env bash
# Compara configuraciones de llama.cpp midiendo VRAM y velocidad (Regla 11:
# una variable a la vez). No asume ganancias: las mide o las declara ausentes.
#
# Uso: ./scripts/bench-llama-config.sh "etiqueta" [variables de entorno...]
#   ./scripts/bench-llama-config.sh "kv q8_0" LAI_KV_CACHE_TYPE=q8_0
#   ./scripts/bench-llama-config.sh "kv f16"  LAI_KV_CACHE_TYPE=
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

LABEL="${1:?uso: bench-llama-config.sh <etiqueta> [VAR=valor...]}"
shift || true

# shellcheck disable=SC2068
env "$@" ./scripts/start-llama.sh --restart >/tmp/user/1000/opencode/start-bench.log 2>&1
if ! curl -sf --max-time 5 http://127.0.0.1:8080/health >/dev/null; then
    echo "$LABEL: FAILED_TO_START"
    tail -3 /tmp/user/1000/opencode/start-bench.log
    exit 1
fi

VRAM=$(nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits)
CTX=$(curl -s http://127.0.0.1:8080/props | python3 -c "import json,sys; print(json.load(sys.stdin)['default_generation_settings']['n_ctx'])" 2>/dev/null || echo '?')

RESP=$(curl -s --max-time 240 http://127.0.0.1:8080/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{"model":"qwen3-8b","messages":[{"role":"user","content":"Escribe exactamente 150 palabras sobre el mar, en prosa."}],"max_tokens":260,"temperature":0.2,"cache_prompt":false,"chat_template_kwargs":{"enable_thinking":false}}')

python3 - "$LABEL" "$VRAM" "$CTX" "$RESP" <<'PY'
import json, sys
label, vram, ctx, raw = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
try:
    data = json.loads(raw)
    t = data.get("timings", {})
    gen = t.get("predicted_per_second", 0)
    prompt = t.get("prompt_per_second", 0)
    toks = t.get("predicted_n", 0)
    print(f"{label:<18} ctx={ctx:<6} gen={gen:6.1f} t/s  prompt={prompt:6.0f} t/s  "
          f"tokens={toks:<4} vram={vram} MiB")
except Exception as exc:
    print(f"{label:<18} ctx={ctx} vram={vram} MiB  ERROR: {exc}")
PY
