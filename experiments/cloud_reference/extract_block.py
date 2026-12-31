#!/usr/bin/env python3
"""Extrae el bloque objetivo dentro del contenedor SWE-bench (sin gold patch).

Uso dentro de la imagen:
    python3 /tmp/extract_block.py /testbed /tmp/keywords.txt
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, "/tmp")
import locate_hint


def best_line(text, keywords):
    best_score = None
    best_number = 1
    for number, line in enumerate(text.splitlines(), 1):
        score = locate_hint.line_score(line, keywords)
        if best_score is None or score > best_score:
            best_score = score
            best_number = number
    return best_number


def main():
    root = Path(sys.argv[1])
    keywords = [
        line.strip().lower()
        for line in Path(sys.argv[2]).read_text(encoding="utf-8").splitlines()
        if len(line.strip()) >= 4
    ][:14]
    ranked = locate_hint.rank(root, keywords)
    if not ranked:
        print(json.dumps({"error": "no_target"}))
        return 1
    _score, rel, _snippets = ranked[0]
    path = root / rel
    text = path.read_text(encoding="utf-8", errors="ignore")
    lines = text.splitlines()
    line_no = best_line(text, keywords)
    start = max(1, line_no - 30)
    end = min(len(lines), line_no + 30)
    print(
        json.dumps(
            {
                "rel": rel,
                "start": start,
                "end": end,
                "block": "\n".join(lines[start - 1 : end]),
                "file_text": text,
            },
            ensure_ascii=True,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
