#!/usr/bin/env python3
"""Corrida pareada n=29 para T4 (hint_search + fallback E8)."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
N29 = 29
EXCLUDED = "django__django-10097"


def main() -> int:
    sample = json.loads(
        (ROOT / "experiments/swe_strategy/sample_n30.json").read_text()
    )
    ids = [
        x["instance_id"]
        for x in sample["instances"]
        if x["instance_id"] != EXCLUDED
    ]
    if len(ids) != N29:
        raise ValueError(N29, len(ids))
    cmd = [
        sys.executable,
        str(ROOT / "swebench/run_eval.py"),
        "--model",
        "lai-t1a-e8-3b:latest",
        "--run-name",
        "t4-hint-n29",
        "--no-oracle-hints",
        "--agentless",
        "--agentless-mode",
        "hint_search",
        "--timeout",
        "900",
        "--max-iterations",
        "1",
        "--profile",
        "full",
        "--planner",
        "deterministic",
        "--base-url",
        "http://127.0.0.1:11434/v1",
    ]
    for instance_id in ids:
        cmd += ["--instance", instance_id]
    sys.stdout.write(f"running {len(ids)} instances\n")
    return subprocess.call(cmd, cwd=str(ROOT))


if __name__ == "__main__":
    raise SystemExit(main())
