"""Comprueba que cada fixture es resoluble: aplica una solución de referencia
en un directorio temporal y exige que su runner pase. No toca fixtures/."""

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

FX = Path(__file__).resolve().parent / "fixtures"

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
    "task7_rust_bug": {
        "src/lib.rs": ("    a - b\n", "    a + b\n"),
    },
    "task8_rust_feature": {
        "src/lib.rs": (
            '    todo!("implement slugify")',
            """    let mut out = String::new();
    let mut pending_sep = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_sep && !out.is_empty() {
                out.push('-');
            }
            out.push(ch.to_ascii_lowercase());
            pending_sep = false;
        } else {
            pending_sep = true;
        }
    }
    out""",
        ),
    },
    "task9_js_bug": {
        "calc.js": [
            ("return a - b;", "return a + b;"),
            (
                "return a / b;",
                'if (b === 0) throw new Error("division by zero");\n  return a / b;',
            ),
        ],
    },
    "task10_go_bug": {
        "calc.go": ("return a - b", "return a + b"),
    },
}

COMMANDS = {
    "task1_bug": [sys.executable, "-m", "pytest", "-q", "test_calc.py"],
    "task2_feature": [sys.executable, "-m", "pytest", "-q", "test_textutil.py"],
    "task3_refactor": [sys.executable, "-m", "pytest", "-q", "test_app.py"],
    "task4_bug_hidden": [sys.executable, "-m", "pytest", "-q", "test_handlers.py"],
    "task5_algo": [sys.executable, "-m", "pytest", "-q", "test_scheduler.py"],
    "task6_state": [sys.executable, "-m", "pytest", "-q", "test_ratelimit.py"],
    "task7_rust_bug": ["cargo", "test", "--quiet"],
    "task8_rust_feature": ["cargo", "test", "--quiet"],
    "task9_js_bug": ["npm", "test", "--silent"],
    "task10_go_bug": ["go", "test", "./..."],
}

# Solo se comprueban las tareas con parche de referencia definido arriba.
for task, files in PATCHES.items():
    d = Path(tempfile.mkdtemp()) / "w"
    shutil.copytree(
        FX / task,
        d,
        ignore=shutil.ignore_patterns("target", "node_modules", "__pycache__", "*.pyc"),
    )
    for rel, changes in files.items():
        p = d / rel
        text = p.read_text(encoding="utf-8")
        if isinstance(changes, list):
            for old, new in changes:
                if old not in text:
                    print(f"{task}: NO SE ENCUENTRA el ancla en {rel}")
                    break
                text = text.replace(old, new, 1)
            else:
                p.write_text(text, encoding="utf-8")
                continue
            break
        old, new = changes
        if old not in text:
            print(f"{task}: NO SE ENCUENTRA el ancla en {rel}")
            break
        p.write_text(text.replace(old, new, 1), encoding="utf-8")
    else:
        r = subprocess.run(COMMANDS[task], cwd=d, capture_output=True, text=True)
        last = (r.stdout or "").strip().splitlines()
        last = last[-1] if last else (r.stderr or "").strip().splitlines()[-1:]
        print(f"{task:20} solución de referencia rc={r.returncode}  {last}")
    shutil.rmtree(d.parent, ignore_errors=True)
