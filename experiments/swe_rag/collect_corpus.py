#!/usr/bin/env python3
"""F0 — corpus de parches reales para el plan RAG (sin tests ni evaluación).

Descarga una vez el split `train` de SWE-bench, excluye los IDs de
`SWE-bench Verified` usados por lai y guarda issues + parches single-file.
No descarga código ni usa `test_patch`; el corpus es solo texto para el
audit de recuperación.
"""

from __future__ import annotations

import hashlib
import json
import re
from collections import Counter
from pathlib import Path

from datasets import load_dataset

ROOT = Path(__file__).resolve().parent
CORPUS = ROOT / "corpus.jsonl"
META = ROOT / "corpus.meta.json"
EVAL_IDS = {
    row["instance_id"]
    for row in (
        json.loads(line)
        for line in (ROOT.parents[1] / "swebench" / "data" / "instances.jsonl")
        .read_text(encoding="utf-8")
        .splitlines()
        if line.strip()
    )
}
EVAL_REPOS = {
    "django/django",
    "sympy/sympy",
    "sphinx-doc/sphinx",
    "matplotlib/matplotlib",
    "scikit-learn/scikit-learn",
}
MAX_TOTAL = 2500
MAX_PER_REPO = 300
MAX_PATCH = 8000


def files_in_patch(patch: str) -> list[str]:
    return sorted(set(re.findall(r"^diff --git a/(.+?) b/", patch or "", re.M)))


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    digest.update(path.read_bytes())
    return digest.hexdigest()


def main() -> int:
    ds = load_dataset("princeton-nlp/SWE-bench", split="train", streaming=True)
    counts: Counter[str] = Counter()
    kept = 0
    scanned = 0
    with CORPUS.open("w", encoding="utf-8", newline="\n") as out:
        for row in ds:
            scanned += 1
            if kept >= MAX_TOTAL:
                break
            repo = row.get("repo") or ""
            if repo in EVAL_REPOS:
                continue
            iid = row.get("instance_id") or ""
            if iid in EVAL_IDS:
                continue
            patch = row.get("patch") or ""
            problem = row.get("problem_statement") or ""
            if not patch.strip() or not problem.strip() or len(patch) > MAX_PATCH:
                continue
            files = files_in_patch(patch)
            if len(files) != 1 or not files[0].endswith(".py"):
                continue
            if "test" in files[0].lower():
                continue
            if counts[repo] >= MAX_PER_REPO:
                continue
            record = {
                "instance_id": iid,
                "repo": repo,
                "base_commit": row.get("base_commit"),
                "problem_statement": problem,
                "patch": patch,
                "file": files[0],
            }
            out.write(json.dumps(record, ensure_ascii=False) + "\n")
            counts[repo] += 1
            kept += 1
    meta = {
        "source": "princeton-nlp/SWE-bench train",
        "scanned_rows": scanned,
        "kept": kept,
        "per_repo": dict(counts),
        "eval_ids_excluded": len(EVAL_IDS),
        "eval_repos_excluded": sorted(EVAL_REPOS),
        "max_patch_chars": MAX_PATCH,
        "corpus_sha256": sha256(CORPUS),
    }
    META.write_text(json.dumps(meta, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
