#!/usr/bin/env python3
"""Estadística pareada del test de IA avanzada: McNemar, Wilson y por familia."""

from __future__ import annotations

import argparse
import json
import math
from math import comb


def wilson(k: int, n: int, z: float = 1.959963984540054) -> tuple[float, float]:
    if n == 0:
        return 0.0, 0.0
    p = k / n
    den = 1 + z * z / n
    centre = (p + z * z / (2 * n)) / den
    half = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / den
    return max(0.0, centre - half), min(1.0, centre + half)


def mcnemar(b: int, c: int) -> float:
    n = b + c
    if n == 0:
        return 1.0
    tail = sum(comb(n, i) for i in range(min(b, c) + 1)) / (2**n)
    return min(1.0, 2 * tail)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--adapter", required=True)
    args = parser.parse_args()
    base = json.load(open(args.base, encoding="utf-8"))
    adapter = json.load(open(args.adapter, encoding="utf-8"))
    bp = {r["id"]: r["pass"] for r in base["rows"]}
    ap = {r["id"]: r["pass"] for r in adapter["rows"]}
    ids = sorted(bp)
    base_only = sum(1 for i in ids if bp[i] and not ap[i])
    adapter_only = sum(1 for i in ids if ap[i] and not bp[i])
    p = mcnemar(base_only, adapter_only)
    print(f"base {base['passed']}/{base['n']} = {base['passed']/base['n']:.3f}")
    print(f"adapter {adapter['passed']}/{adapter['n']} = {adapter['passed']/adapter['n']:.3f}")
    print(f"delta {100*(adapter['passed']-base['passed'])/base['n']:+.1f} pp")
    print(f"base_only={base_only} adapter_only={adapter_only} mcnemar_p={p:.3g}")
    print(f"adapter Wilson95 {tuple(round(x,3) for x in wilson(adapter['passed'], adapter['n']))}")
    families = sorted({r['family'] for r in base['rows']})
    for fam in families:
        b = sum(bp[i] for i in ids if i.startswith(fam + "-"))
        a = sum(ap[i] for i in ids if i.startswith(fam + "-"))
        n = sum(1 for i in ids if i.startswith(fam + "-"))
        print(f"{fam:22s} base {b}/{n} adapter {a}/{n} delta {100*(a-b)/n:+.1f} pp")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
