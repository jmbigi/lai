#!/usr/bin/env python3
"""Arnés OpenCode: agente real (leer/editar/shell) dentro del contenedor SWE.

A diferencia del bloque de una pasada, aquí el modelo explora el repo, edita y
verifica. Es el protocolo estándar (tipo mini-SWE-agent).

Referencias permitidas: `refuseless/deepseek-v4.1-flash-fast` y
`openrouter/free` (máximo permitido). No se envía código del proyecto: el issue
y el repo son públicos de SWE-bench.

Uso:
    python3 experiments/cloud_reference/run_opencode_harness.py \
      --model refuseless/deepseek-v4.1-flash-fast --run-name oc-dev6 \
      --instance django__django-13417
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
OPENCODE_BIN = Path.home() / ".opencode" / "bin" / "opencode"
PROBLEMS = ROOT / "swebench" / "data" / "logs" / "problems"
PREDICTIONS = ROOT / "swebench" / "data" / "predictions"
INSTANCES = ROOT / "swebench" / "data" / "instances.jsonl"

PROVIDERS = {
    "refuseless": ("https://api.refuseless.com/v1", "REFUSELESS_API_KEY", "Refuseless"),
    "openrouter": ("https://openrouter.ai/api/v1", "OPENROUTER_API_KEY", "OpenRouter"),
    "ollamalocal": ("http://127.0.0.1:11434/v1", "", "Ollama local"),
    "nvidia": ("https://integrate.api.nvidia.com/v1", "NVIDIA_API_KEY", "NVIDIA NIM"),
}

CONFIG_TEMPLATE = """{
  "$schema": "https://opencode.ai/config.json",
  "model": "%(model)s",
  "providers": {
    "%(provider)s": {
      "name": "%(label)s",
      "npm": "%(npm)s",
      "settings": { "baseURL": "%(base)s" },
      "models": {
        "%(name)s": {
          "name": "%(name)s",
          "capabilities": { "tools": true },
          "limit": { "context": 200000, "output": 16384 }
        }
      }
    }
  }
}
"""


def config_for(model: str) -> tuple[str, str]:
    provider, _, name = model.partition("/")
    if provider not in PROVIDERS:
        raise SystemExit(f"proveedor no soportado: {provider}")
    base, key_env, label = PROVIDERS[provider]
    npm = (
        "@ai-sdk/openai-compatible"
        if provider in ("ollamalocal",)
        else "@opencode/ai/providers/openai-compatible"
    )
    config = CONFIG_TEMPLATE % {
        "model": model,
        "provider": provider,
        "label": label,
        "base": base,
        "name": name,
        "npm": npm,
    }
    return config, key_env


def load_instances() -> dict[str, dict]:
    return {
        row["instance_id"]: row
        for row in (
            json.loads(line)
            for line in INSTANCES.read_text(encoding="utf-8").splitlines()
            if line.strip()
        )
    }


def run_one(instance: dict, model: str, timeout: int, log_name: str) -> tuple[str, str]:
    iid = instance["instance_id"]
    config, key_env = config_for(model)
    problem = PROBLEMS / f"oc__{log_name}__{iid}.txt"
    problem.parent.mkdir(parents=True, exist_ok=True)
    problem.write_text(instance.get("problem_statement") or "", encoding="utf-8", newline="\n")
    inner = f"""
set -uo pipefail
mkdir -p /tmp/oc
cat > /tmp/oc/opencode.json <<'OCEOF'
{config}
OCEOF
cd /testbed || exit 90
git checkout -- . 2>/dev/null || true
git clean -fdq 2>/dev/null || true
BASE=$(git rev-parse HEAD) || exit 89
HOME=/tmp/oc timeout {timeout} opencode run --standalone --auto \\
  --model {model} --format default "$(cat /tmp/lai_problem.txt)" 2>&1
echo "OC_RC=$?"
echo LAI_DIFF_BEGIN_MARKER
git add -A 2>/dev/null || true
git diff --cached "$BASE" -- . ':(exclude)**/tests/**' ':(exclude)**/test_*.py' ':(exclude)**/*_test.py' ':(exclude)**/testing/**' ':(exclude)doc/**' ':(exclude)**/*.rst' ':(exclude)**/*.txt' | base64 | tr -d '\n'
echo
echo LAI_DIFF_END_MARKER
"""
    cmd = [
        "docker",
        "run",
        "--rm",
        "--network",
        "host",
        *(["-e", key_env] if key_env else []),
        "--mount",
        f"type=bind,source={OPENCODE_BIN},target=/usr/local/bin/opencode,readonly",
        "--mount",
        f"type=bind,source={problem},target=/tmp/lai_problem.txt,readonly",
        instance["image"],
        "bash",
        "-lc",
        inner,
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout + 300)
    out = proc.stdout or ""
    log = PROBLEMS / f"oc__{log_name}__{iid}.out"
    log.write_text((out + "\n--- STDERR ---\n" + (proc.stderr or ""))[-20000:], encoding="utf-8")
    start = out.find("LAI_DIFF_BEGIN_MARKER")
    end = out.find("LAI_DIFF_END_MARKER")
    raw = out[start + len("LAI_DIFF_BEGIN_MARKER") : end] if start >= 0 and end > start else ""
    import base64

    chunks = [line for line in raw.splitlines() if line and not line.startswith("LAI_")]
    encoded = next((line for line in chunks if len(line) > 40 and " " not in line), "")
    try:
        diff = base64.b64decode(encoded).decode("utf-8") if encoded else ""
    except Exception:  # noqa: BLE001
        diff = raw
    diff = diff.rstrip("\n")
    return diff.strip(), (proc.stderr or "")[-400:]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="refuseless/deepseek-v4.1-flash-fast")
    parser.add_argument("--run-name", required=True)
    parser.add_argument("--instance", action="append", default=[])
    parser.add_argument("--timeout", type=int, default=900)
    parser.add_argument("--workers", type=int, default=1)
    args = parser.parse_args()

    instances = load_instances()
    ids = args.instance or ["django__django-13417"]
    def work(iid: str) -> dict:
        diff, err = run_one(instances[iid], args.model, args.timeout, args.run_name)
        print(f"{iid}: {'patch ' + str(len(diff)) + 'B' if diff else 'sin parche'}", flush=True)
        if err.strip():
            print(f"  stderr: {err.strip()[:160]}", flush=True)
        return {
            "instance_id": iid,
            "model_name_or_path": args.model,
            # git apply exige salto de linea final (si no: corrupt patch).
            "model_patch": diff + "\n" if diff else "",
        }

    known = [iid for iid in ids if iid in instances]
    for iid in ids:
        if iid not in instances:
            print(f"desconocida: {iid}", file=sys.stderr)
    rows = []
    with ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
        for row in pool.map(work, known):
            rows.append(row)
    out = PREDICTIONS / f"{args.run_name}.jsonl"
    with out.open("w", encoding="utf-8", newline="\n") as handle:
        for row in rows:
            handle.write(json.dumps(row, ensure_ascii=False) + "\n")
    print("predicciones:", out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
