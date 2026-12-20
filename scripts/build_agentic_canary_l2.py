#!/usr/bin/env python3
"""Genera `canary_L2.json`: 96 tareas de 32 familias OOD nuevas y 5 estilos no vistos.

Motivo (medido): L1 tiene 96 tareas y el efecto observado de v10 es ~6 pp; la
fórmula de Connor pide ~214 pares para ese tamaño. Esta segunda tanda añade 96
pares con **familias distintas** de `CANARY`/`FLYWHEEL` (`CANARY2`) y **estilos
distintos** de los 8 del entrenamiento y de los 5 de L1.

Uso: python3 scripts/build_agentic_canary_l2.py
"""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from agentic_family_bank import CANARY2  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "experiments" / "agentic_ab" / "canary_L2.json"
SOL = ROOT / "experiments" / "agentic_ab" / "canary_L2_solutions.json"

FILES = [
    "pieza_a", "pieza_b", "pieza_c", "pieza_d", "helper_1", "helper_2", "helper_3", "helper_4",
    "libreria_1", "libreria_2", "libreria_3", "libreria_4", "caso_1", "caso_2", "caso_3", "caso_4",
]
# Estilos NUEVOS: no aparecen ni en los 8 del flywheel v10 ni en los 5 de L1.
STYLES = [
    "Diseña {op}(x) en {file}.py; su resultado tiene que ser {desc}",
    "Quiero que {file}.py contenga {op}; para x debe calcular {desc}",
    "Genera {file}.py con una definición de {op}(x) cuyo valor sea {desc}",
    "El módulo {file}.py necesita {op}(x) para calcular {desc}",
    "Añadir a {file}.py un método {op} que, aplicada a x, produzca {desc}",
]


def expected_for(expr: str, sample: str):
    value = eval(sample)  # noqa: S307 - muestra literal del banco de familias
    return eval(expr, {"__import__": __import__}, {"x": value})  # noqa: S307


def main() -> int:
    tasks = []
    solutions = {}
    for index, (op, desc, expr, sample) in enumerate(CANARY2):
        expected = expected_for(expr, sample)
        for variant in range(3):
            tid = f"m{index + 1:02d}v{variant + 1}"
            file_name = f"{FILES[(index + variant) % len(FILES)]}_{index + 1}"
            style = STYLES[(index + variant) % len(STYLES)]
            task = style.format(file=file_name, op=op, desc=desc)
            cmp = "is" if isinstance(expected, bool) else "=="
            check = (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {file_name} import {op}\n"
                f"_got = {op}({sample})\n"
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
    for task in tasks:
        compile(task["check"], task["id"], "exec")
    # Estilos de L2 no pueden coincidir con los de L1 ni con los del entrenamiento.
    forbidden = [
        "dado x, entregue",
        "debe retornar",
        "recibe x y su resultado",
        "cuya salida sea",
        "(x) ->",
        "con una función",
        "definiendo",
        "la función",
        "dentro de",
        "debe incluir",
        "codifica",
        "devolviendo",
    ]
    for style in STYLES:
        assert not any(token in style.lower() for token in forbidden), style
    body = json.dumps(
        {
            "schema": "lai.agentic_ab_tasks.v1",
            "created_at": "2026-12-19",
            "role": "canary_ood_L2_n96",
            "preregistration": "DOCS/PREREGISTRO_V10_L2_2026-12-19.md",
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
