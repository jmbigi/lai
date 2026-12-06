#!/usr/bin/env python3
"""Métricas de selección para Best-of-N (Regla 12).

Distinguen tres cosas que el plan 2.0 exige separar y que no son lo mismo:

- ``pass@k``  : probabilidad de que *al menos uno* de k candidatos sea correcto.
  Es un límite optimista: asume un oráculo que elige el bueno.
- ``best@k``  : proporción de tareas en las que el **selector real** elige un
  candidato correcto sin conocer la solución.
- ``pass^k``  : probabilidad de que *los k* intentos sean correctos (consistencia).

La diferencia entre ``pass@k`` y ``best@k`` es la que decide si merece la pena
generar más candidatos: si el selector no acierta, ``pass@k`` alto no sirve.

Uso:
    python swebench/bestof_metrics.py --input candidates.json --k 3

Formato de entrada (por tarea):

    {"tasks": [
      {"instance_id": "a", "candidates": [
         {"correct": false}, {"correct": true}, {"correct": false}],
       "selected": 1}
    ]}

``selected`` es el índice que eligió el selector; si falta, se usa el primero.
"""

from __future__ import annotations

import argparse
import json
import sys
from math import comb
from pathlib import Path


def _comb(n: int, k: int) -> int:
    if k < 0 or n < 0 or k > n:
        return 0
    return comb(n, k)


def pass_at_k(n: int, c: int, k: int) -> float:
    """Estimador insesgado de pass@k con n muestras y c correctas.

    Devuelve 1.0 si c > n - k (siempre hay al menos una correcta entre k).
    """
    if n <= 0 or k <= 0:
        return 0.0
    if c <= 0:
        return 0.0
    if n - c < k:
        return 1.0
    return 1.0 - _comb(n - c, k) / _comb(n, k)


def pass_hat_k(n: int, c: int, k: int) -> float:
    """Probabilidad de que los k intentos elegidos sean todos correctos."""
    if n <= 0 or k <= 0:
        return 0.0
    if c < k:
        return 0.0
    return _comb(c, k) / _comb(n, k)


def best_at_k(tasks: list[dict], k: int) -> dict:
    """Calcula pass@k (oráculo), best@k (selector) y pass^k sobre las tareas.

    Cada tarea aporta ``candidates`` (lista de ``{"correct": bool}``) y,
    opcionalmente, ``selected`` (índice elegido por el selector). Se usan como
    mucho los primeros ``k`` candidatos.
    """
    total = 0
    oracle_hits = 0
    selector_hits = 0
    consistent = 0
    selected_out_of_range = 0

    for task in tasks:
        candidates = (task.get("candidates") or [])[:k]
        if not candidates:
            continue
        total += 1
        n = len(candidates)
        c = sum(1 for cand in candidates if cand.get("correct"))

        if c > 0:
            oracle_hits += 1
        if c == n:
            consistent += 1

        selected = task.get("selected", 0)
        if not isinstance(selected, int) or selected < 0 or selected >= n:
            selected_out_of_range += 1
            selected = 0
        if candidates[selected].get("correct"):
            selector_hits += 1

    if total == 0:
        return {
            "tasks": 0,
            "k": k,
            "pass_at_k": 0.0,
            "best_at_k": 0.0,
            "pass_hat_k": 0.0,
            "selection_gap": 0.0,
            "selected_out_of_range": selected_out_of_range,
        }

    oracle = oracle_hits / total
    selector = selector_hits / total
    return {
        "tasks": total,
        "k": k,
        "pass_at_k": oracle,
        "best_at_k": selector,
        "pass_hat_k": consistent / total,
        # Cuánto se pierde por no saber elegir: si es grande, generar más
        # candidatos no ayuda sin un selector mejor.
        "selection_gap": oracle - selector,
        "selected_out_of_range": selected_out_of_range,
    }


def load_tasks(path: Path) -> list[dict]:
    data = json.loads(path.read_text(encoding="utf-8"))
    if isinstance(data, dict):
        return data.get("tasks") or []
    if isinstance(data, list):
        return data
    raise ValueError("el JSON debe ser una lista de tareas o {\"tasks\": [...]}")


def render(result: dict) -> str:
    if result["tasks"] == 0:
        return "Sin tareas con candidatos: no hay nada que medir."
    lines = [
        f"Tareas: {result['tasks']} (k={result['k']})",
        f"  pass@{result['k']} (oráculo): {result['pass_at_k']:.1%}",
        f"  best@{result['k']} (selector): {result['best_at_k']:.1%}",
        f"  pass^{result['k']} (consistencia): {result['pass_hat_k']:.1%}",
        f"  brecha de selección: {result['selection_gap']:.1%}",
    ]
    if result["selected_out_of_range"]:
        lines.append(
            f"  aviso: {result['selected_out_of_range']} tareas con índice "
            "de selección fuera de rango (se usó el primero)"
        )
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Métricas Best-of-N (pass@k/best@k/pass^k)")
    parser.add_argument("--input", required=True, help="JSON con tareas y candidatos")
    parser.add_argument("--k", type=int, default=3, help="Número de candidatos (por defecto 3)")
    parser.add_argument("--json", action="store_true", help="Salida JSON")
    args = parser.parse_args(argv)

    if args.k < 1:
        parser.error("--k debe ser >= 1")
    tasks = load_tasks(Path(args.input))
    result = best_at_k(tasks, args.k)
    if args.json:
        print(json.dumps(result, indent=2, ensure_ascii=False))
    else:
        print(render(result))
    return 0


if __name__ == "__main__":
    sys.exit(main())
