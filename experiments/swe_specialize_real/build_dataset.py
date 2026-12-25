#!/usr/bin/env python3
"""Construye pares prompt/completion para el piloto de especialización 3B.

Fuente: `raw_train.jsonl` (split train de SWE-bench, repos disjuntos de la
evaluación). Para cada tarea de un solo archivo y un solo hunk:

1. hace checkout del `base_commit` en el clon local;
2. extrae un bloque de ±60 líneas alrededor del hunk;
3. construye el bloque corregido con las líneas `+`/contexto del parche gold;
4. valida que el archivo completo corregido sea Python válido;
5. escribe `train.jsonl`/`val.jsonl` con prompt/completion y un meta con hashes.

No aplica el `test_patch` ni usa tests ocultos. El parche gold del split train
es la única supervisión.
"""

from __future__ import annotations

import hashlib
import json
import random
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
RAW = ROOT / "raw_train.jsonl"
REPOS = ROOT / "repos"
TRAIN = ROOT / "train.jsonl"
VAL = ROOT / "val.jsonl"
META = ROOT / "dataset.meta.json"
CONTEXT = 20
HUNK_RE = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    digest.update(path.read_bytes())
    return digest.hexdigest()


def repo_dir(repo: str) -> Path:
    return REPOS / repo.split("/")[-1]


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
        if line.startswith(("\\ No newline",)):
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


def build_completion(old_block: list[str], new_lines: list[str], offset: int, old_count: int) -> list[str]:
    return old_block[:offset] + new_lines + old_block[offset + old_count :]


def main() -> int:
    rows = [
        json.loads(line)
        for line in RAW.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    built: list[dict] = []
    skipped = {"checkout": 0, "file": 0, "hunks": 0, "match": 0, "syntax": 0, "large": 0}
    for row in rows:
        repo = repo_dir(row["repo"])
        commit = row["base_commit"]
        rel = row["file"]
        if not repo.is_dir():
            skipped["checkout"] += 1
            continue
        check = subprocess.run(
            ["git", "-C", str(repo), "cat-file", "-e", f"{commit}^{{commit}}"],
            capture_output=True,
            text=True,
        )
        if check.returncode != 0:
            skipped["checkout"] += 1
            continue
        if subprocess.run(
            ["git", "-C", str(repo), "checkout", "-q", commit],
            capture_output=True,
            text=True,
        ).returncode != 0:
            skipped["checkout"] += 1
            continue
        path = repo / rel
        try:
            text = path.read_text(encoding="utf-8")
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
        new_block = build_completion(old_block, new_lines, offset, len(old_lines))
        patched = lines[:start_idx] + new_lines + lines[start_idx + len(old_lines) :]
        try:
            compile("\n".join(patched) + "\n", str(path), "exec")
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
    random.Random(42).shuffle(built)
    cut = max(1, int(len(built) * 0.8))
    train_rows, val_rows = built[:cut], built[cut:]
    for path, subset in ((TRAIN, train_rows), (VAL, val_rows)):
        with path.open("w", encoding="utf-8", newline="\n") as out:
            for item in subset:
                out.write(json.dumps(item, ensure_ascii=False) + "\n")
    meta = {
        "source": "princeton-nlp/SWE-bench train",
        "raw_sha256": sha256(RAW),
        "built": len(built),
        "train": len(train_rows),
        "val": len(val_rows),
        "skipped": skipped,
        "train_sha256": sha256(TRAIN),
        "val_sha256": sha256(VAL),
        "context": CONTEXT,
        "split_seed": 42,
        "repos": sorted({row["repo"] for row in built}),
    }
    META.write_text(json.dumps(meta, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
