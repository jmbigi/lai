#!/usr/bin/env python3
"""Genera un conjunto de control objetivo y verificable para la auditoría de
olvido (REQ-048 / R1).

Por qué sintético: no hay C-Eval/CMMLU en disco y no se puede descargar sin
salir de la Regla 0. Un conjunto cuyas respuestas se **calculan** tiene una
ventaja: es imposible que esté contaminado por el entrenamiento del modelo en el
sentido de «la respuesta está memorizada sin entender la tarea»; y es
reproducible byte a byte a partir de la semilla.

Límite declarado (se imprime y se escribe en el manifiesto): mide capacidades
básicas (aritmética, cadenas, orden, semántica de código), **no** conocimiento
del mundo. Solo detecta pérdida grave. Para detectar 2-3 pp hacen falta
≈3.136 ítems de conocimiento real.

Uso:
    python3 scripts/make_control_set.py --n 400 --out experiments/forgetting/control.jsonl
"""

from __future__ import annotations

import argparse
import json
import random
from pathlib import Path

LETTERS = ["A", "B", "C", "D"]


def _arith(rng: random.Random) -> tuple[str, list[str], str]:
    a, b = rng.randint(2, 99), rng.randint(2, 99)
    op = rng.choice(["+", "-", "*"])
    value = {"+": a + b, "-": a - b, "*": a * b}[op]
    question = f"¿Cuál es el resultado de {a} {op} {b}?"
    wrong = {value + rng.choice([-3, -2, -1, 1, 2, 3]) for _ in range(12)}
    wrong.discard(value)
    options = list(wrong)[:3]
    while len(options) < 3:
        options.append(value + rng.randint(4, 20))
    choices = options + [value]
    rng.shuffle(choices)
    return question, [str(c) for c in choices], LETTERS[choices.index(value)]


def _string(rng: random.Random) -> tuple[str, list[str], str]:
    word = "".join(rng.choice("abcdefghij") for _ in range(rng.randint(5, 9)))
    kind = rng.choice(["reverse", "upper", "length"])
    if kind == "reverse":
        value = word[::-1]
        question = f"¿Cuál es la cadena '{word}' invertida?"
    elif kind == "upper":
        value = word.upper()
        question = f"¿Cuál es la cadena '{word}' en mayúsculas?"
    else:
        value = str(len(word))
        question = f"¿Cuántos caracteres tiene la cadena '{word}'?"
    distractors = set()
    while len(distractors) < 3:
        if kind == "length":
            distractors.add(str(rng.randint(3, 12)))
        else:
            shuffled = list(word)
            rng.shuffle(shuffled)
            candidate = "".join(shuffled)
            if kind == "upper":
                candidate = candidate.upper()
            if candidate != value:
                distractors.add(candidate)
    choices = list(distractors) + [value]
    rng.shuffle(choices)
    return question, choices, LETTERS[choices.index(value)]


def _ordering(rng: random.Random) -> tuple[str, list[str], str]:
    numbers = rng.sample(range(1, 200), 4)
    if rng.random() < 0.5:
        question = f"¿Cuál de estos números es el mayor: {', '.join(map(str, numbers))}?"
        value = max(numbers)
    else:
        question = f"¿Cuál de estos números es el menor: {', '.join(map(str, numbers))}?"
        value = min(numbers)
    choices = [str(n) for n in numbers]
    return question, choices, LETTERS[choices.index(str(value))]


def _code(rng: random.Random) -> tuple[str, list[str], str]:
    kind = rng.choice(["range", "index", "slice", "len"])
    if kind == "range":
        start, stop = rng.randint(0, 5), rng.randint(6, 20)
        value = list(range(start, stop))
        question = f"En Python, ¿qué devuelve list(range({start}, {stop}))?"
        correct = f"[{value[0]}, ..., {value[-1]}] ({len(value)} elementos)"
        options = [
            f"[{value[0]}, ..., {value[-1]}] ({len(value) - 1} elementos)",
            f"[{value[0] + 1}, ..., {value[-1]}] ({len(value)} elementos)",
            f"[]",
        ]
    elif kind == "index":
        # Alfabeto amplio y palabra con caracteres distintos: si no, no hay tres
        # distractores válidos y el validador rechaza el ítem (le pasó a la
        # primera versión: «se esperan 4 opciones, hay 3»).
        alphabet = "abcdefghijklmnopqrstuvwxyz"
        length = rng.randint(4, 8)
        word = "".join(rng.sample(alphabet, length))
        idx = rng.randrange(len(word))
        value = word[idx]
        question = f"En Python, ¿qué devuelve '{word}'[{idx}]?"
        correct = f"'{value}'"
        options = [f"'{c}'" for c in rng.sample([c for c in alphabet if c != value], 3)]
    elif kind == "slice":
        word = "".join(rng.choice("abcdefgh") for _ in range(rng.randint(5, 8)))
        idx = rng.randrange(1, len(word))
        value = word[:idx]
        question = f"En Python, ¿qué devuelve '{word}'[:{idx}]?"
        correct = f"'{value}'"
        options = [f"'{word[idx:]}'", f"'{word}'", f"'{word[: idx + 1]}'"]
        # Sin duplicados con la respuesta correcta.
        options = [o for o in options if o != correct]
        while len(options) < 3:
            options.append(f"'{word[::-1]}'")
    else:
        text = "".join(rng.choice("abc") for _ in range(rng.randint(3, 9)))
        value = len(text)
        question = f"En Python, ¿qué devuelve len('{text}')?"
        correct = str(value)
        options = [str(value + 1), str(value - 1), "0"]
    choices = options + [correct]
    rng.shuffle(choices)
    return question, choices, LETTERS[choices.index(correct)]


GENERATORS = [_arith, _string, _ordering, _code]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--n", type=int, default=400, help="número de ítems")
    parser.add_argument("--seed", type=int, default=20261209, help="semilla")
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("experiments/forgetting/control.jsonl"),
        help="ruta de salida",
    )
    args = parser.parse_args()

    if args.n < 4:
        parser.error("--n debe ser al menos 4")

    rng = random.Random(args.seed)
    rows: list[dict[str, object]] = []
    seen: set[str] = set()
    attempts = 0
    while len(rows) < args.n:
        attempts += 1
        if attempts > args.n * 50:
            raise SystemExit("no se pudieron generar ítems únicos; sube --n o cambia la semilla")
        generator = GENERATORS[len(rows) % len(GENERATORS)]
        question, choices, answer = generator(rng)
        if question in seen:
            continue
        seen.add(question)
        rows.append(
            {
                "id": f"ctl-{len(rows) + 1:05d}",
                "question": question,
                "choices": choices,
                "answer": answer,
            }
        )

    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8") as handle:
        for row in rows:
            handle.write(json.dumps(row, ensure_ascii=False) + "\n")

    print(f"Escritos {len(rows)} ítems en {args.out} (semilla {args.seed}).")
    print(
        "Límite: mide capacidades básicas (aritmética, cadenas, orden, código), "
        "NO conocimiento del mundo."
    )
    print(
        "Para detectar 2,5 pp hacen falta ≈3.136 ítems de conocimiento real; "
        "este conjunto solo detecta olvido severo."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
