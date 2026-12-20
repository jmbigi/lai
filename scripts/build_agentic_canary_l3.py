#!/usr/bin/env python3
"""Construye `canary_L3.json`: 96 tareas de confirmación externa independiente.

16 familias nuevas (CANARY4), disjuntas de FLYWHEEL, L1 (CANARY), L2 (CANARY2)
y de los guardianes del servicio (CANARY3); 6 variantes por familia con los 5
estilos de L1. Se valida 96/96 referencia y 96/96 rota antes de escribir.

Uso: python3 scripts/build_agentic_canary_l3.py
"""

from __future__ import annotations

import argparse
import hashlib
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from agentic_family_bank import CANARY4, FLYWHEEL, CANARY, CANARY2, CANARY3  # noqa: E402
from data_flywheel import make_bank_task  # noqa: E402

OUT = ROOT / "experiments" / "agentic_ab" / "canary_L3.json"
SEED = 20261240
VARIANTS = 6
STYLES = [
    "En {file}.py define {op} que, dado x, entregue {desc}",
    "Necesito una función {op}(x) en {file}.py; debe retornar {desc}",
    "Añade {op} a {file}.py: recibe x y su resultado es {desc}",
    "En el archivo {file}.py, escribe una función {op} cuya salida sea {desc}",
    "Función requerida en {file}.py: {op}(x) -> {desc}",
]


def build_tasks(style_set: str = "l1", prefix: str = "n") -> list[dict]:
    tasks: list[dict] = []
    for family_index, family in enumerate(CANARY4):
        op, desc, _expr, _sample = family
        for variant in range(VARIANTS):
            rng = random.Random(SEED + family_index * 100 + variant)
            spec = make_bank_task(rng, family)
            file_name = next(iter(spec["files"]))
            if style_set == "l1":
                style = STYLES[(family_index + variant) % len(STYLES)]
                task_text = style.format(file=file_name, op=op, desc=desc)
            else:
                task_text = spec["task"]
            tasks.append(
                {
                    "id": f"{prefix}{family_index + 1:02d}v{variant + 1}",
                    "kind": spec["kind"],
                    "family": spec["family"],
                    "task": task_text,
                    "files": spec["files"],
                    "check": spec["check"],
                }
            )
    return tasks


def validate(tasks: list[dict]) -> None:
    by_op = {item[0]: item for item in CANARY4}
    for task in tasks:
        op = task["kind"]
        expr = by_op[op][2]
        file_name = next(iter(task["files"]))
        for body, should_pass in (
            (f"def {op}(x):\n    return {expr}\n", True),
            (f"def {op}(x):\n    return None\n", False),
        ):
            with tempfile.TemporaryDirectory(prefix="l3_") as tmp:
                workspace = Path(tmp)
                (workspace / file_name).write_text(body, encoding="utf-8")
                check = workspace / "check.py"
                check.write_text(task["check"], encoding="utf-8")
                proc = subprocess.run(
                    [sys.executable, str(check)], cwd=workspace,
                    capture_output=True, text=True, timeout=60,
                )
                passed = proc.returncode == 0 and "HIDDEN_OK" in proc.stdout
                if passed != should_pass:
                    raise SystemExit(
                        f"validación fallida en {task['id']} ({op}): "
                        f"esperaba pasar={should_pass}, obtuvo {passed}"
                    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--style-set", choices=["l1", "training"], default="l1")
    parser.add_argument("--prefix", default="n")
    parser.add_argument("--out", default=str(OUT))
    args = parser.parse_args(argv)
    out = Path(args.out)
    families = {item[0] for item in CANARY4}
    for name, bank in (("L1", CANARY), ("L2", CANARY2), ("guard", CANARY3), ("train", FLYWHEEL)):
        overlap = families & {item[0] for item in bank}
        if overlap:
            raise SystemExit(f"CANARY4 se solapa con {name}: {sorted(overlap)}")
    tasks = build_tasks(args.style_set, args.prefix)
    validate(tasks)
    body = json.dumps(
        {
            "schema": "lai.agentic_ab_tasks.v1",
            "created_at": "2026-12-20",
            "role": f"canary_L3_independent_confirmation_{args.style_set}",
            "preregistration": "DOCS/PREREGISTRO_L3_2026-12-20.md",
            "count": len(tasks),
            "families": len(CANARY4),
            "tasks": tasks,
        },
        indent=2,
        ensure_ascii=False,
    ) + "\n"
    out.write_text(body, encoding="utf-8")
    digest = hashlib.sha256(body.encode()).hexdigest()
    (out.parent / f"{out.stem}_manifest.json").write_text(
        json.dumps(
            {
                "created_at": "2026-12-20",
                "tasks": len(tasks),
                "families": len(CANARY4),
                "variants_per_family": VARIANTS,
                "sha256": digest,
                "validated": "96/96 referencia pasa; 96/96 roto falla",
            },
            indent=2,
            ensure_ascii=False,
        ) + "\n",
        encoding="utf-8",
    )
    print(f"{out} tasks={len(tasks)} sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())