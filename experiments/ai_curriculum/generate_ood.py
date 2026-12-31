#!/usr/bin/env python3
"""Genera el test OOD/transferencia del currículo IA (REQ-062).

- 40 tareas OOD de las 4 familias entrenadas (10/familia), con formas y valores
  fuera de la distribución de train (p. ej. MLP 3-5 entradas, 3-5 ocultas,
  1-3 salidas; train solo vio 2-2-1).
- 20 tareas de 2 familias nunca vistas en train (`softmax`,
  `layernorm_forward`) para medir transferencia cero-shot.
- Cada tarea tiene 3 checks ocultos con semillas propias y comprueba tipo,
  longitud y valores. No se usa para entrenar ni elegir checkpoint.
"""

from __future__ import annotations

import json
import random
from pathlib import Path

import generate as base

HERE = Path(__file__).resolve().parent

FILES = dict(base.FILES)
FILES.update({"softmax": "softmax.py", "layernorm_forward": "layernorm.py"})

STUBS = dict(base.STUBS)
STUBS.update(
    {
        "softmax": "def softmax(x):\n    return None\n",
        "layernorm_forward": "def layernorm_forward(x, gamma, beta, eps=1e-5):\n    return None\n",
    }
)

SPECS = dict(base.SPECS)
SPECS.update(
    {
        "softmax": (
            "devuelve softmax(x) estable: resta max(x), aplica exp y divide "
            "por la suma."
        ),
        "layernorm_forward": (
            "normaliza x por media y varianza (eps=1e-5), y aplica "
            "gamma[i]*normalizado + beta[i]."
        ),
    }
)

REFERENCES = dict(base.REFERENCES)
REFERENCES.update(
    {
        "softmax": (
            "import math\n\n"
            "def softmax(x):\n"
            "    m = max(x)\n"
            "    ex = [math.exp(v - m) for v in x]\n"
            "    s = sum(ex)\n"
            "    return [v / s for v in ex]\n"
        ),
        "layernorm_forward": (
            "import math\n\n"
            "def layernorm_forward(x, gamma, beta, eps=1e-5):\n"
            "    n = len(x)\n"
            "    mean = sum(x) / n\n"
            "    var = sum((v - mean) ** 2 for v in x) / n\n"
            "    inv = 1.0 / math.sqrt(var + eps)\n"
            "    return [(v - mean) * inv * gamma[i] + beta[i] for i, v in enumerate(x)]\n"
        ),
    }
)


def linear_ood(rng: random.Random):
    n_in = rng.randint(5, 7)
    n_out = rng.randint(3, 5)
    x = [rng.randint(-9, 9) for _ in range(n_in)]
    w = [[rng.randint(-9, 9) for _ in range(n_in)] for _ in range(n_out)]
    b = [rng.randint(-5, 5) for _ in range(n_out)]
    out = [float(b[i] + sum(w[i][j] * x[j] for j in range(n_in))) for i in range(n_out)]
    return x, w, b, out


def relu_ood(rng: random.Random):
    n = rng.randint(8, 12)
    dout = [rng.randint(-9, 9) for _ in range(n)]
    x = [rng.randint(-9, 9) for _ in range(n)]
    out = [float(d) if v > 0 else 0.0 for d, v in zip(dout, x)]
    return dout, x, out


def sgd_ood(rng: random.Random):
    n = rng.randint(6, 10)
    params = [rng.randint(-10, 10) for _ in range(n)]
    grads = [rng.randint(-5, 5) for _ in range(n)]
    lr = rng.choice([0.0, 0.001, 0.03, 0.25, 1.0])
    out = [p - lr * g for p, g in zip(params, grads)]
    return params, grads, lr, out


def mlp_ood(rng: random.Random):
    n_in = rng.randint(3, 5)
    n_hid = rng.randint(3, 5)
    n_out = rng.randint(1, 3)
    x = [rng.randint(-5, 5) for _ in range(n_in)]
    w1 = [[rng.randint(-5, 5) for _ in range(n_in)] for _ in range(n_hid)]
    b1 = [rng.randint(-3, 3) for _ in range(n_hid)]
    w2 = [[rng.randint(-5, 5) for _ in range(n_hid)] for _ in range(n_out)]
    b2 = [rng.randint(-3, 3) for _ in range(n_out)]
    hidden = [
        max(0.0, b1[i] + sum(w1[i][j] * x[j] for j in range(n_in)))
        for i in range(n_hid)
    ]
    out = [
        float(b2[i] + sum(w2[i][j] * hidden[j] for j in range(n_hid)))
        for i in range(n_out)
    ]
    return x, w1, b1, w2, b2, out


def softmax_ood(rng: random.Random):
    import math

    n = rng.randint(4, 8)
    x = [rng.randint(-5, 5) for _ in range(n)]
    m = max(x)
    ex = [math.exp(v - m) for v in x]
    s = sum(ex)
    out = [v / s for v in ex]
    return x, out


def layernorm_ood(rng: random.Random):
    import math

    n = rng.randint(4, 8)
    x = [rng.randint(-5, 5) / 2.0 for _ in range(n)]
    gamma = [rng.choice([0.5, 1.0, 1.5]) for _ in range(n)]
    beta = [rng.randint(-2, 2) / 2.0 for _ in range(n)]
    eps = 1e-5
    mean = sum(x) / n
    var = sum((v - mean) ** 2 for v in x) / n
    inv = 1.0 / math.sqrt(var + eps)
    out = [(v - mean) * inv * gamma[i] + beta[i] for i, v in enumerate(x)]
    return x, gamma, beta, out


OOD_CASES = {
    "linear_forward": linear_ood,
    "relu_backward": relu_ood,
    "sgd_step": sgd_ood,
    "mlp_forward": mlp_ood,
    "softmax": softmax_ood,
    "layernorm_forward": layernorm_ood,
}

TOLERANCE = {
    "linear_forward": 1e-9,
    "relu_backward": 1e-9,
    "sgd_step": 1e-9,
    "mlp_forward": 1e-9,
    "softmax": 1e-6,
    "layernorm_forward": 1e-6,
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
    if name == "mlp_forward":
        x, w1, b1, w2, b2, _ = case
        return f"{x!r}, {w1!r}, {b1!r}, {w2!r}, {b2!r}"
    if name == "softmax":
        x, _ = case
        return f"{x!r}"
    x, gamma, beta, _ = case
    return f"{x!r}, {gamma!r}, {beta!r}"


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


def check_for(name: str, rng: random.Random) -> str:
    tol = TOLERANCE[name]
    lines = ["import math", "import sys", "sys.path.insert(0, '.')"]
    lines.append(f"from {FILES[name][:-3]} import {name} as f")
    for _ in range(3):
        case = OOD_CASES[name](rng)
        args = call_args(name, case)
        expected = case[-1]
        lines.append(f"got = f({args})")
        lines.append(
            f"assert isinstance(got, list) and len(got) == len({expected!r}), "
            f"(got, {expected!r})"
        )
        lines.append(
            f"assert all(abs(a - b) < {tol} for a, b in zip(got, {expected!r})), "
            f"(got, {expected!r})"
        )
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


def main() -> int:
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed-tag", default="", help="etiqueta para semillas nuevas")
    parser.add_argument("--out", default="ood_tasks.json")
    args = parser.parse_args()
    tag = f"{args.seed_tag}-" if args.seed_tag else ""
    tasks = []
    trained = ["linear_forward", "relu_backward", "sgd_step", "mlp_forward"]
    unseen = ["softmax", "layernorm_forward"]
    for group, families, prefix in (
        ("ood", trained, "ood"),
        ("transfer", unseen, "transfer"),
    ):
        for name in families:
            for index in range(10):
                example = OOD_CASES[name](
                    random.Random(f"{name}-{prefix}-{tag}example-{index}")
                )
                tasks.append(
                    {
                        "id": f"{name}-{prefix}-{index}",
                        "family": name,
                        "group": group,
                        "files": {FILES[name]: STUBS[name]},
                        "task": prompt_for(name, example),
                        "check": check_for(
                            name,
                            random.Random(f"{name}-{prefix}-{tag}hidden-{index}"),
                        ),
                    }
                )
    payload = {
        "schema": "lai.ai_curriculum.ood.v1",
        "seed_tag": args.seed_tag,
        "tasks": tasks,
    }
    out_path = Path(args.out)
    if not out_path.is_absolute():
        out_path = HERE / out_path
    out_path.write_text(
        json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"ood={sum(1 for t in tasks if t['group'] == 'ood')} "
          f"transfer={sum(1 for t in tasks if t['group'] == 'transfer')} -> {out_path.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
