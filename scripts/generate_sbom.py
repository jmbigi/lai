#!/usr/bin/env python3
"""Genera SBOM CycloneDX 1.5 desde `cargo metadata` actual y audita RustSec.

- Refresca `cargo-metadata-full.json` y `SBOM-cyclonedx.json` con todas las
  dependencias resueltas (no una foto obsoleta).
- La auditoría de advisories usa el motor real `rustsec_audit`
  (RustSec advisory-db local, patched/unaffected con semver). Si no hay base
  local no escribe una lista vacía falsa: avisa de que no se auditó.
"""
from __future__ import annotations

import argparse
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import rustsec_audit as ra  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
META_FILE = ROOT / "cargo-metadata-full.json"
SBOM_FILE = ROOT / "SBOM-cyclonedx.json"
ADV_FILE = ROOT / "rustsec-advisories.json"
MANIFEST_DIR = ROOT / "lai_rust"


def build_sbom(packages: list[dict]) -> dict:
    """Construye un CycloneDX 1.5 determinista y deduplicado."""
    components = []
    seen = set()
    root_version = "0.1.0"
    for pkg in sorted(packages, key=lambda p: (str(p.get("name", "")), str(p.get("version", "")))):
        name = pkg.get("name")
        version = pkg.get("version")
        if not isinstance(name, str) or not isinstance(version, str):
            continue
        is_root = name == "lai" and not pkg.get("source")
        if is_root:
            root_version = version
        ref = f"pkg:cargo/{name}@{version}"
        if ref in seen:
            continue
        seen.add(ref)
        components.append(
            {
                "type": "application" if is_root else "library",
                "bom-ref": ref,
                "name": name,
                "version": version,
                "purl": ref,
            }
        )
    return {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": {
            "component": {
                "type": "application",
                "name": "lai",
                "version": root_version,
                "purl": f"pkg:cargo/lai@{root_version}",
            }
        },
        "components": components,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--metadata",
        default=None,
        help="usar este cargo metadata JSON en vez de cargo metadata --offline",
    )
    parser.add_argument("--db-dir", default=None)
    parser.add_argument("--no-clone", action="store_true")
    args = parser.parse_args(argv)

    try:
        metadata = ra.load_metadata(path=args.metadata, manifest_dir=MANIFEST_DIR)
    except Exception as exc:  # noqa: BLE001
        print(f"ERROR: no se pudieron obtener metadatos: {exc}", file=sys.stderr)
        return 2

    if args.metadata is None:
        META_FILE.write_text(json.dumps(metadata) + "\n", encoding="utf-8")
    sbom = build_sbom(metadata.get("packages", []))
    SBOM_FILE.write_text(json.dumps(sbom, indent=2) + "\n", encoding="utf-8")
    print(f"SBOM escrito en {SBOM_FILE} ({len(sbom['components'])} componentes)")

    db_dir, cloned = ra.resolve_db_dir(
        explicit=args.db_dir, repo_root=ROOT, allow_clone=not args.no_clone
    )
    if db_dir is None:
        print(
            "AVISO: SBOM generado, pero sin RustSec advisory-db local; "
            "auditoría de advisories NO ejecutada (no se escribe lista vacía falsa).",
            file=sys.stderr,
        )
        return 0
    result = ra.audit(ra.packages_from_metadata(metadata), db_dir)
    findings = result["findings"]
    ADV_FILE.write_text(json.dumps(findings, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(
        f"Advisories RustSec escritos en {ADV_FILE}: {len(findings)} "
        f"(DB: {db_dir}{' clonada ahora' if cloned else ''}; errores: {len(result['errors'])})"
    )
    if result["errors"]:
        print("AVISO: auditoría incompleta por errores de parseo/requisitos", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
