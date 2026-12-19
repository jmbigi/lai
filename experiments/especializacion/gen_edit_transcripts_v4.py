#!/usr/bin/env python3
"""Dataset v4: transcripciones «tarea + contenido leído → edición exacta».

Motivo (medido): el adaptador v3 añadió ejemplos tarea → edit **sin dar el
contenido del archivo**; el modelo no podía saber el `old_string` y aprendió a
alucinarlo. En el canario v2 v3 bajó las mutaciones válidas de 51,2 % a 24,3 %.

Aquí cada ejemplo incluye la transcripción real del bucle:
    Usuario: <tarea>
    Asistente: {"tool":"read_file","args":{"path":X}}
    Herramienta (read_file):
    <contenido del archivo>
    Asistente:  -> completion: {"tool":"edit","args":{"path":X,"old_string":...,"new_string":...}}

Así el modelo aprende a **copiar el fragmento exacto del archivo leído** y
cambiarlo, que es la habilidad que falta. Nombres y valores son disjuntos de las
baterías de evaluación.

Uso: python3 experiments/especializacion/gen_edit_transcripts_v4.py --n 420
"""

from __future__ import annotations

import argparse
import json
import random
from pathlib import Path

HERE = Path(__file__).resolve().parent
DEFAULT_OUT = HERE / "data" / "transcripts_v4_train.jsonl"

FILES = [
    "cobro", "envio", "clientes", "proveedor", "deposito", "medidor",
    "factura2", "remito", "planilla", "talonario", "cheque", "resumen3",
]
NAMES = ["ana", "bruno", "carla", "diego", "elena", "fabi", "gabi", "hugo"]
NUMS = [3, 7, 11, 14, 21, 33, 45, 58, 64, 77, 90, 108]


def prompt_transcript(task: str, path: str, content: str) -> str:
    return (
        f"Usuario: {task}\n"
        f'Asistente: {{"tool":"read_file","args":{{"path":"{path}"}}}}\n'
        f"Herramienta (read_file):\n{content}\n"
        "Asistente: "
    )


def completion_edit(path: str, old: str, new: str) -> str:
    return json.dumps(
        {"tool": "edit", "args": {"path": path, "old_string": old, "new_string": new}},
        ensure_ascii=False,
    )


def gen_fix_return(rng: random.Random) -> dict:
    path = f"{rng.choice(FILES)}.py"
    fn = rng.choice(["valor", "total", "precio", "stock", "saldo", "cuota"])
    n = rng.choice(NUMS)
    wrong = rng.choice([0, 1, -1, 999])
    content = f"def {fn}():\n    return {wrong}\n"
    task = f"Corrige {path} para que {fn}() devuelva {n}"
    new_line = f"    return {n}"
    old_line = f"    return {wrong}"
    return {
        "prompt": prompt_transcript(task, path, content),
        "completion": completion_edit(path, old_line, new_line),
        "kind": "fix_return",
    }


def gen_change_number(rng: random.Random) -> dict:
    path = f"{rng.choice(FILES)}.txt"
    path = path.replace(".txt", ".cfg")
    old, new = rng.sample(NUMS, 2)
    content = f"limite={old}\nmodo=seguro\n"
    task = f"Cambia en {path} el valor de limite de {old} a {new}"
    return {
        "prompt": prompt_transcript(task, path, content),
        "completion": completion_edit(path, f"limite={old}", f"limite={new}"),
        "kind": "change_number",
    }


def gen_change_word(rng: random.Random) -> dict:
    path = f"{rng.choice(FILES)}.txt"
    old, new = rng.sample(NAMES, 2)
    content = f"responsable={old}\n"
    task = f"Cambia en {path} el responsable de {old} a {new}"
    return {
        "prompt": prompt_transcript(task, path, content),
        "completion": completion_edit(path, f"responsable={old}", f"responsable={new}"),
        "kind": "change_word",
    }


def gen_rename_fn(rng: random.Random) -> dict:
    path = f"{rng.choice(FILES)}.py"
    old = rng.choice(["calcular", "obtener", "procesar", "generar"])
    new = rng.choice(["computar", "recuperar", "transformar", "crear"])
    content = f"def {old}(x):\n    return x\n"
    task = f"Renombra en {path} la función {old} a {new}"
    return {
        "prompt": prompt_transcript(task, path, content),
        "completion": completion_edit(path, f"def {old}(x):", f"def {new}(x):"),
        "kind": "rename_fn",
    }


def gen_change_operator(rng: random.Random) -> dict:
    path = f"{rng.choice(FILES)}.py"
    fn = rng.choice(["sumar", "restar", "multiplicar"])
    a, b = rng.sample(NUMS, 2)
    content = f"def {fn}(a, b):\n    return a - b\n"
    task = f"Corrige {path} para que {fn}({a}, {b}) devuelva {a + b}"
    return {
        "prompt": prompt_transcript(task, path, content),
        "completion": completion_edit(path, "    return a - b", "    return a + b"),
        "kind": "change_operator",
    }


GENERATORS = [
    (gen_fix_return, 0.34),
    (gen_change_number, 0.22),
    (gen_change_word, 0.18),
    (gen_rename_fn, 0.14),
    (gen_change_operator, 0.12),
]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--n", type=int, default=420)
    parser.add_argument("--seed", type=int, default=20261218)
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--val-fraction", type=float, default=0.1)
    args = parser.parse_args()

    rng = random.Random(args.seed)
    kinds = [g for g, _ in GENERATORS]
    weights = [w for _, w in GENERATORS]
    rows: list[dict] = []
    seen: set[tuple[str, str]] = set()
    attempts = 0
    while len(rows) < args.n and attempts < args.n * 20:
        attempts += 1
        row = rng.choices(kinds, weights=weights, k=1)[0](rng)
        key = (row["prompt"], row["completion"])
        if key in seen:
            continue
        seen.add(key)
        rows.append(row)

    rng.shuffle(rows)
    n_val = max(1, int(len(rows) * args.val_fraction))
    val, train = rows[:n_val], rows[n_val:]

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(
        "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in train), encoding="utf-8"
    )
    val_path = out.with_name(out.stem + "_val.jsonl")
    val_path.write_text(
        "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in val), encoding="utf-8"
    )
    from collections import Counter

    print(f"train {len(train)} -> {out}")
    print(f"val   {len(val)} -> {val_path}")
    print("kinds:", dict(Counter(r["kind"] for r in train)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
