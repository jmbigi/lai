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
import hashlib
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
PREDICTIONS = ROOT / "swebench" / "data" / "predictions"
RUNS = ROOT / "experiments" / "swe_strategy" / "runs"
MODEL = "lai-v10-3b-chat:latest"
RUN_TAG = "v3"
RUN_NAMES = {
    "baseline": f"baseline_n30_{RUN_TAG}",
    "intervencion": f"intervencion_n30_{RUN_TAG}",
}
EXPECTED_BIN_SHA256 = "9f43db47c4bbbf46128eda8b7269acabf6d0b7b85babbc92fb396e51d5306de0"
BIN = Path(
    os.environ.get("LAI_SWEBENCH_BIN")
    or (ROOT.parent / "models" / "lai_swe_bin" / "lai")
)


def file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def mcnemar(b: int, c: int) -> float:
    n = b + c
    if n == 0:
        return 1.0
    tail = sum(math.comb(n, i) for i in range(min(b, c) + 1)) / (2**n)
    return min(1.0, 2 * tail)


def ids() -> list[str]:
    return [x["instance_id"] for x in json.loads(SAMPLE.read_text(encoding="utf-8"))["instances"]]


def run_arm(arm: str) -> int:
    if not BIN.exists():
        print(f"Falta el binario SWE {BIN}", file=sys.stderr)
        return 2
    actual_sha = file_sha256(BIN)
    if actual_sha != EXPECTED_BIN_SHA256:
        print(
            f"Binario SWE no coincide con el hash congelado: {actual_sha} != "
            f"{EXPECTED_BIN_SHA256}",
            file=sys.stderr,
        )
        return 2
    run_name = RUN_NAMES[arm]
    RUNS.mkdir(parents=True, exist_ok=True)
    cmd = [
        sys.executable,
        str(ROOT / "swebench" / "run_eval.py"),
        "--model",
        MODEL,
        "--run-name",
        run_name,
        "--no-oracle-hints",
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
    env["LAI_SWEBENCH_BIN"] = str(BIN)
    env["LAI_SWEBENCH_INSTALL_BWRAP"] = "0"
    print(
        f"Ejecutando {arm} run_name={run_name} bin={BIN} "
        f"sha256={actual_sha} oracle_hints=False",
        flush=True,
    )
    try:
        rc = subprocess.run(
            cmd, cwd=str(ROOT), env=env, timeout=7200, check=False
        ).returncode
    except subprocess.TimeoutExpired:
        print("Timeout global del brazo (7200 s)", file=sys.stderr)
        rc = 124
    if rc != 0:
        print(f"AVISO: run_eval rc={rc}", file=sys.stderr)
    pred_path = PREDICTIONS / f"{run_name}.jsonl"
    out = RUNS / f"{arm}_n30_{RUN_TAG}.jsonl"
    if pred_path.exists():
        shutil.copy2(pred_path, out)
        for suffix in (".meta.json", ".config.json"):
            sidecar = PREDICTIONS / f"{run_name}{suffix}"
            if sidecar.exists():
                shutil.copy2(sidecar, RUNS / f"{arm}_n30_{RUN_TAG}{suffix}")
        print("Predicciones guardadas en", out, flush=True)
    else:
        print("No hay predicciones", file=sys.stderr)
        return 2
    run_id = f"{arm}-n30-{RUN_TAG}-{datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')}"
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
        candidates = sorted(
            (ROOT / "swebench" / "data" / "evaluation").glob(
                f"{arm}-n30-{RUN_TAG}-*/report.json"
            )
        )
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
