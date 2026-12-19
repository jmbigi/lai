#!/usr/bin/env python3
"""Verificador de vulnerabilidades Rust (RustSec) — cobertura completa y honesta.

Usa TODAS las dependencias de `cargo metadata` (offline) y una copia local de
RustSec advisory-db (caché en `.lai/rustsec-advisory-db`, gitignored, o
`LAI_RUSTSEC_DB`/`--db-dir`). Compara versiones reales contra
`[versions] patched/unaffected` con semver.

Códigos de salida (Regla 15/24: sin pass silencioso):
- 0: auditoría completa, sin vulnerabilidades (puede haber avisos informativos).
- 1: auditoría completa con al menos una vulnerabilidad no informativa.
- 2: auditoría INCOMPLETA (sin base RustSec, sin metadatos o errores de
     parseo/requisitos). No se escribe un falso «sin hallazgos».
"""
from __future__ import annotations

import argparse
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import rustsec_audit as ra  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "vulnerability-findings.json"
MANIFEST_DIR = ROOT / "lai_rust"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--db-dir", default=None, help="RustSec advisory-db local")
    parser.add_argument(
        "--no-clone",
        action="store_true",
        help="no clonar la base si falta (para entornos offline/pruebas)",
    )
    parser.add_argument(
        "--metadata",
        default=None,
        help="cargo metadata JSON; si se omite ejecuta `cargo metadata --offline`",
    )
    parser.add_argument("--json-out", default=str(DEFAULT_OUT))
    args = parser.parse_args(argv)

    db_dir, cloned = ra.resolve_db_dir(
        explicit=args.db_dir, repo_root=ROOT, allow_clone=not args.no_clone
    )
    if db_dir is None:
        print(
            "INCOMPLETO: no hay RustSec advisory-db local y no se pudo clonar; "
            "NO se afirma ausencia de vulnerabilidades.",
            file=sys.stderr,
        )
        return 2

    try:
        metadata = ra.load_metadata(path=args.metadata, manifest_dir=MANIFEST_DIR)
    except Exception as exc:  # noqa: BLE001
        print(f"INCOMPLETO: no se pudieron cargar los metadatos de Cargo: {exc}", file=sys.stderr)
        return 2

    packages = ra.packages_from_metadata(metadata)
    try:
        result = ra.audit(packages, db_dir)
    except Exception as exc:  # noqa: BLE001
        print(f"INCOMPLETO: la auditoría no se pudo completar: {exc}", file=sys.stderr)
        return 2

    errors = result["errors"]
    if errors:
        print(
            f"INCOMPLETO: {len(errors)} error(es) de parseo/requisitos; "
            "NO se afirma ausencia de vulnerabilidades.",
            file=sys.stderr,
        )
        for err in errors[:5]:
            print(f"  - {err}", file=sys.stderr)
        return 2

    findings = result["findings"]
    vulns = [f for f in findings if not f.get("informational")]
    infos = [f for f in findings if f.get("informational")]
    out = pathlib.Path(args.json_out)
    out.write_text(json.dumps(findings, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    print("Verificador de vulnerabilidades Rust (RustSec)")
    print(f"DB: {db_dir}{' (clonada ahora)' if cloned else ''}")
    print(
        f"Dependencias únicas: {len(packages)}; advisories revisados: "
        f"{result['stats']['files']} (withdrawn saltados: {result['stats']['withdrawn']}; "
        f"expect-deleted incluidos: {result['stats']['expect_deleted']})"
    )
    print(f"Vulnerabilidades: {len(vulns)}; informativos (unsound/unmaintained/notice): {len(infos)}")
    for f in vulns[:20]:
        print(
            f"  VULN {f['advisory_id']} {f['package']} {f['version']} - "
            f"{f.get('title') or ''}"
        )
    for f in infos[:20]:
        print(
            f"  INFO {f['advisory_id']} {f['package']} {f['version']} "
            f"({f['informational']}) - {f.get('title') or ''}"
        )
    print(f"JSON: {out}")
    if vulns:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
