#!/usr/bin/env python3
"""Aplica `lai patch refine` a predicciones SWE congeladas (REQ-049/REQ-061).

Pre-registro: `DOCS/PREREGISTRO_SWE_REFINADOR_N32_2026-12-18.md`.

Lee un JSONL oficial de predicciones, refina cada `model_patch` con el binario
local (`lai patch refine --json`) y escribe otro JSONL. Si el refinador rechaza
el parche, la predicción queda vacía: el parche se considera no evaluable y no
se inventa contenido. Guarda un informe por instancia con la decisión, las
acciones y los cambios antes/después.

Uso:
    python3 scripts/swe_refine_predictions.py \
        --predictions swebench/data/predictions/qwen3-8b.jsonl \
        --out swebench/data/predictions/qwen3-8b-refined.jsonl \
        --report experiments/swe_refiner/refine-n32.json --limit 32
"""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_LAI = ROOT / "lai_rust" / "target" / "release" / "lai"
SAMPLE = ROOT / "swebench" / "data" / "sample62.txt"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def refine_patch(lai: Path, patch: str) -> dict:
    with tempfile.NamedTemporaryFile("w", suffix=".diff", delete=False, encoding="utf-8") as fh:
        fh.write(patch)
        path = Path(fh.name)
    try:
        proc = subprocess.run(
            [str(lai), "patch", "refine", str(path), "--json"],
            capture_output=True,
            text=True,
            timeout=120,
        )
    finally:
        path.unlink(missing_ok=True)
    start = proc.stdout.find("{")
    if start >= 0:
        # El CLI devuelve rc=2 cuando el parche se rechaza (p. ej. toca tests),
        # pero el JSON de decisión sigue siendo válido y necesario para medir.
        return json.loads(proc.stdout[start:])
    raise RuntimeError(
        f"patch refine rc={proc.returncode} sin JSON: {proc.stderr[-500:] or proc.stdout[-500:]}"
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--predictions", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--report", required=True)
    parser.add_argument("--lai", default=str(DEFAULT_LAI))
    parser.add_argument(
        "--sample",
        default=str(SAMPLE),
        help="Archivo con instance_id en orden; se conservan solo las primeras N",
    )
    parser.add_argument("--limit", type=int, default=32)
    args = parser.parse_args(argv)

    lai = Path(args.lai).resolve()
    pred_path = Path(args.predictions)
    rows = [json.loads(line) for line in pred_path.read_text(encoding="utf-8").splitlines() if line.strip()]
    by_id = {row["instance_id"]: row for row in rows}
    order = [line.strip() for line in Path(args.sample).read_text(encoding="utf-8").splitlines() if line.strip()]
    ids = [iid for iid in order[: args.limit] if iid in by_id]
    missing = [iid for iid in order[: args.limit] if iid not in by_id]

    out_rows: list[dict] = []
    report: dict[str, dict] = {}
    for iid in ids:
        patch = by_id[iid].get("model_patch", "") or ""
        if not patch.strip():
            report[iid] = {
                "decision": "empty_input",
                "refined": "",
                "before": {"total_changes": 0},
                "after": {"total_changes": 0},
                "actions": [],
            }
            out_rows.append({**by_id[iid], "model_patch": ""})
            continue
        outcome = refine_patch(lai, patch)
        refined = outcome.get("refined", "") or ""
        decision = str(outcome.get("decision", "")).lower()
        if decision != "acceptable":
            refined = ""
        # `render()` puede añadir/reubicar el marcador `\ No newline at end of
        # file`. Aplicar ese byte extra rompió el parche en
        # `django__django-11433` (apply_failed, medido 2026-12-18). Si el
        # refinador no ejecutó ninguna acción (no descartó ni rechazó nada), su
        # salida no aporta cambio semántico: se conserva el original byte a byte.
        if refined and decision == "acceptable" and not outcome.get("actions"):
            refined = patch
        # `render()` normaliza saltos finales; para comparar contenido se ignoran
        # solo los espacios/saltos de los extremos, no el interior del parche.
        report[iid] = {
            "decision": decision,
            "reason": outcome.get("reason"),
            "before": outcome.get("before"),
            "after": outcome.get("after"),
            "reduction_percent": outcome.get("reduction_percent"),
            "actions": outcome.get("actions"),
            "input_sha256": sha256_bytes(patch.encode("utf-8")),
            "changed": refined.strip() != patch.strip(),
        }
        out_rows.append({**by_id[iid], "model_patch": refined})

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in out_rows),
        encoding="utf-8",
    )

    accepted = sum(1 for r in report.values() if r["decision"] == "acceptable")
    rejected = [iid for iid, r in report.items() if r["decision"] not in ("acceptable", "empty_input")]
    changed = [iid for iid, r in report.items() if r.get("changed")]
    payload = {
        "schema": "lai.swe_refiner.v1",
        "preregistration": "DOCS/PREREGISTRO_SWE_REFINADOR_N32_2026-12-18.md",
        "predictions_in": str(pred_path),
        "predictions_in_sha256": hashlib.sha256(pred_path.read_bytes()).hexdigest(),
        "predictions_out": str(out_path),
        "limit": args.limit,
        "instances": ids,
        "missing_from_predictions": missing,
        "accepted": accepted,
        "rejected": rejected,
        "changed": changed,
        "per_instance": report,
    }
    Path(args.report).parent.mkdir(parents=True, exist_ok=True)
    Path(args.report).write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(
        f"refinadas {len(ids)}: aceptadas {accepted}, rechazadas {len(rejected)} "
        f"({', '.join(rejected) if rejected else 'ninguna'}), modificadas {len(changed)}"
    )
    print(f"JSONL: {out_path}")
    print(f"Informe: {args.report}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
