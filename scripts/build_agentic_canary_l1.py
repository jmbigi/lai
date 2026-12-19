#!/usr/bin/env python3
"""Genera `canary_L1.json`: mismo contenido que `canary_v3` pero con estilos de
enunciado **nunca vistos** en entrenamiento (nivel L1 léxico del plan v10).

Motivo medido (2026-12-19): los 7 éxitos de v9 en `canary_v3` eran **todos** de
la variante v1, cuyo enunciado coincide con el estilo `"Crea {file}.py con una
función {op}(x) que devuelva {desc}"` usado en el flywheel. Eso no distingue
transferencia semántica de adaptación al estilo del prompt. Este set mantiene la
tarea y el verificador, y cambia **solo** la redacción (5 estilos nuevos).

Uso: python3 scripts/build_agentic_canary_l1.py
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

BASE = Path(__file__).resolve().parent.parent / "experiments" / "agentic_ab" / "canary_v3.json"
OUT = Path(__file__).resolve().parent.parent / "experiments" / "agentic_ab" / "canary_L1.json"

# Estilos NO usados ni en flywheel ni en canary_v3.
STYLES = [
    "En {file}.py define {op} que, dado x, entregue {desc}",
    "Necesito una función {op}(x) en {file}.py; debe retornar {desc}",
    "Añade {op} a {file}.py: recibe x y su resultado es {desc}",
    "En el archivo {file}.py, escribe una función {op} cuya salida sea {desc}",
    "Función requerida en {file}.py: {op}(x) -> {desc}",
]


def main() -> int:
    payload = json.loads(BASE.read_text(encoding="utf-8"))
    import sys

    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from agentic_family_bank import CANARY

    desc_by_op = {op: desc for op, desc, _expr, _sample in CANARY}
    tasks = []
    for index, task in enumerate(payload["tasks"]):
        op = task["kind"]
        desc = desc_by_op[op]
        style = STYLES[index % len(STYLES)]
        # El nombre de archivo ya está en el check; se reutiliza para no tocar
        # el verificador (solo cambia el texto de la tarea).
        file_name = task["check"].split("from ")[1].split(" import")[0]
        text = style.format(file=file_name, op=op, desc=desc)
        tasks.append({**task, "id": task["id"].replace("c", "l", 1), "task": text})
    body = json.dumps(
        {
            "schema": "lai.agentic_ab_tasks.v1",
            "created_at": "2026-12-19",
            "role": "canary_lexical_L1",
            "preregistration": "DOCS/PREREGISTRO_V9_L1_2026-12-19.md",
            "count": len(tasks),
            "tasks": tasks,
        },
        indent=2,
        ensure_ascii=False,
    ) + "\n"
    OUT.write_text(body, encoding="utf-8")
    print(f"{OUT} tasks={len(tasks)} sha256={hashlib.sha256(body.encode()).hexdigest()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
