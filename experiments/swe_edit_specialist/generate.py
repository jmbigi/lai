#!/usr/bin/env python3
"""Currículo SWE sintético de edición/parche (S4, categoría 14).

Genera tareas con un archivo Python con bug, un issue, un test que falla y el
diff unified de referencia. Entrena al especialista a devolver el diff; la
evaluación lo aplica con `patch` y ejecuta tests ocultos. Datos 100% locales y
verificables; no se usan instancias de SWE-bench para entrenar.
"""

from __future__ import annotations

import difflib
import json
import random
from pathlib import Path

HERE = Path(__file__).resolve().parent


def spec(base, buggy, correct, cases, example):
    return {
        "base": base,
        "buggy": buggy,
        "correct": correct,
        "cases": cases,
        "example": example,
    }


SPECS = {
    "off_by_one": [
        spec(
            "listar_hasta",
            "def {name}(n):\n    return list(range(1, n))\n",
            "def {name}(n):\n    return list(range(1, n + 1))\n",
            [("0", [], "eq"), ("1", [1], "eq"), ("5", [1, 2, 3, 4, 5], "eq")],
            ("3", [1, 2, 3], "eq"),
        ),
        spec(
            "sumar_hasta",
            "def {name}(n):\n    return sum(range(1, n))\n",
            "def {name}(n):\n    return sum(range(1, n + 1))\n",
            [("0", 0, "eq"), ("1", 1, "eq"), ("10", 55, "eq")],
            ("4", 10, "eq"),
        ),
        spec(
            "ultimos",
            "def {name}(xs, k):\n    return xs[-k - 1:]\n",
            "def {name}(xs, k):\n    return xs[-k:]\n",
            [("[1, 2, 3], 2", [2, 3], "eq"), ("[1], 1", [1], "eq"), ("[], 1", [], "eq")],
            ("[1, 2, 3, 4], 2", [3, 4], "eq"),
        ),
    ],
    "wrong_operator": [
        spec(
            "sumar",
            "def {name}(a, b):\n    return a - b\n",
            "def {name}(a, b):\n    return a + b\n",
            [("2, 3", 5, "eq"), ("-1, 1", 0, "eq"), ("0, 0", 0, "eq")],
            ("4, 5", 9, "eq"),
        ),
        spec(
            "multiplicar",
            "def {name}(a, b):\n    return a + b\n",
            "def {name}(a, b):\n    return a * b\n",
            [("2, 3", 6, "eq"), ("-2, 4", -8, "eq"), ("0, 5", 0, "eq")],
            ("3, 4", 12, "eq"),
        ),
        spec(
            "es_par",
            "def {name}(n):\n    return n % 2 == 1\n",
            "def {name}(n):\n    return n % 2 == 0\n",
            [("2", True, "eq"), ("3", False, "eq"), ("0", True, "eq")],
            ("4", True, "eq"),
        ),
    ],
    "wrong_return": [
        spec(
            "doble",
            "def {name}(n):\n    resultado = n * 2\n    return n\n",
            "def {name}(n):\n    return n * 2\n",
            [("2", 4, "eq"), ("-3", -6, "eq"), ("0", 0, "eq")],
            ("5", 10, "eq"),
        ),
        spec(
            "longitud",
            "def {name}(xs):\n    return xs\n",
            "def {name}(xs):\n    return len(xs)\n",
            [("[1, 2, 3]", 3, "eq"), ("[]", 0, "eq"), ("[0]", 1, "eq")],
            ("[1, 2]", 2, "eq"),
        ),
        spec(
            "invertir",
            "def {name}(texto):\n    return texto\n",
            "def {name}(texto):\n    return texto[::-1]\n",
            [("'abc'", "cba", "eq"), ("''", "", "eq"), ("'a'", "a", "eq")],
            ("'hola'", "aloh", "eq"),
        ),
    ],
    "wrong_condition": [
        spec(
            "clasificar",
            "def {name}(n):\n    if n >= 0:\n        return 'positivo'\n    if n <= 0:\n        return 'negativo'\n    return 'cero'\n",
            "def {name}(n):\n    if n > 0:\n        return 'positivo'\n    if n < 0:\n        return 'negativo'\n    return 'cero'\n",
            [("1", "positivo", "eq"), ("0", "cero", "eq"), ("-1", "negativo", "eq")],
            ("2", "positivo", "eq"),
        ),
        spec(
            "mayor_de_edad",
            "def {name}(edad):\n    return edad > 18\n",
            "def {name}(edad):\n    return edad >= 18\n",
            [("17", False, "eq"), ("18", True, "eq"), ("20", True, "eq")],
            ("19", True, "eq"),
        ),
        spec(
            "en_rango",
            "def {name}(x, lo, hi):\n    return lo < x < hi\n",
            "def {name}(x, lo, hi):\n    return lo <= x <= hi\n",
            [("1, 1, 3", True, "eq"), ("3, 1, 3", True, "eq"), ("4, 1, 3", False, "eq")],
            ("2, 1, 3", True, "eq"),
        ),
    ],
    "missing_guard": [
        spec(
            "dividir",
            "def {name}(a, b):\n    return a / b\n",
            "def {name}(a, b):\n    if b == 0:\n        return None\n    return a / b\n",
            [("4, 2", 2.0, "float"), ("5, 0", None, "none"), ("0, 3", 0.0, "float")],
            ("10, 2", 5.0, "float"),
        ),
        spec(
            "primero",
            "def {name}(xs):\n    return xs[0]\n",
            "def {name}(xs):\n    return xs[0] if xs else None\n",
            [("[1, 2]", 1, "eq"), ("[]", None, "none"), ("[0]", 0, "eq")],
            ("[3, 4]", 3, "eq"),
        ),
        spec(
            "promedio_seguro",
            "def {name}(xs):\n    return sum(xs) / len(xs)\n",
            "def {name}(xs):\n    return None if not xs else sum(xs) / len(xs)\n",
            [("[1, 2]", 1.5, "float"), ("[]", None, "none"), ("[4]", 4.0, "float")],
            ("[2, 4]", 3.0, "float"),
        ),
    ],
    "wrong_index": [
        spec(
            "segundo",
            "def {name}(xs):\n    return xs[0]\n",
            "def {name}(xs):\n    return xs[1]\n",
            [("[1, 2, 3]", 2, "eq"), ("[5, 6]", 6, "eq"), ("[9, 8, 7]", 8, "eq")],
            ("[10, 20, 30]", 20, "eq"),
        ),
        spec(
            "ultimo",
            "def {name}(xs):\n    return xs[0]\n",
            "def {name}(xs):\n    return xs[-1]\n",
            [("[1, 2, 3]", 3, "eq"), ("[5, 6]", 6, "eq"), ("[9]", 9, "eq")],
            ("[10, 20, 30]", 30, "eq"),
        ),
        spec(
            "mitad",
            "def {name}(xs):\n    return xs[len(xs) // 2 - 1]\n",
            "def {name}(xs):\n    return xs[len(xs) // 2]\n",
            [("[1, 2, 3]", 2, "eq"), ("[1, 2, 3, 4]", 3, "eq"), ("[5]", 5, "eq")],
            ("[10, 20, 30]", 20, "eq"),
        ),
    ],
}

FAMILIES = list(SPECS)


def make_diff(buggy: str, correct: str, file_name: str = "module.py") -> str:
    diff = difflib.unified_diff(
        buggy.splitlines(True),
        correct.splitlines(True),
        fromfile="a/" + file_name,
        tofile="b/" + file_name,
    )
    return "".join(diff)


def check_for(name: str, cases) -> str:
    lines = ["import sys", "sys.path.insert(0, '.')", f"from module import {name}"]
    for args, expected, kind in cases:
        lines.append(f"_got = {name}({args})")
        if kind == "none":
            lines.append("assert _got is None, _got")
        elif kind == "float":
            lines.append(f"assert abs(_got - {expected!r}) < 1e-9, (_got, {expected!r})")
        else:
            lines.append(f"assert _got == {expected!r}, (_got, {expected!r})")
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


def example_assert(name: str, example) -> str:
    args, expected, kind = example
    if kind == "none":
        return f"{name}({args}) is None"
    if kind == "float":
        return f"abs({name}({args}) - {expected!r}) < 1e-9"
    return f"{name}({args}) == {expected!r}"


def prompt_for(name: str, buggy: str, example) -> str:
    return (
        "Repositorio: module.py\n"
        f"Issue: corrige la función `{name}`; el test `{example_assert(name, example)}` falla.\n\n"
        f"Código actual:\n```python\n{buggy}```\n"
        "Devuelve SOLO un diff unified que corrija el issue, con cabeceras "
        "`--- a/module.py` y `+++ b/module.py`. No expliques."
    )


def build(split: str, per_family: int, seed: int) -> list[dict]:
    rows = []
    for family in FAMILIES:
        specs = SPECS[family]
        for index in range(per_family):
            s = specs[index % len(specs)]
            tag = {"train": "t", "val": "v", "test": "x", "dev": "d"}[split]
            name = f"{s['base']}_{tag}{index:02d}"
            buggy = s["buggy"].format(name=name)
            correct = s["correct"].format(name=name)
            rows.append(
                {
                    "id": f"{family}-{tag}{index:02d}",
                    "family": family,
                    "name": name,
                    "prompt": prompt_for(name, buggy, s["example"]),
                    "diff": make_diff(buggy, correct),
                    "buggy": buggy,
                    "correct": correct,
                    "check": check_for(name, s["cases"]),
                }
            )
    random.Random(seed).shuffle(rows)
    return rows


def main() -> int:
    train = build("train", 40, 20261223)
    val = build("val", 6, 20261224)
    test = build("test", 10, 20261225)
    dev = build("dev", 2, 20261226)
    (HERE / "train.jsonl").write_text(
        "".join(
            json.dumps({"prompt": r["prompt"], "completion": r["diff"], "family": r["family"]}, ensure_ascii=False) + "\n"
            for r in train
        ),
        encoding="utf-8",
    )
    (HERE / "val.jsonl").write_text(
        "".join(
            json.dumps({"prompt": r["prompt"], "completion": r["diff"], "family": r["family"]}, ensure_ascii=False) + "\n"
            for r in val
        ),
        encoding="utf-8",
    )
    for name, rows in (("test_tasks.jsonl", test), ("dev_tasks.jsonl", dev)):
        (HERE / name).write_text(
            "".join(
                json.dumps({k: r[k] for k in ("id", "family", "name", "prompt", "diff", "buggy", "correct", "check")}, ensure_ascii=False) + "\n"
                for r in rows
            ),
            encoding="utf-8",
        )
    print(f"train={len(train)} val={len(val)} test={len(test)} dev={len(dev)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
