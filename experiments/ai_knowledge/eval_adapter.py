#!/usr/bin/env python3
"""Evalúa base vs adaptador en las tareas retenidas del banco de IA.

Genera código con el modelo local (CPU), lo escribe en el archivo de la tarea y
ejecuta el `check` oculto. Reporta pass@1 por tarea y global. No usa cloud.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "ai_challenges"))
from bank import TASKS  # noqa: E402


def extract_code(text: str) -> str:
    blocks = re.findall(r"```(?:python)?\s*(.*?)```", text, re.S)
    if blocks:
        return blocks[-1].strip() + "\n"
    marker = "### Respuesta"
    if marker in text:
        return text.split(marker, 1)[1].strip() + "\n"
    return text.strip() + "\n"


def prompt_for(task: dict) -> str:
    name = next(iter(task["files"]))
    starter = task["files"][name]
    return (
        "Restricción obligatoria: implementa en Python estándar. Prohibido "
        "importar numpy, torch, tensorflow u otras librerías. La entrada y la "
        "salida son listas de Python.\n\n"
        "### Tarea\n"
        f"{task['task']}\n\n"
        f"### Archivo inicial: {name}\n"
        f"{starter}\n"
        "### Respuesta\n"
        "Devuelve únicamente el código completo del archivo, sin explicaciones."
    )


def run_check(task: dict, code: str) -> tuple[bool, str]:
    with tempfile.TemporaryDirectory(prefix=f"eval_{task['id']}_") as raw:
        tmp = Path(raw)
        name = next(iter(task["files"]))
        (tmp / name).write_text(code, encoding="utf-8")
        (tmp / "_check.py").write_text(task["check"], encoding="utf-8")
        proc = subprocess.run(
            [sys.executable, "_check.py"],
            cwd=tmp,
            capture_output=True,
            text=True,
            timeout=60,
        )
        ok = proc.returncode == 0 and "HIDDEN_OK" in proc.stdout
        return ok, (proc.stdout + proc.stderr)[-400:]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="/home/kubuntu/models/hf/Qwen2.5-0.5B-Instruct")
    parser.add_argument("--adapter", default=None)
    parser.add_argument("--device", default="cpu", choices=["cpu", "cuda"])
    parser.add_argument("--split", default="test", choices=["train", "test"])
    parser.add_argument("--max-new-tokens", type=int, default=256)
    parser.add_argument("--json-out", default=None)
    args = parser.parse_args()

    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    tokenizer = AutoTokenizer.from_pretrained(args.model)
    dtype = torch.float16 if args.device == "cuda" else torch.float32
    model = AutoModelForCausalLM.from_pretrained(args.model, torch_dtype=dtype)
    if args.adapter:
        from peft import PeftModel

        model = PeftModel.from_pretrained(model, args.adapter)
    model.to(args.device)
    model.eval()

    rows = []
    passed = 0
    tasks = [t for t in TASKS if args.split == "all" or t["split"] == args.split]
    for task in tasks:
        messages = [{"role": "user", "content": prompt_for(task)}]
        prompt = tokenizer.apply_chat_template(
            messages, tokenize=False, add_generation_prompt=True
        )
        inputs = tokenizer(prompt, return_tensors="pt")
        inputs = {key: value.to(args.device) for key, value in inputs.items()}
        with torch.no_grad():
            output = model.generate(
                **inputs,
                max_new_tokens=args.max_new_tokens,
                do_sample=False,
                pad_token_id=tokenizer.eos_token_id,
            )
        text = tokenizer.decode(output[0][inputs["input_ids"].shape[1]:], skip_special_tokens=True)
        code = extract_code(text)
        ok, detail = run_check(task, code)
        passed += 1 if ok else 0
        rows.append(
            {
                "id": task["id"],
                "kind": task["kind"],
                "pass": ok,
                "generated_chars": len(code),
                "code": code,
                "check_output": detail if not ok else "",
            }
        )
        print(f"{'PASS' if ok else 'FAIL'} {task['id']} ({len(code)} chars)")

    payload = {
        "model": args.model,
        "adapter": args.adapter,
        "split": args.split,
        "n": len(tasks),
        "passed": passed,
        "pass_rate": passed / len(tasks) if tasks else 0.0,
        "rows": rows,
    }
    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
    print(f"pass {passed}/{len(tasks)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
