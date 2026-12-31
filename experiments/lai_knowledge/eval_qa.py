#!/usr/bin/env python3
"""Evalúa base vs adaptador en Q&A de LAI (pass por palabras clave).

Normaliza el texto (minúsculas, sin acentos) y exige que la respuesta generada
contenga todas las palabras clave de la pregunta. n pequeño = PRELIMINAR.
"""

from __future__ import annotations

import argparse
import json
import unicodedata
from pathlib import Path

HERE = Path(__file__).resolve().parent


def norm(text: str) -> str:
    text = unicodedata.normalize("NFKD", text.lower())
    return "".join(ch for ch in text if not unicodedata.combining(ch))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="/home/kubuntu/models/hf/Qwen2.5-1.5B-Instruct")
    parser.add_argument("--adapter", default=None)
    parser.add_argument("--device", default="cpu", choices=["cpu", "cuda"])
    parser.add_argument("--max-new-tokens", type=int, default=80)
    parser.add_argument("--json-out", default=None)
    args = parser.parse_args()

    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    rows = [json.loads(line) for line in (HERE / "test.jsonl").read_text().splitlines() if line.strip()]
    tokenizer = AutoTokenizer.from_pretrained(args.model)
    dtype = torch.float16 if args.device == "cuda" else torch.float32
    model = AutoModelForCausalLM.from_pretrained(args.model, torch_dtype=dtype)
    if args.adapter:
        from peft import PeftModel

        model = PeftModel.from_pretrained(model, args.adapter)
    model.to(args.device)
    model.eval()

    passed = 0
    out_rows = []
    for row in rows:
        messages = [{"role": "user", "content": row["prompt"]}]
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
        answer = tokenizer.decode(
            output[0][inputs["input_ids"].shape[1]:], skip_special_tokens=True
        )
        text = norm(answer)
        missing = [
            group
            for group in row["keywords"]
            if not any(norm(keyword) in text for keyword in group)
        ]
        ok = not missing
        passed += 1 if ok else 0
        out_rows.append(
            {
                "id": row["id"],
                "pass": ok,
                "missing": missing,
                "answer": answer.strip()[:400],
            }
        )
        print(f"{'PASS' if ok else 'FAIL'} {row['id']} missing={missing}")

    payload = {
        "model": args.model,
        "adapter": args.adapter,
        "n": len(rows),
        "passed": passed,
        "pass_rate": passed / len(rows) if rows else 0.0,
        "rows": out_rows,
    }
    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
    print(f"pass {passed}/{len(rows)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
