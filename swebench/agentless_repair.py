#!/usr/bin/env python3
"""Reparación estilo Agentless: localizar un bloque y sustituirlo completo.

Compatible con Python 3.6 (imágenes SWE-bench). No usa tool calls ni el
`edit` exacto (que los modelos pequeños fallan al copiar). Flujo:

1. Localiza el fichero más probable con palabras clave del issue.
2. Extrae un bloque de ~60 líneas alrededor de la línea más relevante.
3. Pide al modelo local el bloque corregido completo entre marcadores.
4. Sustituye el rango de líneas y valida sintaxis; si falla, revierte y hace
   un único reintento con el error.

Uso (dentro del contenedor):
    python3 /tmp/lai_agentless.py /testbed /tmp/lai_problem.txt \
        /tmp/lai_keywords.txt <model> http://127.0.0.1:11434/v1
"""

import json
import os
import re
import sys
import urllib.request
from pathlib import Path

import locate_hint

CONTEXT_LINES = 30
MAX_FILE_BYTES = 200000
BLOCK_START = "BLOCK_START"
BLOCK_END = "BLOCK_END"


def pick_target(root, keywords):
    ranked = locate_hint.rank(root, keywords)
    if not ranked:
        return None, None
    score, rel, _snippets = ranked[0]
    return root / rel, score


def best_line(text, keywords):
    best = (0, 1)
    for number, line in enumerate(text.splitlines(), 1):
        lowered = line.lower()
        hits = sum(1 for keyword in keywords if keyword in lowered)
        if hits > best[0]:
            best = (hits, number)
    return best[1]


def chat(base_url, model, system, user, max_tokens=2048):
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "temperature": 0,
        "max_tokens": max_tokens,
    }
    request = urllib.request.Request(
        base_url.rstrip("/") + "/chat/completions",
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=600) as response:
        data = json.loads(response.read().decode("utf-8"))
    return data["choices"][0]["message"]["content"]


def extract_block(answer):
    start = answer.find(BLOCK_START)
    end = answer.find(BLOCK_END)
    if start != -1 and end > start:
        return answer[start + len(BLOCK_START):end].strip("\n")
    fenced = re.search(r"```[a-zA-Z0-9_+-]*\n(.*?)```", answer, re.S)
    if fenced:
        return fenced.group(1).rstrip("\n")
    return answer.strip("\n")


def valid_python(text):
    try:
        compile(text, "<block>", "exec")
    except SyntaxError as exc:
        return False, f"{exc.msg} (line {exc.lineno})"
    else:
        return True, ""


def attempt(root, problem, keywords, model, base_url, previous_error=None):
    target, score = pick_target(root, keywords)
    if target is None or not target.is_file():
        print("AGENTLESS_NO_TARGET")
        return False
    if target.stat().st_size > MAX_FILE_BYTES:
        print(f"AGENTLESS_TOO_LARGE {target}")
        return False
    original = target.read_text(encoding="utf-8", errors="ignore")
    lines = original.splitlines()
    line_no = best_line(original, keywords)
    start = max(1, line_no - CONTEXT_LINES)
    end = min(len(lines), line_no + CONTEXT_LINES)
    block = "\n".join(lines[start - 1:end])
    rel = os.path.relpath(str(target), str(root))

    system = (
        "You are an expert software engineer. You receive an issue and a block "
        "of a source file. Return ONLY the complete corrected block, with the "
        f"same surrounding code and indentation, between {BLOCK_START} and "
        f"{BLOCK_END}. Do not use markdown fences. Do not explain."
    )
    user = (
        f"ISSUE:\n{problem}\n\nFILE: {rel} (lines {start}-{end})\n\n"
        f"CURRENT BLOCK:\n{block}\n"
    )
    if previous_error:
        user += f"\nYour previous block did not compile: {previous_error}\nFix it.\n"
    answer = chat(base_url, model, system, user)
    candidate = extract_block(answer)
    if not candidate.strip():
        print("AGENTLESS_EMPTY_BLOCK")
        return False

    rebuilt = lines[:start - 1] + candidate.splitlines() + lines[end:]
    new_content = "\n".join(rebuilt) + "\n"
    ok, error = valid_python(new_content)
    if not ok:
        print(f"AGENTLESS_SYNTAX_ERROR {error}")
        return False, error
    target.write_text(new_content, encoding="utf-8")
    print(f"AGENTLESS_APPLIED {rel} lines {start}-{end} (score {score})")
    return True, ""


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "/testbed")
    problem = Path(sys.argv[2] if len(sys.argv) > 2 else "/tmp/lai_problem.txt").read_text(
        encoding="utf-8", errors="ignore"
    )
    keywords_path = Path(sys.argv[3] if len(sys.argv) > 3 else "/tmp/lai_keywords.txt")
    keywords = locate_hint.load_keywords(keywords_path)
    model = sys.argv[4] if len(sys.argv) > 4 else "qwen2.5-coder:7b"
    base_url = sys.argv[5] if len(sys.argv) > 5 else "http://127.0.0.1:11434/v1"
    if not keywords:
        print("AGENTLESS_NO_KEYWORDS")
        return 0
    result = attempt(root, problem, keywords, model, base_url)
    if isinstance(result, tuple) and not result[0]:
        attempt(root, problem, keywords, model, base_url, previous_error=result[1])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
