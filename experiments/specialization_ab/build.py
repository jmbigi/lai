#!/usr/bin/env python3
"""Construye train/val combinando desafíos de IA y conocimiento LAI.

Split determinista: las últimas 2 filas de IA y las últimas 3 de LAI van a
validación; el resto a train. El test de cada corpus queda intacto.
"""

from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
AI = ROOT / "experiments" / "ai_knowledge" / "train.jsonl"
LAI = ROOT / "experiments" / "lai_knowledge" / "train.jsonl"
HERE = Path(__file__).resolve().parent


def read(path: Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def main() -> int:
    ai = read(AI)
    lai = read(LAI)
    train = ai[:-2] + lai[:-3]
    val = ai[-2:] + lai[-3:]
    for name, rows in (("train.jsonl", train), ("val.jsonl", val)):
        (HERE / name).write_text(
            "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
            encoding="utf-8",
        )
    print(f"train={len(train)} val={len(val)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
