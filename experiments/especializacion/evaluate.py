#!/usr/bin/env python3
"""Experimento de especialización: ¿un modelo pequeño especializado compite con
uno grande generalista en una distribución concreta?

Diseño (Regla 11: una variable a la vez; Regla 12: denominador e IC; Regla 13:
registro):

- Misma muestra de tareas con contrato verificable (`tasks.jsonl`).
- Mismos parámetros de decodificación y presupuesto por tarea.
- Se compara, sobre las MISMAS tareas:
    * modelo grande generalista (p. ej. `qwen3:8b`),
    * modelo pequeño base (p. ej. `qwen2.5:0.5b`),
    * modelo pequeño especializado (LoRA entrenado con `specialist synthesize`).

La métrica es el contrato: se genera `solution.py` con `lai code` y se exige que
el contrato pase. No se mide "calidad subjetiva".

Uso:
    python3 experiments/especializacion/evaluate.py \
        --tasks experiments/especializacion/tasks.jsonl \
        --model qwen3:8b --model qwen2.5:0.5b \
        --out experiments/especializacion/resultados.md \
        --json experiments/especializacion/resultados.json
"""

from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
import sys
import tempfile
import time
from dataclasses import asdict, dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
LAI_BIN = REPO / "lai_rust" / "target" / "debug" / "lai"


def wilson(successes: int, total: int, z: float = 1.959963984540054) -> tuple[float, float]:
    """Intervalo de Wilson 95 % (Regla 12)."""
    if total == 0:
        return (0.0, 1.0)
    p = successes / total
    denom = 1 + z * z / total
    centre = (p + z * z / (2 * total)) / denom
    half = z * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total)) / denom
    return (max(0.0, centre - half), min(1.0, centre + half))


@dataclass
class Outcome:
    task: str
    model: str
    success: bool
    duration_s: float
    exit_code: int
    detail: str = ""


def build_description(task: dict) -> str:
    contract = "\n".join(task["contract"])
    return f"{task['task']}\n\nCONTRACT:\n{contract}\n"


def run_one(task: dict, model: str, timeout: int) -> Outcome:
    entry = task.get("entry", "solution")
    with tempfile.TemporaryDirectory(prefix=f"esp-{task['id']}-") as tmp:
        workdir = Path(tmp)
        started = time.time()
        try:
            proc = subprocess.run(
                [
                    str(LAI_BIN),
                    "--model",
                    model,
                    "--base-url",
                    "http://127.0.0.1:11434/v1",
                    "code",
                    build_description(task),
                    f"{entry}.py",
                    "--yolo",
                    "--max-seconds",
                    str(timeout),
                ],
                cwd=workdir,
                capture_output=True,
                text=True,
                timeout=timeout + 60,
                check=False,
                env={**os.environ, "LAI_TOOL_PROFILE": "bash"},
            )
            combined = proc.stdout + proc.stderr
            ok = proc.returncode == 0 and "Contrato superado" in combined
            detail = "" if ok else _last_relevant_line(combined)
            return Outcome(task["id"], model, ok, round(time.time() - started, 1), proc.returncode, detail)
        except subprocess.TimeoutExpired:
            return Outcome(task["id"], model, False, float(timeout), -1, "timeout")


def _last_relevant_line(text: str) -> str:
    for raw_line in reversed(text.splitlines()):
        line = raw_line.strip()
        if line.startswith(("Contrato", "Error", "⛔", "✗")):
            return line[:160]
    return ""


def check_hidden(task: dict, model: str, timeout: int) -> bool | None:
    """Comprueba los casos ocultos sobre el último `solution.py` generado.

    Se ejecuta en un directorio nuevo con el mismo contrato visible: si el
    modelo "aprendió" a especializar los casos del contrato en vez de la función,
    los ocultos lo delatan. Devuelve None si la tarea no declara ocultos.
    """
    hidden = task.get("hidden") or []
    if not hidden:
        return None
    entry = task.get("entry", "solution")
    with tempfile.TemporaryDirectory(prefix=f"esp-h-{task['id']}-") as tmp:
        workdir = Path(tmp)
        desc = f"{task['task']}\n\nCONTRACT:\n" + "\n".join(hidden) + "\n"
        try:
            proc = subprocess.run(
                [str(LAI_BIN), "--model", model, "--base-url", "http://127.0.0.1:11434/v1",
                 "code", desc, f"{entry}.py", "--yolo", "--max-seconds", str(timeout)],
                cwd=workdir, capture_output=True, text=True, timeout=timeout + 60, check=False,
                env={**os.environ, "LAI_TOOL_PROFILE": "bash"},
            )
            return proc.returncode == 0 and "Contrato superado" in (proc.stdout + proc.stderr)
        except subprocess.TimeoutExpired:
            return False


def render(outcomes: list[Outcome], models: list[str]) -> str:
    tasks = sorted({o.task for o in outcomes})
    lines = [
        "# Especialización vs tamaño — resultados",
        "",
        f"- **Tareas:** {len(tasks)} · **Modelos:** {', '.join(f'`{m}`' for m in models)}",
        "- **Métrica:** el contrato de aceptación pasa (no hay juicio subjetivo).",
        "- **Estado:** PRELIMINAR si n < 30 (Regla 12).",
        "",
        "| Modelo | Resueltas | Tasa | IC 95 % (Wilson) | Tiempo medio |",
        "|---|---:|---:|---|---:|",
    ]
    for model in models:
        rs = [o for o in outcomes if o.model == model]
        ok = sum(1 for o in rs if o.success)
        lo, hi = wilson(ok, len(rs))
        avg = sum(o.duration_s for o in rs) / len(rs) if rs else 0.0
        lines.append(
            f"| `{model}` | {ok}/{len(rs)} | {ok / len(rs) * 100:.1f} % | "
            f"[{lo * 100:.1f} % – {hi * 100:.1f} %] | {avg:.0f}s |"
        )
    lines += ["", "## Por tarea", "", "| Tarea | " + " | ".join(f"`{m}`" for m in models) + " |",
              "|---|" + "---|" * len(models)]
    for task in tasks:
        cells = []
        for model in models:
            o = next((o for o in outcomes if o.task == task and o.model == model), None)
            cells.append("—" if o is None else ("✅" if o.success else "❌"))
        lines.append(f"| `{task}` | " + " | ".join(cells) + " |")
    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", required=True)
    parser.add_argument("--model", action="append", required=True)
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--out", default=None)
    parser.add_argument("--json", default=None)
    parser.add_argument("--hidden", action="store_true", help="Comprobar también los casos ocultos")
    args = parser.parse_args(argv)

    if not LAI_BIN.exists():
        print(f"falta el binario: {LAI_BIN} (cargo build)", file=sys.stderr)
        return 2

    tasks = [json.loads(line) for line in Path(args.tasks).read_text(encoding="utf-8").splitlines() if line.strip()]
    outcomes: list[Outcome] = []
    hidden_results: list[dict] = []

    for model in args.model:
        for task in tasks:
            print(f"→ {task['id']} / {model} …", flush=True)
            outcome = run_one(task, model, args.timeout)
            outcomes.append(outcome)
            print(f"   {'OK' if outcome.success else 'FALLO'} {outcome.duration_s}s {outcome.detail}", flush=True)
            if args.hidden and task.get("hidden"):
                passed = check_hidden(task, model, args.timeout)
                hidden_results.append({"task": task["id"], "model": model, "hidden_passed": passed})

    md = render(outcomes, args.model)
    print()
    print(md)
    if args.out:
        Path(args.out).write_text(md, encoding="utf-8")
    if args.json:
        Path(args.json).write_text(
            json.dumps({"outcomes": [asdict(o) for o in outcomes], "hidden": hidden_results}, indent=2),
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
