#!/usr/bin/env python3
"""Verifica que el problema entregado al modelo no filtra el oráculo.

Anti-trampa (Reglas 12, 18, 24): si el prompt contiene `FAIL_TO_PASS`,
`PASS_TO_PASS`, el parche gold o la lista de tests, la corrida no es válida
aunque resuelva. Este script lo comprueba de forma determinista.

Uso:
    python3 scripts/check_no_oracle_leak.py            # escanea todos los logs
    python3 scripts/check_no_oracle_leak.py --run-name=<prefijo>
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROBLEMS = ROOT / "swebench" / "data" / "logs" / "problems"
INSTANCES = ROOT / "swebench" / "data" / "instances.jsonl"

FORBIDDEN = (
    "FAIL_TO_PASS",
    "PASS_TO_PASS",
    "fail_to_pass",
    "pass_to_pass",
)


def load_gold_added_lines(limit: int = 30) -> dict[str, list[str]]:
    """Líneas añadidas por el gold que NO aparecen ya en el enunciado.

    El issue cita a veces el código deseado (`def __iter__(self):`); eso es
    contexto legítimo del problema, no fuga del oráculo. Se descarta.
    """
    if not INSTANCES.is_file():
        return {}
    gold: dict[str, list[str]] = {}
    for line in INSTANCES.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        patch = row.get("patch") or ""
        statement = row.get("problem_statement") or ""
        added = [
            item[1:].strip()
            for item in patch.splitlines()
            if item.startswith("+") and not item.startswith("+++")
        ]
        added = [
            item
            for item in added
            if len(item) >= 20 and item not in statement
        ]
        if added:
            gold[row["instance_id"]] = added[:limit]
    return gold


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-name", default="")
    args = parser.parse_args()

    if not PROBLEMS.is_dir():
        print("No hay logs de problemas; nada que revisar.")
        return 0

    gold = load_gold_added_lines()
    files = sorted(PROBLEMS.glob("*.txt"))
    if args.run_name:
        files = [path for path in files if path.name.startswith(args.run_name)]

    leaks: list[str] = []
    checked = 0
    for path in files:
        if path.name.endswith(".kw.txt"):
            continue
        text = path.read_text(encoding="utf-8", errors="ignore")
        checked += 1
        for needle in FORBIDDEN:
            if needle in text:
                leaks.append(f"{path.name}: contiene {needle}")
        # El parche gold no debe estar literalmente en el prompt.
        for iid, added in gold.items():
            if iid not in path.name:
                continue
            hits = [line for line in added if line in text]
            if hits:
                leaks.append(f"{path.name}: {len(hits)} línea(s) del gold en el prompt")

    print(f"archivos revisados: {checked}")
    if leaks:
        print("FUGA DETECTADA:")
        for leak in leaks[:20]:
            print("  -", leak)
        return 1
    print("Sin fugas del oráculo en los prompts revisados.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
