#!/usr/bin/env python3
"""Batallas rápidas entre modelos locales con el MISMO subconjunto SWE.

No es una medición de capacidad n=29: es un cribado descriptivo (normalmente
5 tareas) para comparar parches/resoluciones/tiempos bajo el mismo arnés.
Secuencial por defecto: la GPU de 8 GB no permite servir varios 3B a la vez.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
RUN_EVAL = ROOT / "swebench" / "run_eval.py"
EVALUATE = ROOT / "swebench" / "evaluate.py"
PREDICTIONS = ROOT / "swebench" / "data" / "predictions"
EVALUATION = ROOT / "swebench" / "data" / "evaluation"


@dataclass
class Arm:
    model: str
    env: tuple[str, ...] = ()


def read_report(run_id: str) -> dict:
    path = EVALUATION / run_id / "report.json"
    if not path.exists():
        raise SystemExit(f"Falta {path}")
    return json.loads(path.read_text(encoding="utf-8"))


def arm_env(model: str) -> tuple[str, ...]:
    """Entorno específico del brazo sin cambiar el payload de otros modelos."""
    env: list[str] = []
    if "d1d2" in model:
        env.append("LAI_AGENTLESS_D1D2=1")
    if "nanbeige" in model.lower():
        # El chat template de Nanbeige4.3 active reasoning por defecto; el shim
        # /v1 de Ollama honra reasoning_effort=none para no agotar max_tokens.
        env.append("LAI_AGENTLESS_REASONING_EFFORT=none")
    return tuple(env)


def run_arm(arm: Arm, instances: list[str], run_id: str, timeout: int) -> dict:
    cmd = [
        sys.executable,
        str(RUN_EVAL),
        "--model",
        arm.model,
        "--run-name",
        run_id,
        "--no-oracle-hints",
        "--agentless",
        "--agentless-mode",
        "block",
        "--timeout",
        str(timeout),
        "--force",
    ]
    for env in arm.env:
        cmd += ["--env", env]
    for iid in instances:
        cmd += ["--instance", iid]
    print(f"\n== {arm.model} ({run_id}) ==", flush=True)
    rc = subprocess.call(cmd, cwd=str(ROOT))
    if rc != 0:
        print(f"AVISO: run_eval rc={rc}", file=sys.stderr)
    pred = PREDICTIONS / f"{run_id}.jsonl"
    if not pred.exists():
        return {"model": arm.model, "run_id": run_id, "error": "sin predicciones"}
    eval_rc = subprocess.call(
        [
            sys.executable,
            str(EVALUATE),
            "--predictions",
            str(pred),
            "--run-id",
            run_id,
            "--force",
        ],
        cwd=str(ROOT),
    )
    if eval_rc != 0:
        print(f"AVISO: evaluate rc={eval_rc}", file=sys.stderr)
    report = read_report(run_id)
    summary = report.get("summary", {})
    return {
        "model": arm.model,
        "run_id": run_id,
        "attempted": summary.get("instances"),
        "scored": summary.get("scored"),
        "resolved": summary.get("resolved"),
        "empty": summary.get("empty_patch"),
        "infra": summary.get("infra_errors"),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--models",
        default="lai-v10-3b-chat:latest,lai-d1d2-3b:latest,lai-p5-ck16:latest",
        help="Modelos separados por coma",
    )
    parser.add_argument(
        "--instances",
        default="django__django-11999,sympy__sympy-11618,"
        "sphinx-doc__sphinx-10323,matplotlib__matplotlib-13989,"
        "scikit-learn__scikit-learn-10297",
        help="IDs separados por coma (mismo subconjunto para todos)",
    )
    parser.add_argument("--timeout", type=int, default=600)
    parser.add_argument("--stamp", default="")
    args = parser.parse_args()
    instances = [part.strip() for part in args.instances.split(",") if part.strip()]
    if not instances:
        raise SystemExit("sin instancias")
    stamp = args.stamp or datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    models = [part.strip() for part in args.models.split(",") if part.strip()]
    arms = [Arm(model=model, env=arm_env(model)) for model in models]
    results = []
    for index, arm in enumerate(arms, 1):
        # El nombre del modelo puede traer '/' (p. ej. nanbeige/...); run_eval
        # sanea el prefijo de artefactos y run_battle debe usar el mismo.
        model_slug = "".join(
            char if char.isalnum() or char in "._-" else "_"
            for char in arm.model.split(":")[0]
        )
        run_id = f"battle-{stamp}-{index}-{model_slug}"
        results.append(run_arm(arm, instances, run_id, args.timeout))
    print("\n== RESULTADOS (cribado descriptivo; n pequeño) ==")
    print("| Modelo | Intentos | Puntuadas | Resueltas | Vacías | Infra |")
    print("|---|---:|---:|---:|---:|---:|")
    for row in results:
        if "error" in row:
            print(f"| {row['model']} | — | — | — | — | {row['error']} |")
        else:
            print(
                f"| {row['model']} | {row['attempted']} | {row['scored']} | "
                f"{row['resolved']} | {row['empty']} | {row['infra']} |"
            )
    print("\nNo usar n=5 para afirmar capacidad ni para subir la categoría 14.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
