#!/usr/bin/env python3
"""Calibración de la decisión del servicio (Regla 30) con validación externa.

El servicio acepta/rechaza candidatos con un guardián interno. Este script
compara esa decisión con el resultado externo (L1/L2) cuando existe, para
decidir con datos si la política v2 (p<0,05 o +6) es demasiado estricta.

Uso:
    python3 scripts/calibrate_service.py \
        --calibration experiments/especializacion/service/calibration.jsonl \
        --external cycle=2,base=11,adapted=24,n=96
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path


def parse_external(raw: list[str]) -> dict[int, dict]:
    out: dict[int, dict] = {}
    for item in raw:
        fields = dict(part.split("=", 1) for part in item.split(",") if "=" in part)
        cycle = int(fields["cycle"])
        base = int(fields["base"])
        adapted = int(fields["adapted"])
        n = int(fields.get("n", 96))
        out[cycle] = {
            "base": base,
            "adapted": adapted,
            "n": n,
            "diff_pp": round(100.0 * (adapted - base) / n, 2),
            "improved": adapted > base,
        }
    return out


def load_calibration(path: Path) -> dict[int, dict]:
    rows: dict[int, dict] = {}
    if not path.exists():
        return rows
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            row = json.loads(line)
            rows[int(row["cycle"])] = row
    return rows


def analyse(calibration: dict[int, dict], external: dict[int, dict]) -> dict:
    matched = []
    for cycle, ext in sorted(external.items()):
        cal = calibration.get(cycle)
        if cal is None:
            continue
        guard_cand = cal.get("guard_cand", {})
        guard_base = cal.get("guard_base", {})
        family_gain = guard_cand.get("family", 0) - guard_base.get("family", 0)
        id_gain = guard_cand.get("id", 0) - guard_base.get("id", 0)
        matched.append(
            {
                "cycle": cycle,
                "accepted": cal.get("accepted"),
                "family_gain": family_gain,
                "id_gain": id_gain,
                "external_diff_pp": ext["diff_pp"],
                "external_improved": ext["improved"],
                "guard_direction_ok": (family_gain > 0) == ext["improved"],
            }
        )
    correct = sum(1 for row in matched if row["guard_direction_ok"])
    return {
        "matched_cycles": len(matched),
        "direction_agreement": round(correct / len(matched), 3) if matched else None,
        "rows": matched,
        "note": (
            "Acuerdo de dirección guardián/externo. Con 1 ciclo no se concluye; "
            "se usa para decidir si v2 bloquea señal real tras varios ciclos."
        ),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--calibration",
        default="experiments/especializacion/service/calibration.jsonl",
    )
    parser.add_argument("--external", action="append", default=[],
                        help="cycle=N,base=A,adapted=B,n=M")
    parser.add_argument("--external-json", default=None,
                        help="JSON con {cycle: {base, adapted, n}}")
    args = parser.parse_args(argv)
    external = parse_external(args.external)
    if args.external_json:
        raw = json.loads(Path(args.external_json).read_text(encoding="utf-8"))
        for cycle, values in raw.items():
            external[int(cycle)] = {
                **values,
                "diff_pp": round(100.0 * (values["adapted"] - values["base"]) / values["n"], 2),
                "improved": values["adapted"] > values["base"],
            }
    report = analyse(load_calibration(Path(args.calibration)), external)
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())