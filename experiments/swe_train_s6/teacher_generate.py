#!/usr/bin/env python3
"""Destilación S6b: profesor local 7B genera parches verificados para entrenar 3B.

No usa cloud. Split piloto: 10 tareas de test_tasks para generar trayectorias y
10 distintas para evaluar. Solo los parches que aplican y pasan pytest entran.
"""

from __future__ import annotations

import json
import sys
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import eval_swe  # noqa: E402

BASE_URL = "http://127.0.0.1:11434/v1/chat/completions"
MODEL = "qwen2.5-coder:7b"


def chat(system: str, user: str) -> str:
    payload = {
        "model": MODEL,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "temperature": 0,
        "max_tokens": 1200,
    }
    request = urllib.request.Request(
        BASE_URL,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=600) as response:
        data = json.loads(response.read().decode("utf-8"))
    return data["choices"][0]["message"]["content"]


def main() -> int:
    tasks = [json.loads(line) for line in (HERE / "test_tasks.jsonl").read_text(encoding="utf-8").splitlines() if line.strip()]
    teacher_tasks = tasks[::2]
    heldout = tasks[1::2]
    (HERE / "heldout_s6b.jsonl").write_text(
        "".join(json.dumps(t, ensure_ascii=False) + "\n" for t in heldout),
        encoding="utf-8",
    )
    rows = []
    for task in teacher_tasks:
        system = "Eres un experto en Python. Devuelve solo el diff solicitado."
        full_file = task["buggy"]
        user = (
            f"Repositorio: {task['file']}\n"
            f"Issue: corrige la función; el test `{task['test_file']}` falla.\n\n"
            f"Código actual:\n```python\n{full_file}```\n"
            "Devuelve SOLO un diff unified que corrija el issue, con cabeceras "
            f"`--- a/{task['file']}` y `+++ b/{task['file']}`. No expliques."
        )
        answer = chat(system, user)
        diff = eval_swe.extract_diff(answer)
        root = eval_swe.materialize(task, task["buggy"])
        applied, detail = eval_swe.apply_diff(root, diff)
        ok = applied and eval_swe.run_tests(root, task["test_file"])[0]
        print(f"{'VERDE' if ok else 'ROJO'} {task['id']} diff={len(diff)}B {detail[:80]}")
        if ok:
            rows.append(
                {
                    "prompt": task["prompt"],
                    "completion": diff,
                    "family": task["family"],
                }
            )
    (HERE / "teacher_verified.jsonl").write_text(
        "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows),
        encoding="utf-8",
    )
    base = [json.loads(line) for line in (HERE / "train.jsonl").read_text(encoding="utf-8").splitlines()]
    combined = base + rows
    (HERE / "train_s6b.jsonl").write_text(
        "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in combined),
        encoding="utf-8",
    )
    print(f"teacher_verified={len(rows)} combined={len(combined)} heldout={len(heldout)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
