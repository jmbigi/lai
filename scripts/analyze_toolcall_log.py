#!/usr/bin/env python3
"""Analiza el log de `tool_call_accuracy` y calcula dos métricas de selección.

- **estricta**: la herramienta elegida es exactamente la esperada.
- **con equivalencias**: cuenta como acierto cuando el catálogo declara que dos
  herramientas son la misma operación (`bash` == `run_command`, `git_undo` ==
  `git_rollback`). Contar estas como fallo mide el vocabulario del dataset, no
  la capacidad del modelo.

Uso: `python3 scripts/analyze_toolcall_log.py <log> < n_esperado>`
"""
from __future__ import annotations

import argparse
import re
import sys

# Grupos de herramientas que el catálogo declara equivalentes.
ALIASES = {
    "bash": "shell",
    "run_command": "shell",
    "git_undo": "git_revert",
    "git_rollback": "git_revert",
}


def canonical(name: str) -> str:
    return ALIASES.get(name, name)


def analyze(text: str, n_expected: int) -> dict:
    misses = []
    no_calls = 0
    for line in text.splitlines():
        m = re.match(r"MISS expected=(\S+) got=(\S+) prompt=", line)
        if m:
            misses.append((m.group(1), m.group(2)))
            continue
        if re.match(r"NO-CALL expected=\S+ prompt=", line):
            no_calls += 1

    # Aciertos estrictos: los que no aparecen como MISS ni NO-CALL.
    strict_hits = n_expected - len(misses) - no_calls
    alias_misses = [
        (exp, got) for exp, got in misses if canonical(exp) != canonical(got)
    ]
    alias_hits = n_expected - len(alias_misses) - no_calls

    return {
        "n": n_expected,
        "strict_hits": strict_hits,
        "alias_hits": alias_hits,
        "no_calls": no_calls,
        "misses": misses,
        "alias_misses": alias_misses,
        "alias_rescued": len(misses) - len(alias_misses),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log")
    parser.add_argument("--n", type=int, default=105)
    args = parser.parse_args(argv)

    with open(args.log, encoding="utf-8", errors="replace") as handle:
        result = analyze(handle.read(), args.n)

    n = result["n"]
    print(f"n = {n}")
    print(
        f"estricta          : {result['strict_hits']}/{n} = "
        f"{result['strict_hits'] / n * 100:.1f} %"
    )
    print(
        f"con equivalencias : {result['alias_hits']}/{n} = "
        f"{result['alias_hits'] / n * 100:.1f} % "
        f"(rescatadas {result['alias_rescued']})"
    )
    print(f"sin tool call     : {result['no_calls']}")
    if result["alias_misses"]:
        print("fallos que persisten con equivalencias:")
        for exp, got in result["alias_misses"]:
            print(f"  esperado={exp} elegido={got}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
