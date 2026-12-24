#!/usr/bin/env python3
"""Campaña SWE n=30 pareada para la categoría 14 (pre-registro 2026-12-23).

Brazos:
- baseline: `lai auto` completo (lai-v10-3b-chat), sin pistas.
- intervencion: Agentless lines + localización determinista (mismo modelo).

Ejecuta el arnés, guarda predicciones, evalúa con el script oficial y calcula
McNemar exacto. No cambia ninguna nota: solo produce evidencia.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
SAMPLE = ROOT / "experiments" / "swe_strategy" / "sample_n30.json"
PRED = ROOT / "swebench" / "data" / "predictions" / "lai-v10-3b-chat_latest.jsonl"
RUNS = ROOT / "experiments" / "swe_strategy" / "runs"
MODEL = "lai-v10-3b-chat:latest"


def mcnemar(b: int, c: int) -> float:
    n = b + c
    if n == 0:
        return 1.0
    tail = sum(math.comb(n, i) for i in range(min(b, c) + 1)) / (2**n)
    return min(1.0, 2 * tail)


def ids() -> list[str]:
    return [x["instance_id"] for x in json.loads(SAMPLE.read_text(encoding="utf-8"))["instances"]]


def run_arm(arm: str) -> int:
    RUNS.mkdir(parents=True, exist_ok=True)
    cmd = [
        sys.executable,
        str(ROOT / "swebench" / "run_eval.py"),
        "--model",
        MODEL,
        "--max-iterations",
        "5",
        "--timeout",
        "600",
        "--force",
    ]
    for iid in ids():
        cmd += ["--instance", iid]
    if arm == "intervencion":
        cmd += ["--agentless", "--agentless-mode", "lines"]
    env = os.environ.copy()
    env["LAI_SWEBENCH_BIN"] = "/home/kubuntu/models/lai_swe_bin/lai"
    print("Ejecutando", arm, "con", len(ids()), "tareas", flush=True)
    try:
        rc = subprocess.run(
            cmd, cwd=str(ROOT), env=env, timeout=7200, check=False
        ).returncode
    except subprocess.TimeoutExpired:
        print("Timeout global del brazo (7200 s)", file=sys.stderr)
        rc = 124
    if rc != 0:
        print(f"AVISO: run_eval rc={rc}", file=sys.stderr)
    out = RUNS / f"{arm}_n30.jsonl"
    if PRED.exists():
        shutil.copy2(PRED, out)
        print("Predicciones guardadas en", out, flush=True)
    else:
        print("No hay predicciones", file=sys.stderr)
        return 2
    run_id = f"{arm}-n30-{datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')}"
    eval_rc = subprocess.call(
        [
            sys.executable,
            str(ROOT / "swebench" / "evaluate.py"),
            "--predictions",
            str(out),
            "--run-id",
            run_id,
            "--force",
        ],
        cwd=str(ROOT),
        timeout=3600,
    )
    print("Evaluación", arm, "rc=", eval_rc, "run_id=", run_id, flush=True)
    return 0


def stats() -> int:
    reports = {}
    for arm in ("baseline", "intervencion"):
        candidates = sorted((ROOT / "swebench" / "data" / "evaluation").glob(f"{arm}-n30-*/report.json"))
        if not candidates:
            print(f"Falta reporte de {arm}", file=sys.stderr)
            return 2
        reports[arm] = json.loads(candidates[-1].read_text(encoding="utf-8"))
    sets = {}
    for arm, report in reports.items():
        inst = report.get("instances", [])
        resolved = {x["instance_id"] for x in inst if x.get("resolved")}
        sets[arm] = resolved
        print(arm, report["summary"], flush=True)
    b = len(sets["baseline"] - sets["intervencion"])
    c = len(sets["intervencion"] - sets["baseline"])
    p = mcnemar(b, c)
    print(f"baseline_only={b} intervencion_only={c} mcnemar_p={p:.3g}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arm", choices=["baseline", "intervencion", "stats"])
    args = parser.parse_args()
    return stats() if args.arm == "stats" else run_arm(args.arm)


if __name__ == "__main__":
    raise SystemExit(main())
