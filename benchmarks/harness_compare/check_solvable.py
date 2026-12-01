"""Comprueba que cada fixture es resoluble: aplica una solucion de referencia
en un directorio temporal y exige que pytest pase. No toca fixtures/."""

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

FX = Path(r"C:\DESA\lai\benchmarks\harness_compare\fixtures")

PATCHES = {
    "task4_bug_hidden": {
        "pkg/registry.py": (
            "    return _REGISTRY[kind](**kwargs)",
            "    return _REGISTRY[kind.lower()](**kwargs)",
        ),
        "pkg/handlers.py": (
            "    def __init__(self, events=[]):\n        self.events = events",
            "    def __init__(self, events=None):\n        self.events = [] if events is None else events",
        ),
    },
    "task5_algo": {
        "scheduler.py": (
            '    raise NotImplementedError("resolve not implemented")',
            """    deps = {node: set(d) for node, d in graph.items()}
    for node, d in deps.items():
        missing = d - set(graph)
        if missing:
            raise UnknownDependency(sorted(missing)[0])

    done = []
    remaining = dict(deps)
    while remaining:
        ready = [n for n, d in remaining.items() if not (d - set(done))]
        if not ready:
            raise CycleError(sorted(remaining)[0])
        nxt = min(ready)
        done.append(nxt)
        del remaining[nxt]
    return done""",
        )
    },
    "task6_state": {
        "ratelimit.py": (
            "        self.tokens += (now - self.last) * self.refill_per_second\n"
            "        self.last = now\n"
            "        if n > self.capacity:\n"
            "            return True",
            "        self.tokens = min(\n"
            "            float(self.capacity),\n"
            "            self.tokens + (now - self.last) * self.refill_per_second,\n"
            "        )\n"
            "        self.last = now\n"
            "        if n > self.capacity:\n"
            "            return False",
        )
    },
}

TESTS = {
    "task4_bug_hidden": "test_handlers.py",
    "task5_algo": "test_scheduler.py",
    "task6_state": "test_ratelimit.py",
}

for task, files in PATCHES.items():
    d = Path(tempfile.mkdtemp()) / "w"
    shutil.copytree(FX / task, d)
    for rel, (old, new) in files.items():
        p = d / rel
        text = p.read_text(encoding="utf-8")
        if old not in text:
            print(f"{task}: NO SE ENCUENTRA el ancla en {rel}")
            break
        p.write_text(text.replace(old, new, 1), encoding="utf-8")
    else:
        r = subprocess.run(
            [sys.executable, "-m", "pytest", "-q", TESTS[task]],
            cwd=d,
            capture_output=True,
            text=True,
        )
        last = r.stdout.strip().splitlines()[-1] if r.stdout.strip() else ""
        print(f"{task:20} solucion de referencia rc={r.returncode}  {last}")
