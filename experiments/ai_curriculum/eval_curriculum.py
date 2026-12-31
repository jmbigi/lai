#!/usr/bin/env python3
"""Evalúa base vs adaptador en las instancias retenidas del currículo IA."""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent


def extract_code(text: str) -> str:
    blocks = re.findall(r"```(?:python)?\s*(.*?)```", text, re.S)
    if blocks:
        return blocks[-1].strip() + "\n"
    # Salida truncada por max_new_tokens: queda la valla de apertura sin cerrar,
    # la regex no la empareja y el texto crudo (con "```python" en la linea 1)
    # se escribe en el fichero del test -> SyntaxError automatico. Medido el
    # 2026-12-30: 50/90 adam_step y 20/90 cosine_lr_schedule del brazo base
    # fallaban asi (DOCS/MEDICION_OOD_C_GPU_2026-12-30.md). No-op para salidas
    # sin valla sin cerrar, asi el brazo adaptador no se ve afectado.
    stripped = text.strip()
    if stripped.startswith("```"):
        stripped = re.sub(r"^```[A-Za-z0-9_+-]*[ \t]*\n?", "", stripped)
    return stripped + "\n"


def run_check(task: dict, code: str) -> tuple[bool, str]:
    with tempfile.TemporaryDirectory(prefix=f"cur_{task['id']}_") as raw:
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
        return ok, (proc.stdout + proc.stderr)[-300:]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="/home/kubuntu/models/hf/Qwen2.5-1.5B-Instruct")
    parser.add_argument("--adapter", default=None)
    parser.add_argument("--device", default="cpu", choices=["cpu", "cuda"])
    parser.add_argument(
        "--load-in-4bit",
        action="store_true",
        help="Carga el modelo base en NF4 (igual que el entrenamiento QLoRA)",
    )
    parser.add_argument("--max-new-tokens", type=int, default=220)
    parser.add_argument("--tasks", default="test_tasks.json")
    parser.add_argument("--json-out", default=None)
    args = parser.parse_args()

    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    tasks_path = Path(args.tasks)
    if not tasks_path.is_absolute():
        tasks_path = HERE / tasks_path
    tasks = json.loads(tasks_path.read_text(encoding="utf-8"))["tasks"]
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
        messages = [{"role": "user", "content": task["task"]}]
        prompt = tokenizer.apply_chat_template(
            messages, tokenize=False, add_generation_prompt=True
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
        code = extract_code(text)
        ok, detail = run_check(task, code)
        passed += 1 if ok else 0
        rows.append(
            {
                "id": task["id"],
                "family": task["family"],
                "pass": ok,
                "code": code,
                "check_output": detail if not ok else "",
            }
        )
        print(f"{'PASS' if ok else 'FAIL'} {task['id']}")

    by_family = {}
    for row in rows:
        stats = by_family.setdefault(row["family"], {"n": 0, "pass": 0})
        stats["n"] += 1
        stats["pass"] += 1 if row["pass"] else 0
    payload = {
        "model": args.model,
        "adapter": args.adapter,
        "tasks": str(tasks_path),
        "load_in_4bit": args.load_in_4bit,
        "n": len(rows),
        "passed": passed,
        "pass_rate": passed / len(rows) if rows else 0.0,
        "by_family": by_family,
        "rows": rows,
    }
    if args.json_out:
        out = Path(args.json_out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(
            json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
    print(f"pass {passed}/{len(rows)}; by_family={by_family}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
