#!/usr/bin/env python3
"""Guardarraíl determinista de autoría (P1.13).

Rechaza trailers de coautoría de un modelo/IA en los mensajes de commit. El
proyecto exige autoría humana: se admite `Assisted-by:`/`Generated-by:` para
declarar el uso de IA, pero **no** `Co-authored-by:` de una IA.

Uso:
    python3 scripts/check_commit_trailers.py                 # commits de la rama
    python3 scripts/check_commit_trailers.py --message-file .git/COMMIT_EDITMSG
    git log -1 --format=%B | python3 scripts/check_commit_trailers.py --stdin
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

TRAILER = re.compile(r"^\s*co-authored-by:\s*(?P<value>.+)$", re.IGNORECASE | re.MULTILINE)
HUMAN_HINTS = ("<", "@users.noreply.github.com")
AI_HINTS = (
    "bot",
    "ai",
    "assistant",
    "gpt",
    "claude",
    "codex",
    "copilot",
    "commandcode",
    "deepseek",
    "gemini",
    "llama",
    "qwen",
    "opencode",
)


def is_ai_coauthor(value: str) -> bool:
    text = value.lower()
    if any(hint in text for hint in HUMAN_HINTS) and not any(
        ai in text for ai in AI_HINTS if ai not in {"ai"}
    ):
        # Un humano con nombre + correo genérico sigue siendo humano salvo que
        # aparezca una marca de IA explícita (p. ej. "Bot <...>").
        if not any(ai in text for ai in ("bot", "assistant", "gpt", "claude", "copilot")):
            return False
    return any(ai in text.split("@")[0] or ai in text.split("<")[0] for ai in AI_HINTS)


def violations(message: str) -> list[str]:
    found: list[str] = []
    for match in TRAILER.finditer(message):
        value = match.group("value").strip()
        if is_ai_coauthor(value):
            found.append(value)
    return found


def check_message_file(path: Path) -> list[str]:
    return violations(path.read_text(encoding="utf-8", errors="replace"))


def check_commits(rev_range: str) -> tuple[list[str], int]:
    out = subprocess.run(
        ["git", "log", "--format=%H%x00%B%x00", rev_range],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    if out.returncode != 0:
        return [f"git log falló: {out.stderr.strip()}"], 0
    parts = out.stdout.split("\x00")
    problems: list[str] = []
    count = 0
    for index in range(0, len(parts) - 1, 2):
        sha, body = parts[index].strip(), parts[index + 1]
        count += 1
        for value in violations(body):
            problems.append(f"{sha[:9]}: Co-authored-by de IA rechazado: {value}")
    return problems, count


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--message-file")
    parser.add_argument("--stdin", action="store_true")
    parser.add_argument("--range", default="HEAD~20..HEAD")
    args = parser.parse_args(argv)
    if args.message_file:
        problems = check_message_file(Path(args.message_file))
        total = 1
    elif args.stdin:
        problems = violations(sys.stdin.read())
        total = 1
    else:
        problems, total = check_commits(args.range)
    if problems:
        print("⛔ P1.13: autoría humana obligatoria; no se admiten Co-authored-by de IA:")
        for problem in problems[:20]:
            print(f"  - {problem}")
        print("  Usa 'Assisted-by:' o 'Generated-by:' para declarar el uso de IA.")
        return 1
    print(f"OK: {total} mensaje(s) sin coautoría de IA")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())