#!/usr/bin/env python3
"""Puente determinista entre la matriz de evidencia y el registro de investigación.

La matriz (`DOCS/EVIDENCIA_ESTADOS.json`) describe el estado actual de
afirmaciones. El programa de investigación
(`experiments/research/registry.jsonl`) es append-only y describe el ciclo de
vida de hipótesis. No se fusionan: se valida que las referencias entre ambos
sean coherentes.

Uso:
    python3 scripts/check_evidence_bridge.py
    python3 scripts/check_evidence_bridge.py --require

Si el registro de investigación no existe en el checkout, sale con 0 y un
`[SKIP]` explícito, salvo que se use `--require`.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEDGER = ROOT / "DOCS" / "EVIDENCIA_ESTADOS.json"
FINAL = {"confirmed", "refuted", "inconclusive"}
COMPLETED_CLAIM_STATUSES = {"criterio_cumplido", "nominal", "refutada"}


def read_json(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ValueError(f"no se pudo leer {path}: {exc}") from exc
    if not isinstance(data, dict):
        raise ValueError(f"{path} debe contener un objeto JSON")
    return data


def read_events(path: Path) -> list[dict]:
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except OSError as exc:
        raise ValueError(f"no se pudo leer {path}: {exc}") from exc
    events: list[dict] = []
    for number, line in enumerate(lines, start=1):
        if not line.strip():
            continue
        try:
            event = json.loads(line)
        except ValueError as exc:
            raise ValueError(f"{path}:{number}: JSON inválido: {exc}") from exc
        if not isinstance(event, dict):
            raise ValueError(f"{path}:{number}: el evento debe ser un objeto")
        events.append(event)
    return events


def fold_events(events: list[dict]) -> dict[str, dict]:
    records: dict[str, dict] = {}
    for event in events:
        kind = event.get("type")
        rid = event.get("id")
        if kind == "registered":
            if not isinstance(rid, str) or not rid:
                raise ValueError("evento registered sin id")
            if rid in records:
                raise ValueError(f"id duplicado: {rid}")
            records[rid] = dict(event)
        elif kind == "result":
            if rid not in records:
                raise ValueError(f"resultado para id no registrado: {rid!r}")
            records[rid]["result_event"] = dict(event)
            records[rid]["status"] = event.get("status", "inconclusive")
        else:
            raise ValueError(f"tipo de evento desconocido: {kind!r}")
    return records


def resolve_local(raw: str, root: Path) -> Path:
    path = Path(raw)
    if path.is_absolute():
        raise ValueError(f"ruta absoluta no permitida: {raw}")
    resolved = (root / path).resolve()
    try:
        resolved.relative_to(root.resolve())
    except ValueError as exc:
        raise ValueError(f"ruta fuera del repo: {raw}") from exc
    return resolved


def validate_bridge(ledger: dict, events: list[dict], root: Path) -> list[str]:
    errors: list[str] = []
    registry_ref = ledger.get("research_registry")
    if registry_ref is not None and not isinstance(registry_ref, str):
        errors.append("research_registry debe ser una ruta o null")
    claims = ledger.get("claims")
    if not isinstance(claims, list):
        errors.append("claims debe ser una lista")
        return errors
    try:
        records = fold_events(events)
    except ValueError as exc:
        return [str(exc)]

    linked = 0
    for claim in claims:
        if not isinstance(claim, dict):
            continue
        research_id = claim.get("research_id")
        if research_id is None:
            continue
        linked += 1
        if not isinstance(research_id, str) or research_id not in records:
            errors.append(f"{claim.get('id')}: research_id no registrado: {research_id!r}")
            continue
        record = records[research_id]
        if claim.get("status") in COMPLETED_CLAIM_STATUSES and record.get("status") not in FINAL:
            errors.append(
                f"{claim.get('id')}: estado {claim.get('status')} exige resultado final "
                f"en {research_id}, pero está {record.get('status')!r}"
            )

    for rid, record in records.items():
        result = record.get("result_event")
        if not result:
            continue
        evidence = result.get("evidence") or []
        if not evidence:
            errors.append(f"{rid}: resultado sin evidencia")
        for raw in evidence:
            if not isinstance(raw, str):
                errors.append(f"{rid}: evidencia no textual {raw!r}")
                continue
            try:
                path = resolve_local(raw, root)
            except ValueError as exc:
                errors.append(f"{rid}: evidencia: {exc}")
                continue
            if not path.is_file():
                errors.append(f"{rid}: no existe evidencia {raw}")
        if result.get("score_change") and result.get("status") != "confirmed":
            errors.append(f"{rid}: score_change exige estado confirmed")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ledger", default=str(LEDGER))
    parser.add_argument("--registry", default=None)
    parser.add_argument("--require", action="store_true")
    args = parser.parse_args(argv)
    try:
        ledger = read_json(Path(args.ledger))
        registry_ref = args.registry or ledger.get("research_registry")
        if not registry_ref:
            if args.require:
                print("[FALLO] no hay research_registry declarado", file=sys.stderr)
                return 1
            print("[SKIP] no hay research_registry declarado")
            return 0
        registry = Path(registry_ref)
        if not registry.is_absolute():
            registry = ROOT / registry
        if not registry.is_file():
            if args.require:
                print(f"[FALLO] no existe el registro de investigación: {registry}", file=sys.stderr)
                return 1
            print("[SKIP] registro de investigación no presente en este checkout")
            return 0
        events = read_events(registry)
        errors = validate_bridge(ledger, events, ROOT)
    except ValueError as exc:
        print(f"[FALLO] {exc}", file=sys.stderr)
        return 1
    if errors:
        print(f"[FALLO] {len(errors)} problema(s) de integración", file=sys.stderr)
        for error in errors:
            print(f"  - {error}", file=sys.stderr)
        return 1
    linked = sum(1 for claim in ledger.get("claims", []) if claim.get("research_id"))
    print(f"[OK] puente de evidencia: {len(events)} eventos, {linked} afirmaciones enlazadas")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
