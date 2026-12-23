#!/usr/bin/env python3
"""Valida el banco de desafíos de IA (Regla 15).

Para cada tarea: el stub debe fallar el check y la solución de referencia debe
pasarlo. Escribe un JSON con el resultado. Si algo no falla/pasa, sale != 0.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

from bank import TASKS


def run_check(task: dict, code: str, tmp: Path) -> tuple[bool, str]:
    files = dict(task["files"])
    name = next(iter(files))
    files[name] = code
    for filename, content in files.items():
        (tmp / filename).write_text(content, encoding="utf-8")
    (tmp / "_check.py").write_text(task["check"], encoding="utf-8")
    proc = subprocess.run(
        [sys.executable, "_check.py"],
        cwd=tmp,
        capture_output=True,
        text=True,
        timeout=60,
    )
    return proc.returncode == 0 and "HIDDEN_OK" in proc.stdout, (
        proc.stdout + proc.stderr
    )[-500:]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json-out", default=None)
    args = parser.parse_args()
    rows = []
    failed = 0
    for task in TASKS:
        with tempfile.TemporaryDirectory(prefix=f"aichk_{task['id']}_") as raw:
            tmp = Path(raw)
            stub_ok, stub_out = run_check(task, task["files"][next(iter(task["files"]))], tmp)
        with tempfile.TemporaryDirectory(prefix=f"aichk_ref_{task['id']}_") as raw:
            tmp = Path(raw)
            ref_ok, ref_out = run_check(task, task["reference"], tmp)
        ok = (not stub_ok) and ref_ok
        failed += 0 if ok else 1
        rows.append(
            {
                "id": task["id"],
                "kind": task["kind"],
                "split": task["split"],
                "stub_fails": not stub_ok,
                "reference_passes": ref_ok,
                "ok": ok,
                "stub_output": stub_out if stub_ok else "",
                "reference_output": ref_out if not ref_ok else "",
            }
        )
        print(
            f"{'OK ' if ok else 'FAIL'} {task['id']:<22} "
            f"stub_fails={not stub_ok} reference_passes={ref_ok}"
        )
    payload = {"tasks": len(rows), "failed": failed, "rows": rows}
    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(payload, indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
    print(f"total={len(rows)} failed={failed}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
