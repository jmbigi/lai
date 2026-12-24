#!/usr/bin/env python3
"""Auditoría de calidad de los datos de P5 (sin modelo, sin Docker).

Mide tamaño de contexto, cambios por parche, balance por repo, truncamiento
del issue y posibles duplicados. No evalúa resolución SWE.
"""

from __future__ import annotations

import difflib
import json
import re
import statistics
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent
TRAIN = ROOT / "p5_train.jsonl"
VAL = ROOT / "p5_val.jsonl"
OUT = ROOT / "p5_data_audit.json"


def rows(path: Path) -> list[dict]:
    return [
        json.loads(line)
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def block_completion(record: dict) -> tuple[list[str], list[str]]:
    prompt = record["prompt"]
    match = re.search(r"CURRENT BLOCK:\n(.*)$", prompt, re.S)
    old = match.group(1).splitlines() if match else []
    new_match = re.search(r"BLOCK_START\n(.*)\nBLOCK_END", record["completion"], re.S)
    new = new_match.group(1).splitlines() if new_match else []
    return old, new


def audit(name: str, records: list[dict]) -> dict:
    repos = Counter()
    block_lines: list[int] = []
    changes: list[int] = []
    issue_chars: list[int] = []
    completion_chars: list[int] = []
    funcs = 0
    truncated_issues = 0
    hashes = Counter()
    for record in records:
        repos[record["repo"]] += 1
        old, new = block_completion(record)
        block_lines.append(len(old))
        diff = list(difflib.ndiff(old, new))
        changes.append(sum(1 for line in diff if line[:1] in "+-"))
        prompt = record["prompt"]
        issue = prompt.split("CURRENT BLOCK:")[0]
        issue_chars.append(len(issue))
        completion_chars.append(len(record["completion"]))
        if "def " in record["completion"] or "class " in record["completion"]:
            funcs += 1
        if len(issue) >= 2000:
            truncated_issues += 1
        hashes[record["completion"]] += 1
    return {
        "split": name,
        "n": len(records),
        "repos": dict(repos),
        "block_lines_median": statistics.median(block_lines),
        "block_lines_p90": sorted(block_lines)[int(len(block_lines) * 0.9)],
        "changed_lines_median": statistics.median(changes),
        "changed_lines_p90": sorted(changes)[int(len(changes) * 0.9)],
        "changed_lines_max": max(changes),
        "changed_le_2": sum(1 for value in changes if value <= 2),
        "issue_chars_median": statistics.median(issue_chars),
        "issue_truncated_ge_2000": truncated_issues,
        "completion_chars_median": statistics.median(completion_chars),
        "has_def_or_class": funcs,
        "duplicate_completions": sum(1 for count in hashes.values() if count > 1),
        "max_duplicate": max(hashes.values()),
    }


def main() -> int:
    payload = {
        "train": audit("train", rows(TRAIN)),
        "val": audit("val", rows(VAL)),
    }
    OUT.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(payload, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
