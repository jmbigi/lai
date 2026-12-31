#!/usr/bin/env python3
"""D1+D2 — reconstruye ~100 ejemplos con función completa y tests públicos.

Usa los ejemplos P5 ya construidos, los enriquece con:
- contexto de la función completa que contiene el bloque (AST);
- tests públicos existentes que mencionan la función (nunca test_patch).

No entrena ni evalúa; produce el dataset para un adaptador corto.
"""

from __future__ import annotations

import hashlib
import json
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent
REPOS = ROOT / "repos"
TRAIN_SRC = ROOT / "p5_train.jsonl"
TRAIN = ROOT / "d1d2_train.jsonl"
VAL = ROOT / "d1d2_val.jsonl"
META = ROOT / "d1d2.meta.json"
PER_REPO = 15
sys.path.insert(0, str(ROOT.parent.parent / "swebench"))
import agentless_repair as ar  # noqa: E402


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    digest.update(path.read_bytes())
    return digest.hexdigest()


def main() -> int:
    source = [
        json.loads(line)
        for line in TRAIN_SRC.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    by_repo = {}
    for row in source:
        by_repo.setdefault(row["repo"], []).append(row)
    chosen = []
    for repo, rows in sorted(by_repo.items()):
        chosen.extend(rows[:PER_REPO])
    built = []
    counts = Counter()
    with_function = 0
    with_tests = 0
    for row in chosen:
        repo = REPOS / row["repo"].split("/")[-1]
        if not repo.is_dir():
            continue
        if subprocess.run(
            ["git", "-C", str(repo), "checkout", "-q", row["base_commit"]],
            capture_output=True,
            text=True,
        ).returncode != 0:
            continue
        match = re.search(r"FILE: (.*?) \(lines (\d+)-(\d+)\)", row["prompt"])
        if not match:
            continue
        rel, start = match.group(1), int(match.group(2))
        target = repo / rel
        try:
            text = target.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        name_match = re.search(
            r"(?m)^\s*(?:async\s+)?def\s+([A-Za-z_]\w*)", row["completion"]
        )
        name = name_match.group(1) if name_match else ""
        func = ar.function_context(repo, rel, start)
        tests = ar.public_test_context(repo, name) if name else []
        if not func and not tests:
            continue
        extra = ""
        if func:
            extra += "\nFUNCTION CONTEXT (full current function):\n{}\n".format(func)
            with_function += 1
        if tests:
            extra += (
                "\nPUBLIC TEST CONTEXT (existing repository tests; do not edit):\n{}\n"
            ).format("\n\n".join(tests))
            with_tests += 1
        built.append(
            {
                "prompt": row["prompt"].rstrip("\n") + "\n" + extra,
                "completion": row["completion"],
                "instance_id": row["instance_id"],
                "repo": row["repo"],
                "file": rel,
                "function": name,
            }
        )
        counts[row["repo"]] += 1
    built.sort(key=lambda item: item["instance_id"])
    cut = max(1, int(len(built) * 0.8))
    for path, subset in ((TRAIN, built[:cut]), (VAL, built[cut:])):
        with path.open("w", encoding="utf-8", newline="\n") as out:
            for item in subset:
                out.write(json.dumps(item, ensure_ascii=False) + "\n")
    meta = {
        "source": "p5_train enriquecido D1+D2",
        "selected": len(chosen),
        "built": len(built),
        "train": cut,
        "val": len(built) - cut,
        "per_repo": dict(counts),
        "with_function": with_function,
        "with_public_tests": with_tests,
        "train_sha256": sha256(TRAIN),
        "val_sha256": sha256(VAL),
    }
    META.write_text(json.dumps(meta, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
