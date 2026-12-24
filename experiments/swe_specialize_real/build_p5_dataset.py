#!/usr/bin/env python3
"""P5 — construye un dataset real más grande a partir de corpus.jsonl.

Usa los clones locales de repos disjuntos de la evaluación. Mantiene la misma
formulación de bloque ±20 que P4, pero diversifica repos y aumenta la escala.
"""

from __future__ import annotations

import hashlib
import json
import random
import re
import subprocess
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent
CORPUS = ROOT.parent / "swe_rag" / "corpus.jsonl"
REPOS = ROOT / "repos"
TRAIN = ROOT / "p5_train.jsonl"
VAL = ROOT / "p5_val.jsonl"
META = ROOT / "p5_dataset.meta.json"
CONTEXT = 20
MAX_PER_REPO = 180
MAX_TOTAL = 1000
HUNK_RE = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    digest.update(path.read_bytes())
    return digest.hexdigest()


def parse_hunks(patch: str) -> list[dict]:
    hunks: list[dict] = []
    current = None
    for line in patch.splitlines():
        match = HUNK_RE.match(line)
        if match:
            if current is not None:
                hunks.append(current)
            current = {
                "old_start": int(match.group(1)),
                "old_count": int(match.group(2) or "1"),
                "lines": [],
            }
            continue
        if current is None:
            continue
        if line.startswith(("diff --git ", "--- ", "+++ ")):
            continue
        if line.startswith("\\ No newline"):
            continue
        current["lines"].append(line)
    if current is not None:
        hunks.append(current)
    return hunks


def hunk_parts(hunk: dict) -> tuple[list[str], list[str]]:
    old: list[str] = []
    new: list[str] = []
    for line in hunk["lines"]:
        tag, body = line[:1], line[1:]
        if tag == " ":
            old.append(body)
            new.append(body)
        elif tag == "-":
            old.append(body)
        elif tag == "+":
            new.append(body)
        else:
            raise ValueError(f"línea de hunk inválida: {line!r}")
    return old, new


def main() -> int:
    rows = [
        json.loads(line)
        for line in CORPUS.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    random.Random(42).shuffle(rows)
    built: list[dict] = []
    counts: Counter[str] = Counter()
    skipped: Counter[str] = Counter()
    for row in rows:
        if len(built) >= MAX_TOTAL:
            break
        repo_name = row["repo"].split("/")[-1]
        repo = REPOS / repo_name
        if not repo.is_dir():
            skipped["no_repo:" + repo_name] += 1
            continue
        if counts[row["repo"]] >= MAX_PER_REPO:
            continue
        commit = row["base_commit"]
        rel = row["file"]
        if subprocess.run(
            ["git", "-C", str(repo), "cat-file", "-e", f"{commit}^{{commit}}"],
            capture_output=True,
            text=True,
        ).returncode != 0:
            skipped["no_commit"] += 1
            continue
        if subprocess.run(
            ["git", "-C", str(repo), "checkout", "-q", commit],
            capture_output=True,
            text=True,
        ).returncode != 0:
            skipped["checkout"] += 1
            continue
        try:
            text = (repo / rel).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            skipped["file"] += 1
            continue
        lines = text.splitlines()
        if len(lines) > 1500 or len(text) > 120_000:
            skipped["large"] += 1
            continue
        hunks = parse_hunks(row["patch"])
        if len(hunks) != 1:
            skipped["hunks"] += 1
            continue
        hunk = hunks[0]
        old_lines, new_lines = hunk_parts(hunk)
        start_idx = hunk["old_start"] - 1
        if start_idx < 0 or lines[start_idx : start_idx + len(old_lines)] != old_lines:
            skipped["match"] += 1
            continue
        block_start = max(1, hunk["old_start"] - CONTEXT)
        block_end = min(len(lines), hunk["old_start"] + len(old_lines) + CONTEXT)
        old_block = lines[block_start - 1 : block_end]
        offset = start_idx - (block_start - 1)
        new_block = old_block[:offset] + new_lines + old_block[offset + len(old_lines) :]
        patched = lines[:start_idx] + new_lines + lines[start_idx + len(old_lines) :]
        try:
            compile("\n".join(patched) + "\n", str(repo / rel), "exec")
        except SyntaxError:
            skipped["syntax"] += 1
            continue
        prompt = (
            f"ISSUE:\n{row['problem_statement'][:2000]}\n\n"
            f"FILE: {rel} (lines {block_start}-{block_end})\n\n"
            f"CURRENT BLOCK:\n" + "\n".join(old_block) + "\n"
        )
        completion = "BLOCK_START\n" + "\n".join(new_block) + "\nBLOCK_END\n"
        built.append(
            {
                "prompt": prompt,
                "completion": completion,
                "instance_id": row["instance_id"],
                "repo": row["repo"],
                "file": rel,
                "base_commit": commit,
            }
        )
        counts[row["repo"]] += 1
    random.Random(42).shuffle(built)
    cut = max(1, int(len(built) * 0.8))
    for path, subset in ((TRAIN, built[:cut]), (VAL, built[cut:])):
        with path.open("w", encoding="utf-8", newline="\n") as out:
            for item in subset:
                out.write(json.dumps(item, ensure_ascii=False) + "\n")
    meta = {
        "source": "SWE-bench train / corpus.jsonl",
        "built": len(built),
        "train": cut,
        "val": len(built) - cut,
        "per_repo": dict(counts),
        "skipped": dict(skipped),
        "context": CONTEXT,
        "train_sha256": sha256(TRAIN),
        "val_sha256": sha256(VAL),
        "split_seed": 42,
    }
    META.write_text(json.dumps(meta, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
