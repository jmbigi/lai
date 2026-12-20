#!/usr/bin/env python3
"""Análisis confirmatorio OOD: combina varios sets (L1, L2, v3...) y reporta
McNemar exacto pareado, Wilson por brazo, bootstrap agrupado por familia y
desglose por familia.

Uso:
    python3 scripts/ood_confirm.py runs/L1-....json runs/L2-....json

Excluye las corridas marcadas con `invalid_reason` (no son resultados).
Familia: se deriva del id de la tarea (`l05v1` -> `l05`, `m12v3` -> `m12`,
`c07v2` -> `c07`); las familias nunca se repiten entre sets por construcción
del banco (`agentic_family_bank.py` lo comprueba con asserts).
"""

from __future__ import annotations

import json
import math
import sys
from collections import defaultdict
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
    head, sep, tail = task_id.partition("v")
    if sep and tail.isdigit() and len(head) > 1:
        return head
    return task_id


def load_pairs(path: Path) -> tuple[list[tuple[str, bool, bool]], str | None]:
    data = json.loads(path.read_text(encoding="utf-8"))
    invalid = data.get("invalid_reason")
    per_task: dict[str, dict[str, bool]] = defaultdict(dict)
    for trial in data["trials"]:
        per_task[trial["task"]][trial["arm"]] = bool(trial["success"])
    pairs = [
        (family_of(task), arms.get("base", False), arms.get("adapted", False))
        for task, arms in per_task.items()
        if {"base", "adapted"} <= set(arms)
    ]
    return pairs, invalid


def report(pairs: list[tuple[str, bool, bool]], label: str) -> dict:
    n = len(pairs)
    base_hits = sum(1 for _, b, _ in pairs if b)
    adapted_hits = sum(1 for _, _, a in pairs if a)
    base_only = sum(1 for _, b, a in pairs if b and not a)
    adapted_only = sum(1 for _, b, a in pairs if a and not b)
    p_value = ab.mcnemar_exact(base_only, adapted_only)
    boot = ab.bootstrap_by_family(pairs, iterations=10_000)
    by_family: dict[str, list[int]] = defaultdict(lambda: [0, 0, 0])
    for fam, b, a in pairs:
        by_family[fam][0] += 1
        by_family[fam][1] += int(b)
        by_family[fam][2] += int(a)
    fam_base = sum(1 for _, hits in by_family.items() if hits[1] > 0)
    fam_adapted = sum(1 for _, hits in by_family.items() if hits[2] > 0)
    fam_both = sum(1 for _, hits in by_family.items() if hits[1] > 0 and hits[2] > 0)
    result = {
        "label": label,
        "n": n,
        "families": len(by_family),
        "base": base_hits,
        "adapted": adapted_hits,
        "diff_pp": round(100.0 * (adapted_hits - base_hits) / n, 2) if n else None,
        "base_wilson_pct": [round(100 * x, 2) for x in wilson(base_hits, n)],
        "adapted_wilson_pct": [round(100 * x, 2) for x in wilson(adapted_hits, n)],
        "base_only": base_only,
        "adapted_only": adapted_only,
        "mcnemar_p": p_value,
        "bootstrap": boot,
        "families_base_ok": fam_base,
        "families_adapted_ok": fam_adapted,
        "families_both_ok": fam_both,
        "families_adapted_only": fam_adapted - fam_both,
    }
    print(
        f"{label:<22} n={n:<4} fam={len(by_family):<3} "
        f"base {base_hits}/{n} [{result['base_wilson_pct'][0]:.1f}-{result['base_wilson_pct'][1]:.1f}] "
        f"vs v10 {adapted_hits}/{n} [{result['adapted_wilson_pct'][0]:.1f}-{result['adapted_wilson_pct'][1]:.1f}] "
        f"diff={result['diff_pp']:+.1f}pp p={p_value:.5f} "
        f"fam_ok={fam_adapted}/{len(by_family)} (solo v10: {fam_adapted - fam_both})"
    )
    if boot["mean_pp"] is None:
        print(f"{'':<22} bootstrap por familia: no aplicable ({boot['families']} familia)")
    else:
        print(
            f"{'':<22} bootstrap por familia: media {boot['mean_pp']:+.2f} pp "
            f"IC95 [{boot['ci95_pp'][0]:+.2f}, {boot['ci95_pp'][1]:+.2f}] "
            f"({boot['iterations']} remuestreos, {boot['families']} conglomerados)"
        )
    return result


def main(argv: list[str]) -> int:
    if not argv:
        print("uso: python3 scripts/ood_confirm.py <run.json> [...]")
        return 2
    all_pairs: list[tuple[str, bool, bool]] = []
    results = []
    for raw in argv:
        path = Path(raw)
        pairs, invalid = load_pairs(path)
        if invalid:
            print(f"OMITIDO {path.name}: {invalid}")
            continue
        results.append(report(pairs, path.stem))
        all_pairs.extend(pairs)
    if not all_pairs:
        print("sin corridas válidas")
        return 1
    print()
    combined = report(all_pairs, "COMBINADO (confirmatorio)")
    print()
    return 0 if combined["n"] == len(all_pairs) else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
