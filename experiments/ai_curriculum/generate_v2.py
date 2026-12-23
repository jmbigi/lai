#!/usr/bin/env python3
"""Genera train/val del currículo IA v2 (6 familias, formas amplias) (REQ-062)."""

from __future__ import annotations

import json
import random
from pathlib import Path

import generate as base
import generate_ood as ood

HERE = Path(__file__).resolve().parent

FAMILIES = [
    "linear_forward",
    "relu_backward",
    "sgd_step",
    "mlp_forward",
    "softmax",
    "layernorm_forward",
]


def v2_case(name: str, rng: random.Random, index: int) -> tuple:
    """Alterna distribución original y amplia para cubrir formas pequeñas y OOD."""
    if name in base.CASES and index % 2 == 0:
        return base.CASES[name](rng)
    return ood.OOD_CASES[name](rng)


def build_rows(prefix: str, count: int) -> list[dict]:
    rows = []
    for name in FAMILIES:
        for index in range(count):
            rng = random.Random(f"{name}-v2-{prefix}-{index}")
            case = v2_case(name, rng, index)
            rows.append(
                {
                    "family": name,
                    "prompt": ood.prompt_for(name, case),
                    "completion": ood.REFERENCES[name],
                }
            )
    return rows


def write_jsonl(path: Path, rows: list[dict]) -> None:
    path.write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
        encoding="utf-8",
    )


def main() -> int:
    train = build_rows("train", 40)
    val = build_rows("val", 2)
    write_jsonl(HERE / "train_v2.jsonl", train)
    write_jsonl(HERE / "val_v2.jsonl", val)
    print(f"train_v2={len(train)} val_v2={len(val)} families={len(FAMILIES)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
