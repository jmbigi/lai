#!/usr/bin/env python3
"""Fusiona dos corridas `agentic_ab.py --only-arm` (base y adaptado) en una sola
corrida pareada con el esquema `lai.agentic_ab.v1`.

Motivo: con Ollama en una GPU de 8 GB, alternar modelos por tarea provoca
recargas constantes. Ejecutar cada brazo en una pasada (una carga de modelo) y
emparejar después mide lo mismo con mucho menos coste de infraestructura.

Uso:
    python3 scripts/merge_ab_arms.py base.json adapted.json --out merged.json
"""

from __future__ import annotations

import argparse
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import agentic_ab as ab  # noqa: E402


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def merge(base: dict, adapted: dict) -> dict:
    if base["tasks_sha256"] != adapted["tasks_sha256"]:
        raise SystemExit("los dos brazos no usan el mismo fichero de tareas")
    base_trials = [row for row in base["trials"] if row.get("arm") == "base"]
    adapted_trials = [row for row in adapted["trials"] if row.get("arm") == "adapted"]
    if not base_trials or not adapted_trials:
        raise SystemExit("algún brazo no tiene trials de su propio tipo")
    rows = base_trials + adapted_trials
    tasks = [row["task"] for row in base_trials]
    if tasks != [row["task"] for row in adapted_trials]:
        raise SystemExit("los brazos no recorrieron las mismas tareas en el mismo orden")
    report = {
        "schema": base["schema"],
        "run_id": f"merged-{base['run_id']}-{adapted['run_id']}",
        "started_at": min(base["started_at"], adapted["started_at"]),
        "finished_at": datetime.now(timezone.utc).isoformat(),
        "tasks_file": base["tasks_file"],
        "tasks_sha256": base["tasks_sha256"],
        "lai_binary": base["lai_binary"],
        "lai_sha256": base["lai_sha256"],
        "logs_dir": base.get("logs_dir"),
        "config": {
            **base["config"],
            "only_arm": "merged",
            "arms": {
                "base": adapted["config"]["arms"]["base"],
                "adapted": adapted["config"]["arms"]["adapted"],
            },
        },
        "summary": ab.summarize(rows, len(tasks)),
        "trials": rows,
        "merged_from": [base["run_id"], adapted["run_id"]],
    }
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base_run")
    parser.add_argument("adapted_run")
    parser.add_argument("--out", required=True)
    args = parser.parse_args(argv)
    report = merge(load(Path(args.base_run)), load(Path(args.adapted_run)))
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    summary = report["summary"]
    print(
        f"fusionado: base {summary['base']['success']}/{summary['base']['n']} vs "
        f"adaptado {summary['adapted']['success']}/{summary['adapted']['n']} "
        f"p={summary['mcnemar_p']:.3g}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
