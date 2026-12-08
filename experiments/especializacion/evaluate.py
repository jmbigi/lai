#!/usr/bin/env python3
"""Experimento de especialización: ¿un modelo pequeño especializado compite con
uno grande generalista en una distribución concreta?

Diseño (Regla 11: una variable a la vez; Regla 12: denominador e IC; Regla 18:
pre-registro y equidad):

- Misma muestra de tareas con contrato verificable (`tasks.jsonl`).
- Mismos parámetros de decodificación y presupuesto por tarea.
- Se compara, sobre las MISMAS tareas:
    * modelo grande generalista (p. ej. `qwen3:8b`),
    * modelo pequeño base (p. ej. `qwen2.5:0.5b`),
    * modelo pequeño especializado (LoRA entrenado con `specialist synthesize`).

La métrica es el contrato: se genera `solution.py` con `lai code` y se exige que
el contrato pase. No se mide «calidad subjetiva».

**Casos ocultos:** se ejecutan sobre la solución YA generada, no regenerando.
Regenerar con los ocultos como contrato convierte el examen en otra tarea y no
detecta memorización.

Uso:
    python3 experiments/especializacion/evaluate.py \
        --tasks experiments/especializacion/heldout/tasks.jsonl \
        --model qwen3:8b --model qwen2.5:0.5b --model especialista \
        --model-base-url "especialista=http://127.0.0.1:8083/v1" \
        --repeat 3 --hidden \
        --out experiments/especializacion/heldout/resultados.md \
        --json experiments/especializacion/heldout/resultados.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import asdict, dataclass
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
BASE_URL = "http://127.0.0.1:11434/v1"


def default_binary() -> Path:
    """Release si existe; si no, debug. Nunca asumir una ruta que no exista."""
    for candidate in (
        REPO / "lai_rust" / "target" / "release" / "lai",
        REPO / "lai_rust" / "target" / "debug" / "lai",
    ):
        if candidate.exists():
            return candidate
    return REPO / "lai_rust" / "target" / "release" / "lai"


def sha256_file(path: Path) -> str | None:
    try:
        h = hashlib.sha256()
        with path.open("rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h.update(chunk)
        return h.hexdigest()
    except OSError:
        return None


def wilson(successes: int, total: int, z: float = 1.959963984540054) -> tuple[float, float]:
    """Intervalo de Wilson 95 % (Regla 12)."""
    if total == 0:
        return (0.0, 1.0)
    p = successes / total
    denom = 1 + z * z / total
    centre = (p + z * z / (2 * total)) / denom
    half = z * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total)) / denom
    return (max(0.0, centre - half), min(1.0, centre + half))


def mcnemar_exact(b: int, c: int) -> float:
    """p-valor exacto bilateral de McNemar (binomial con p=0,5).

    `b` y `c` son los pares discordantes. Con n = b + c = 0 el test no dice
    nada: se devuelve 1,0, nunca un falso «significativo».
    """
    n = b + c
    if n == 0:
        return 1.0
    k = min(b, c)
    tail = sum(math.comb(n, i) for i in range(k + 1)) / (2 ** n)
    return min(1.0, 2 * tail)


@dataclass
class Outcome:
    task: str
    model: str
    run: int
    success: bool
    duration_s: float
    exit_code: int
    detail: str = ""
    solution_found: bool = False
    # "ok" | "fail" | "timeout". Un timeout es un límite de recursos, no un
    # fallo de corrección: mezclarlo sesga la tasa contra el brazo más lento.
    status: str = "fail"


def build_description(task: dict) -> str:
    contract = "\n".join(task["contract"])
    return f"{task['task']}\n\nCONTRACT:\n{contract}\n"


def resolve_base_url(model: str, default: str, overrides: dict[str, str]) -> str:
    return overrides.get(model, default)


def run_one(
    task: dict,
    model: str,
    run: int,
    timeout: int,
    binary: Path,
    base_url: str,
    temperature: str,
) -> tuple[Outcome, str | None]:
    """Ejecuta una tarea. Devuelve (resultado, código de la solución si existe)."""
    entry = task.get("entry", "solution")
    with tempfile.TemporaryDirectory(prefix=f"esp-{task['id']}-") as tmp:
        workdir = Path(tmp)
        started = time.time()
        solution = None
        try:
            proc = subprocess.run(
                [
                    str(binary),
                    "--model",
                    model,
                    "--base-url",
                    base_url,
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
                env={
                    **os.environ,
                    "LAI_TOOL_PROFILE": "bash",
                    "LAI_TEMPERATURE": str(temperature),
                },
            )
            combined = proc.stdout + proc.stderr
            ok = proc.returncode == 0 and "Contrato superado" in combined
            detail = "" if ok else _last_relevant_line(combined)
            solution_path = workdir / f"{entry}.py"
            if solution_path.exists():
                solution = solution_path.read_text(encoding="utf-8", errors="replace")
            outcome = Outcome(
                task["id"], model, run, ok, round(time.time() - started, 1),
                proc.returncode, detail, solution is not None,
                "ok" if ok else "fail",
            )
            return outcome, solution
        except subprocess.TimeoutExpired:
            return Outcome(
                task["id"], model, run, False, float(timeout), -1, "timeout",
                False, "timeout",
            ), None


def _last_relevant_line(text: str) -> str:
    for raw_line in reversed(text.splitlines()):
        line = raw_line.strip()
        if line.startswith(("Contrato", "Error", "⛔", "✗")):
            return line[:160]
    return ""


_HIDDEN_HARNESS = """\
import importlib.util, json, sys

spec = importlib.util.spec_from_file_location("solution", "__ENTRY__")
mod = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(mod)
except Exception as exc:  # un fallo de carga es un fallo, no un aprobado
    print("HIDDEN_FAILED load:", repr(exc))
    sys.exit(1)

ns = vars(mod)
cases = json.load(open("cases.json", encoding="utf-8"))
failed = []
for index, expr in enumerate(cases):
    try:
        ok = bool(eval(expr, ns))
    except Exception as exc:
        ok = False
        failed.append(f"[{index}] {expr!r} -> {exc!r}")
        continue
    if not ok:
        failed.append(f"[{index}] {expr!r} -> False")

if failed:
    print("HIDDEN_FAILED " + "; ".join(failed))
    sys.exit(1)
print("HIDDEN_PASSED")
"""


def check_hidden(task: dict, solution_code: str, timeout: int = 60) -> bool | None:
    """Ejecuta los casos ocultos sobre la solución YA generada.

    Devuelve None si la tarea no declara ocultos. Un fallo de carga o una
    excepción cuenta como fallo (nunca como aprobado).
    """
    cases = task.get("hidden") or []
    if not cases or not solution_code:
        return None
    entry = task.get("entry", "solution")
    with tempfile.TemporaryDirectory(prefix=f"esp-h-{task['id']}-") as tmp:
        workdir = Path(tmp)
        (workdir / f"{entry}.py").write_text(solution_code, encoding="utf-8")
        (workdir / "cases.json").write_text(json.dumps(cases), encoding="utf-8")
        (workdir / "check_hidden.py").write_text(
            _HIDDEN_HARNESS.replace("__ENTRY__", f"{entry}.py"), encoding="utf-8"
        )
        try:
            proc = subprocess.run(
                [sys.executable, "check_hidden.py"],
                cwd=workdir, capture_output=True, text=True, timeout=timeout, check=False,
            )
            return proc.returncode == 0 and "HIDDEN_PASSED" in proc.stdout
        except subprocess.TimeoutExpired:
            return False


def _median_iqr(values: list[float]) -> tuple[float, float]:
    if not values:
        return (0.0, 0.0)
    ordered = sorted(values)
    med = statistics.median(ordered)
    if len(ordered) == 1:
        return (med, 0.0)
    # IQR por posición (método de Tukey): robusto con pocas muestras.
    mid = len(ordered) // 2
    lower = ordered[:mid]
    upper = ordered[mid:] if len(ordered) % 2 == 0 else ordered[mid + 1:]
    q1 = statistics.median(lower) if lower else ordered[0]
    q3 = statistics.median(upper) if upper else ordered[-1]
    return (med, q3 - q1)


def paired_summary(outcomes: list[Outcome], models: list[str]) -> list[str]:
    """McNemar exacto para cada par de modelos, emparejando por (tarea, run)."""
    lines = [
        "",
        "## Comparación pareada (McNemar exacto)",
        "",
        "| A vs B | b (A✓ B✗) | c (A✗ B✓) | n discordante | p exacto |",
        "|---|---:|---:|---:|---:|",
    ]
    by_key = {(o.model, o.task, o.run): o for o in outcomes}
    pairs = [(a, b) for i, a in enumerate(models) for b in models[i + 1:]]
    keys = sorted({(o.task, o.run) for o in outcomes})
    for a, b in pairs:
        disc_b = disc_c = 0
        for task, run in keys:
            if (a, task, run) not in by_key or (b, task, run) not in by_key:
                continue
            a_out, b_out = by_key[(a, task, run)], by_key[(b, task, run)]
            # Un timeout no es un desacuerdo de corrección: se excluye el par.
            if a_out.status == "timeout" or b_out.status == "timeout":
                continue
            a_ok, b_ok = a_out.success, b_out.success
            if a_ok and not b_ok:
                disc_b += 1
            elif b_ok and not a_ok:
                disc_c += 1
        lines.append(
            f"| `{a}` vs `{b}` | {disc_b} | {disc_c} | {disc_b + disc_c} | "
            f"{mcnemar_exact(disc_b, disc_c):.4f} |"
        )
    lines += ["", "Los pares con timeout en cualquiera de los brazos se excluyen: "
              "es un límite de recursos, no una diferencia de corrección."]
    return lines


def render(
    outcomes: list[Outcome],
    models: list[str],
    hidden_results: list[dict] | None = None,
) -> str:
    tasks = sorted({o.task for o in outcomes})
    lines = [
        "# Especialización vs tamaño — resultados",
        "",
        f"- **Tareas:** {len(tasks)} · **Modelos:** {', '.join(f'`{m}`' for m in models)}",
        f"- **Corridas por modelo:** {len(outcomes) // max(1, len(models))}",
        "- **Métrica:** el contrato de aceptación pasa (no hay juicio subjetivo).",
        "- **Estado:** PRELIMINAR si n < 30 (Regla 12).",
        "",
        "| Modelo | Resueltas | Tasa (sin timeouts) | IC 95 % (Wilson) | Mediana | IQR | Timeouts |",
        "|---|---:|---:|---|---:|---:|---:|",
    ]
    for model in models:
        rs = [o for o in outcomes if o.model == model]
        # Un timeout es un límite de recursos: se reporta aparte y no entra en
        # la tasa primaria ni en McNemar (enmienda pre-ejecución, §8).
        valid = [o for o in rs if o.status != "timeout"]
        timeouts = len(rs) - len(valid)
        ok = sum(1 for o in valid if o.success)
        lo, hi = wilson(ok, len(valid))
        med, iqr = _median_iqr([o.duration_s for o in valid])
        rate = f"{ok / len(valid) * 100:.1f} %" if valid else "—"
        lines.append(
            f"| `{model}` | {ok}/{len(valid)} | {rate} | "
            f"[{lo * 100:.1f} % – {hi * 100:.1f} %] | {med:.0f}s | {iqr:.0f}s | {timeouts} |"
        )

    if hidden_results:
        lines += [
            "",
            "## Casos ocultos (sobre la solución ya generada)",
            "",
            "| Modelo | Ocultos superados | Tasa | IC 95 % (Wilson) |",
            "|---|---:|---:|---|",
        ]
        for model in models:
            hs = [h for h in hidden_results if h["model"] == model and h["hidden_passed"] is not None]
            ok = sum(1 for h in hs if h["hidden_passed"])
            lo, hi = wilson(ok, len(hs))
            rate = f"{ok / len(hs) * 100:.1f} %" if hs else "—"
            lines.append(f"| `{model}` | {ok}/{len(hs)} | {rate} | [{lo*100:.1f} % – {hi*100:.1f} %] |")

    lines += [
        "",
        "## Por tarea",
        "",
        "| Tarea | " + " | ".join(f"`{m}`" for m in models) + " |",
        "|---|" + "---|" * len(models),
    ]
    for task in tasks:
        cells = []
        for model in models:
            rs = [o for o in outcomes if o.task == task and o.model == model]
            valid = [o for o in rs if o.status != "timeout"]
            timeouts = len(rs) - len(valid)
            ok = sum(1 for o in valid if o.success)
            cell = "—" if not rs else f"{ok}/{len(valid)}"
            if timeouts:
                cell += f" (+{timeouts}⏱)"
            cells.append(cell)
        lines.append(f"| `{task}` | " + " | ".join(cells) + " |")

    lines += paired_summary(outcomes, models)
    return "\n".join(lines) + "\n"


def collect_context(
    args: argparse.Namespace,
    binary: Path,
    tasks_path: Path,
    base_urls: dict[str, str],
) -> dict:
    commit = None
    try:
        commit = subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=REPO, capture_output=True, text=True, check=False
        ).stdout.strip() or None
    except OSError:
        pass
    return {
        "model": args.model,
        "lai_binary": binary.name,
        "lai_binary_sha256": sha256_file(binary),
        "tasks_sha256": sha256_file(tasks_path),
        "git_commit": commit,
        "temperature": str(args.temperature),
        "repeats": args.repeat,
        "timeout_s": args.timeout,
        "base_urls": base_urls,
        "timeout_policy": "timeouts excluidos de la tasa primaria y de McNemar; se reportan aparte",
        "timestamp_utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "pre_registration": "DOCS/PREREGISTRO_ESPECIALIZACION_2026-12-08.md",
    }


def parse_model_urls(values: list[str] | None) -> dict[str, str]:
    overrides: dict[str, str] = {}
    for raw in values or []:
        model, sep, url = raw.partition("=")
        if not sep or not model or not url:
            raise SystemExit(f"--model-base-url inválido: {raw!r} (formato modelo=url)")
        overrides[model] = url
    return overrides


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", required=True)
    parser.add_argument("--model", action="append", required=True)
    parser.add_argument("--binary", default=None, help="binario de lai (por defecto release/debug)")
    parser.add_argument("--base-url", default=BASE_URL, help="endpoint por defecto (OpenAI-compatible)")
    parser.add_argument(
        "--model-base-url", action="append", default=None,
        help="endpoint por modelo, formato modelo=url (repetible)",
    )
    parser.add_argument("--repeat", type=int, default=1)
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument(
        "--temperature", default=os.environ.get("LAI_TEMPERATURE", "0.2"),
        help="temperatura uniforme para todos los brazos; se exporta y se registra",
    )
    parser.add_argument("--out", default=None)
    parser.add_argument("--json", default=None)
    parser.add_argument("--hidden", action="store_true", help="Comprobar los casos ocultos")
    args = parser.parse_args(argv)

    binary = Path(args.binary).resolve() if args.binary else default_binary()
    if not binary.exists():
        print(f"falta el binario: {binary} (cargo build)", file=sys.stderr)
        return 2

    tasks_path = Path(args.tasks)
    tasks = [
        json.loads(line)
        for line in tasks_path.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    overrides = parse_model_urls(args.model_base_url)
    base_urls = {model: resolve_base_url(model, args.base_url, overrides) for model in args.model}

    outcomes: list[Outcome] = []
    hidden_results: list[dict] = []
    expected_binary_sha = sha256_file(binary)

    for model in args.model:
        for run in range(1, args.repeat + 1):
            for task in tasks:
                if sha256_file(binary) != expected_binary_sha:
                    print(
                        f"✗ El binario {binary} cambió durante la evaluación. "
                        "Abortando: mezclar versiones invalidaría el resultado.",
                        file=sys.stderr,
                    )
                    return 4
                print(f"→ {task['id']} / {model} r{run} …", flush=True)
                outcome, solution = run_one(
                    task, model, run, args.timeout, binary, base_urls[model], args.temperature
                )
                outcomes.append(outcome)
                print(
                    f"   {'OK' if outcome.success else 'FALLO'} {outcome.duration_s}s "
                    f"{outcome.detail}",
                    flush=True,
                )
                if args.hidden and task.get("hidden"):
                    if outcome.status == "timeout":
                        passed = None
                    else:
                        passed = check_hidden(task, solution) if solution else False
                    hidden_results.append(
                        {"task": task["id"], "model": model, "run": run, "hidden_passed": passed}
                    )

    md = render(outcomes, args.model, hidden_results)
    print()
    print(md)
    if args.out:
        Path(args.out).parent.mkdir(parents=True, exist_ok=True)
        Path(args.out).write_text(md, encoding="utf-8")
    if args.json:
        Path(args.json).parent.mkdir(parents=True, exist_ok=True)
        Path(args.json).write_text(
            json.dumps(
                {
                    "context": collect_context(args, binary, tasks_path, base_urls),
                    "outcomes": [asdict(o) for o in outcomes],
                    "hidden": hidden_results,
                },
                indent=2,
            ),
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
