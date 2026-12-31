#!/usr/bin/env python3
"""Evalúa S6 sobre módulos reales: aplica diff y ejecuta pytest real."""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent


def extract_diff(text: str) -> str:
    blocks = re.findall(r"```(?:diff|patch)?\s*(.*?)```", text, re.S)
    if blocks:
        text = blocks[-1]
    text = text.strip()
    match = re.search(r"(?m)^---\s+a/", text)
    if match:
        text = text[match.start():]
    if not text.endswith("\n"):
        text += "\n"
    return text


def materialize(task: dict, code: str) -> Path:
    raw = tempfile.mkdtemp(prefix=f"s6_{task['id']}_")
    root = Path(raw)
    for name, content in task["repo_files"].items():
        (root / name).write_text(content, encoding="utf-8")
    (root / task["file"]).write_text(code, encoding="utf-8")
    return root


def run_tests(root: Path, test_file: str) -> tuple[bool, str]:
    proc = subprocess.run(
        [sys.executable, "-m", "pytest", "-x", "-q", test_file],
        cwd=root,
        capture_output=True,
        text=True,
        timeout=60,
    )
    return proc.returncode == 0, (proc.stdout + proc.stderr)[-400:]


def apply_diff(root: Path, diff: str) -> tuple[bool, str]:
    patch = root / "_patch.diff"
    patch.write_text(diff, encoding="utf-8")
    proc = subprocess.run(
        ["patch", "-p1", "--batch", "-i", "_patch.diff"],
        cwd=root,
        capture_output=True,
        text=True,
        timeout=30,
    )
    return proc.returncode == 0, (proc.stdout + proc.stderr)[-300:]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="/home/kubuntu/models/hf/Qwen2.5-3B-Instruct")
    parser.add_argument("--adapter", default=None)
    parser.add_argument("--device", default="cuda", choices=["cpu", "cuda"])
    parser.add_argument("--load-in-4bit", action="store_true")
    parser.add_argument("--max-new-tokens", type=int, default=500)
    parser.add_argument("--tasks", default="test_tasks.jsonl")
    parser.add_argument("--json-out", default=None)
    parser.add_argument("--validate", action="store_true", help="Solo validar diffs de referencia y buggy")
    args = parser.parse_args()

    tasks_path = Path(args.tasks)
    if not tasks_path.is_absolute():
        tasks_path = tasks_path if tasks_path.exists() else HERE / tasks_path
    tasks = [json.loads(line) for line in tasks_path.read_text(encoding="utf-8").splitlines() if line.strip()]

    if args.validate:
        ok = bad = 0
        for task in tasks:
            root = materialize(task, task["buggy"])
            buggy_ok, _ = run_tests(root, task["test_file"])
            root2 = materialize(task, task["buggy"])
            applied, detail = apply_diff(root2, task["diff"])
            ref_ok = applied and run_tests(root2, task["test_file"])[0]
            if (not buggy_ok) and ref_ok:
                ok += 1
            else:
                bad += 1
                print(f"FAIL {task['id']} buggy_ok={buggy_ok} applied={applied} ref_ok={ref_ok} {detail}")
        print(f"valid {ok}/{len(tasks)}; bad={bad}")
        return 0 if bad == 0 else 1

    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    tokenizer = AutoTokenizer.from_pretrained(args.model)
    if args.load_in_4bit:
        from transformers import BitsAndBytesConfig

        quant = BitsAndBytesConfig(
            load_in_4bit=True,
            bnb_4bit_quant_type="nf4",
            bnb_4bit_compute_dtype=torch.float16,
            bnb_4bit_use_double_quant=True,
        )
        model = AutoModelForCausalLM.from_pretrained(
            args.model,
            quantization_config=quant,
            dtype=torch.float16,
            device_map={"": 0},
            low_cpu_mem_usage=True,
        )
        if args.adapter:
            from peft import prepare_model_for_kbit_training

            model = prepare_model_for_kbit_training(model)
    else:
        dtype = torch.float16 if args.device == "cuda" else torch.float32
        model = AutoModelForCausalLM.from_pretrained(args.model, torch_dtype=dtype)
    if args.adapter:
        from peft import PeftModel

        model = PeftModel.from_pretrained(model, args.adapter)
    if not args.load_in_4bit:
        model.to(args.device)
    model.eval()

    rows = []
    passed = 0
    for task in tasks:
        prompt = tokenizer.apply_chat_template(
            [{"role": "user", "content": task["prompt"]}],
            tokenize=False,
            add_generation_prompt=True,
        )
        inputs = tokenizer(prompt, return_tensors="pt")
        inputs = {k: v.to(args.device) for k, v in inputs.items()}
        with torch.no_grad():
            output = model.generate(
                **inputs,
                max_new_tokens=args.max_new_tokens,
                do_sample=False,
                pad_token_id=tokenizer.eos_token_id,
            )
        text = tokenizer.decode(output[0][inputs["input_ids"].shape[1]:], skip_special_tokens=True)
        diff = extract_diff(text)
        root = materialize(task, task["buggy"])
        applied, detail = apply_diff(root, diff)
        ok = False
        if applied:
            ok, detail = run_tests(root, task["test_file"])
        passed += 1 if ok else 0
        rows.append({"id": task["id"], "family": task["family"], "pass": ok, "diff": diff, "check_output": detail if not ok else ""})
        print(f"{'PASS' if ok else 'FAIL'} {task['id']}")

    by_family = {}
    for row in rows:
        stats = by_family.setdefault(row["family"], {"n": 0, "pass": 0})
        stats["n"] += 1
        stats["pass"] += 1 if row["pass"] else 0
    payload = {
        "model": args.model,
        "adapter": args.adapter,
        "n": len(rows),
        "passed": passed,
        "pass_rate": passed / len(rows) if rows else 0.0,
        "by_family": by_family,
        "rows": rows,
    }
    if args.json_out:
        out = Path(args.json_out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"pass {passed}/{len(rows)}; by_family={by_family}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
