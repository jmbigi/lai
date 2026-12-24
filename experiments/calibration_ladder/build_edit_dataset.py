#!/usr/bin/env python3
"""Genera el dataset de edición mínima para especializar un 3B local.

Cada ejemplo es una tarea real del banco de calibración (una sola mutación que
el test público detecta) y su parche mínimo conocido en formato JSON:

    prompt      = issue sintético + función rota + fallo del test
    completion  = {"old": "<línea rota>", "new": "<línea correcta>"}

Ventajas frente a entrenar con parches SWE completos: el objetivo es corto,
verificable y con parche mínimo conocido (arXiv:2609.04061). El split es por
**módulo**, no por ejemplo, para medir generalización.

Uso:
    python3 experiments/calibration_ladder/build_edit_dataset.py
"""

from __future__ import annotations

import argparse
import ast
import importlib.util
import json
import shutil
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("build_tasks", HERE / "build_tasks.py")
bt = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(bt)

HOLDOUT_MODULES = {"scripts/merge_ab_arms.py", "scripts/evaluate_localizer.py"}


def prompt_for(task: dict) -> str:
    return (
        f"ARCHIVO: {task['module']}\n"
        f"FUNCIÓN: {task['function']}\n\n"
        "ESTADO ACTUAL (roto):\n```python\n"
        f"{task['mutant_function']}\n```\n\n"
        "El test público falla con:\n"
        f"{task['failure_tail'][-500:]}\n\n"
        "Devuelve SOLO JSON con las líneas exactas a sustituir:\n"
        '{"old": "...", "new": "..."}\n'
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", default=str(HERE))
    args = parser.parse_args()
    out_dir = Path(args.out_dir)
    work = Path(tempfile.mkdtemp(prefix="edit_data_"))
    bt.copy_subset(work)

    rows: list[dict] = []
    try:
        for module_rel, fn_name, test_rel in bt.TARGETS:
            module_path = work / module_rel
            original = module_path.read_text(encoding="utf-8")
            if bt.run_test(work, test_rel) != 0:
                continue
            fn_src = bt.function_text(original, fn_name)
            start_line = bt.function_span(original, fn_name)[0]
            for site in bt.candidates(fn_src):
                mutant = bt.apply_mutations(fn_src, [site])
                try:
                    ast.parse(mutant)
                except SyntaxError:
                    continue
                module_path.write_text(original.replace(fn_src, mutant, 1), encoding="utf-8")
                try:
                    detected = bt.run_test(work, test_rel) != 0
                    tail = bt.test_output(work, test_rel) if detected else ""
                finally:
                    module_path.write_text(original, encoding="utf-8")
                if not detected:
                    continue
                old_lines = mutant.splitlines()
                new_lines = fn_src.splitlines()
                if len(old_lines) != len(new_lines):
                    continue
                changed = [
                    (old, new)
                    for old, new in zip(old_lines, new_lines)
                    if old != new
                ]
                if len(changed) != 1:
                    continue
                old, new = changed[0]
                task = {
                    "module": module_rel,
                    "function": fn_name,
                    "mutant_function": mutant,
                    "failure_tail": tail,
                }
                rows.append(
                    {
                        "prompt": prompt_for(task),
                        "completion": json.dumps({"old": old, "new": new}, ensure_ascii=False),
                        "module": module_rel,
                        "function": fn_name,
                        "split": "holdout" if module_rel in HOLDOUT_MODULES else "train",
                    }
                )
    finally:
        shutil.rmtree(work, ignore_errors=True)

    out_dir.mkdir(parents=True, exist_ok=True)
    for name, subset in (
        ("edits_train.jsonl", [r for r in rows if r["split"] == "train"]),
        ("edits_val.jsonl", [r for r in rows if r["split"] == "holdout"]),
    ):
        with (out_dir / name).open("w", encoding="utf-8", newline="\n") as handle:
            for row in subset:
                handle.write(json.dumps(row, ensure_ascii=False) + "\n")
        print(f"{name}: {len(subset)}")
    print(f"total: {len(rows)}  módulos: {len({r['module'] for r in rows})}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
