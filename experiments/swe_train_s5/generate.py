#!/usr/bin/env python3
"""S5a: currículo de parches con contexto realista (archivo largo + distractores).

Reutiliza las familias y referencias de S4, pero el prompt incluye un módulo más
realista: docstring, imports y varias funciones no relacionadas. El diff sigue
siendo pequeño; el objetivo es que el modelo localice y parchee dentro de
contexto, no en una función aislada. Held-out por instancia (misma familia).
"""

from __future__ import annotations

import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "swe_edit_specialist"))
import generate as s4  # noqa: E402

HEADER = '''"""Módulo de utilidades de ejemplo.

Contiene funciones auxiliares y una función que debe corregirse.
"""
'''

DISTRACTORES = [
    "def util_suma(xs):\n    return sum(xs)\n",
    "def util_maximo(xs):\n    return max(xs) if xs else None\n",
    "def util_invertir(xs):\n    return list(reversed(xs))\n",
    "def util_contar(xs, valor):\n    return xs.count(valor)\n",
    "def util_pares(xs):\n    return [x for x in xs if x % 2 == 0]\n",
    "def util_normalizar(xs):\n    total = sum(xs)\n    return [x / total for x in xs] if total else []\n",
]


def prompt_for(name: str, buggy_module: str, example) -> str:
    return (
        "Repositorio: module.py (contiene funciones auxiliares; no las toques).\n"
        f"Issue: corrige la función `{name}`; el test `{s4.example_assert(name, example)}` falla.\n\n"
        f"Código actual de module.py:\n```python\n{buggy_module}```\n"
        "Devuelve SOLO un diff unified que corrija el issue, con cabeceras "
        "`--- a/module.py` y `+++ b/module.py`. No expliques."
    )


def build(split: str, per_family: int, seed: int) -> list[dict]:
    rows = []
    for family in s4.FAMILIES:
        specs = s4.SPECS[family]
        for index in range(per_family):
            s = specs[index % len(specs)]
            tag = {"train": "t", "val": "v", "test": "x", "dev": "d"}[split]
            name = f"{s['base']}_{tag}{index:02d}"
            buggy_target = s["buggy"].format(name=name)
            correct_target = s["correct"].format(name=name)
            chosen = random.Random(f"{family}-{split}-{index}").sample(
                DISTRACTORES, k=3
            )
            buggy_module = HEADER + "\n" + "\n".join(chosen) + "\n" + buggy_target
            correct_module = HEADER + "\n" + "\n".join(chosen) + "\n" + correct_target
            rows.append(
                {
                    "id": f"{family}-{tag}{index:02d}",
                    "family": family,
                    "name": name,
                    "prompt": prompt_for(name, buggy_module, s["example"]),
                    "diff": s4.make_diff(buggy_module, correct_module),
                    "completion": s4.make_diff(buggy_module, correct_module),
                    "buggy": buggy_module,
                    "correct": correct_module,
                    "check": s4.check_for(name, s["cases"]),
                }
            )
    random.Random(seed).shuffle(rows)
    return rows


def main() -> int:
    train = build("train", 40, 20261223)
    val = build("val", 4, 20261224)
    test = build("test", 10, 20261225)
    dev = build("dev", 2, 20261226)
    for name, rows, fields in (
        ("train.jsonl", train, ("prompt", "completion", "family")),
        ("val.jsonl", val, ("prompt", "completion", "family")),
        ("test_tasks.jsonl", test, ("id", "family", "name", "prompt", "diff", "buggy", "correct", "check")),
        ("dev_tasks.jsonl", dev, ("id", "family", "name", "prompt", "diff", "buggy", "correct", "check")),
    ):
        (HERE / name).write_text(
            "".join(
                json.dumps({k: r[k] for k in fields}, ensure_ascii=False) + "\n"
                for r in rows
            ),
            encoding="utf-8",
        )
    print(f"train={len(train)} val={len(val)} test={len(test)} dev={len(dev)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
