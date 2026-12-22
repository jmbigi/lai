#!/usr/bin/env python3
"""Clasifica los 105 casos de tool calling con eval_count y raw de logprobs.

Responde a la objeción: `NO-CALL = 0` no prueba `server_dropped = 0` ni
`parse_failure = 0`. El descarte del servidor (ollama #19187) se ve desde el
cliente como `content: ""` + `tool_calls: null` + `eval_count` alto, y solo se
distingue mirando el texto crudo de `logprobs`.

Este script pide `logprobs` en cada caso y clasifica:
  tool_call       / no_tool_call / parse_failure / server_dropped / unknown

Usa los mismos prompts y esquemas que `lai_rust/tests/tool_call_accuracy.rs`.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.request
from pathlib import Path

DATASET = Path("/tmp/user/1000/opencode/dataset105.json")
BASE = "http://127.0.0.1:11434/v1/chat/completions"
SYSTEM = (
    "You are a coding agent. Call exactly one tool that best matches the "
    "user's request. Do not answer with prose."
)

TOOL_PROPS = {
    "read_file": {"path": "string"},
    "write_file": {"path": "string", "content": "string"},
    "edit": {"path": "string", "old_string": "string", "new_string": "string"},
    "replace_lines": {"path": "string", "start_line": "integer", "end_line": "integer", "new_content": "string"},
    "apply_patch": {"patch": "string"},
    "list_dir": {"path": "string"},
    "find_files": {"pattern": "string"},
    "grep": {"pattern": "string"},
    "repo_map": {},
    "run_command": {"command": "string"},
    "bash": {"command": "string"},
    "run_python": {"code": "string"},
    "git_status": {},
    "git_diff": {},
    "git_add": {"paths": "string"},
    "git_commit": {"message": "string"},
    "git_rollback": {},
    "git_undo": {},
    "git_blame": {"path": "string"},
    "todo": {"tasks": "string"},
    "load_tools": {"profile": "string"},
}


def schemas() -> list[dict]:
    out = []
    for name, props in TOOL_PROPS.items():
        out.append({
            "type": "function",
            "function": {
                "name": name,
                "description": f"Tool {name}",
                "parameters": {
                    "type": "object",
                    "properties": {k: {"type": v} for k, v in props.items()},
                    "required": list(props),
                },
            },
        })
    return out


def looks_like_call(text: str) -> bool:
    return bool(text) and any(
        m in text for m in ("<tool_call", '"name"', '"tool"', '"arguments"')
    )


def classify(content: str, calls, eval_count: int, raw: str) -> str:
    if calls:
        return "tool_call"
    if looks_like_call(content):
        return "parse_failure"
    if looks_like_call(raw):
        return "server_dropped"
    if content.strip():
        return "no_tool_call"
    if eval_count > 0:
        # Sin texto crudo utilizable: no hay evidencia positiva de descarte.
        return "unknown" if raw else "unknown"
    return "empty"


def one(prompt: str, expected: str) -> dict:
    body = {
        "model": "qwen3:8b",
        "stream": False,
        "reasoning_effort": "none",
        "logprobs": True,
        "top_logprobs": 3,
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": prompt},
        ],
        "tools": schemas(),
        "temperature": 0,
    }
    req = urllib.request.Request(
        BASE, data=json.dumps(body).encode(),
        headers={"content-type": "application/json"},
    )
    data = json.load(urllib.request.urlopen(req, timeout=180))
    choice = data["choices"][0]
    message = choice.get("message") or {}
    logprobs = (choice.get("logprobs") or {}).get("content") or []
    raw = "".join(
        bytes(entry["bytes"]).decode("utf-8", "replace")
        for entry in logprobs
        if entry.get("bytes")
    )
    calls = message.get("tool_calls") or []
    eval_count = (data.get("usage") or {}).get("completion_tokens") or 0
    got = calls[0]["function"]["name"] if calls else None
    return {
        "prompt": prompt,
        "expected": expected,
        "got": got,
        "eval_count": eval_count,
        "content_len": len(message.get("content") or ""),
        "raw_has_tool_call": "<tool_call" in raw,
        "classification": classify(message.get("content") or "", calls, eval_count, raw),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--limit", type=int, default=0, help="0 = todos")
    parser.add_argument("--json-out", required=True)
    args = parser.parse_args(argv)

    pairs = json.loads(DATASET.read_text())
    if args.limit:
        pairs = pairs[: args.limit]

    rows = []
    for index, (prompt, expected) in enumerate(pairs, 1):
        try:
            row = one(prompt, expected)
        except Exception as error:  # noqa: BLE001 - se reporta
            row = {"prompt": prompt, "expected": expected, "error": str(error)[:120]}
        rows.append(row)
        print(
            f"[{index}/{len(pairs)}] {row.get('classification')} "
            f"exp={expected} got={row.get('got')} eval={row.get('eval_count')}",
            flush=True,
        )

    Path(args.json_out).write_text(
        json.dumps(rows, ensure_ascii=False, indent=1), encoding="utf-8"
    )
    from collections import Counter

    counts = Counter(r.get("classification") for r in rows)
    print("\nclasificación:", dict(counts))
    print(
        "server_dropped:",
        counts.get("server_dropped", 0),
        "| parse_failure:",
        counts.get("parse_failure", 0),
        "| unknown:",
        counts.get("unknown", 0),
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
