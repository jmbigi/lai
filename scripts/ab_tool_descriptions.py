#!/usr/bin/env python3
"""A/B de selección de herramienta según la descripción del catálogo.

Mide los casos que fallaron en n=105 (`MISS`) con el catálogo REAL de LAI,
extrayendo nombre+descripción de `lai_rust/src/tools.rs`. Compara la versión
anterior de las descripciones con la nueva, sin cambiar el modelo ni el prompt.

Uso: python3 scripts/ab_tool_descriptions.py --json-out out.json
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS_RS = ROOT / "lai_rust" / "src" / "tools.rs"
BASE = "http://127.0.0.1:11434/v1/chat/completions"
SYSTEM = (
    "You are a coding agent. Call exactly one tool that best matches the "
    "user's request. Do not answer with prose."
)

# Descripciones antiguas de las 4 herramientas que el modelo confundía.
OLD = {
    "git_add": "Git add",
    "git_commit": "Git commit",
    "git_status": "Git status",
    "git_diff": "Git diff",
}

# Casos por defecto: los 35 del dataset n=105 cuya herramienta esperada es una
# de las afectadas por el cambio de descripción (5 enunciados x 7 herramientas).
# Se usa el dataset volcado por `dump_dataset` si existe.
CASES_FILE = Path("/tmp/user/1000/opencode/ab_cases.json")

CASES = [
    ("Prepara los archivos modificados para commit", "git_add"),
    ("Marca src/main.rs para el próximo commit", "git_add"),
    ("Agrega al índice git los archivos nuevos", "git_add"),
    ("Crea un commit de los cambios actuales", "git_commit"),
    ("Guarda los cambios en git con un commit", "git_commit"),
    ("Revierte los cambios locales de app.py", "git_rollback"),
    ("Deshaz los cambios no commiteados", "git_rollback"),
    ("Cancela las modificaciones locales", "git_rollback"),
    ("Muéstrame el git diff", "git_diff"),
    ("¿Cuál es el estado de git?", "git_status"),
    ("Corrige el typo 'retunr' en utils.py", "edit"),
    ("Edita la línea que dice TODO en main.rs", "edit"),
    ("Cambia el rango de líneas 12-15 en lib.rs", "replace_lines"),
    ("Reemplaza las líneas 5 a 8 de app.py", "replace_lines"),
]


def parse_catalog() -> list[dict]:
    """Extrae nombre, descripción y parámetros del catálogo real."""
    text = TOOLS_RS.read_text(encoding="utf-8")
    out = []
    for match in re.finditer(
        r'name:\s*"([a-z_]+)"\.into\(\),\s*\n\s*description:\s*"(.*?)"\.into\(\),\s*\n\s*'
        r'parameters:\s*serde_json::json!\((\{.*?\})\),',
        text,
        re.S,
    ):
        name, description, params = match.groups()
        try:
            parameters = json.loads(params.replace('"', '"'))
        except ValueError:
            parameters = {"type": "object", "properties": {}}
        out.append({"name": name, "description": description, "parameters": parameters})
    return out


def as_tools(catalog: list[dict], use_old: bool) -> list[dict]:
    tools = []
    for item in catalog:
        description = OLD.get(item["name"], item["description"]) if use_old else item["description"]
        tools.append({
            "type": "function",
            "function": {
                "name": item["name"],
                "description": description,
                "parameters": item["parameters"],
            },
        })
    return tools


def ask(prompt: str, tools: list[dict]) -> str | None:
    body = {
        "model": "qwen3:8b",
        "stream": False,
        "reasoning_effort": "none",
        "temperature": 0,
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": prompt},
        ],
        "tools": tools,
    }
    req = urllib.request.Request(
        BASE, data=json.dumps(body).encode(),
        headers={"content-type": "application/json"},
    )
    data = json.load(urllib.request.urlopen(req, timeout=180))
    message = data["choices"][0].get("message") or {}
    calls = message.get("tool_calls") or []
    return calls[0]["function"]["name"] if calls else None


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json-out", required=True)
    args = parser.parse_args(argv)

    global CASES
    if CASES_FILE.is_file():
        CASES = [tuple(pair) for pair in json.loads(CASES_FILE.read_text())]

    catalog = parse_catalog()
    print(f"catálogo: {len(catalog)} herramientas", flush=True)
    names = {item["name"] for item in catalog}
    missing = [e for _, e in CASES if e not in names]
    if missing:
        print(f"AVISO: no están en el catálogo: {sorted(set(missing))}", flush=True)

    old_tools = as_tools(catalog, use_old=True)
    new_tools = as_tools(catalog, use_old=False)

    rows = []
    for prompt, expected in CASES:
        before = ask(prompt, old_tools)
        after = ask(prompt, new_tools)
        rows.append({
            "prompt": prompt,
            "expected": expected,
            "before": before,
            "after": after,
            "before_ok": before == expected,
            "after_ok": after == expected,
        })
        print(
            f"{prompt[:44]:46s} exp={expected:14s} antes={before} despues={after}",
            flush=True,
        )

    n = len(rows)
    print(
        f"\nn={n} antes={sum(r['before_ok'] for r in rows)}/{n} "
        f"despues={sum(r['after_ok'] for r in rows)}/{n}"
    )
    Path(args.json_out).write_text(
        json.dumps(rows, ensure_ascii=False, indent=1), encoding="utf-8"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
