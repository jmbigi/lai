#!/usr/bin/env python3
"""Recolecta tareas reales del split train de SWE-bench (no del test).

Objetivo: construir un piloto de especialización 3B con código real y parches
gold verificados, usando repositorios disjuntos de la muestra de evaluación
(django, sympy, sphinx, matplotlib, scikit-learn).

No usa la red en tiempo de ejecución del agente: solo descarga una vez datos
públicos y clona repos públicos. El resultado se registra con SHA-256.
"""

from __future__ import annotations

import hashlib
import json
import re
from collections import Counter
from pathlib import Path

from datasets import load_dataset

ROOT = Path(__file__).resolve().parent
RAW = ROOT / "raw_train.jsonl"
META = ROOT / "raw_train.meta.json"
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
# Repos disjuntos de la muestra de evaluación; no se entrenó con django,
# sympy, sphinx, matplotlib ni scikit-learn.
REPOS = {"conan-io/conan", "celery/celery", "docker/compose"}
MAX_PER_REPO = 300
MAX_PATCH_CHARS = 8000


def paths(patch: str) -> list[str]:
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
    with RAW.open("w", encoding="utf-8", newline="\n") as out:
        for row in ds:
            scanned += 1
            repo = row.get("repo") or ""
            if repo not in REPOS:
                continue
            if counts[repo] >= MAX_PER_REPO:
                if sum(counts.values()) >= MAX_PER_REPO * len(REPOS):
                    break
                continue
            iid = row.get("instance_id") or ""
            if iid in EVAL_IDS:
                continue
            patch = row.get("patch") or ""
            test_patch = row.get("test_patch") or ""
            if not patch.strip():
                continue
            if len(patch) > MAX_PATCH_CHARS:
                continue
            files = paths(patch)
            if len(files) != 1:
                continue
            # No entrenar con el test_patch ni con archivos de test.
            if not files[0].endswith(".py") or "test" in files[0].lower():
                continue
            record = {
                "instance_id": iid,
                "repo": repo,
                "base_commit": row.get("base_commit"),
                "problem_statement": row.get("problem_statement") or "",
                "patch": patch,
                "test_patch": test_patch,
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
        "raw_sha256": sha256(RAW),
        "max_patch_chars": MAX_PATCH_CHARS,
        "repos": sorted(REPOS),
    }
    META.write_text(json.dumps(meta, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
