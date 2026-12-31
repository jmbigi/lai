#!/usr/bin/env python3
"""Currículo de reparación verificado (categoría 13, REQ-060).

8 familias de bugs. Cada tarea muestra un archivo con un bug y un test que falla;
la completion es el archivo corregido. Los checks ocultos (3 por tarea) usan
casos distintos del ejemplo y comprueban el resultado real.

Genera train/val/test/dev con nombres de función disjuntos:
- train 320 (40/familia)
- val 32 (4/familia)
- test 80 (10/familia), retenido
- dev 24 (3/familia), solo para calibrar dificultad antes del pre-registro
"""

from __future__ import annotations

import json
import random
from pathlib import Path

HERE = Path(__file__).resolve().parent


def spec(base, buggy, correct, cases, example):
    """cases: lista de (args_repr, expected, kind) con kind 'eq'|'float'|'none'."""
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
            "def {name}(xs, k):\n    if k <= 0:\n        return []\n    return xs[-k - 1:]\n",
            "def {name}(xs, k):\n    if k <= 0:\n        return []\n    return xs[-k:]\n",
            [
                ("[1, 2, 3], 2", [2, 3], "eq"),
                ("[1], 1", [1], "eq"),
                ("[], 1", [], "eq"),
            ],
            ("[1, 2, 3, 4], 2", [3, 4], "eq"),
        ),
        spec(
            "contar_hasta",
            "def {name}(n):\n    return len(range(1, n))\n",
            "def {name}(n):\n    return len(range(1, n + 1))\n",
            [("0", 0, "eq"), ("1", 1, "eq"), ("7", 7, "eq")],
            ("3", 3, "eq"),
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
        spec(
            "promedio",
            "def {name}(xs):\n    return sum(xs) // len(xs)\n",
            "def {name}(xs):\n    return sum(xs) / len(xs)\n",
            [("[1, 2]", 1.5, "float"), ("[2, 4]", 3.0, "float"), ("[1, 1, 1]", 1.0, "float")],
            ("[1, 2, 3]", 2.0, "float"),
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
        spec(
            "es_vocal",
            "def {name}(c):\n    return c in 'aeiou'\n",
            "def {name}(c):\n    return c.lower() in 'aeiou'\n",
            [("'a'", True, "eq"), ("'E'", True, "eq"), ("'z'", False, "eq")],
            ("'i'", True, "eq"),
        ),
    ],
    "wrong_init": [
        spec(
            "producto",
            "def {name}(xs):\n    total = 0\n    for x in xs:\n        total *= x\n    return total\n",
            "def {name}(xs):\n    total = 1\n    for x in xs:\n        total *= x\n    return total\n",
            [("[2, 3]", 6, "eq"), ("[5]", 5, "eq"), ("[]", 1, "eq")],
            ("[2, 3, 4]", 24, "eq"),
        ),
        spec(
            "maximo",
            "def {name}(xs):\n    return max(xs, default=0)\n",
            "def {name}(xs):\n    return max(xs) if xs else None\n",
            [("[-5, -2]", -2, "eq"), ("[0]", 0, "eq"), ("[]", None, "none")],
            ("[-1, -2]", -1, "eq"),
        ),
        spec(
            "suma_pares",
            "def {name}(xs):\n    total = 1\n    for x in xs:\n        if x % 2 == 0:\n            total += x\n    return total\n",
            "def {name}(xs):\n    total = 0\n    for x in xs:\n        if x % 2 == 0:\n            total += x\n    return total\n",
            [("[2, 4]", 6, "eq"), ("[1, 3]", 0, "eq"), ("[]", 0, "eq")],
            ("[2, 3, 4]", 6, "eq"),
        ),
        spec(
            "contar_positivos",
            "def {name}(xs):\n    total = 1\n    for x in xs:\n        if x > 0:\n            total += 1\n    return total\n",
            "def {name}(xs):\n    total = 0\n    for x in xs:\n        if x > 0:\n            total += 1\n    return total\n",
            [("[1, 2]", 2, "eq"), ("[-1]", 0, "eq"), ("[]", 0, "eq")],
            ("[1, -2, 3]", 2, "eq"),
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
        spec(
            "area_rectangulo",
            "def {name}(ancho, alto):\n    return ancho + alto\n",
            "def {name}(ancho, alto):\n    return ancho * alto\n",
            [("2, 3", 6, "eq"), ("0, 5", 0, "eq"), ("1, 1", 1, "eq")],
            ("4, 5", 20, "eq"),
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
        spec(
            "penultimo",
            "def {name}(xs):\n    return xs[-1]\n",
            "def {name}(xs):\n    return xs[-2]\n",
            [("[1, 2, 3]", 2, "eq"), ("[5, 6]", 5, "eq"), ("[9, 8, 7]", 8, "eq")],
            ("[10, 20, 30]", 20, "eq"),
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
        spec(
            "raiz_segura",
            "def {name}(n):\n    return n ** 0.5\n",
            "def {name}(n):\n    return None if n < 0 else n ** 0.5\n",
            [("4", 2.0, "float"), ("-1", None, "none"), ("0", 0.0, "float")],
            ("9", 3.0, "float"),
        ),
    ],
    "wrong_accumulator": [
        spec(
            "suma_acumulada",
            "def {name}(xs):\n    total = 0\n    out = []\n    for x in xs:\n        out.append(total)\n        total += x\n    return out\n",
            "def {name}(xs):\n    total = 0\n    out = []\n    for x in xs:\n        total += x\n        out.append(total)\n    return out\n",
            [("[1, 2, 3]", [1, 3, 6], "eq"), ("[]", [], "eq"), ("[5]", [5], "eq")],
            ("[2, 3]", [2, 5], "eq"),
        ),
        spec(
            "producto_acumulado",
            "def {name}(xs):\n    out = []\n    for x in xs:\n        total = 1\n        total *= x\n        out.append(total)\n    return out\n",
            "def {name}(xs):\n    total = 1\n    out = []\n    for x in xs:\n        total *= x\n        out.append(total)\n    return out\n",
            [("[2, 3]", [2, 6], "eq"), ("[4]", [4], "eq"), ("[]", [], "eq")],
            ("[2, 3, 4]", [2, 6, 24], "eq"),
        ),
        spec(
            "max_acumulado",
            "def {name}(xs):\n    best = 0\n    out = []\n    for x in xs:\n        best = max(best, x)\n        out.append(best)\n    return out\n",
            "def {name}(xs):\n    if not xs:\n        return []\n    best = xs[0]\n    out = []\n    for x in xs:\n        best = max(best, x)\n        out.append(best)\n    return out\n",
            [("[-5, -2]", [-5, -2], "eq"), ("[3, 1]", [3, 3], "eq"), ("[]", [], "eq")],
            ("[-1, -2]", [-1, -1], "eq"),
        ),
        spec(
            "contar_acumulado",
            "def {name}(xs):\n    count = 0\n    out = []\n    for x in xs:\n        out.append(count)\n        if x > 0:\n            count += 1\n    return out\n",
            "def {name}(xs):\n    count = 0\n    out = []\n    for x in xs:\n        if x > 0:\n            count += 1\n        out.append(count)\n    return out\n",
            [("[1, 2]", [1, 2], "eq"), ("[-1, 1]", [0, 1], "eq"), ("[]", [], "eq")],
            ("[1, -1, 2]", [1, 1, 2], "eq"),
        ),
    ],
}

FAMILIES = list(SPECS)


def render_code(template: str, name: str) -> str:
    return template.format(name=name)


def check_for(name: str, file_name: str, cases) -> str:
    lines = ["import sys", "sys.path.insert(0, '.')", f"from {file_name[:-3]} import {name}"]
    for args, expected, kind in cases:
        lines.append(f"_got = {name}({args})")
        if kind == "none":
            lines.append(f"assert _got is None, _got")
        elif kind == "float":
            lines.append(f"assert abs(_got - {expected!r}) < 1e-9, (_got, {expected!r})")
        else:
            lines.append(f"assert _got == {expected!r}, (_got, {expected!r})")
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


def prompt_for(name: str, file_name: str, buggy: str, example) -> str:
    args, expected, kind = example
    if kind == "none":
        test_line = f"{name}({args}) is None"
    elif kind == "float":
        test_line = f"abs({name}({args}) - {expected!r}) < 1e-9"
    else:
        test_line = f"{name}({args}) == {expected!r}"
    return (
        f"Corrige el archivo {file_name}. La función {name} falla este test:\n"
        f"assert {test_line}\n\n"
        f"Código actual:\n{buggy}\n"
        "Devuelve solo el archivo completo corregido, sin explicaciones."
    )


def build(split: str, per_family: int, seed: int) -> list[dict]:
    rows = []
    for family in FAMILIES:
        specs = SPECS[family]
        for index in range(per_family):
            s = specs[index % len(specs)]
            tag = "t" if split == "train" else ("v" if split == "val" else ("x" if split == "test" else "d"))
            name = f"{s['base']}_{tag}{index:02d}"
            file_name = f"{family}_{tag}{index:02d}.py"
            buggy = render_code(s["buggy"], name)
            correct = render_code(s["correct"], name)
            example = s["example"]
            rows.append(
                {
                    "family": family,
                    "id": f"{family}-{tag}{index:02d}",
                    "name": name,
                    "file": file_name,
                    "buggy": buggy,
                    "correct": correct,
                    "cases": s["cases"],
                    "prompt": prompt_for(name, file_name, buggy, example),
                    "check": check_for(name, file_name, s["cases"]),
                }
            )
    rng = random.Random(seed)
    rng.shuffle(rows)
    return rows


def write_jsonl(path: Path, rows: list[dict], fields: tuple[str, ...]) -> None:
    path.write_text(
        "".join(json.dumps({k: r[k] for k in fields}, ensure_ascii=False) + "\n" for r in rows),
        encoding="utf-8",
    )


def main() -> int:
    train = build("train", 40, 20261223)
    val = build("val", 4, 20261224)
    test = build("test", 10, 20261225)
    dev = build("dev", 3, 20261226)
    write_jsonl(HERE / "train.jsonl", train, ("prompt", "correct", "family"))
    write_jsonl(HERE / "val.jsonl", val, ("prompt", "correct", "family"))
    write_jsonl(
        HERE / "test_tasks.json",
        test,
        ("id", "family", "file", "buggy", "correct", "prompt", "check"),
    )
    write_jsonl(
        HERE / "dev_tasks.json",
        dev,
        ("id", "family", "file", "buggy", "correct", "prompt", "check"),
    )
    print(f"train={len(train)} val={len(val)} test={len(test)} dev={len(dev)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
