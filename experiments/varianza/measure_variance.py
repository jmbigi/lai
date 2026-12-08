#!/usr/bin/env python3
"""Mide la varianza del arnés de evaluación antes de ampliar la muestra.

Motivo (medido el 2026-12-07): dos corridas idénticas del A/B clásico vs
jerárquico dieron 4/5 vs 2/5 y luego 2/5 vs 3/5 con el MISMO binario y la MISMA
muestra. La variabilidad del modelo es mayor que la diferencia entre variantes.
Sin estimar esa varianza, correr 30 tareas nuevas es adivinar cuántas
repeticiones hacen falta (Regla 12: n y contexto explícitos).

Qué hace:
- Repite la misma muestra `--repeats` veces por variante.
- Reporta, por variante: tasa media, desviación típica entre repeticiones y el
  rango observado.
- Estima cuántas repeticiones harían falta para detectar una diferencia de
  `--mde` puntos porcentuales con la varianza observada.

No declara superioridad: su salida es un dato de diseño experimental.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from dataclasses import asdict, dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
# experiments/varianza/ -> raíz del repositorio (dos niveles arriba).
REPO = HERE.parent.parent
LAI_BIN = REPO / "lai_rust" / "target" / "release" / "lai"
BASE_URL = "http://127.0.0.1:11434/v1"


@dataclass
class Run:
    variant: str
    repeat: int
    task: str
    success: bool
    duration_s: float
    # Un run cuyo backend no respondía no es un fallo del modelo: es un error
    # del arnés y debe quedar fuera de las estadísticas (P1.19/P1.26).
    valid: bool = True


def backend_alive(url: str, timeout: float = 5.0) -> bool:
    """Comprueba que el backend responde antes de gastar una corrida."""
    try:
        with urllib.request.urlopen(f"{url.rstrip('/')}/models", timeout=timeout) as resp:
            return 200 <= resp.status < 300
    except Exception:
        return False


def prepare_workdir(task: Path, dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    setup = task / "setup"
    if setup.is_dir():
        for item in setup.iterdir():
            if item.name == "__pycache__":
                continue
            if item.is_dir():
                shutil.copytree(item, dest / item.name)
            else:
                shutil.copy2(item, dest / item.name)
    for args in (
        ["init", "-q"],
        ["config", "user.email", "t@example.com"],
        ["config", "user.name", "t"],
        ["add", "-A"],
        ["commit", "-q", "--allow-empty", "-m", "base"],
    ):
        subprocess.run(["git", *args], cwd=dest, check=False)


def run_task(task: Path, env_extra: dict[str, str], model: str, timeout: int) -> tuple[bool, float, bool]:
    """Devuelve (éxito, duración, válido).

    `válido` es False cuando la corrida no llegó a ejecutarse de verdad: el
    binario terminó en menos de un segundo o devolvió un código de error de
    arranque. Esos runs se excluyen de las estadísticas en vez de contarse como
    fallos del modelo.
    """
    prompt = (task / "task.txt").read_text(encoding="utf-8").strip()
    with tempfile.TemporaryDirectory(prefix="var-") as tmp:
        workdir = Path(tmp) / "repo"
        prepare_workdir(task, workdir)
        started = time.time()
        rc: int | None = None
        timed_out = False
        # Un timeout cuenta como fallo de la corrida, no como error del arnés.
        try:
            proc = subprocess.run(
                [str(LAI_BIN), "--model", model, "--base-url",
                 "http://127.0.0.1:11434/v1", "auto", prompt,
                 "--max-iterations", "6"],
                cwd=workdir, capture_output=True, text=True, timeout=timeout,
                env={**os.environ, **env_extra}, check=False,
            )
            rc = proc.returncode
        except subprocess.TimeoutExpired:
            timed_out = True
        duration = time.time() - started

        # Sin tiempo real de trabajo no hay medición: el backend no respondió.
        valid = timed_out or (duration >= 1.0 and rc in (0, 1))
        if not valid:
            return False, round(duration, 1), False

        verify = subprocess.run(
            ["bash", str((task / "verify.sh").resolve())],
            cwd=workdir, capture_output=True, text=True, check=False,
        )
        return verify.returncode == 0, round(duration, 1), True


def stats(values: list[float]) -> tuple[float, float, float, float]:
    """media, desviación típica muestral, mínimo, máximo."""
    n = len(values)
    if n == 0:
        return (0.0, 0.0, 0.0, 0.0)
    mean = sum(values) / n
    if n == 1:
        return (mean, 0.0, values[0], values[0])
    var = sum((v - mean) ** 2 for v in values) / (n - 1)
    return (mean, math.sqrt(var), min(values), max(values))


def required_repeats(sd: float, mde: float, z_alpha: float = 1.96, z_beta: float = 0.84) -> int | None:
    """Repeticiones necesarias para detectar `mde` (en fracción) con la SD dada.

    Aproximación normal para dos muestras pareadas de igual tamaño:
    n = ((z_a + z_b) * sd / mde)^2.
    """
    if mde <= 0:
        return None
    n = ((z_alpha + z_beta) * sd / mde) ** 2
    return max(2, math.ceil(n))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", required=True)
    parser.add_argument("--model", default="qwen3:8b")
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=900)
    parser.add_argument("--variant", action="append", required=True, help="nombre=K=V,K2=V2")
    parser.add_argument("--mde", type=float, default=0.20, help="diferencia a detectar (fracción)")
    parser.add_argument("--json", default=None)
    parser.add_argument("--out", default=None)
    parser.add_argument(
        "--only-variant",
        action="append",
        default=None,
        help="ejecutar solo esta variante (repetible); útil para re-ejecutar una sola",
    )
    parser.add_argument(
        "--merge-json",
        default=None,
        help="fusionar los runs válidos de un JSON previo (por variante/repetición/tarea)",
    )
    args = parser.parse_args(argv)

    if not LAI_BIN.exists():
        print(f"falta el binario: {LAI_BIN}", file=sys.stderr)
        return 2

    if not backend_alive(BASE_URL):
        print(
            f"✗ Backend no responde en {BASE_URL}. Arranca el modelo local antes "
            "de medir: sin backend, cualquier cifra sería falsa.",
            file=sys.stderr,
        )
        return 3

    variants: list[tuple[str, dict[str, str]]] = []
    for spec in args.variant:
        name, _, rest = spec.partition("=")
        env = {}
        for pair in filter(None, (p.strip() for p in rest.split(","))):
            k, _, v = pair.partition("=")
            env[k.strip()] = v.strip()
        variants.append((name.strip(), env))

    if args.only_variant:
        wanted = set(args.only_variant)
        unknown = wanted - {n for n, _ in variants}
        if unknown:
            print(f"variante desconocida: {sorted(unknown)}", file=sys.stderr)
            return 2
        variants = [(n, e) for n, e in variants if n in wanted]

    tasks = sorted(p for p in Path(args.tasks).resolve().iterdir() if (p / "task.txt").exists())
    if not tasks:
        print("no hay tareas", file=sys.stderr)
        return 2

    runs: list[Run] = []

    # Fusionar runs válidos de una medición anterior (p. ej. re-ejecutar solo una
    # variante sin tirar el trabajo ya hecho de la otra).
    if args.merge_json:
        previous = json.loads(Path(args.merge_json).read_text(encoding="utf-8"))
        seen = set()
        for raw in previous.get("runs", []):
            run = Run(
                variant=raw["variant"],
                repeat=raw["repeat"],
                task=raw["task"],
                success=raw["success"],
                duration_s=raw["duration_s"],
                valid=raw.get("valid", True),
            )
            # Los JSON antiguos no traían `valid`: un run de 0 s es un fallo de
            # arnés, no una medición.
            if run.duration_s < 1.0:
                run.valid = False
            if run.valid:
                runs.append(run)
                seen.add((run.variant, run.repeat, run.task))
        print(f"Fusionados {len(runs)} runs válidos de {args.merge_json}", flush=True)
    else:
        seen = set()

    for name, env in variants:
        for repeat in range(1, args.repeats + 1):
            for task in tasks:
                if (name, repeat, task.name) in seen:
                    print(f"↷ {name} r{repeat} / {task.name} (ya medido, se omite)", flush=True)
                    continue
                # Nunca gastar una corrida con el backend caído: sería un
                # "fallo" ficticio del modelo (así se perdieron 14 runs).
                if not backend_alive(BASE_URL):
                    print(
                        f"\n✗ Backend no responde en {BASE_URL} antes de "
                        f"{name} r{repeat}/{task.name}. Abortando sin contaminar "
                        "las estadísticas.",
                        file=sys.stderr,
                    )
                    return 3
                print(f"→ {name} r{repeat} / {task.name} …", flush=True)
                ok, dur, valid = run_task(task, env, args.model, args.timeout)
                runs.append(Run(name, repeat, task.name, ok, dur, valid))
                tag = "OK" if ok else "FALLO"
                if not valid:
                    tag = "INVÁLIDO (arnés)"
                print(f"   {tag} {dur}s", flush=True)

    lines = [
        "# Varianza del arnés (diseño experimental)",
        "",
        f"- **Modelo:** `{args.model}` · **Repeticiones:** {args.repeats} · **Tareas:** {len(tasks)}",
        "- **Propósito:** estimar cuánta dispersión hay entre corridas idénticas antes de",
        "  ampliar la muestra. No declara superioridad.",
        "",
        "## Tasa de éxito por repetición",
        "",
        "| Variante | " + " | ".join(f"r{i}" for i in range(1, args.repeats + 1)) + " | media | sd | rango |",
        "|---|" + "---|" * args.repeats + "---|---:|---|",
    ]
    summary = {}
    # Reportar todas las variantes presentes (pedidas o fusionadas).
    report_names: list[str] = []
    for name, _env in variants:
        if name not in report_names:
            report_names.append(name)
    for r in runs:
        if r.variant not in report_names:
            report_names.append(r.variant)

    for name in report_names:
        per_repeat = []
        for repeat in range(1, args.repeats + 1):
            # Solo cuentan los runs válidos: un backend caído no es un fallo
            # del modelo y sesgaría la tasa hacia abajo.
            rs = [
                r for r in runs
                if r.variant == name and r.repeat == repeat and r.valid
            ]
            per_repeat.append(sum(1 for r in rs if r.success) / len(rs) if rs else None)
        valid_values = [p for p in per_repeat if p is not None]
        mean, sd, lo, hi = stats(valid_values)
        summary[name] = {
            "per_repeat": per_repeat,
            "mean": mean,
            "sd": sd,
            "min": lo,
            "max": hi,
            "valid_repeats": len(valid_values),
            "invalid_runs": sum(
                1 for r in runs if r.variant == name and not r.valid
            ),
        }
        cells = " | ".join(
            "sin datos" if p is None else f"{p * 100:.0f} %" for p in per_repeat
        )
        lines.append(
            f"| `{name}` | {cells} | {mean * 100:.1f} % | {sd * 100:.1f} pp | "
            f"{lo * 100:.0f}–{hi * 100:.0f} % |"
        )

    lines += ["", "## Repeticiones necesarias", ""]
    for name, s in summary.items():
        if s["valid_repeats"] < 2:
            lines.append(
                f"- `{name}`: sin repeticiones válidas suficientes "
                f"({s['valid_repeats']}); no se estima n."
            )
            continue
        n = required_repeats(s["sd"], args.mde)
        lines.append(
            f"- `{name}`: sd = {s['sd'] * 100:.1f} pp → **{n}** repeticiones por variante "
            f"para detectar {args.mde * 100:.0f} pp de diferencia (α=0.05, potencia 0.8)."
        )

    invalid = [r for r in runs if not r.valid]
    if invalid:
        lines += [
            "",
            "## Runs inválidos (excluidos)",
            "",
            f"**{len(invalid)}** runs no se ejecutaron realmente (el backend no "
            "respondía o el binario terminó en < 1 s). Se excluyen de las "
            "estadísticas; no se cuentan como fallo del modelo.",
            "",
        ]
        by_variant: dict[str, int] = {}
        for r in invalid:
            by_variant[r.variant] = by_variant.get(r.variant, 0) + 1
        for name, count in sorted(by_variant.items()):
            lines.append(f"- `{name}`: {count}")

    lines += [
        "",
        "> Si la sd entre repeticiones es del mismo orden que la diferencia buscada,",
        "> ninguna corrida corta puede decidir nada. Ese es el dato que este informe aporta.",
        "",
    ]
    md = "\n".join(lines)
    print()
    print(md)
    if args.out:
        Path(args.out).write_text(md, encoding="utf-8")
    if args.json:
        Path(args.json).write_text(
            json.dumps({"runs": [asdict(r) for r in runs], "summary": summary}, indent=2),
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
