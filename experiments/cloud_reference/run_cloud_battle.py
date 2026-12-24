#!/usr/bin/env python3
"""Referencia externa: un modelo OpenRouter free sobre las mismas 5 tareas.

No es una medición de lai ni cuenta para la categoría 14. Envía solo el issue y
el bloque de código público que vería el Agentless local; no envía código del
proyecto, credenciales, parches gold ni tests ocultos. La evaluación final se
hace localmente con el script oficial.

Uso:
    OPENROUTER_API_KEY=... python3 experiments/cloud_reference/run_cloud_battle.py \
      --model z-ai/glm-5.3:free
"""

from __future__ import annotations

import argparse
import difflib
import importlib.util
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
HELPER = Path(__file__).with_name("extract_block.py")
LOCATE = ROOT / "swebench" / "locate_hint.py"
INSTANCES = ROOT / "swebench" / "data" / "instances.jsonl"
PREDICTIONS = ROOT / "swebench" / "data" / "predictions"
EVALUATION = ROOT / "swebench" / "data" / "evaluation"
TASKS = [
    "django__django-11999",
    "sympy__sympy-11618",
    "sphinx-doc__sphinx-10323",
    "matplotlib__matplotlib-13989",
    "scikit-learn__scikit-learn-10297",
]

spec = importlib.util.spec_from_file_location("run_eval_mod", ROOT / "swebench" / "run_eval.py")
run_eval = importlib.util.module_from_spec(spec)
assert spec and spec.loader
spec.loader.exec_module(run_eval)


def load_instances() -> dict[str, dict]:
    return {
        row["instance_id"]: row
        for row in (
            json.loads(line)
            for line in INSTANCES.read_text(encoding="utf-8").splitlines()
            if line.strip()
        )
    }


def extract(instance: dict, keywords: list[str]) -> dict:
    with tempfile.TemporaryDirectory(prefix="cloud-ref-") as tmp:
        tmp_path = Path(tmp)
        kw = tmp_path / "keywords.txt"
        kw.write_text("\n".join(keywords) + "\n", encoding="utf-8")
        cmd = [
            "docker",
            "run",
            "--rm",
            "--network",
            "none",
            "--mount",
            f"type=bind,source={HELPER.resolve()},target=/tmp/extract_block.py,readonly",
            "--mount",
            f"type=bind,source={LOCATE.resolve()},target=/tmp/locate_hint.py,readonly",
            "--mount",
            f"type=bind,source={kw.resolve()},target=/tmp/keywords.txt,readonly",
            instance["image"],
            "bash",
            "-lc",
            "python3 /tmp/extract_block.py /testbed /tmp/keywords.txt",
        ]
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
        if proc.returncode != 0:
            raise RuntimeError((proc.stderr or proc.stdout)[-800:])
        return json.loads(proc.stdout.strip().splitlines()[-1])


def parse_block(answer: str) -> str:
    match = re.search(r"BLOCK_START\s*(.*?)\s*BLOCK_END", answer, re.S)
    if match:
        return match.group(1).strip("\n")
    fenced = re.search(r"```(?:python|py)?\s*\n(.*?)```", answer, re.S)
    if fenced:
        return fenced.group(1).rstrip("\n")
    return answer.strip("\n")


def make_patch(rel: str, original: str, start: int, end: int, candidate: str) -> str:
    lines = original.splitlines(keepends=True)
    replacement = [line + "\n" for line in candidate.splitlines()]
    new_lines = lines[: start - 1] + replacement + lines[end:]
    body = list(
        difflib.unified_diff(
            lines,
            new_lines,
            fromfile=f"a/{rel}",
            tofile=f"b/{rel}",
            lineterm="\n",
        )
    )
    if not body:
        return ""
    return f"diff --git a/{rel} b/{rel}\n" + "".join(body)


def call_openrouter(model: str, prompt: str) -> str:
    key = os.environ.get("OPENROUTER_API_KEY")
    if not key:
        raise SystemExit("Falta OPENROUTER_API_KEY")
    payload = {
        "model": model,
        "messages": [
            {
                "role": "system",
                "content": (
                    "Eres un ingeniero experto en Python. Devuelve SOLO el bloque "
                    "corregido entre BLOCK_START y BLOCK_END, con la misma "
                    "indentación y contexto. No expliques."
                ),
            },
            {"role": "user", "content": prompt},
        ],
        "temperature": 0.0,
        "max_tokens": 2048,
    }
    request = urllib.request.Request(
        "https://openrouter.ai/api/v1/chat/completions",
        data=json.dumps(payload).encode("utf-8"),
        headers={
            "Authorization": "Bearer " + key,
            "Content-Type": "application/json",
            "HTTP-Referer": "http://127.0.0.1",
            "X-Title": "lai-external-reference",
        },
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=180) as response:
        data = json.loads(response.read().decode("utf-8"))
    choices = data.get("choices") or []
    if not choices:
        raise RuntimeError(json.dumps(data)[:800])
    return choices[0]["message"].get("content") or ""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="z-ai/glm-5.3:free")
    parser.add_argument("--limit", type=int, default=0)
    args = parser.parse_args()
    instances = load_instances()
    tasks = TASKS[: args.limit] if args.limit else TASKS
    run_id = "cloud-ref-" + re.sub(r"[^A-Za-z0-9_.-]+", "-", args.model)
    predictions = []
    errors = []
    for iid in tasks:
        instance = instances[iid]
        keywords = run_eval.extract_keywords(instance.get("problem_statement", ""))
        try:
            context = extract(instance, keywords)
        except Exception as exc:  # noqa: BLE001
            errors.append((iid, f"extract: {exc}"))
            continue
        prompt = (
            f"ISSUE:\n{instance.get('problem_statement', '')}\n\n"
            f"FILE: {context['rel']} (lines {context['start']}-{context['end']})\n\n"
            f"CURRENT BLOCK:\n{context['block']}\n"
        )
        try:
            answer = call_openrouter(args.model, prompt)
        except Exception as exc:  # noqa: BLE001
            errors.append((iid, f"api: {exc}"))
            continue
        candidate = parse_block(answer)
        patch = make_patch(
            context["rel"],
            context["file_text"],
            int(context["start"]),
            int(context["end"]),
            candidate,
        )
        if patch:
            predictions.append(
                {
                    "instance_id": iid,
                    "model_name_or_path": f"openrouter/{args.model}",
                    "model_patch": patch,
                }
            )
        else:
            predictions.append(
                {
                    "instance_id": iid,
                    "model_name_or_path": f"openrouter/{args.model}",
                    "model_patch": "",
                }
            )
        print(f"{iid}: {'patch' if patch else 'empty'} ({len(patch)}B)", flush=True)
    if errors:
        print("errores:", errors, file=sys.stderr)
    PREDICTIONS.mkdir(parents=True, exist_ok=True)
    pred_path = PREDICTIONS / f"{run_id}.jsonl"
    with pred_path.open("w", encoding="utf-8", newline="\n") as out:
        for row in predictions:
            out.write(json.dumps(row, ensure_ascii=False) + "\n")
    print("predicciones:", pred_path)
    eval_rc = subprocess.call(
        [
            sys.executable,
            str(ROOT / "swebench" / "evaluate.py"),
            "--predictions",
            str(pred_path),
            "--run-id",
            run_id,
            "--force",
        ],
        cwd=str(ROOT),
    )
    if eval_rc != 0:
        print(f"evaluate rc={eval_rc}", file=sys.stderr)
        return eval_rc
    report = json.loads((EVALUATION / run_id / "report.json").read_text(encoding="utf-8"))
    print(json.dumps(report.get("summary", {}), indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
