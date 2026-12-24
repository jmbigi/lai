#!/usr/bin/env python3
"""Completa una corrida SWE en paralelo y la evalúa (mismo protocolo).

Reparte las instancias pendientes en N workers (contenedores independientes),
fusiona las predicciones y ejecuta el oráculo oficial. Imprime la tasa de
acierto con intervalo de Wilson 95 %.

Uso:
    python3 experiments/cloud_reference/run_parallel.py \
      --run-name anchor29ref-20261224 --model deepseek-v4.1-flash-fast \
      --base-url http://127.0.0.1:8801/v1 --workers 3
"""

from __future__ import annotations

import argparse
import json
import math
import subprocess
import sys
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
SAMPLE = ROOT / "experiments" / "swe_strategy" / "sample_n30.json"
PREDICTIONS = ROOT / "swebench" / "data" / "predictions"
EXCLUDED = {"django__django-10097"}


def wilson(k: int, n: int, z: float = 1.96) -> tuple[float, float]:
    if n == 0:
        return (0.0, 1.0)
    p = k / n
    denom = 1 + z * z / n
    centre = p + z * z / (2 * n)
    margin = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return (max(0.0, (centre - margin) / denom), min(1.0, (centre + margin) / denom))


def run_verdict(scored: int, empty: int, infra: int) -> tuple[str, str]:
    """Veredicto de validez (L-2026-243): vacías altas o infra => NO VALIDA."""
    total = scored + empty
    if total == 0:
        return "NO_VALIDA", "sin instancias"
    if infra:
        return "NO_VALIDA", f"{infra} error(es) de infraestructura"
    if empty / total > 0.5:
        return "NO_VALIDA", f"vacías {empty}/{total} > 50%"
    return "VALIDA", f"vacías {empty}/{total}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-name", required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--base-url", required=True)
    parser.add_argument("--workers", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=600)
    parser.add_argument("--agentless-mode", default="block", choices=["block", "diff", "lines", "edits"])
    args = parser.parse_args()

    sample = {
        row["instance_id"]
        for row in json.loads(SAMPLE.read_text(encoding="utf-8"))["instances"]
    } - EXCLUDED
    pred = PREDICTIONS / f"{args.run_name}.jsonl"
    done: set[str] = set()
    if pred.exists():
        for line in pred.read_text(encoding="utf-8").splitlines():
            if line.strip():
                done.add(json.loads(line)["instance_id"])
    todo = sorted(sample - done)
    print(f"pendientes: {len(todo)} de {len(sample)}", flush=True)
    if not todo:
        todo = []

    chunks = [todo[i :: args.workers] for i in range(args.workers)]
    chunks = [chunk for chunk in chunks if chunk]
    threads: list[threading.Thread] = []

    def worker(index: int, ids: list[str]) -> None:
        cmd = [
            sys.executable,
            str(ROOT / "swebench" / "run_eval.py"),
            "--model",
            args.model,
            "--base-url",
            args.base_url,
            "--skip-preflight",
            "--run-name",
            f"{args.run_name}-w{index}",
            "--no-oracle-hints",
            "--agentless",
            "--agentless-mode",
            args.agentless_mode,
            "--timeout",
            str(args.timeout),
            "--force",
        ]
        for iid in ids:
            cmd += ["--instance", iid]
        print(f"[w{index}] {len(ids)} tareas", flush=True)
        proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
        tail = (proc.stdout or proc.stderr).strip().splitlines()[-3:]
        print(f"[w{index}] rc={proc.returncode} :: {' | '.join(tail)[:200]}", flush=True)

    for index, ids in enumerate(chunks):
        thread = threading.Thread(target=worker, args=(index, ids))
        thread.start()
        threads.append(thread)
    for thread in threads:
        thread.join()

    # Fusiona todas las predicciones en el archivo de la corrida.
    merged: dict[str, dict] = {}
    for path in sorted(PREDICTIONS.glob(f"{args.run_name}*.jsonl")):
        for line in path.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            row = json.loads(line)
            merged[row["instance_id"]] = row
    with pred.open("w", encoding="utf-8", newline="\n") as handle:
        for iid in sorted(merged):
            handle.write(json.dumps(merged[iid], ensure_ascii=False) + "\n")
    print(f"predicciones fusionadas: {len(merged)}/{len(sample)}", flush=True)

    subprocess.run(
        [
            sys.executable,
            str(ROOT / "swebench" / "evaluate.py"),
            "--predictions",
            str(pred),
            "--run-id",
            args.run_name,
            "--force",
        ],
        cwd=str(ROOT),
    )
    report = json.loads(
        (ROOT / "swebench" / "data" / "evaluation" / args.run_name / "report.json").read_text(
            encoding="utf-8"
        )
    )
    summary = report.get("summary", {})
    resolved = int(summary.get("resolved") or 0)
    scored = int(summary.get("scored") or 0)
    low, high = wilson(resolved, scored)
    print(f"\n{args.run_name}: {resolved}/{scored} = {resolved / scored:.1%}" if scored else "sin evaluadas")
    print(f"Wilson 95 %: [{low:.1%} – {high:.1%}]")
    empty = int(summary.get("empty_patch") or 0)
    infra = int(summary.get("infra_errors") or 0)
    print(f"vacías: {empty}  infra: {infra}")
    verdict, reason = run_verdict(scored, empty, infra)
    print(f"VEREDICTO: {verdict} ({reason})")
    if verdict != "VALIDA":
        print("Esta corrida NO mide capacidad (Reglas 24 y 35).")
        return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
