#!/usr/bin/env python3
"""Verifica la matriz de evidencia y estados de lai.

# REQ-054: las afirmaciones de estado deben tener fuente local, alcance y un
#           estado cerrado; no se admite "confirmada" sin criterio explícito.

Uso:
    python3 scripts/check_claims.py
    python3 scripts/check_claims.py --ledger DOCS/EVIDENCIA_ESTADOS.json

Sale con código 1 si el JSON es inválido, si falta un campo obligatorio, si una
fuente o un pre-registro no existen, si se repite un id o si un estado exige
datos que no están presentes. No modifica nada.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_LEDGER = ROOT / "DOCS" / "EVIDENCIA_ESTADOS.json"

ALLOWED_STATUSES = {
    "concedida",
    "criterio_cumplido",
    "nominal",
    "invalidada",
    "no_medida",
    "refutada",
}
REQUIRED = ("id", "claim", "scope", "source", "status")
ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]+$")
DATE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")


def read_ledger(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ValueError(f"no se pudo leer {path}: {exc}") from exc
    if not isinstance(data, dict):
        raise ValueError("el ledger debe ser un objeto JSON")
    return data


def _resolve_local(raw: str, root: Path) -> Path:
    path = Path(raw)
    if path.is_absolute():
        raise ValueError(f"la ruta debe ser relativa al repo: {raw}")
    resolved = (root / path).resolve()
    try:
        resolved.relative_to(root.resolve())
    except ValueError as exc:
        raise ValueError(f"la ruta sale del repo: {raw}") from exc
    return resolved


def validate_ledger(data: dict, root: Path | None = None) -> list[str]:
    """Devuelve una lista de errores; vacía significa ledger válido."""
    root = root or ROOT
    errors: list[str] = []

    if data.get("schema") != 1:
        errors.append("schema debe ser 1")
    updated = data.get("updated")
    if not isinstance(updated, str) or not DATE_RE.match(updated):
        errors.append("updated debe ser YYYY-MM-DD")
    statuses = data.get("statuses")
    if (
        not isinstance(statuses, list)
        or len(statuses) != len(ALLOWED_STATUSES)
        or set(statuses) != ALLOWED_STATUSES
    ):
        errors.append("statuses debe listar exactamente los estados permitidos, sin duplicados")
    claims = data.get("claims")
    if not isinstance(claims, list) or not claims:
        errors.append("claims debe ser una lista no vacía")
        return errors

    seen: set[str] = set()
    for index, claim in enumerate(claims, start=1):
        label = f"claims[{index}]"
        if not isinstance(claim, dict):
            errors.append(f"{label}: debe ser un objeto")
            continue
        for key in REQUIRED:
            if not claim.get(key):
                errors.append(f"{label}: falta {key}")
        for key in ("claim", "scope", "source", "status"):
            if key in claim and not isinstance(claim[key], str):
                errors.append(f"{label}: {key} debe ser texto")
        for key in ("prereg", "ci95", "p_value", "criterion", "estimate", "notes"):
            if claim.get(key) is not None and not isinstance(claim[key], str):
                errors.append(f"{label}: {key} debe ser texto o null")
        n_value = claim.get("n")
        if n_value is not None and (not isinstance(n_value, int) or n_value < 1):
            errors.append(f"{label}: n debe ser entero >= 1 o null")
        claim_id = claim.get("id")
        if isinstance(claim_id, str):
            if not ID_RE.match(claim_id):
                errors.append(f"{label}: id inválido {claim_id!r}")
            if claim_id in seen:
                errors.append(f"{label}: id duplicado {claim_id!r}")
            seen.add(claim_id)
        status = claim.get("status")
        if status not in ALLOWED_STATUSES:
            errors.append(f"{label}: estado no permitido {status!r}")
            continue
        for field in ("source", "prereg"):
            raw = claim.get(field)
            if raw is None:
                continue
            if not isinstance(raw, str) or not raw:
                errors.append(f"{label}: {field} debe ser una ruta no vacía o null")
                continue
            try:
                path = _resolve_local(raw, root)
            except ValueError as exc:
                errors.append(f"{label}: {field}: {exc}")
                continue
            if not path.is_file():
                errors.append(f"{label}: {field} no existe: {raw}")
        if status in {"criterio_cumplido", "nominal", "refutada"}:
            if not isinstance(claim.get("n"), int) or claim["n"] < 1:
                errors.append(f"{label}: {status} exige n entero >= 1")
            if not claim.get("criterion"):
                errors.append(f"{label}: {status} exige criterion")
            if not claim.get("estimate"):
                errors.append(f"{label}: {status} exige estimate")
        if status == "nominal" and not claim.get("p_value"):
            errors.append(f"{label}: nominal exige p_value")
        if status == "invalidada" and not claim.get("notes"):
            errors.append(f"{label}: invalidada exige notes con la causa")
        if status == "no_medida" and claim.get("n") is not None:
            errors.append(f"{label}: no_medida no debe declarar n")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ledger", default=str(DEFAULT_LEDGER))
    args = parser.parse_args(argv)
    path = Path(args.ledger)
    try:
        data = read_ledger(path)
    except ValueError as exc:
        print(f"[FALLO] {exc}", file=sys.stderr)
        return 1
    errors = validate_ledger(data)
    if errors:
        print(f"[FALLO] {len(errors)} problema(s) en {path}", file=sys.stderr)
        for error in errors:
            print(f"  - {error}", file=sys.stderr)
        return 1
    counts: dict[str, int] = {}
    for claim in data["claims"]:
        counts[claim["status"]] = counts.get(claim["status"], 0) + 1
    summary = ", ".join(f"{key}={value}" for key, value in sorted(counts.items()))
    print(f"[OK] {len(data['claims'])} afirmaciones verificadas ({summary})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
