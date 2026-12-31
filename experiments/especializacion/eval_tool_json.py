#!/usr/bin/env python3
"""Evaluación determinista de salidas JSON de herramientas para un LoRA local.

Métricas principales:
- json_ok: la salida contiene un objeto JSON parseable.
- tool_ok: la herramienta predicha coincide con la esperada.
- exact_ok: herramienta y argumentos coinciden semánticamente con el oro.

No ejecuta código generado. Usa decodificación greedy y un parser de llaves
equilibradas, sin expresiones regulares codiciosas ni excepciones silenciosas.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def wilson(successes: int, total: int, z: float = 1.959963984540054) -> list[float]:
    if total == 0:
        return [0.0, 1.0]
    p = successes / total
    denom = 1 + z * z / total
    centre = (p + z * z / (2 * total)) / denom
    half = z * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total)) / denom
    return [max(0.0, centre - half), min(1.0, centre + half)]


def mcnemar_exact(b: int, c: int) -> float:
    n = b + c
    if n == 0:
        return 1.0
    k = min(b, c)
    tail = sum(math.comb(n, i) for i in range(k + 1)) / (2**n)
    return min(1.0, 2 * tail)


def extract_first_json_object(text: str) -> dict[str, Any] | None:
    """Extrae el primer objeto JSON balanceado del texto, si existe."""
    start = text.find("{")
    while start != -1:
        depth = 0
        in_string = False
        escaped = False
        for index in range(start, len(text)):
            char = text[index]
            if in_string:
                if escaped:
                    escaped = False
                elif char == "\\":
                    escaped = True
                elif char == '"':
                    in_string = False
                continue
            if char == '"':
                in_string = True
            elif char == "{":
                depth += 1
            elif char == "}":
                depth -= 1
                if depth == 0:
                    candidate = text[start : index + 1]
                    try:
                        value = json.loads(candidate)
                    except json.JSONDecodeError:
                        break
                    if isinstance(value, dict):
                        return value
                    break
        start = text.find("{", start + 1)
    return None


def canonical_calls(value: dict[str, Any]) -> list[dict[str, Any]] | None:
    """Normaliza envelopes ``{"tool": ...}`` y ``{"tool_calls": [...]}``."""
    if isinstance(value.get("tool"), str) and isinstance(value.get("args"), dict):
        return [{"tool": value["tool"], "args": value["args"]}]
    calls = value.get("tool_calls")
    if not isinstance(calls, list):
        return None
    normalized: list[dict[str, Any]] = []
    for call in calls:
        if (
            not isinstance(call, dict)
            or not isinstance(call.get("tool"), str)
            or not isinstance(call.get("args"), dict)
        ):
            return None
        normalized.append({"tool": call["tool"], "args": call["args"]})
    return normalized


def score_prediction(prediction: str, gold_completion: str) -> dict[str, Any]:
    gold_obj = json.loads(gold_completion)
    if not isinstance(gold_obj, dict):
        raise ValueError("el completion oro no es un objeto JSON")
    gold_calls = canonical_calls(gold_obj)
    if gold_calls is None:
        raise ValueError("el completion oro no tiene tool/args o tool_calls válido")

    pred_obj = extract_first_json_object(prediction)
    pred_calls = canonical_calls(pred_obj) if pred_obj is not None else None
    json_ok = pred_obj is not None
    tool_ok = bool(
        pred_calls is not None
        and len(pred_calls) == len(gold_calls)
        and all(a["tool"] == b["tool"] for a, b in zip(pred_calls, gold_calls))
    )
    exact_ok = bool(
        pred_calls is not None
        and len(pred_calls) == len(gold_calls)
        and all(a == b for a, b in zip(pred_calls, gold_calls))
    )
    return {
        "json_ok": json_ok,
        "tool_ok": tool_ok,
        "exact_ok": exact_ok,
    }


def summarize(rows: list[dict[str, Any]], field: str) -> dict[str, Any]:
    successes = sum(1 for row in rows if row[field])
    total = len(rows)
    return {
        "successes": successes,
        "total": total,
        "rate": successes / total if total else 0.0,
        "wilson": wilson(successes, total),
    }


def compare(baseline: dict[str, Any], current: dict[str, Any]) -> dict[str, Any]:
    base_rows = {row["id"]: row for row in baseline["items"]}
    cur_rows = {row["id"]: row for row in current["items"]}
    ids = sorted(set(base_rows) & set(cur_rows))
    b = c = 0
    pairs = []
    for row_id in ids:
        base_ok = bool(base_rows[row_id]["exact_ok"])
        cur_ok = bool(cur_rows[row_id]["exact_ok"])
        if cur_ok and not base_ok:
            b += 1
        elif base_ok and not cur_ok:
            c += 1
        pairs.append(
            {
                "id": row_id,
                "base_exact": base_ok,
                "current_exact": cur_ok,
            }
        )
    return {
        "common_n": len(ids),
        "adapted_only": b,
        "base_only": c,
        "delta_pp": round(100 * (b - c) / len(ids), 2) if ids else 0.0,
        "mcnemar_p": mcnemar_exact(b, c),
        "pairs": pairs,
    }


def read_jsonl(path: Path) -> list[dict[str, Any]]:
    rows = []
    with path.open("r", encoding="utf-8") as handle:
        for line_no, line in enumerate(handle, 1):
            if not line.strip():
                continue
            row = json.loads(line)
            if not isinstance(row.get("prompt"), str) or not isinstance(
                row.get("completion"), str
            ):
                raise ValueError(f"{path}:{line_no}: falta prompt o completion")
            rows.append(row)
    return rows


def generate_one(model, tokenizer, prompt: str, max_new_tokens: int) -> tuple[str, float]:
    import torch

    messages = [{"role": "user", "content": prompt}]
    rendered = tokenizer.apply_chat_template(
        messages, tokenize=False, add_generation_prompt=True
    )
    inputs = tokenizer(rendered, return_tensors="pt")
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


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True, help="ruta local al modelo base")
    parser.add_argument("--adapter", default=None, help="ruta al adaptador LoRA")
    parser.add_argument("--data", required=True, help="JSONL con prompt/completion")
    parser.add_argument("--label", required=True)
    parser.add_argument("--threads", type=int, default=3)
    parser.add_argument("--max-new-tokens", type=int, default=160)
    parser.add_argument("--compare-to", default=None)
    parser.add_argument("--out", required=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    import torch
    from peft import PeftModel
    from transformers import AutoModelForCausalLM, AutoTokenizer

    torch.set_num_threads(max(1, args.threads))
    torch.manual_seed(0)
    model_path = Path(args.model).resolve()
    data_path = Path(args.data).resolve()
    out_path = Path(args.out).resolve()
    if not model_path.exists():
        raise SystemExit(f"modelo no encontrado: {model_path}")
    if not data_path.exists():
        raise SystemExit(f"datos no encontrados: {data_path}")

    rows = read_jsonl(data_path)
    tokenizer = AutoTokenizer.from_pretrained(model_path, trust_remote_code=False)
    if tokenizer.pad_token_id is None:
        tokenizer.pad_token = tokenizer.eos_token
    model = AutoModelForCausalLM.from_pretrained(
        model_path,
        dtype=torch.float32,
        low_cpu_mem_usage=True,
        trust_remote_code=False,
    )
    adapter_path = None
    if args.adapter:
        adapter_path = Path(args.adapter).resolve()
        if not adapter_path.exists():
            raise SystemExit(f"adaptador no encontrado: {adapter_path}")
        model = PeftModel.from_pretrained(model, str(adapter_path))
    model.eval()

    started = time.perf_counter()
    items = []
    for index, row in enumerate(rows, 1):
        prompt = row["prompt"]
        prediction, elapsed = generate_one(
            model, tokenizer, prompt, args.max_new_tokens
        )
        metrics = score_prediction(prediction, row["completion"])
        items.append(
            {
                "id": row.get("id", f"row-{index:04d}"),
                "prompt_sha256": hashlib.sha256(prompt.encode("utf-8")).hexdigest(),
                "prediction": prediction,
                "gold": row["completion"],
                "elapsed_s": round(elapsed, 3),
                **metrics,
            }
        )
        print(
            f"[{index}/{len(rows)}] exact={metrics['exact_ok']} "
            f"json={metrics['json_ok']} tool={metrics['tool_ok']} t={elapsed:.2f}s",
            flush=True,
        )
    total_elapsed = time.perf_counter() - started

    payload: dict[str, Any] = {
        "schema": "lai.tool_json_eval.v1",
        "created_at": datetime.now(timezone.utc).isoformat(),
        "label": args.label,
        "model": str(model_path),
        "adapter": str(adapter_path) if adapter_path else None,
        "adapter_sha256": (
            sha256_file(adapter_path / "adapter_model.safetensors")
            if adapter_path and (adapter_path / "adapter_model.safetensors").exists()
            else None
        ),
        "data": str(data_path),
        "data_sha256": sha256_file(data_path),
        "n": len(items),
        "elapsed_s": round(total_elapsed, 3),
        "metrics": {
            "exact": summarize(items, "exact_ok"),
            "json": summarize(items, "json_ok"),
            "tool": summarize(items, "tool_ok"),
        },
        "items": items,
    }
    if args.compare_to:
        baseline = json.loads(Path(args.compare_to).read_text(encoding="utf-8"))
        payload["comparison"] = compare(baseline, payload)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    with out_path.open("w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=2, ensure_ascii=False)
        handle.write("\n")
    print(json.dumps(payload["metrics"], ensure_ascii=False))
    if "comparison" in payload:
        comparison = dict(payload["comparison"])
        comparison.pop("pairs", None)
        print(json.dumps(comparison, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
