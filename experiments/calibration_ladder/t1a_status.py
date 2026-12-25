#!/usr/bin/env python3
"""Estado legible de T1a (trayectorias y entrenamiento)."""

from __future__ import annotations

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
STATE = HERE / "t1a_state.json"
TRAJ = HERE / "t1a_trajectories.jsonl"
ADAPTER = HERE / "adapter_t1a" / "metrics.json"


def main() -> int:
    state = json.loads(STATE.read_text(encoding="utf-8")) if STATE.exists() else {}
    done = state.get("sites_done") or []
    collected = state.get("collected", 0)
    print(f"trayectorias guardadas : {collected}")
    print(f"sitios procesados      : {len(done)}")
    if TRAJ.exists():
        rows = [json.loads(line) for line in TRAJ.read_text(encoding="utf-8").splitlines() if line.strip()]
        train = sum(1 for row in rows if row.get("split") == "train")
        print(f"split                  : train={train} val={len(rows) - train}")
        if rows:
            last = rows[-1]
            turns = sum(1 for m in last["messages"] if m["role"] == "assistant")
            print(f"última trayectoria     : {last['module']}::{last['function']} ({turns} turnos)")
    if ADAPTER.exists():
        metrics = json.loads(ADAPTER.read_text(encoding="utf-8"))
        print(f"adapter entrenado      : train_loss={metrics.get('train_loss')} samples={metrics.get('samples')}")
    else:
        print("adapter entrenado      : no")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
