#!/usr/bin/env python3
"""
Check RustSec advisories for our dependencies using GitHub API with rate limiting.
"""
import json
import urllib.request
import urllib.error
import time
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
METADATA_FILE = ROOT / "cargo-metadata-full.json"
FINDINGS_FILE = ROOT / "vulnerability-findings.json"

GITHUB_API = "https://api.github.com/repos/RustSec/advisory-db/contents/crates"
RAW_BASE = "https://raw.githubusercontent.com/RustSec/advisory-db/main/crates"

# GitHub API rate limit: 60 req/hour unauthenticated
# We'll add delays and only check high-profile crates


HIGH_PROFILE_CRATES = {
    "tokio", "reqwest", "serde", "serde_json", "clap", "anyhow",
    "thiserror", "tracing", "regex", "chrono", "uuid", "rand",
    "ring", "rustls", "hyper", "http", "bytes", "futures",
    "async-trait", "parking_lot", "crossbeam", "dashmap",
    "sqlx", "rusqlite", "sea-orm", "diesel", "mongodb",
    "axum", "actix-web", "warp", "rocket", "tide",
    "yaml", "toml", "json", "csv", "arrow", "parquet",
    "openssl", "native-tls", "ssh2", "ssh",
    "wasm", "wasm-bindgen", "web-sys", "js-sys",
}


def get_our_deps() -> dict[str, str]:
    with open(METADATA_FILE, encoding="utf-8-sig") as f:
        metadata = json.load(f)
    return {pkg["name"]: pkg["version"] for pkg in metadata.get("packages", [])}


def fetch_advisory_content(crate: str, adv_file: str) -> dict | None:
    url = f"{RAW_BASE}/{crate}/{adv_file}"
    try:
        with urllib.request.urlopen(url, timeout=10) as resp:
            content = resp.read().decode("utf-8")
        if content.startswith("---"):
            parts = content.split("---", 2)
            if len(parts) >= 3:
                import yaml
                frontmatter = yaml.safe_load(parts[1])
                return frontmatter
    except Exception as e:
        pass
    return None


def check_crate_advisories(crate: str, version: str) -> list[dict]:
    findings = []
    url = f"{GITHUB_API}/{crate}"
    try:
        req = urllib.request.Request(url, headers={"User-Agent": "lai-sbom-check"})
        with urllib.request.urlopen(req, timeout=10) as resp:
            items = json.load(resp)
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return []
        if e.code == 403:
            print(f"  Rate limited on {crate}, stopping...", file=sys.stderr)
            raise
        raise
    except Exception:
        return []

    for item in items:
        if not item["name"].endswith(".md"):
            continue
        adv = fetch_advisory_content(crate, item["name"])
        if not adv:
            continue
        affected = adv.get("affected", [])
        for a in affected:
            findings.append({
                "advisory_id": adv.get("id"),
                "package": crate,
                "our_version": version,
                "title": adv.get("title"),
                "description": adv.get("description"),
                "cvss": adv.get("cvss"),
                "date": adv.get("date"),
                "url": f"https://github.com/RustSec/advisory-db/blob/main/crates/{crate}/{item['name']}",
                "patched_versions": adv.get("patched", []),
                "affected_ranges": a.get("ranges", []),
            })
    return findings


def main():
    deps = get_our_deps()
    # Only check high-profile crates to avoid rate limits
    to_check = {k: v for k, v in deps.items() if k in HIGH_PROFILE_CRATES}
    print(f"Checking {len(to_check)} high-profile dependencies (of {len(deps)} total)...")

    all_findings = []
    for i, (crate, version) in enumerate(to_check.items(), 1):
        try:
            findings = check_crate_advisories(crate, version)
            if findings:
                print(f"  ⚠️  {crate} {version}: {len(findings)} advisory(ies)")
                all_findings.extend(findings)
        except urllib.error.HTTPError as e:
            if e.code == 403:
                print(f"\n  Rate limit hit. Stopping after {i} crates.")
                break
            raise
        time.sleep(1)  # Be nice to the API

    with open(FINDINGS_FILE, "w") as f:
        json.dump(all_findings, f, indent=2)

    print(f"\nVulnerability findings written to {FINDINGS_FILE}")
    print(f"Total findings: {len(all_findings)}")

    if all_findings:
        for f in all_findings:
            print(f"  - {f['package']} {f['our_version']}: {f['advisory_id']} - {f['title']}")
    else:
        print("✅ No advisories found for checked high-profile dependencies")
        print("Note: Only high-profile crates checked due to GitHub API rate limits.")
        print("For full coverage, run 'cargo audit' locally (installation failed on Windows).")


if __name__ == "__main__":
    main()
