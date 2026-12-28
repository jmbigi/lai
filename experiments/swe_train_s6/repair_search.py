#!/usr/bin/env python3
"""CLI de reparación guiada por tests con un modelo local pequeño (Regla 26).

El núcleo determinista vive en `swebench/scoped_repair.py` (probado en
`swebench/test_scoped_repair.py`); aquí solo está el generador HF local y la
agregación de resultados.

Modos:
  - `single`: una propuesta greedy, sin feedback (ablación).
  - `search`: N candidatos por ronda + feedback de tests, R rondas.
  - `retry`: 1 propuesta greedy + 1 reintento greedy con feedback
    (`--feedback raw|structured`).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(REPO / "swebench"))

import scoped_repair as sr  # noqa: E402


def effective_budget(mode: str, samples: int, rounds: int) -> tuple[int, int]:
    """Presupuesto real por tarea: `single` y `retry` son greedy (1 muestra)."""
    if mode == "search":
        return samples, rounds
    if mode == "retry":
        return 1, 2
    if mode == "single":
        return 1, 1
    raise ValueError(f"modo inválido: {mode}")


class Generator:
    """Generador local HF (4-bit opcional) con la interfaz `Propose`."""

    def __init__(self, model: str, adapter: str | None, device: str, load_4bit: bool):
        import torch
        from transformers import AutoModelForCausalLM, AutoTokenizer

        self.torch = torch
        self.tokenizer = AutoTokenizer.from_pretrained(model)
        kwargs: dict = {"low_cpu_mem_usage": True}
        if load_4bit:
            from transformers import BitsAndBytesConfig

            kwargs["quantization_config"] = BitsAndBytesConfig(
                load_in_4bit=True,
                bnb_4bit_quant_type="nf4",
                bnb_4bit_compute_dtype=torch.float16,
                bnb_4bit_use_double_quant=True,
            )
            kwargs["dtype"] = torch.float16
            kwargs["device_map"] = {"": 0}
        else:
            kwargs["torch_dtype"] = torch.float16 if device == "cuda" else torch.float32
        self.model = AutoModelForCausalLM.from_pretrained(model, **kwargs)
        if adapter:
            from peft import PeftModel

            self.model = PeftModel.from_pretrained(self.model, adapter)
        if not load_4bit:
            self.model.to(device)
        self.model.eval()
        self.device = device
        self.max_new_tokens = 400

    def __call__(self, prompt: str, n: int, sample: bool) -> list[str]:
        chat = self.tokenizer.apply_chat_template(
            [{"role": "system", "content": sr.SYSTEM}, {"role": "user", "content": prompt}],
            tokenize=False,
            add_generation_prompt=True,
        )
        inputs = self.tokenizer(chat, return_tensors="pt")
        inputs = {k: v.to(self.device) for k, v in inputs.items()}
        outputs = []
        with self.torch.no_grad():
            for _ in range(n):
                out = self.model.generate(
                    **inputs,
                    max_new_tokens=self.max_new_tokens,
                    do_sample=sample,
                    temperature=0.8 if sample else None,
                    top_p=0.95 if sample else None,
                    pad_token_id=self.tokenizer.eos_token_id,
                )
                outputs.append(
                    self.tokenizer.decode(out[0][inputs["input_ids"].shape[1]:], skip_special_tokens=True)
                )
        return outputs


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--model",
        default=str(Path("~/models/hf/Qwen2.5-3B-Instruct").expanduser()),
    )
    parser.add_argument("--adapter", default=None)
    parser.add_argument("--device", default="cuda", choices=["cpu", "cuda"])
    parser.add_argument("--load-in-4bit", action="store_true")
    parser.add_argument("--tasks", default=str(HERE / "heldout_s6b.jsonl"))
    parser.add_argument("--mode", default="search", choices=["single", "search", "retry"])
    parser.add_argument(
        "--feedback",
        default="raw",
        choices=["raw", "structured"],
        help="Formato del feedback de tests entre rondas",
    )
    parser.add_argument("--samples", type=int, default=4)
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--limit", type=int, default=0)
    parser.add_argument("--context", default="full", choices=["full", "compact"])
    parser.add_argument(
        "--lenient",
        action="store_true",
        help="Parser tolerante: envuelve un cuerpo suelto con la firma original",
    )
    parser.add_argument("--json-out", default=None)
    args = parser.parse_args()

    tasks_path = Path(args.tasks)
    if not tasks_path.is_absolute():
        tasks_path = tasks_path if tasks_path.exists() else HERE / tasks_path
    tasks = sr.load_tasks(tasks_path)
    if args.limit:
        tasks = tasks[: args.limit]

    gen = Generator(args.model, args.adapter, args.device, args.load_in_4bit)
    eff_samples, eff_rounds = effective_budget(args.mode, args.samples, args.rounds)
    sample = args.mode == "search"
    rows = []
    for task in tasks:
        row = sr.run_task(
            task,
            gen,
            samples=eff_samples,
            rounds=eff_rounds,
            sample=sample,
            lenient=args.lenient,
            context=args.context,
            feedback_mode=args.feedback,
        )
        rows.append(row)
        print(
            f"{'PASS' if row['pass'] else 'FAIL'} {row['id']} rounds={row['rounds']} "
            f"failed={row['final_failed']} passed={row['final_passed']}",
            flush=True,
        )

    solved = sum(1 for r in rows if r["pass"])
    by_family: dict[str, dict[str, int]] = {}
    for row in rows:
        stats = by_family.setdefault(row["family"], {"n": 0, "pass": 0})
        stats["n"] += 1
        stats["pass"] += 1 if row["pass"] else 0
    payload = {
        "model": args.model,
        "adapter": args.adapter,
        "mode": args.mode,
        "feedback": args.feedback,
        "samples": eff_samples,
        "rounds": eff_rounds,
        "requested_samples": args.samples,
        "requested_rounds": args.rounds,
        "n": len(rows),
        "passed": solved,
        "pass_rate": solved / len(rows) if rows else 0.0,
        "by_family": by_family,
        "rows": rows,
    }
    if args.json_out:
        out = Path(args.json_out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"pass {solved}/{len(rows)}; by_family={by_family}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
