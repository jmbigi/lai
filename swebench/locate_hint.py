#!/usr/bin/env python3
"""Pista determinista de localización para el arnés SWE (estilo Agentless).

Uso dentro del contenedor:
    python3 /tmp/lai_locate.py /testbed /tmp/lai_keywords.txt

Lee términos clave del issue (extraídos en el host), puntúa los ficheros del
repositorio por coincidencia en ruta y contenido y escribe una pista corta
(top-8 ficheros con líneas candidatas). No usa red ni modelo: es determinista y
solo orienta la búsqueda; el agente sigue leyendo y decidiendo.
"""

from __future__ import annotations

import os
import re
from pathlib import Path

SKIP_DIRS = {".git", ".venv", "venv", "node_modules", "__pycache__", "build", "dist", ".tox"}
MAX_FILES = 8
MAX_SNIPPETS = 2
SNIPPET_CHARS = 140


def load_keywords(path: Path) -> list[str]:
    if not path.exists():
        return []
    words = [line.strip().lower() for line in path.read_text(encoding="utf-8").splitlines()]
    return [word for word in words if len(word) >= 4][:14]


def iter_source_files(root: Path, limit: int = 6000):
    count = 0
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS and not d.startswith("."))
        for name in sorted(filenames):
            if not name.endswith((".py", ".rst", ".md", ".txt")):
                continue
            path = Path(dirpath) / name
            try:
                if path.stat().st_size > 400_000:
                    continue
            except OSError:
                continue
            yield path
            count += 1
            if count >= limit:
                return


def rank(root: Path, keywords: list[str]) -> list[tuple[int, Path, list[str]]]:
    scored: list[tuple[int, str, Path, list[str]]] = []
    for path in iter_source_files(root):
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        rel = path.relative_to(root).as_posix()
        lowered = text.lower()
        rel_lower = rel.lower()
        score = 0
        snippets: list[str] = []
        for keyword in keywords:
            if keyword in rel_lower:
                score += 4
            hits = lowered.count(keyword)
            if hits:
                score += min(hits, 3)
                if len(snippets) < MAX_SNIPPETS:
                    for line_no, line in enumerate(text.splitlines(), 1):
                        if keyword in line.lower():
                            snippet = f"  L{line_no}: {line.strip()[:SNIPPET_CHARS]}"
                            if snippet not in snippets:
                                snippets.append(snippet)
                            break
        if score > 0:
            scored.append((score, rel, path, snippets))
    scored.sort(key=lambda item: (-item[0], item[1]))
    return [(score, path, snippets) for score, _rel, path, snippets in scored[:MAX_FILES]]


def main() -> int:
    import sys

    root = Path(sys.argv[1] if len(sys.argv) > 1 else "/testbed")
    keywords_path = Path(sys.argv[2] if len(sys.argv) > 2 else "/tmp/lai_keywords.txt")
    keywords = load_keywords(keywords_path)
    if not keywords or not root.is_dir():
        return 0
    ranked = rank(root, keywords)
    if not ranked:
        return 0
    print()
    print("LIKELY FILES (deterministic keyword localization; verify by reading):")
    for score, path, snippets in ranked:
        print(f"- {path.relative_to(root).as_posix()} (score {score})")
        for snippet in snippets:
            print(snippet)
    print()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())