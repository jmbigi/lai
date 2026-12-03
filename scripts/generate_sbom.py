#!/usr/bin/env python3
"""
Generate SBOM from cargo metadata and check RustSec advisories.
"""
import json
import urllib.request
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
METADATA_FILE = ROOT / "cargo-metadata-full.json"
SBOM_FILE = ROOT / "SBOM-cyclonedx.json"
ADVISORIES_FILE = ROOT / "rustsec-advisories.json"

# RustSec advisory database - using the git repo index
RUSTSEC_INDEX = "https://raw.githubusercontent.com/RustSec/advisory-db/main/"


def fetch_rustsec_index() -> dict:
    """Fetch the RustSec advisory index."""
    try:
        with urllib.request.urlopen(RUSTSEC_INDEX + "index.json", timeout=30) as resp:
            return json.load(resp)
    except Exception as e:
        print(f"Warning: Could not fetch RustSec index: {e}", file=sys.stderr)
        return {}


def fetch_advisory(adv_id: str) -> dict | None:
    """Fetch a specific advisory by ID."""
    try:
        # Advisories are stored in year/ADVISORY-ID.json format
        year = adv_id.split("-")[1] if "-" in adv_id else "2024"
        with urllib.request.urlopen(f"{RUSTSEC_INDEX}{year}/{adv_id}.json", timeout=10) as resp:
            return json.load(resp)
    except Exception:
        return None


def parse_pkg_name(pkg_id: str) -> tuple[str, str] | None:
    """Parse package name and version from cargo package ID."""
    # Format: registry+https://github.com/rust-lang/crates.io-index#name@version
    if "#" in pkg_id:
        pkg_part = pkg_id.split("#")[1]
        if "@" in pkg_part:
            name, version = pkg_part.rsplit("@", 1)
            return name, version
    return None


def main():
    if not METADATA_FILE.exists():
        print(f"Error: {METADATA_FILE} not found. Run 'cargo metadata --format-version=1 > cargo-metadata-full.json' first.", file=sys.stderr)
        sys.exit(1)

    with open(METADATA_FILE, encoding="utf-8-sig") as f:
        metadata = json.load(f)

    packages = metadata.get("packages", [])
    resolve = metadata.get("resolve", {})
    nodes = resolve.get("nodes", []) if resolve else []

    print(f"Processing {len(packages)} packages from metadata...")
    print(f"Resolve nodes: {len(nodes)}")

    # Build component list from all packages
    components = []
    pkg_versions = {}
    for pkg in packages:
        name = pkg["name"]
        version = pkg["version"]
        pkg_versions[name] = version
        components.append({
            "type": "library",
            "name": name,
            "version": version,
            "purl": f"pkg:cargo/{name}@{version}"
        })

    # Generate CycloneDX SBOM
    sbom = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": {
            "component": {
                "type": "application",
                "name": "lai",
                "version": "0.1.0",
                "purl": "pkg:cargo/lai@0.1.0"
            }
        },
        "components": components
    }

    with open(SBOM_FILE, "w") as f:
        json.dump(sbom, f, indent=2)
    print(f"SBOM written to {SBOM_FILE} ({len(components)} components)")

    # Check RustSec advisories - fetch index first
    index = fetch_rustsec_index()
    advisories_list = index.get("advisories", [])
    print(f"Fetched {len(advisories_list)} advisory IDs from RustSec index")

    # Match advisories to our dependencies
    findings = []
    checked = 0
    for adv_entry in advisories_list:
        adv_id = adv_entry.get("id") or adv_entry.get("advisory_id")
        if not adv_id:
            continue
        checked += 1
        if checked % 100 == 0:
            print(f"  Checked {checked} advisories...")

        # Fetch full advisory
        adv = fetch_advisory(adv_id)
        if not adv:
            continue

        pkg_info = adv.get("package", {})
        name = pkg_info.get("name")
        if name in pkg_versions:
            version = pkg_versions[name]
            findings.append({
                "advisory_id": adv.get("id"),
                "package": name,
                "version": version,
                "title": adv.get("title"),
                "description": adv.get("description"),
                "cvss": adv.get("cvss"),
                "date": adv.get("date"),
                "url": adv.get("url"),
                "patched_versions": adv.get("patched", []),
            })

    with open(ADVISORIES_FILE, "w") as f:
        json.dump(findings, f, indent=2)
    print(f"Advisories written to {ADVISORIES_FILE}")

    if findings:
        print(f"\n⚠️  Found {len(findings)} potential vulnerabilities:")
        for f in findings:
            print(f"  - {f['package']} {f['version']}: {f['advisory_id']} - {f['title']}")
    else:
        print("\n✅ No known vulnerabilities in current dependencies")

    print(f"\nSummary:")
    print(f"  Total dependencies: {len(packages)}")
    print(f"  SBOM components: {len(components)}")
    print(f"  Advisories checked: {checked}")
    print(f"  Vulnerability findings: {len(findings)}")


if __name__ == "__main__":
    main()
