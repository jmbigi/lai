#!/usr/bin/env python3
"""Evalúa el modelo base y un adaptador LoRA con contratos ejecutables.

No usa juicio del agente: extrae el código generado, lo ejecuta en un
subproceso con timeout y comprueba las expresiones del contrato y los casos
ocultos. También mide un control de opción múltiple para detectar olvido.

Uso:
    python experiments/especializacion/eval_lora.py \
        --label base \
        --out experiments/especializacion/heldout/lora-base.json

    python experiments/especializacion/eval_lora.py \
        --label lora-r16 \
        --adapter experiments/especializacion/adapter-lora-r16 \
        --compare-to experiments/especializacion/heldout/lora-base.json \
        --out experiments/especializacion/heldout/lora-r16.json
"""

from __future__ import annotations

import argparse
import ast
import hashlib
import json
import math
import random
import re
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

import torch
from peft import PeftModel
from transformers import AutoModelForCausalLM, AutoTokenizer

HERE = Path(__file__).resolve().parent


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def wilson(successes: int, total: int, z: float = 1.959963984540054) -> tuple[float, float]:
    if total == 0:
        return (0.0, 1.0)
    p = successes / total
    denom = 1 + z * z / total
    centre = (p + z * z / (2 * total)) / denom
    half = z * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total)) / denom
    return (max(0.0, centre - half), min(1.0, centre + half))


def mcnemar_exact(b: int, c: int) -> float:
    n = b + c
    if n == 0:
        return 1.0
    k = min(b, c)
    tail = sum(math.comb(n, i) for i in range(k + 1)) / (2**n)
    return min(1.0, 2 * tail)


def read_jsonl(path: Path) -> list[dict]:
    with path.open("r", encoding="utf-8") as handle:
        return [json.loads(line) for line in handle if line.strip()]


def extract_code(text: str) -> str:
    text = text.strip()
    fence = re.search(r"```(?:python)?\s*(.*?)```", text, re.DOTALL)
    if fence:
        text = fence.group(1).strip()
    match = re.search(r"(?m)^(?:async\s+)?(?:def|class)\s+\w+", text)
    if match:
        text = text[match.start() :].strip()
    # Recorta explicaciones finales: conserva el mayor prefijo que parsea.
    lines = text.splitlines()
    for end in range(len(lines), 0, -1):
        candidate = "\n".join(lines[:end]).rstrip()
        if not candidate:
            continue
        try:
            ast.parse(candidate)
        except SyntaxError:
            continue
        return candidate
    return text


HARNESS = """
import json, sys

payload = json.load(sys.stdin)
namespace = {}
try:
    exec(compile(payload["code"], "solution.py", "exec"), namespace)
except Exception:
    print(json.dumps({"ok": False, "checks": [False] * len(payload["checks"])}))
    raise SystemExit(0)

checks = []
for expression in payload["checks"]:
    try:
        checks.append(bool(eval(expression, namespace)))
    except Exception:
        checks.append(False)
print(json.dumps({"ok": True, "checks": checks}))
"""


def run_contract(code: str, checks: list[str], timeout: float = 10.0) -> list[bool]:
    if not code.strip():
        return [False] * len(checks)
    try:
        completed = subprocess.run(
            [sys.executable, "-c", HARNESS],
            input=json.dumps({"code": code, "checks": checks}),
            capture_output=True,
            text=True,
            timeout=timeout,
        )
    except subprocess.TimeoutExpired:
        return [False] * len(checks)
    if completed.returncode != 0:
        return [False] * len(checks)
    try:
        payload = json.loads(completed.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return [False] * len(checks)
    values = payload.get("checks", [])
    return [bool(value) for value in values] + [False] * (len(checks) - len(values))


def build_prompt(task: str) -> str:
    return (
        task.rstrip()
        + "\n\nDevuelve solo el código Python de la función, sin explicaciones."
    )


def generate_code(model, tokenizer, task: str, max_new_tokens: int) -> tuple[str, float]:
    messages = [{"role": "user", "content": build_prompt(task)}]
    prompt = tokenizer.apply_chat_template(
        messages, tokenize=False, add_generation_prompt=True
    )
    inputs = tokenizer(prompt, return_tensors="pt")
    started = time.perf_counter()
    with torch.inference_mode():
        output = model.generate(
            **inputs,
            max_new_tokens=max_new_tokens,
            do_sample=False,
            pad_token_id=tokenizer.pad_token_id,
            eos_token_id=tokenizer.eos_token_id,
        )
    elapsed = time.perf_counter() - started
    new_tokens = output[0, inputs["input_ids"].shape[1] :]
    return tokenizer.decode(new_tokens, skip_special_tokens=True), elapsed


def score_choice(model, tokenizer, prompt: str, choice: str) -> float:
    prompt_ids = tokenizer(prompt, add_special_tokens=False)["input_ids"]
    choice_ids = tokenizer(" " + choice, add_special_tokens=False)["input_ids"]
    input_ids = torch.tensor([prompt_ids + choice_ids], dtype=torch.long)
    with torch.inference_mode():
        logits = model(input_ids=input_ids).logits[0].float()
    log_probs = torch.log_softmax(logits[:-1], dim=-1)
    targets = input_ids[0, 1:]
    start = len(prompt_ids) - 1
    selected = log_probs[start:].gather(1, targets[start:].unsqueeze(1)).squeeze(1)
    return float(selected.mean().item())


def control_accuracy(
    model, tokenizer, control: list[dict], limit: int, seed: int
) -> dict:
    items = list(control)
    random.Random(seed).shuffle(items)
    if limit > 0:
        items = items[:limit]
    correct = 0
    rows = []
    letters = "ABCD"
    for item in items:
        choices = item["choices"]
        prompt = (
            item["question"]
            + "\n"
            + "\n".join(f"{letters[index]}) {choice}" for index, choice in enumerate(choices))
            + "\nRespuesta:"
        )
        scores = [
            score_choice(model, tokenizer, prompt, letters[index])
            for index in range(len(choices))
        ]
        predicted = letters[max(range(len(scores)), key=lambda index: scores[index])]
        ok = predicted == item["answer"]
        correct += int(ok)
        rows.append(
            {
                "id": item["id"],
                "answer": item["answer"],
                "predicted": predicted,
                "ok": ok,
                "scores": [round(score, 6) for score in scores],
            }
        )
    return {
        "n": len(items),
        "correct": correct,
        "accuracy": correct / len(items) if items else 0.0,
        "wilson": wilson(correct, len(items)),
        "items": rows,
    }


def compare(baseline: dict, current: dict) -> dict:
    base_tasks = {row["id"]: row for row in baseline["results"]}
    cur_tasks = {row["id"]: row for row in current["results"]}
    ids = sorted(set(base_tasks) & set(cur_tasks))
    b = c = 0
    hb = hc = 0
    pairs = []
    for task_id in ids:
        base_ok = bool(base_tasks[task_id]["passed"])
        cur_ok = bool(cur_tasks[task_id]["passed"])
        if cur_ok and not base_ok:
            b += 1
        elif base_ok and not cur_ok:
            c += 1
        base_hidden = bool(base_tasks[task_id].get("hidden_passed"))
        cur_hidden = bool(cur_tasks[task_id].get("hidden_passed"))
        if cur_hidden and not base_hidden:
            hb += 1
        elif base_hidden and not cur_hidden:
            hc += 1
        pairs.append(
            {
                "id": task_id,
                "base": base_ok,
                "current": cur_ok,
                "base_hidden": base_hidden,
                "current_hidden": cur_hidden,
            }
        )
    control = None
    if baseline.get("control") and current.get("control"):
        base_control = {row["id"]: row["ok"] for row in baseline["control"]["items"]}
        cur_control = {row["id"]: row["ok"] for row in current["control"]["items"]}
        cb = cc = 0
        for item_id in sorted(set(base_control) & set(cur_control)):
            base_ok = bool(base_control[item_id])
            cur_ok = bool(cur_control[item_id])
            if cur_ok and not base_ok:
                cb += 1
            elif base_ok and not cur_ok:
                cc += 1
        control = {
            "base_accuracy": baseline["control"]["accuracy"],
            "current_accuracy": current["control"]["accuracy"],
            "delta_pp": round(
                (current["control"]["accuracy"] - baseline["control"]["accuracy"])
                * 100,
                2,
            ),
            "discordant_current_ok": cb,
            "discordant_base_ok": cc,
            "mcnemar_p": mcnemar_exact(cb, cc),
        }
    return {
        "tasks": len(ids),
        "base_passed": sum(1 for pair in pairs if pair["base"]),
        "current_passed": sum(1 for pair in pairs if pair["current"]),
        "gained": b,
        "lost": c,
        "mcnemar_p": mcnemar_exact(b, c),
        "base_hidden_passed": sum(1 for pair in pairs if pair["base_hidden"]),
        "current_hidden_passed": sum(1 for pair in pairs if pair["current_hidden"]),
        "hidden_gained": hb,
        "hidden_lost": hc,
        "hidden_mcnemar_p": mcnemar_exact(hb, hc),
        "pairs": pairs,
        "control": control,
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="models/qwen2.5-coder-0.5b-instruct")
    parser.add_argument("--adapter", default="")
    parser.add_argument("--label", default="base")
    parser.add_argument(
        "--tasks", default="experiments/especializacion/heldout/tasks.jsonl"
    )
    parser.add_argument(
        "--control", default="experiments/forgetting/control-3200.jsonl"
    )
    parser.add_argument("--control-limit", type=int, default=100)
    parser.add_argument("--control-seed", type=int, default=42)
    parser.add_argument("--max-new-tokens", type=int, default=256)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--compare-to", default="")
    parser.add_argument("--out", required=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    model_path = Path(args.model).resolve()
    tasks_path = Path(args.tasks).resolve()
    out_path = Path(args.out).resolve()
    if not model_path.exists():
        raise SystemExit(f"modelo no encontrado: {model_path}")
    if not tasks_path.exists():
        raise SystemExit(f"tareas no encontradas: {tasks_path}")

    torch.set_num_threads(max(1, args.threads))
    tokenizer = AutoTokenizer.from_pretrained(model_path, trust_remote_code=False)
    if tokenizer.pad_token_id is None:
        tokenizer.pad_token = tokenizer.eos_token
    model = AutoModelForCausalLM.from_pretrained(
        model_path,
        dtype=torch.float32,
        low_cpu_mem_usage=True,
        trust_remote_code=False,
    )
    adapter_hash = None
    if args.adapter:
        adapter_path = Path(args.adapter).resolve()
        if not adapter_path.exists():
            raise SystemExit(f"adaptador no encontrado: {adapter_path}")
        model = PeftModel.from_pretrained(model, adapter_path)
        adapter_hash = sha256_file(adapter_path / "adapter_model.safetensors")
    model.eval()

    tasks = read_jsonl(tasks_path)
    results = []
    for task in tasks:
        code, elapsed = generate_code(model, tokenizer, task["task"], args.max_new_tokens)
        code = extract_code(code)
        contract = run_contract(code, task["contract"])
        hidden = run_contract(code, task["hidden"])
        results.append(
            {
                "id": task["id"],
                "task": task["task"],
                "code": code,
                "contract": contract,
                "hidden": hidden,
                "passed": all(contract),
                "hidden_passed": all(hidden),
                "seconds": round(elapsed, 3),
            }
        )
        print(
            f"{args.label} {task['id']}: contrato={all(contract)} "
            f"ocultos={all(hidden)} ({elapsed:.1f}s)",
            flush=True,
        )

    control = None
    control_path = Path(args.control).resolve()
    if args.control_limit != 0 and control_path.exists():
        control = control_accuracy(
            model,
            tokenizer,
            read_jsonl(control_path),
            args.control_limit,
            args.control_seed,
        )
        print(
            f"{args.label} control: {control['correct']}/{control['n']} "
            f"({control['accuracy']:.1%})",
            flush=True,
        )

    passed = sum(1 for row in results if row["passed"])
    hidden_passed = sum(1 for row in results if row["hidden_passed"])
    payload = {
        "schema": "lai.lora_eval.v1",
        "created_at": datetime.now(timezone.utc).isoformat(),
        "label": args.label,
        "model": str(model_path),
        "adapter": str(Path(args.adapter).resolve()) if args.adapter else None,
        "adapter_sha256": adapter_hash,
        "tasks": str(tasks_path),
        "decoding": {
            "do_sample": False,
            "max_new_tokens": args.max_new_tokens,
            "dtype": "float32",
            "threads": torch.get_num_threads(),
        },
        "passed": passed,
        "total": len(results),
        "wilson": wilson(passed, len(results)),
        "hidden_passed": hidden_passed,
        "hidden_total": len(results),
        "results": results,
        "control": control,
    }
    if args.compare_to:
        baseline_path = Path(args.compare_to).resolve()
        baseline = json.loads(baseline_path.read_text(encoding="utf-8"))
        payload["comparison"] = compare(baseline, payload)
        print(json.dumps(payload["comparison"], indent=2, ensure_ascii=False))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(
        json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(json.dumps({key: payload[key] for key in ("passed", "total", "wilson", "hidden_passed", "hidden_total")}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
