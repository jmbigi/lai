#!/usr/bin/env python3
"""Genera el dataset prompt/completion desde las tareas de train del banco IA.

Solo se usan las tareas con split=train; las de test quedan retenidas para la
evaluación (no se entrenan ni se filtran por ellas).
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "ai_challenges"))
from bank import TASKS  # noqa: E402

HERE = Path(__file__).resolve().parent
OUT = HERE / "train.jsonl"


def prompt_for(task: dict) -> str:
    name = next(iter(task["files"]))
    starter = task["files"][name]
    return (
        "Restricción obligatoria: implementa en Python estándar. Prohibido "
        "importar numpy, torch, tensorflow u otras librerías. La entrada y la "
        "salida son listas de Python.\n\n"
        "### Tarea\n"
        f"{task['task']}\n\n"
        f"### Archivo inicial: {name}\n"
        f"{starter}\n"
        "### Respuesta\n"
        "Devuelve únicamente el código completo del archivo, sin explicaciones."
    )


def main() -> int:
    rows = []
    for task in TASKS:
        if task["split"] != "train":
            continue
        rows.append(
            {
                "id": task["id"],
                "kind": task["kind"],
                "prompt": prompt_for(task),
                "completion": task["reference"],
            }
        )
    OUT.write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
        encoding="utf-8",
    )
    print(f"{OUT}: {len(rows)} filas de train")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
