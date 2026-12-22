#!/usr/bin/env python3
"""Clasifica los casos «sin tool call» de la medición n=105.

Motivo (Regla 24): una métrica que solo mira `tool_calls` mezcla al menos tres
causas distintas:

- `no_tool_call`: el modelo respondió en prosa o vacío y NO intentó llamar.
- `parse_failure`: el modelo generó una llamada (hay texto con forma de llamada
  o `eval_count` alto con `content`/`tool_calls` vacíos) y el servidor la
  descartó.
- `thinking_starvation`: el modelo gastó el presupuesto en razonamiento
  (`think` activo) y no llegó a emitir la llamada.
- `unknown`: `eval_count > 0` con `content` vacío, sin `tool_calls` y sin raw.
  La firma coincide con #19187 **y** con thinking residual **y** con hold-back
  de stop-strings; sin evidencia positiva no se atribuye a ninguna. El campo
  `signature_match` registra la coincidencia sin afirmarla.
- `server_dropped`: el servidor recibió/generó una llamada y no la entregó. Se
  detecta con `logprobs` (texto crudo generado) o con `eval_count > 0` y
  `content == ""` + `tool_calls == null`. Medido en ollama #19187: el modelo emite
  `<tool_call>{"name":"deploy_to_prod",...}</tool_call>` y el servidor devuelve
  `content: ""`, `tool_calls: null` con 21 tokens de evaluación.

Se replican las peticiones exactas del harness (mismo system prompt, mismas
`tools`, misma temperatura) y se registra lo que la métrica anterior no guardaba.

Uso: `python3 scripts/classify_no_tool_calls.py --cases casos.tsv --json-out out.json`
"""
from __future__ import annotations

import argparse
import json
import sys
import urllib.request

BASE = "http://127.0.0.1:11434/api/chat"

SYSTEM = (
    "You are a coding agent. Call exactly one tool that best matches the "
    "user's request. Do not answer with prose."
)

# Subconjunto de esquemas que el harness n=105 usa (21 herramientas del perfil
# full). Se declaran las que aparecen en los casos «sin llamada» más el resto
# para que el servidor reciba el mismo contexto que en la medición.
TOOLS = [
    ("write_file", "Write a file", {"path": "string", "content": "string"}),
    ("edit", "Edit a file with exact text replacement", {"path": "string", "old_string": "string", "new_string": "string"}),
    ("replace_lines", "Replace a line range", {"path": "string", "start": "integer", "end": "integer", "new_content": "string"}),
    ("apply_patch", "Apply a unified diff", {"patch": "string"}),
    ("git_diff", "Show the git diff", {}),
    ("git_add", "Stage files for commit", {"paths": "string"}),
    ("git_commit", "Commit staged changes", {"message": "string"}),
    ("git_blame", "Show git blame for a file", {"path": "string"}),
    ("git_status", "Show git status", {}),
    ("git_undo", "Revert the last commit", {}),
    ("git_rollback", "Revert local changes", {"path": "string"}),
    ("todo", "Create a task list", {"tasks": "string"}),
    ("list_dir", "List a directory", {"path": "string"}),
    ("find_files", "Find files by pattern", {"pattern": "string"}),
    ("grep", "Search file contents", {"pattern": "string"}),
    ("read_file", "Read a file", {"path": "string"}),
    ("run_command", "Run a shell command", {"command": "string"}),
    ("bash", "Run one shell command (same as run_command)", {"command": "string"}),
    ("repo_map", "Show the repository map", {}),
    ("web_fetch", "Fetch a URL", {"url": "string"}),
    ("web_search", "Search the web", {"query": "string"}),
]


def tool_schemas() -> list[dict]:
    out = []
    for name, desc, props in TOOLS:
        out.append(
            {
                "type": "function",
                "function": {
                    "name": name,
                    "description": desc,
                    "parameters": {
                        "type": "object",
                        "properties": {k: {"type": v} for k, v in props.items()},
                        "required": list(props),
                    },
                },
            }
        )
    return out


def looks_like_call(text: str) -> bool:
    if not text:
        return False
    markers = ("<tool_call", '"name"', '"tool"', '"arguments"', '"function"')
    return any(m in text for m in markers)


def classify(case: dict) -> str:
    content = case.get("content") or ""
    calls = case.get("tool_calls")
    eval_count = case.get("eval_count") or 0
    think = case.get("think")
    raw = case.get("raw_generated") or ""

    if calls:
        return "tool_call"  # no debería ocurrir: son los casos «sin llamada»
    if looks_like_call(content):
        # El modelo escribió una llamada en el contenido y no se estructuró.
        return "parse_failure"
    # `server_dropped`: el texto crudo contiene una tool call como TOKEN ELEGIDO
    # pero el servidor no la entregó. Es la categoría que la métrica de
    # `tool_calls` no puede ver (ollama #19187, reproducido en 0.32.14).
    #
    # LIMITE DECLARADO: `raw` concatena solo los tokens ELEGIDOS (logprobs), no
    # las alternativas rechazadas de `top_logprobs` (ollama #18579: no se puede
    # consultar el logprob de un token fuera del top-K). Si el modelo dudo y
    # `<tool_call>` era una alternativa rechazada, esta rama no lo ve; esos
    # casos caen en `no_tool_call`/`unknown` y no se reclaman como descarte.
    if looks_like_call(raw) and not calls:
        return "server_dropped"
    if content.strip():
        return "no_tool_call"  # prosa real
    if eval_count > 0 and think:
        return "thinking_starvation"
    if eval_count > 0 and raw:
        # Hay texto crudo pero NO contiene una llamada. OJO: `content` está
        # vacío, así que NO es `no_tool_call` (esa etiqueta afirma que el modelo
        # respondió en prosa y el usuario la vio). Es el patrón de ollama #17274:
        # el servidor generó tokens y no entregó ninguno. Tampoco se afirma
        # descarte: la firma es ambigua (parser, thinking, hold-back).
        return "thinking_starvation" if think else "unknown"
    if eval_count > 0:
        # Sin texto crudo: la firma `eval>0 + content vacio + sin tool_calls`
        # coincide con #19187, PERO tambien con thinking residual y con
        # hold-back de stop-strings. Sin evidencia positiva no se afirma nada:
        # `unknown` (la firma queda en `signature_match`, no en la etiqueta).
        return "unknown"
    return "empty"  # sin tokens: no generó nada


def run_case(prompt: str, think: bool) -> dict:
    body = {
        "model": "qwen3:8b",
        "stream": False,
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": prompt},
        ],
        "tools": tool_schemas(),
        "options": {"temperature": 0},
        "think": think,
        "logprobs": True,
        "top_logprobs": 3,
    }
    request = urllib.request.Request(
        BASE,
        data=json.dumps(body).encode(),
        headers={"content-type": "application/json"},
    )
    data = json.load(urllib.request.urlopen(request, timeout=240))
    message = data.get("message") or {}
    return {
        "prompt": prompt,
        "think": think,
        "content": message.get("content", ""),
        "tool_calls": message.get("tool_calls"),
        "eval_count": data.get("eval_count"),
        "done_reason": data.get("done_reason"),
        "raw_generated": "".join(
            bytes(e["bytes"]).decode("utf-8", "replace")
            for e in (data.get("logprobs") or [])
        ),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cases", required=True, help="TSV: esperado<TAB>prompt")
    parser.add_argument("--json-out", required=True)
    parser.add_argument(
        "--think-mode",
        choices=("both", "true", "false"),
        default="false",
        help="qué valor de `think` probar; `false` es la configuración accionable",
    )
    args = parser.parse_args(argv)

    modes = {"both": (True, False), "true": (True,), "false": (False,)}[args.think_mode]

    rows = []
    with open(args.cases, encoding="utf-8") as handle:
        for line in handle:
            line = line.rstrip("\n")
            if not line.strip():
                continue
            expected, _, prompt = line.partition("\t")
            for think in modes:
                try:
                    case = run_case(prompt, think)
                except Exception as error:  # noqa: BLE001 - se reporta, no se oculta
                    case = {
                        "prompt": prompt,
                        "think": think,
                        "error": str(error),
                        "content": "",
                        "tool_calls": None,
                        "eval_count": None,
                    }
                case["expected"] = expected
                case["classification"] = classify(case)
                case["signature_match"] = bool(
                    case["classification"] == "unknown"
                    and (case.get("eval_count") or 0) > 0
                    and not (case.get("content") or "").strip()
                    and not case.get("tool_calls")
                )
                rows.append(case)
                print(
                    f"[think={think}] expected={expected} -> {case['classification']} "
                    f"(eval={case['eval_count']}, content_len={len(case['content'])}, "
                    f"calls={bool(case['tool_calls'])})",
                    file=sys.stderr,
                )

    with open(args.json_out, "w", encoding="utf-8") as handle:
        json.dump(rows, handle, ensure_ascii=False, indent=2)

    from collections import Counter

    counts = Counter((r["think"], r["classification"]) for r in rows)
    print("resumen (think, clasificación) -> n:")
    for (think, klass), n in sorted(counts.items()):
        print(f"  think={think} {klass}: {n}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
