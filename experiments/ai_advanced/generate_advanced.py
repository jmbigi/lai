#!/usr/bin/env python3
"""Currículo inicial de conocimiento avanzado de IA (REQ-013/REQ-062).

12 familias de funciones reales de IA/Deep Learning, con referencia ejecutable y
3 checks ocultos por tarea. El entrenamiento inicial de los modelos locales debe
ser conocimiento de IA avanzada (Regla Primera / Regla 19 / Regla 28).

Genera:
- train 480 (40/familia) + val 48 (4/familia)
- test 96 (8/familia), retenido
- dev 24 (2/familia), solo para calibrar dificultad antes del pre-registro
"""

from __future__ import annotations

import json
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "ai_curriculum"))
import generate_ood as base

HERE = Path(__file__).resolve().parent

FILES = dict(base.FILES)
STUBS = dict(base.STUBS)
SPECS = dict(base.SPECS)
REFERENCES = dict(base.REFERENCES)
CASES = dict(base.OOD_CASES)

FILES.update(
    {
        "attention_scores": "attention.py",
        "cross_entropy": "loss.py",
        "conv2d_valid": "conv.py",
        "max_pool2d": "pool.py",
        "precision_recall_f1": "metrics.py",
        "positional_encoding": "positional.py",
    }
)
STUBS.update(
    {
        "attention_scores": "def attention_scores(q, k):\n    return None\n",
        "cross_entropy": "def cross_entropy(logits, target):\n    return None\n",
        "conv2d_valid": "def conv2d_valid(image, kernel):\n    return None\n",
        "max_pool2d": "def max_pool2d(image):\n    return None\n",
        "precision_recall_f1": "def precision_recall_f1(y_true, y_pred):\n    return None\n",
        "positional_encoding": "def positional_encoding(seq_len, d_model):\n    return None\n",
    }
)
SPECS.update(
    {
        "attention_scores": "puntuaciones de atención q·k^T / sqrt(d).",
        "cross_entropy": "entropía cruzada estable: softmax con resta de max y -log(p[target]).",
        "conv2d_valid": "convolución 2D válida (sin padding): salida (h-kh+1, w-kw+1).",
        "max_pool2d": "max pooling 2x2 con stride 2; la entrada tiene dimensiones pares.",
        "precision_recall_f1": "precisión, recall y F1 binarios; división por cero -> 0.0.",
        "positional_encoding": "encoding posicional sinusoidal con sin en índices pares y cos en impares.",
    }
)
REFERENCES.update(
    {
        "attention_scores": (
            "import math\n\n"
            "def attention_scores(q, k):\n"
            "    d = len(q[0])\n"
            "    scale = 1.0 / math.sqrt(d)\n"
            "    return [\n"
            "        [sum(q[i][t] * k[j][t] for t in range(d)) * scale for j in range(len(k))]\n"
            "        for i in range(len(q))\n"
            "    ]\n"
        ),
        "cross_entropy": (
            "import math\n\n"
            "def cross_entropy(logits, target):\n"
            "    m = max(logits)\n"
            "    ex = [math.exp(v - m) for v in logits]\n"
            "    s = sum(ex)\n"
            "    return -(math.log(ex[target]) - math.log(s))\n"
        ),
        "conv2d_valid": (
            "def conv2d_valid(image, kernel):\n"
            "    h, w = len(image), len(image[0])\n"
            "    kh, kw = len(kernel), len(kernel[0])\n"
            "    out = []\n"
            "    for i in range(h - kh + 1):\n"
            "        row = []\n"
            "        for j in range(w - kw + 1):\n"
            "            total = 0.0\n"
            "            for a in range(kh):\n"
            "                for b in range(kw):\n"
            "                    total += image[i + a][j + b] * kernel[a][b]\n"
            "            row.append(total)\n"
            "        out.append(row)\n"
            "    return out\n"
        ),
        "max_pool2d": (
            "def max_pool2d(image):\n"
            "    h, w = len(image), len(image[0])\n"
            "    out = []\n"
            "    for i in range(0, h, 2):\n"
            "        row = []\n"
            "        for j in range(0, w, 2):\n"
            "            row.append(max(image[i][j], image[i][j + 1], image[i + 1][j], image[i + 1][j + 1]))\n"
            "        out.append(row)\n"
            "    return out\n"
        ),
        "precision_recall_f1": (
            "def precision_recall_f1(y_true, y_pred):\n"
            "    tp = sum(1 for t, p in zip(y_true, y_pred) if t == 1 and p == 1)\n"
            "    fp = sum(1 for t, p in zip(y_true, y_pred) if t == 0 and p == 1)\n"
            "    fn = sum(1 for t, p in zip(y_true, y_pred) if t == 1 and p == 0)\n"
            "    precision = tp / (tp + fp) if tp + fp else 0.0\n"
            "    recall = tp / (tp + fn) if tp + fn else 0.0\n"
            "    f1 = 2 * precision * recall / (precision + recall) if precision + recall else 0.0\n"
            "    return [precision, recall, f1]\n"
        ),
        "positional_encoding": (
            "import math\n\n"
            "def positional_encoding(seq_len, d_model):\n"
            "    pe = []\n"
            "    for pos in range(seq_len):\n"
            "        row = []\n"
            "        for i in range(d_model):\n"
            "            if i % 2 == 0:\n"
            "                row.append(math.sin(pos / (10000 ** (i / d_model))))\n"
            "            else:\n"
            "                row.append(math.cos(pos / (10000 ** ((i - 1) / d_model))))\n"
            "        pe.append(row)\n"
            "    return pe\n"
        ),
    }
)


def attention_case(rng):
    n_q, n_k, d = rng.randint(1, 3), rng.randint(1, 3), rng.randint(2, 3)
    q = [[rng.randint(-2, 2) for _ in range(d)] for _ in range(n_q)]
    k = [[rng.randint(-2, 2) for _ in range(d)] for _ in range(n_k)]
    scale = 1.0 / math.sqrt(d)
    out = [[sum(q[i][t] * k[j][t] for t in range(d)) * scale for j in range(n_k)] for i in range(n_q)]
    return q, k, out


def cross_entropy_case(rng):
    n = rng.randint(2, 5)
    logits = [rng.randint(-3, 3) for _ in range(n)]
    target = rng.randrange(n)
    m = max(logits)
    ex = [math.exp(v - m) for v in logits]
    s = sum(ex)
    out = -(math.log(ex[target]) - math.log(s))
    return logits, target, out


def conv2d_case(rng):
    h, w = rng.randint(3, 4), rng.randint(3, 4)
    kh, kw = rng.randint(2, min(3, h)), rng.randint(2, min(3, w))
    image = [[rng.randint(-2, 2) for _ in range(w)] for _ in range(h)]
    kernel = [[rng.randint(-2, 2) for _ in range(kw)] for _ in range(kh)]
    out = []
    for i in range(h - kh + 1):
        row = []
        for j in range(w - kw + 1):
            total = 0.0
            for a in range(kh):
                for b in range(kw):
                    total += image[i + a][j + b] * kernel[a][b]
            row.append(total)
        out.append(row)
    return image, kernel, out


def max_pool_case(rng):
    h, w = rng.choice([2, 4]), rng.choice([2, 4])
    image = [[rng.randint(-5, 5) for _ in range(w)] for _ in range(h)]
    out = []
    for i in range(0, h, 2):
        row = []
        for j in range(0, w, 2):
            row.append(max(image[i][j], image[i][j + 1], image[i + 1][j], image[i + 1][j + 1]))
        out.append(row)
    return image, out


def prf_case(rng):
    n = rng.randint(5, 8)
    y_true = [rng.randint(0, 1) for _ in range(n)]
    y_pred = [rng.randint(0, 1) for _ in range(n)]
    tp = sum(1 for t, p in zip(y_true, y_pred) if t == 1 and p == 1)
    fp = sum(1 for t, p in zip(y_true, y_pred) if t == 0 and p == 1)
    fn = sum(1 for t, p in zip(y_true, y_pred) if t == 1 and p == 0)
    precision = tp / (tp + fp) if tp + fp else 0.0
    recall = tp / (tp + fn) if tp + fn else 0.0
    f1 = 2 * precision * recall / (precision + recall) if precision + recall else 0.0
    return y_true, y_pred, [precision, recall, f1]


def positional_case(rng):
    seq_len = rng.randint(1, 4)
    d_model = rng.choice([2, 4])
    pe = []
    for pos in range(seq_len):
        row = []
        for i in range(d_model):
            if i % 2 == 0:
                row.append(math.sin(pos / (10000 ** (i / d_model))))
            else:
                row.append(math.cos(pos / (10000 ** ((i - 1) / d_model))))
        pe.append(row)
    return seq_len, d_model, pe


CASES.update(
    {
        "attention_scores": attention_case,
        "cross_entropy": cross_entropy_case,
        "conv2d_valid": conv2d_case,
        "max_pool2d": max_pool_case,
        "precision_recall_f1": prf_case,
        "positional_encoding": positional_case,
    }
)

FAMILIES = list(CASES)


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
    if name == "layernorm_forward":
        x, gamma, beta, _ = case
        return f"{x!r}, {gamma!r}, {beta!r}"
    if name == "attention_scores":
        q, k, _ = case
        return f"{q!r}, {k!r}"
    if name == "cross_entropy":
        logits, target, _ = case
        return f"{logits!r}, {target!r}"
    if name == "conv2d_valid":
        image, kernel, _ = case
        return f"{image!r}, {kernel!r}"
    if name == "max_pool2d":
        image, _ = case
        return f"{image!r}"
    if name == "precision_recall_f1":
        y_true, y_pred, _ = case
        return f"{y_true!r}, {y_pred!r}"
    seq_len, d_model, _ = case
    return f"{seq_len!r}, {d_model!r}"


def prompt_for(name: str, case: tuple) -> str:
    args = call_args(name, case)
    expected = case[-1]
    return (
        "Implementa en Python estándar (sin numpy/torch) la función "
        f"`{name}` en `{FILES[name]}`.\n"
        f"Especificación: {SPECS[name]}\n"
        f"Ejemplo: `{name}({args})` debe devolver `{expected!r}`.\n"
        "La entrada y la salida son listas/valores de Python. Devuelve solo el "
        "código completo del archivo, sin explicaciones."
    )


CHECK_PRELUDE = """import math
import sys
sys.path.insert(0, '.')

def _close(a, b, tol=1e-9):
    if isinstance(a, (list, tuple)) and isinstance(b, (list, tuple)):
        return len(a) == len(b) and all(_close(x, y, tol) for x, y in zip(a, b))
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return abs(a - b) <= tol
    return a == b
"""


def check_for(name: str, rng: random.Random) -> str:
    lines = [CHECK_PRELUDE.rstrip(), f"from {FILES[name][:-3]} import {name} as f"]
    for _ in range(3):
        case = CASES[name](rng)
        args = call_args(name, case)
        expected = case[-1]
        lines.append(f"got = f({args})")
        lines.append(f"assert _close(got, {expected!r}), (got, {expected!r})")
    lines.append("print('HIDDEN_OK')")
    return "\n".join(lines) + "\n"


def build(split: str, per_family: int, seed: int) -> list[dict]:
    rows = []
    for name in FAMILIES:
        for index in range(per_family):
            tag = {"train": "t", "val": "v", "test": "x", "dev": "d"}[split]
            case = CASES[name](random.Random(f"{name}-adv-{split}-example-{index}"))
            rows.append(
                {
                    "id": f"{name}-{tag}{index:02d}",
                    "family": name,
                    "files": {FILES[name]: STUBS[name]},
                    "task": prompt_for(name, case),
                    "completion": REFERENCES[name],
                    "check": check_for(name, random.Random(f"{name}-adv-{split}-hidden-{index}")),
                }
            )
    random.Random(seed).shuffle(rows)
    return rows


def main() -> int:
    train = build("train", 40, 20261223)
    val = build("val", 4, 20261224)
    test = build("test", 8, 20261225)
    dev = build("dev", 2, 20261226)
    (HERE / "train.jsonl").write_text(
        "".join(json.dumps({"prompt": r["task"], "completion": r["completion"], "family": r["family"]}, ensure_ascii=False) + "\n" for r in train),
        encoding="utf-8",
    )
    (HERE / "val.jsonl").write_text(
        "".join(json.dumps({"prompt": r["task"], "completion": r["completion"], "family": r["family"]}, ensure_ascii=False) + "\n" for r in val),
        encoding="utf-8",
    )
    for name, rows in (("test_tasks.json", test), ("dev_tasks.json", dev)):
        (HERE / name).write_text(
            "".join(
                json.dumps(
                    {
                        "id": r["id"],
                        "family": r["family"],
                        "file": next(iter(r["files"])),
                        "stub": next(iter(r["files"].values())),
                        "prompt": r["task"],
                        "check": r["check"],
                    },
                    ensure_ascii=False,
                )
                + "\n"
                for r in rows
            ),
            encoding="utf-8",
        )
    print(f"train={len(train)} val={len(val)} test={len(test)} dev={len(dev)} families={len(FAMILIES)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
