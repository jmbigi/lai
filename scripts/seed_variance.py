#!/usr/bin/env python3
"""Agrega varias corridas A/B (una por semilla) y reporta varianza entre semillas.

Uso:
    python3 scripts/seed_variance.py runs/a.json runs/b.json runs/c.json

Para cada corrida calcula éxito por brazo, McNemar exacto pareado, Wilson 95 %
y bootstrap agrupado por familia (si el id de tarea permite agrupar: `cNNvM` o
`lNNvM`). Al final: media y desviación estándar de la diferencia en pp entre
semillas, y cuántas semillas alcanzan p<0,05.

Es solo lectura: no modifica los JSON de entrada.
"""

from __future__ import annotations

import json
import math
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import agentic_ab as ab  # noqa: E402


def wilson(k: int, n: int, z: float = 1.96) -> tuple[float, float]:
    if n == 0:
        return (0.0, 0.0)
    p = k / n
    denom = 1 + z * z / n
    centre = (p + z * z / (2 * n)) / denom
    half = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / denom
    return (max(0.0, centre - half), min(1.0, centre + half))


def family_of(task_id: str) -> str:
    """`c05v1` -> `c05`; `l07v2` -> `l07`; sin patrón -> el id completo."""
    head, sep, tail = task_id.partition("v")
    if sep and tail.isdigit() and len(head) > 1:
        return head
    return task_id


def analyze(path: Path) -> dict:
    data = json.loads(path.read_text(encoding="utf-8"))
    per_task: dict[str, dict[str, bool]] = {}
    for trial in data["trials"]:
        per_task.setdefault(trial["task"], {})[trial["arm"]] = bool(trial["success"])
    pairs = [
        (family_of(task), arms.get("base", False), arms.get("adapted", False))
        for task, arms in per_task.items()
        if {"base", "adapted"} <= set(arms)
    ]
    n = len(pairs)
    base_hits = sum(1 for _, b, _ in pairs if b)
    adapted_hits = sum(1 for _, _, a in pairs if a)
    base_only = sum(1 for _, b, a in pairs if b and not a)
    adapted_only = sum(1 for _, b, a in pairs if a and not b)
    p_value = ab.mcnemar_exact(base_only, adapted_only)
    boot = ab.bootstrap_by_family(pairs, iterations=10_000)
    return {
        "file": str(path),
        "n": n,
        "base": base_hits,
        "adapted": adapted_hits,
        "diff_pp": round(100.0 * (adapted_hits - base_hits) / n, 2) if n else None,
        "base_wilson": [round(100 * x, 2) for x in wilson(base_hits, n)],
        "adapted_wilson": [round(100 * x, 2) for x in wilson(adapted_hits, n)],
        "base_only": base_only,
        "adapted_only": adapted_only,
        "mcnemar_p": p_value,
        "bootstrap": boot,
        "families_adapted_ok": len({f for f, _, a in pairs if a}),
        "families_total": len({f for f, _, _ in pairs}),
    }


def main(argv: list[str]) -> int:
    if not argv:
        print("uso: python3 scripts/seed_variance.py <run.json> [...]")
        return 2
    results = [analyze(Path(p)) for p in argv]
    print(f"{'semilla':<34} {'base':>6} {'v10':>6} {'diff':>8} {'p':>9} {'fam':>7}")
    for r in results:
        print(
            f"{Path(r['file']).name:<34} {r['base']:>3}/{r['n']:<3} "
            f"{r['adapted']:>3}/{r['n']:<3} {r['diff_pp']:>7.2f}pp "
            f"{r['mcnemar_p']:>9.5f} {r['families_adapted_ok']:>2}/{r['families_total']:<3}"
        )
    diffs = [r["diff_pp"] for r in results if r["diff_pp"] is not None]
    if diffs:
        std = statistics.stdev(diffs) if len(diffs) > 1 else 0.0
        print(
            f"\nDiferencia entre semillas: media {statistics.fmean(diffs):+.2f} pp, "
            f"sd {std:.2f} pp, min {min(diffs):+.2f}, max {max(diffs):+.2f}"
        )
        sig = sum(1 for r in results if r["mcnemar_p"] < 0.05)
        print(f"Semillas con McNemar p<0,05: {sig}/{len(results)}")
    base_only = sum(r["base_only"] for r in results)
    adapted_only = sum(r["adapted_only"] for r in results)
    combined_p = ab.mcnemar_exact(base_only, adapted_only)
    print(
        f"\nMcNemar estratificado por semilla (discordancias sumadas): "
        f"base_only={base_only} adapted_only={adapted_only} p={combined_p:.5f}"
    )
    print(
        "Nota: trata cada semilla como réplica independiente del mismo efecto; "
        "las tareas se comparten entre semillas, así que es un contraste de "
        "efecto común, no una estimación de generalización a tareas nuevas."
    )
    print("\nDetalle JSON:")
    print(json.dumps(results, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
