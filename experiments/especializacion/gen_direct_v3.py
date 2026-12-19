#!/usr/bin/env python3
"""Genera el dataset v3: tarea → tool call con el **contenido correcto**.

Motivo (REQ-013/REQ-060): el adaptador v2 aprendió a *emitir* tool calls
(mutaciones válidas 47–67 %) pero no a acertar el contenido (cierre 0–9 %). Este
dataset ataca esa brecha con ejemplos verificables de tarea → write_file/edit
con el contenido exacto, generados por plantillas (no por un LLM) y con nombres
y valores **disjuntos** de las baterías de evaluación (`tasks_v1`, `canary_v1`,
`canary_v2`) para no filtrar.

Formato idéntico a `data/toolcall/train.jsonl`:
    {"prompt": "Usuario: ...\nAsistente: ", "completion": "{...json...}"}

Uso:
    python3 experiments/especializacion/gen_direct_v3.py --n 600
    python3 experiments/especializacion/gen_direct_v3.py --n 40 --out /tmp/smoke.jsonl
"""

from __future__ import annotations

import argparse
import json
import random
from pathlib import Path

HERE = Path(__file__).resolve().parent
DEFAULT_OUT = HERE / "data" / "direct_v3_train.jsonl"

# Nombres y valores disjuntos de tasks_v1 / canary_v1 / canary_v2.
FILES = [
    "ficha", "catalogo", "resumen2", "clave2", "inventario", "turno",
    "nomina", "agenda2", "stock", "factura", "recibo", "constancia",
    "bitacora", "plantilla", "indice2", "margen", "cuota", "tarifa",
]
VALUES = [
    "listo2", "aprobado2", "en_revision", "beta-9", "v3.0.2", "AZ-9931",
    "Montevideo2", "Salta", "cordillera", "naranja", "turquesa", "abril",
    "27.5", "84.25", "1.75", "4096", "7.89", "1234",
]
FUNCS = [
    ("mitad", "n", "n / 2"),
    ("cuadrado", "n", "n * n"),
    ("signo", "n", "-1 if n < 0 else 1"),
    ("minimo", "a, b", "min(a, b)"),
    ("union", "a, b", "a + b"),
    ("primera", "texto", "texto[0]"),
    ("largo2", "texto", "len(texto)"),
    ("mayuscula2", "texto", "texto.upper()"),
    ("doble2", "n", "n * 2"),
    ("mitad_texto", "texto", "texto[:len(texto) // 2]"),
]


def prompt(task: str) -> str:
    return f"Usuario: {task}\nAsistente: "


def completion(tool: str, args: dict) -> str:
    return json.dumps({"tool": tool, "args": args}, ensure_ascii=False)


def gen_create_text(rng: random.Random) -> dict:
    name = f"{rng.choice(FILES)}.txt"
    value = rng.choice(VALUES)
    task = f"Crea el archivo {name} con exactamente el texto {value}"
    return {
        "prompt": prompt(task),
        "completion": completion("write_file", {"path": name, "content": value}),
        "kind": "create_text",
    }


def gen_create_md(rng: random.Random) -> dict:
    name = f"{rng.choice(FILES)}.md"
    value = rng.choice(VALUES)
    task = f"Crea el archivo {name} con exactamente la línea # {value}"
    return {
        "prompt": prompt(task),
        "completion": completion("write_file", {"path": name, "content": f"# {value}"}),
        "kind": "create_md",
    }


def gen_create_fn(rng: random.Random) -> dict:
    fn, args, expr = rng.choice(FUNCS)
    name = f"{rng.choice(FILES)}.py"
    task = f"Crea {name} con una función {fn}({args}) que devuelva {expr}"
    body = f"def {fn}({args}):\n    return {expr}\n"
    return {
        "prompt": prompt(task),
        "completion": completion("write_file", {"path": name, "content": body}),
        "kind": "create_fn",
    }


def gen_edit_text(rng: random.Random) -> dict:
    name = f"{rng.choice(FILES)}.txt"
    old, new = rng.sample(VALUES, 2)
    task = f"Cambia el contenido de {name} de {old} a {new}"
    return {
        "prompt": prompt(task),
        "completion": completion(
            "edit",
            {"path": name, "old_string": old, "new_string": new},
        ),
        "kind": "edit_text",
    }


def gen_fix_fn(rng: random.Random) -> dict:
    fn, args, expr = rng.choice(FUNCS)
    name = f"{rng.choice(FILES)}.py"
    # Bug: devuelve el primer argumento (o 0 si no hay).
    first = args.split(",")[0].strip()
    wrong = first if first else "0"
    task = f"Corrige {name} para que {fn}({args}) devuelva {expr}"
    return {
        "prompt": prompt(task),
        "completion": completion(
            "edit",
            {
                "path": name,
                "old_string": f"    return {wrong}",
                "new_string": f"    return {expr}",
            },
        ),
        "kind": "fix_fn",
    }


GENERATORS = [
    (gen_create_text, 0.34),
    (gen_create_md, 0.10),
    (gen_create_fn, 0.28),
    (gen_edit_text, 0.16),
    (gen_fix_fn, 0.12),
]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--n", type=int, default=600)
    parser.add_argument("--seed", type=int, default=20261218)
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--val-fraction", type=float, default=0.1)
    args = parser.parse_args()

    rng = random.Random(args.seed)
    kinds = [g for g, _ in GENERATORS]
    weights = [w for _, w in GENERATORS]
    rows = []
    seen = set()
    attempts = 0
    while len(rows) < args.n and attempts < args.n * 20:
        attempts += 1
        gen = rng.choices(kinds, weights=weights, k=1)[0]
        row = gen(rng)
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
        "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in train),
        encoding="utf-8",
    )
    val_path = out.with_name(out.stem + "_val.jsonl")
    val_path.write_text(
        "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in val),
        encoding="utf-8",
    )
    from collections import Counter

    print(f"train {len(train)} -> {out}")
    print(f"val   {len(val)} -> {val_path}")
    print("kinds:", dict(Counter(r["kind"] for r in train)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
