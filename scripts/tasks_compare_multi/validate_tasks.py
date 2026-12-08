#!/usr/bin/env python3
"""Valida las tareas multi-archivo del Conjunto B del experimento jerárquico.

Para cada tarea comprueba dos cosas, sin invocar ningún modelo:

1. El `setup/` inicial **falla** `verify.sh` (si ya pasara, la tarea no mide nada).
2. El oráculo (`oracle/solve.sh`) hace que `verify.sh` **pase** (la tarea es
   resoluble y el grader no está roto).

Uso:
    python3 scripts/tasks_compare_multi/validate_tasks.py
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent


def run(cmd: list[str], cwd: Path) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, check=False)


def main() -> int:
    tasks = sorted(p for p in HERE.iterdir() if (p / "task.txt").exists())
    if not tasks:
        print("no hay tareas", file=sys.stderr)
        return 2

    failures = 0
    print(f"{'tarea':<28} {'setup falla':<12} {'oráculo':<10} {'verify':<8} estado")
    for task in tasks:
        verify = (task / "verify.sh").resolve()
        oracle = (task / "oracle" / "solve.sh").resolve()

        with tempfile.TemporaryDirectory(prefix=f"multi-{task.name}-") as tmp:
            work = Path(tmp) / "repo"
            shutil.copytree(task / "setup", work)
            initial = run(["bash", str(verify)], work)

        oracle_ok = False
        final_ok = False
        detail = ""
        if not initial.returncode == 0:
            with tempfile.TemporaryDirectory(prefix=f"multi-{task.name}-") as tmp:
                work = Path(tmp) / "repo"
                shutil.copytree(task / "setup", work)
                oracle_run = run(["bash", str(oracle)], work)
                oracle_ok = oracle_run.returncode == 0
                if oracle_ok:
                    final = run(["bash", str(verify)], work)
                    final_ok = final.returncode == 0
                    if not final_ok:
                        detail = (final.stdout + final.stderr).strip().splitlines()[-1][:80]
                else:
                    detail = (oracle_run.stdout + oracle_run.stderr).strip().splitlines()[-1][:80]
        else:
            detail = "el setup inicial ya pasa: la tarea no puede fallar"

        ok = initial.returncode != 0 and oracle_ok and final_ok
        if not ok:
            failures += 1
        print(
            f"{task.name:<28} {'OK' if initial.returncode != 0 else 'FALLO':<12} "
            f"{'OK' if oracle_ok else 'FALLO':<10} "
            f"{'OK' if final_ok else 'FALLO':<8} {'OK' if ok else detail}"
        )

    print(f"\n{len(tasks) - failures}/{len(tasks)} tareas válidas")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
