#!/usr/bin/env python3
"""Ejecuta la escalera calibrada con un modelo (referencia o local).

Mide pass@1 por nivel con tests públicos del propio proyecto. Es un banco de
DESARROLLO: no sustituye SWE-bench ni mueve la nota 14. Su función es encontrar
el nivel donde la referencia acierta ~50 % (Regla 35) para medir ahí al modelo
local con un umbral legítimo.

Uso:
    python3 experiments/calibration_ladder/run_ladder.py \
      --model deepseek/deepseek-v4.1-flash-1214 --provider openrouter --out ref.jsonl

    python3 experiments/calibration_ladder/run_ladder.py \
      --model lai-v10-3b-chat:latest --provider ollama --out local.jsonl
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
IGNORE = shutil.ignore_patterns(
    ".git", ".venv", "__pycache__", "node_modules", "target", "sessions", "*.gguf", "data"
)
SUBSET_DIRS = ("scripts", "tests", "swebench", "DOCS", ".docs")
SUBSET_FILES = (
    "pyproject.toml",
    "conftest.py",
    "pytest.ini",
    "setup.cfg",
    "tox.ini",
    "DOCUMENTACION_REGLAS.md",
    "CHECKLIST_ENTREGA.md",
    "AGENTS.md",
    "README.md",
    "CHANGELOG.md",
    "Makefile",
    "ESTADO_ACTUAL.md",
)


def copy_subset(dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    for name in SUBSET_DIRS:
        src = ROOT / name
        if src.is_dir():
            shutil.copytree(
                src,
                dest / name,
                ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "bin", "data", "logs"),
            )
    for name in SUBSET_FILES:
        src = ROOT / name
        if src.is_file():
            shutil.copy2(src, dest / name)

spec = importlib.util.spec_from_file_location("scoped_repair", ROOT / "swebench" / "scoped_repair.py")
scoped = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(scoped)

SYSTEM = (
    "Eres un ingeniero de Python. Devuelve SOLO la función corregida dentro de un "
    "bloque ```python, con la misma firma y sin explicaciones."
)


def chat(base_url: str, model: str, prompt: str, api_key: str | None) -> tuple[str, int]:
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": prompt},
        ],
        "temperature": 0.0,
        "max_tokens": 1536,
    }
    headers = {"Content-Type": "application/json"}
    if api_key:
        headers["Authorization"] = "Bearer " + api_key
    request = urllib.request.Request(
        base_url.rstrip("/") + "/chat/completions",
        data=json.dumps(payload).encode("utf-8"),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=300) as response:
            data = json.loads(response.read().decode("utf-8"))
    except urllib.error.HTTPError as exc:
        return "", exc.code
    choices = data.get("choices") or []
    if not choices:
        return "", 0
    return choices[0]["message"].get("content") or "", 200


def build_prompt(task: dict) -> str:
    parts = [
        f"ARCHIVO: {task['module']}",
        f"FUNCIÓN: {task['function']}",
        "",
        "ESTADO ACTUAL (roto):",
        "```python",
        task["mutant_function"],
        "```",
        "",
        "El test público falla con:",
        task["failure_tail"][-700:],
    ]
    if task["level"] >= 2:
        parts += ["", "TEST PÚBLICO:", "```python", task["test_source"][:2500], "```"]
    if task["level"] >= 3:
        parts += ["", "CABECERA DEL MÓDULO:", "```python", task["module_header"][:1500], "```"]
    parts += ["", "Devuelve la función completa corregida."]
    return "\n".join(parts)


def run_test(root: Path, test_file: str) -> bool:
    proc = subprocess.run(
        [sys.executable, "-m", "pytest", test_file, "-q", "--no-header", "-x"],
        cwd=str(root),
        capture_output=True,
        text=True,
        timeout=300,
    )
    return proc.returncode == 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", default=str(Path(__file__).with_name("tasks.jsonl")))
    parser.add_argument("--model", required=True)
    parser.add_argument("--provider", choices=("openrouter", "ollama"), default="ollama")
    parser.add_argument("--levels", default="1,2,3")
    parser.add_argument("--limit", type=int, default=0)
    parser.add_argument("--base-url", default="")
    parser.add_argument("--out", default="")
    args = parser.parse_args()

    levels = {int(x) for x in args.levels.split(",") if x.strip()}
    tasks = [json.loads(line) for line in Path(args.tasks).read_text(encoding="utf-8").splitlines() if line.strip()]
    tasks = [task for task in tasks if task["level"] in levels]
    if args.limit:
        tasks = tasks[: args.limit]

    if args.provider == "openrouter":
        base_url = args.base_url or "https://openrouter.ai/api/v1"
        api_key = os.environ.get("OPENROUTER_API_KEY")
        if not api_key:
            raise SystemExit("Falta OPENROUTER_API_KEY")
    else:
        base_url = args.base_url or "http://127.0.0.1:11434/v1"
        api_key = None

    work = Path(tempfile.mkdtemp(prefix="ladder_run_"))
    copy_subset(work)
    originals: dict[str, str] = {}
    rows: list[dict] = []
    try:
        for task in tasks:
            module_path = work / task["module"]
            if task["module"] not in originals:
                originals[task["module"]] = module_path.read_text(encoding="utf-8")
            original = originals[task["module"]]
            module_path.write_text(original, encoding="utf-8")
            prompt = build_prompt(task)
            answer, status = chat(base_url, args.model, prompt, api_key)
            new_src = scoped.extract_function(answer, task["function"])
            result = {"id": task["id"], "level": task["level"], "model": args.model, "http": status}
            if not new_src:
                result["status"] = "sin_funcion"
                result["passed"] = False
            else:
                try:
                    module_path.write_text(
                        scoped.replace_function(original, task["function"], new_src),
                        encoding="utf-8",
                    )
                except Exception as exc:  # noqa: BLE001
                    result["status"] = f"error_aplicar: {exc}"
                    result["passed"] = False
                else:
                    ok = run_test(work, task["test_file"])
                    result["status"] = "pasa" if ok else "falla"
                    result["passed"] = ok
            rows.append(result)
            print(f"{task['id']:<52} L{task['level']} {result['status']}", flush=True)
    finally:
        shutil.rmtree(work, ignore_errors=True)

    out = Path(args.out) if args.out else Path(__file__).with_name(f"results-{args.model.replace('/', '_')}.jsonl")
    with out.open("w", encoding="utf-8", newline="\n") as handle:
        for row in rows:
            handle.write(json.dumps(row, ensure_ascii=False) + "\n")
    print("\n| Nivel | Tareas | Pasan | Tasa |")
    print("|---|---:|---:|---:|")
    for level in sorted({row["level"] for row in rows}):
        subset = [row for row in rows if row["level"] == level]
        passed = sum(1 for row in subset if row["passed"])
        print(f"| L{level} | {len(subset)} | {passed} | {passed / len(subset):.0%} |")
    total = len(rows)
    passed = sum(1 for row in rows if row["passed"])
    print(f"| **Total** | {total} | {passed} | {passed / total:.0%} |" if total else "")
    print(f"\n{out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
