#!/usr/bin/env python3
"""Currículo sintético verificado de funciones de IA (REQ-062).

4 familias (linear_forward, relu_backward, sgd_step, mlp_forward) con 40
instancias de train y 10 de test por familia. Cada instancia trae un ejemplo en
el prompt, una referencia y un check con 3 casos ocultos distintos del ejemplo.
"""

from __future__ import annotations

import json
import random
from pathlib import Path

HERE = Path(__file__).resolve().parent

REFERENCES = {
    "linear_forward": (
        "def linear_forward(x, w, b):\n"
        "    return [\n"
        "        float(b[i] + sum(w[i][j] * x[j] for j in range(len(x))))\n"
        "        for i in range(len(w))\n"
        "    ]\n"
    ),
    "relu_backward": (
        "def relu_backward(dout, x):\n"
        "    return [d if value > 0 else 0.0 for d, value in zip(dout, x)]\n"
    ),
    "sgd_step": (
        "def sgd_step(params, grads, lr):\n"
        "    return [p - lr * g for p, g in zip(params, grads)]\n"
    ),
    "mlp_forward": (
        "def mlp_forward(x, w1, b1, w2, b2):\n"
        "    hidden = [\n"
        "        max(0.0, b1[i] + sum(w1[i][j] * x[j] for j in range(len(x))))\n"
        "        for i in range(len(w1))\n"
        "    ]\n"
        "    return [\n"
        "        b2[i] + sum(w2[i][j] * hidden[j] for j in range(len(hidden)))\n"
        "        for i in range(len(w2))\n"
        "    ]\n"
    ),
}

STUBS = {
    "linear_forward": "def linear_forward(x, w, b):\n    return None\n",
    "relu_backward": "def relu_backward(dout, x):\n    return None\n",
    "sgd_step": "def sgd_step(params, grads, lr):\n    return None\n",
    "mlp_forward": "def mlp_forward(x, w1, b1, w2, b2):\n    return None\n",
}

FILES = {
    "linear_forward": "linear.py",
    "relu_backward": "relu.py",
    "sgd_step": "sgd.py",
    "mlp_forward": "mlp.py",
}

SPECS = {
    "linear_forward": "y_i = b[i] + suma_j w[i][j]*x[j].",
    "relu_backward": "devuelve dout[i] si x[i] > 0, si no 0.0.",
    "sgd_step": "devuelve params[i] - lr*grads[i].",
    "mlp_forward": "2 capas: ReLU en la oculta y salida lineal.",
}


def linear_case(rng: random.Random) -> tuple[list, list, list, list]:
    n_in = rng.randint(2, 4)
    n_out = rng.randint(1, 3)
    x = [rng.randint(-3, 3) for _ in range(n_in)]
    w = [[rng.randint(-3, 3) for _ in range(n_in)] for _ in range(n_out)]
    b = [rng.randint(-2, 2) for _ in range(n_out)]
    out = [float(b[i] + sum(w[i][j] * x[j] for j in range(n_in))) for i in range(n_out)]
    return x, w, b, out


def relu_case(rng: random.Random) -> tuple[list, list, list]:
    n = rng.randint(3, 5)
    dout = [rng.randint(-3, 3) for _ in range(n)]
    x = [rng.randint(-3, 3) for _ in range(n)]
    out = [float(d) if v > 0 else 0.0 for d, v in zip(dout, x)]
    return dout, x, out


def sgd_case(rng: random.Random) -> tuple[list, list, float, list]:
    n = rng.randint(2, 4)
    params = [rng.randint(-4, 4) for _ in range(n)]
    grads = [rng.randint(0, 3) for _ in range(n)]
    lr = rng.choice([0.01, 0.05, 0.1, 0.2, 0.5])
    out = [p - lr * g for p, g in zip(params, grads)]
    return params, grads, lr, out


def mlp_case(rng: random.Random) -> tuple[list, list, list, list, list, list]:
    x = [rng.randint(-3, 3) for _ in range(2)]
    w1 = [[rng.randint(-3, 3) for _ in range(2)] for _ in range(2)]
    b1 = [rng.randint(-2, 2) for _ in range(2)]
    w2 = [[rng.randint(-3, 3) for _ in range(2)]]
    b2 = [rng.randint(-2, 2)]
    hidden = [max(0.0, b1[i] + sum(w1[i][j] * x[j] for j in range(2))) for i in range(2)]
    out = [float(b2[0] + sum(w2[0][j] * hidden[j] for j in range(2)))]
    return x, w1, b1, w2, b2, out


CASES = {
    "linear_forward": linear_case,
    "relu_backward": relu_case,
    "sgd_step": sgd_case,
    "mlp_forward": mlp_case,
}


def call_args(name: str, case: tuple) -> str:
    if name == "linear_forward":
        x, w, b, _ = case
        return f"{x!r}, {w!r}, {b!r}"
    if name == "relu_backward":
        dout, x, _ = case
        return f"{dout!r}, {x!r}"
    if name == "sgd_step":
        params, grads, lr, _ = case
        return f"{params!r}, {grads!r}, {lr!r}"
    x, w1, b1, w2, b2, _ = case
    return f"{x!r}, {w1!r}, {b1!r}, {w2!r}, {b2!r}"


def check_for(name: str, rng: random.Random) -> str:
    lines = ["import math", "import sys", "sys.path.insert(0, '.')"]
    lines.append(f"from {FILES[name][:-3]} import {name} as f")
    for _ in range(3):
        case = CASES[name](rng)
        args = call_args(name, case)
        expected = case[-1]
        lines.append(f"got = f({args})")
        lines.append(
            f"assert isinstance(got, list) and len(got) == len({expected!r}), "
            f"(got, {expected!r})"
        )
        lines.append(
            f"assert all(abs(a - b) < 1e-9 for a, b in zip(got, {expected!r})), (got, {expected!r})"
        )
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


def prompt_for(name: str, case: tuple) -> str:
    args = call_args(name, case)
    expected = case[-1]
    return (
        "Implementa en Python estándar (sin numpy/torch) la función "
        f"`{name}` en `{FILES[name]}`.\n"
        f"Especificación: {SPECS[name]}\n"
        f"Ejemplo: `{name}({args})` debe devolver `{expected!r}`.\n"
        "La entrada y la salida son listas de Python. Devuelve solo el código "
        "completo del archivo, sin explicaciones."
    )


def main() -> int:
    train_rows = []
    test_tasks = []
    for name in REFERENCES:
        for index in range(40):
            rng = random.Random(f"{name}-train-{index}")
            case = CASES[name](rng)
            train_rows.append(
                {
                    "family": name,
                    "prompt": prompt_for(name, case),
                    "completion": REFERENCES[name],
                }
            )
        for index in range(10):
            rng = random.Random(f"{name}-test-{index}")
            example = CASES[name](random.Random(f"{name}-example-{index}"))
            test_tasks.append(
                {
                    "id": f"{name}-test-{index}",
                    "family": name,
                    "files": {FILES[name]: STUBS[name]},
                    "task": prompt_for(name, example),
                    "check": check_for(name, random.Random(f"{name}-hidden-{index}")),
                }
            )
    (HERE / "train.jsonl").write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in train_rows),
        encoding="utf-8",
    )
    (HERE / "test_tasks.json").write_text(
        json.dumps({"tasks": test_tasks}, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print(f"train={len(train_rows)} test={len(test_tasks)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
