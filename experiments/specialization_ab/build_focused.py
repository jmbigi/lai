#!/usr/bin/env python3
"""Datasets enfocados: código IA y conocimiento LAI separados (con validación)."""

from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
HERE = Path(__file__).resolve().parent


def read(path: Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def write(name: str, rows: list[dict]) -> None:
    (HERE / name).write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
        encoding="utf-8",
    )


def main() -> int:
    ai = read(ROOT / "experiments" / "ai_knowledge" / "train.jsonl")
    lai = read(ROOT / "experiments" / "lai_knowledge" / "train.jsonl")
    write("code_train.jsonl", ai[:-2])
    write("code_val.jsonl", ai[-2:])
    write("knowledge_train.jsonl", lai[:-3])
    write("knowledge_val.jsonl", lai[-3:])
    print(f"code={len(ai)-2}/{len(ai[-2:])} knowledge={len(lai)-3}/{len(lai[-3:])}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
