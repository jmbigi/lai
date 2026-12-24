#!/usr/bin/env python3
"""F1 — auditoría offline de recuperación para el plan RAG.

No usa Docker ni el oráculo oculto. Mide si el corpus del split train puede
recuperar ejemplos cercanos (misma ruta/fichero y solapamiento de issue) en dos
regímenes:

- **same_repo**: consultas retenidas de un repo que sigue en el corpus (útil
  para R1, contexto de código del mismo repo).
- **cross_repo**: un repo completo fuera del corpus (el régimen real de R2,
  correcciones de otros repos).

Métricas: same_file@5, same_dir@5, issue Jaccard@5, cosine top-1. Es solo una
señal de recuperación, no de resolución SWE.
"""

from __future__ import annotations

import json
import random
import re
from collections import defaultdict
from pathlib import Path

import numpy as np
from sentence_transformers import SentenceTransformer
from sklearn.feature_extraction.text import TfidfVectorizer
from sklearn.metrics.pairwise import cosine_similarity

ROOT = Path(__file__).resolve().parent
CORPUS = ROOT / "corpus.jsonl"
OUT = ROOT / "retrieval_audit.json"


def read_corpus() -> list[dict]:
    return [
        json.loads(line)
        for line in CORPUS.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def tokens(text: str) -> set[str]:
    return {
        word.lower()
        for word in re.findall(r"[A-Za-z_][A-Za-z0-9_]{3,}", text or "")
    }


def same_file(a: str, b: str) -> bool:
    return Path(a).name == Path(b).name


def same_dir(a: str, b: str) -> bool:
    return str(Path(a).parent) == str(Path(b).parent)


def rank(
    query_text: str,
    docs: list[dict],
    tfidf: TfidfVectorizer,
    matrix,
    embeddings: np.ndarray,
    query_emb: np.ndarray,
    *,
    top_k: int = 5,
) -> list[int]:
    q = tfidf.transform([query_text])
    lexical = cosine_similarity(q, matrix).ravel()
    semantic = (embeddings @ query_emb).ravel()
    # RRF simple: suma de rangos inversos léxico + semántico.
    lexical_order = np.argsort(-lexical)
    semantic_order = np.argsort(-semantic)
    score = np.zeros(len(docs))
    for rank_pos, idx in enumerate(lexical_order[: max(50, top_k * 10)], start=1):
        score[idx] += 1.0 / (60 + rank_pos)
    for rank_pos, idx in enumerate(semantic_order[: max(50, top_k * 10)], start=1):
        score[idx] += 1.0 / (60 + rank_pos)
    return list(np.argsort(-score)[:top_k])


def evaluate(queries: list[dict], docs: list[dict], top_k: int = 5, include_file: bool = True) -> dict:
    texts = [
        (d["problem_statement"] + "\n" + d["file"]) if include_file else d["problem_statement"]
        for d in docs
    ]
    tfidf = TfidfVectorizer(ngram_range=(1, 2), min_df=2, max_features=200_000)
    matrix = tfidf.fit_transform(texts)
    model = SentenceTransformer("all-MiniLM-L6-v2", local_files_only=True)
    embeddings = model.encode(
        [d["problem_statement"] for d in docs],
        batch_size=64,
        show_progress_bar=False,
        normalize_embeddings=True,
    )
    query_embeddings = model.encode(
        [q["problem_statement"] for q in queries],
        batch_size=64,
        show_progress_bar=False,
        normalize_embeddings=True,
    )
    rows = []
    for query, q_emb in zip(queries, query_embeddings, strict=True):
        text = (query["problem_statement"] + "\n" + query["file"]) if include_file else query["problem_statement"]
        ids = rank(text, docs, tfidf, matrix, embeddings, q_emb, top_k=top_k)
        retrieved = [docs[i] for i in ids]
        jaccards = []
        for item in retrieved:
            a, b = tokens(query["problem_statement"]), tokens(item["problem_statement"])
            jaccards.append(len(a & b) / max(1, len(a | b)))
        rows.append(
            {
                "instance_id": query["instance_id"],
                "repo": query["repo"],
                "file": query["file"],
                "same_file@5": sum(same_file(query["file"], d["file"]) for d in retrieved),
                "same_dir@5": sum(same_dir(query["file"], d["file"]) for d in retrieved),
                "same_repo@5": sum(d["repo"] == query["repo"] for d in retrieved),
                "issue_jaccard@5": round(float(np.mean(jaccards)), 4),
                "top1_cosine": round(float((embeddings[ids[0]] @ q_emb).item()), 4),
                "retrieved": [d["instance_id"] for d in retrieved],
            }
        )
    return {
        "queries": len(queries),
        "same_file@5_mean": round(float(np.mean([r["same_file@5"] for r in rows])), 4),
        "same_dir@5_mean": round(float(np.mean([r["same_dir@5"] for r in rows])), 4),
        "same_repo@5_mean": round(float(np.mean([r["same_repo@5"] for r in rows])), 4),
        "issue_jaccard@5_mean": round(float(np.mean([r["issue_jaccard@5"] for r in rows])), 4),
        "top1_cosine_mean": round(float(np.mean([r["top1_cosine"] for r in rows])), 4),
        "rows": rows,
    }


def main() -> int:
    corpus = read_corpus()
    rng = random.Random(42)
    by_repo: dict[str, list[dict]] = defaultdict(list)
    for row in corpus:
        by_repo[row["repo"]].append(row)

    # Same-repo: retener 15% por repo (máx. 20) y dejar el resto en el índice.
    queries: list[dict] = []
    docs: list[dict] = []
    heldout_ids: set[str] = set()
    for repo, rows in sorted(by_repo.items()):
        rows = list(rows)
        rng.shuffle(rows)
        n = min(20, max(1, len(rows) // 7))
        queries.extend(rows[:n])
        docs.extend(rows[n:])
        heldout_ids.update(row["instance_id"] for row in rows[:n])
    same_repo = evaluate(queries, docs)
    same_repo_issue = evaluate(queries, docs, include_file=False)

    # Cross-repo: un repo completo fuera del corpus; consultas = todas sus filas.
    heldout_repo = "celery/celery"
    cross_queries = by_repo[heldout_repo]
    cross_docs = [row for row in corpus if row["repo"] != heldout_repo]
    cross_repo = evaluate(cross_queries, cross_docs)
    cross_repo_issue = evaluate(cross_queries, cross_docs, include_file=False)

    payload = {
        "corpus_sha256": json.loads((ROOT / "corpus.meta.json").read_text())["corpus_sha256"],
        "heldout_repo": heldout_repo,
        "same_repo": same_repo,
        "same_repo_issue": same_repo_issue,
        "cross_repo": cross_repo,
        "cross_repo_issue": cross_repo_issue,
    }
    OUT.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(
        json.dumps(
            {
                "same_repo": {k: v for k, v in same_repo.items() if k != "rows"},
                "same_repo_issue": {k: v for k, v in same_repo_issue.items() if k != "rows"},
                "cross_repo": {k: v for k, v in cross_repo.items() if k != "rows"},
                "cross_repo_issue": {k: v for k, v in cross_repo_issue.items() if k != "rows"},
                "out": str(OUT),
            },
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
