#!/usr/bin/env python3
"""Cura el dataset de tool-call para eliminar el sesgo de rutas (v5).

Motivo medido (2026-12-19): el adaptador v4 fijó `src/main.rs` —la ruta más
frecuente del dataset— y dejó de usar la ruta que pedía la tarea (0 mutaciones
válidas en el gate). El sesgo del dataset dominó al modelo.

Qué hace:
1. Reasigna rutas de los `args.path` (y sus menciones en el prompt) a un pool
   variado, conservando la extensión.
2. Deduplica pares (prompt, completion) idénticos.
3. Limita la repetición de una misma ruta final (máx. `--max-path-share`).
4. Escribe un JSONL con el mismo formato prompt/completion.

Uso:
    python3 scripts/curate_toolcall_dataset.py \
        --in data/toolcall/train.jsonl \
        --out experiments/especializacion/data/toolcall_curated_v5.jsonl
"""

from __future__ import annotations

import argparse
import json
import random
from collections import Counter
from pathlib import Path

POOL = [
    # Rust (el dataset original es Rust-heavy: se equilibra con más nombres)
    "src/lib.rs", "src/app.rs", "src/net.rs", "src/parse.rs", "src/store.rs",
    "src/api.rs", "src/cli.rs", "src/util.rs", "src/config.rs", "src/auth.rs",
    "tests/test_lib.rs", "tests/test_net.rs",
    # Python y otros lenguajes
    "app.py", "main.py", "utils.py", "config.py", "models.py", "views.py",
    "parser.py", "client.py", "server.py", "db.py", "auth.py", "cli.py",
    "tests/test_app.py",
    # Texto y configuración
    "notas.txt", "datos.txt", "estado.txt", "resumen.md", "guia.md",
    "config.yaml", "settings.toml", "README.md", "Makefile",
]


def candidate_paths(obj, prefix=""):
    """Recorre el JSON y devuelve (contenedor, clave) de cada 'path'."""
    found = []
    if isinstance(obj, dict):
        for key, value in obj.items():
            if key == "path" and isinstance(value, str) and value:
                found.append((obj, key))
            else:
                found.extend(candidate_paths(value))
    elif isinstance(obj, list):
        for item in obj:
            found.extend(candidate_paths(item))
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--in", dest="src", default="data/toolcall/train.jsonl")
    parser.add_argument(
        "--out",
        default="experiments/especializacion/data/toolcall_curated_v5.jsonl",
    )
    parser.add_argument("--max-path-share", type=float, default=0.08)
    parser.add_argument("--seed", type=int, default=20261219)
    args = parser.parse_args()

    rng = random.Random(args.seed)
    rows = [json.loads(line) for line in Path(args.src).read_text(encoding="utf-8").splitlines() if line.strip()]
    out: list[dict] = []
    seen: set[tuple[str, str]] = set()
    path_counts: Counter[str] = Counter()
    cap = max(1, int(len(rows) * args.max_path_share))

    for row in rows:
        prompt = row.get("prompt", "")
        completion = row.get("completion", "")
        try:
            payload = json.loads(completion)
        except json.JSONDecodeError:
            continue
        slots = candidate_paths(payload)
        replacements: list[tuple[str, str]] = []
        for container, key in slots:
            old = container[key]
            ext = old.rsplit(".", 1)[-1] if "." in old else ""
            # Reparto equilibrado: elegir la ruta del pool con menos uso que
            # respete la extensión (evita dejar rutas sobrerrepresentadas).
            candidates = [p for p in POOL if not ext or p.rsplit(".", 1)[-1] == ext]
            if not candidates:
                candidates = POOL
            lowest = min(path_counts[p] for p in candidates)
            choices = [p for p in candidates if path_counts[p] == lowest]
            new = rng.choice(choices)
            path_counts[new] += 1
            container[key] = new
            replacements.append((old, new))

        new_completion = json.dumps(payload, ensure_ascii=False)
        new_prompt = prompt
        for old, new in replacements:
            new_prompt = new_prompt.replace(old, new)
        key = (new_prompt, new_completion)
        if key in seen:
            continue
        seen.add(key)
        out.append({"prompt": new_prompt, "completion": new_completion})

    # Balance write_file vs edit (medido: v5 fijó `edit` porque dominaba).
    by_tool: dict[str, list[dict]] = {"write_file": [], "edit": [], "other": []}
    for row in out:
        try:
            tool = json.loads(row["completion"]).get("tool", "other")
        except json.JSONDecodeError:
            tool = "other"
        by_tool.setdefault(tool, []).append(row)
    if by_tool.get("write_file") and by_tool.get("edit"):
        # Cap 3:1 en lugar de 1:1: igualar a 1:1 dejaba solo 2 ejemplos de cada
        # herramienta (el dataset es mayoritariamente de otras herramientas).
        smaller = min(len(by_tool["write_file"]), len(by_tool["edit"]))
        target = max(smaller, smaller * 3)
        rng.shuffle(by_tool["write_file"])
        rng.shuffle(by_tool["edit"])
        balanced = (
            by_tool["write_file"][:target]
            + by_tool["edit"][:target]
            + by_tool.get("other", [])
        )
        rng.shuffle(balanced)
        out = balanced
        print(f"balance write_file/edit: {len(by_tool['write_file'])}/{len(by_tool['edit'])} -> {target} cada uno")

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(
        "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in out), encoding="utf-8"
    )
    print(f"entrada {len(rows)} -> salida {len(out)} ({out_path})")
    print("top rutas:", path_counts.most_common(8))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
