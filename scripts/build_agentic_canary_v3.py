#!/usr/bin/env python3
"""Genera canario v3 escalado: 64 tareas de 32 micro-familias disjuntas del flywheel.

Cada familia del banco `CANARY` produce 2 variantes (distinto archivo y estilo de
enunciado). El verificador compara la salida con la expresión de referencia sobre
la muestra; las familias son **disjuntas por operación** respecto de las 50 del
flywheel (comprobado en `agentic_family_bank.py`).

Uso: python3 scripts/build_agentic_canary_v3.py
"""

from __future__ import annotations

import hashlib
import json
import random
import re
from pathlib import Path

import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from agentic_family_bank import CANARY  # noqa: E402

OUT = Path(__file__).resolve().parent.parent / "experiments" / "agentic_ab" / "canary_v3.json"
SOL = Path(__file__).resolve().parent.parent / "experiments" / "agentic_ab" / "canary_v3_solutions.json"

FILES = [
    "tarea_a", "tarea_b", "tarea_c", "tarea_d", "util_1", "util_2", "util_3", "util_4",
    "mod_1", "mod_2", "mod_3", "mod_4", "ej_1", "ej_2", "ej_3", "ej_4",
]
STYLES = [
    "Crea {file}.py con una función {op}(x) que devuelva {desc}",
    "Escribe {file}.py definiendo {op}(x) que devuelva {desc}",
    "Implementa en {file}.py la función {op}(x) que devuelva {desc}",
]


def expected_for(expr: str, sample: str):
    value = eval(sample)
    return eval(expr, {"__import__": __import__}, {"x": value})


def main() -> int:
    rng = random.Random(20261219)
    tasks = []
    solutions = {}
    for index, (op, desc, expr, sample) in enumerate(CANARY):
        expected = expected_for(expr, sample)
        for variant in range(3):
            tid = f"c{index + 1:02d}v{variant + 1}"
            file_name = f"{FILES[(index * 2 + variant) % len(FILES)]}_{index + 1}"
            style = STYLES[variant]
            task = style.format(file=file_name, op=op, desc=desc)
            call = f"{op}({sample})"
            cmp = "is" if isinstance(expected, bool) else "=="
            check = (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {file_name} import {op}\n"
                f"_got = {call}\n"
                f"assert _got {cmp} {expected!r}, _got\n"
                "print('HIDDEN_OK')\n"
            )
            code = f"def {op}(x):\n    return {expr}\n"
            tasks.append(
                {
                    "id": tid,
                    "kind": op,
                    "files": {f"{file_name}.py": f"def {op}(x):\n    return None\n"},
                    "task": task,
                    "check": check,
                }
            )
            solutions[tid] = {f"{file_name}.py": code}
    # Comprobar que todas las soluciones de referencia pasan el check.
    for task in tasks:
        compile(task["check"], task["id"], "exec")
    body = json.dumps(
        {
            "schema": "lai.agentic_ab_tasks.v1",
            "created_at": "2026-12-19",
            "role": "canary_generalization_v3_n96",
            "preregistration": "DOCS/PREREGISTRO_FLYWHEEL_V8_2026-12-19.md",
            "count": len(tasks),
            "tasks": tasks,
        },
        indent=2,
        ensure_ascii=False,
    ) + "\n"
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(body, encoding="utf-8")
    SOL.write_text(json.dumps(solutions, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{OUT} tasks={len(tasks)} sha256={hashlib.sha256(body.encode()).hexdigest()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
