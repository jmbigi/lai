"""Tests del motor de auditoría RustSec y de `check_vulns.py` (Regla 15).

Cubren: semver (patched/unaffected, comparadores compuestos, caret/tilde/
wildcard/pre-release), parseo del formato real de advisory-db (bloque TOML),
clasificación vulnerabilidad vs informativo, inclusión de `expect-deleted`,
salto de `withdrawn`, errores tratados como auditoría incompleta y códigos de
salida del CLI (0/1/2). Todo offline con fixtures en tmp_path.
"""
from __future__ import annotations

import json
import pathlib
import subprocess
import sys

import pytest

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPTS = ROOT / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import rustsec_audit as ra  # noqa: E402
import generate_sbom as gs  # noqa: E402

CHECK_VULNS = SCRIPTS / "check_vulns.py"


def _write_advisory(db: pathlib.Path, crate: str, name: str, toml_body: str) -> pathlib.Path:
    crate_dir = db / "crates" / crate
    crate_dir.mkdir(parents=True, exist_ok=True)
    md = crate_dir / name
    md.write_text("```toml\n" + toml_body.strip() + "\n```\n\n# Resumen\n", encoding="utf-8")
    return md


# --- Semver -----------------------------------------------------------------

@pytest.mark.parametrize(
    ("version", "requirement", "expected"),
    [
        ("0.9.0", ">= 0.9.1", False),
        ("0.9.1", ">= 0.9.1", True),
        ("0.10.0", ">= 0.9.18", True),
        # Regla de pre-release: un comparador sin pre no casa con un pre-release
        ("0.10.0-alpha.1", ">= 0.9.18", False),
        ("0.10.0-alpha.0", "< 0.10.0-alpha.1", True),
        ("0.10.0-alpha.1", "< 0.10.0-alpha.1", False),
        ("1.0.0-rc.1", "< 1.0.0-rc.1", False),
        ("0.9.18", "< 0.10.0, >= 0.9.18", True),
        ("0.9.17", "< 0.10.0, >= 0.9.18", False),
        ("2.2.1", "^ 2.2.1", True),
        ("2.9.9", "^ 2.2.1", True),
        ("3.0.0", "^ 2.2.1", False),
        ("0.2.3", "0.2.3", True),
        ("0.2.9", "0.2.3", True),
        ("0.3.0", "0.2.3", False),
        ("0.0.3", "0.0.3", True),
        ("0.0.4", "0.0.3", False),
        ("1.2.3", "~1.2.3", True),
        ("1.2.9", "~1.2.3", True),
        ("1.3.0", "~1.2.3", False),
        ("1.2.7", "1.2.*", True),
        ("1.3.0", "1.2.*", False),
        ("1.2.3", "=1.2.3", True),
        ("1.2.4", "=1.2.3", False),
        ("1.2.3", ">= 1.2.0, < 2.0.0", True),
        ("2.0.0", ">= 1.2.0, < 2.0.0", False),
        ("0.9.9", "< 0.10.0", True),
        ("0.10.0", "< 0.10.0", False),
        ("1.2.3", "*", True),
    ],
)
def test_semver_satisfies_matrix(version, requirement, expected):
    assert ra.satisfies(ra.parse_version(version), requirement) is expected


def test_parse_version_accepts_build_and_prerelease():
    assert ra.parse_version("1.2.3+build.5") == (1, 2, 3, ())
    assert ra.parse_version("1.2.3-rc.1") == (1, 2, 3, ("rc", "1"))
    with pytest.raises(ValueError):
        ra.parse_version("1.2.3.4")


# --- Parseo de la base ------------------------------------------------------

def test_load_advisories_parses_toml_includes_expect_deleted_skips_withdrawn(tmp_path):
    db = tmp_path / "db"
    _write_advisory(
        db,
        "foo",
        "RUSTSEC-2099-0001.md",
        """
[advisory]
id = "RUSTSEC-2099-0001"
package = "foo"
date = "2099-01-01"
title = "vuln activa"

[versions]
patched = [">= 1.0.0"]
""",
    )
    _write_advisory(
        db,
        "foo",
        "RUSTSEC-2099-0002.md",
        """
[advisory]
id = "RUSTSEC-2099-0002"
package = "foo"
date = "2099-01-01"
withdrawn = "2099-02-01"

[versions]
patched = []
""",
    )
    _write_advisory(
        db,
        "foo",
        "RUSTSEC-2099-0003.md",
        """
[advisory]
id = "RUSTSEC-2099-0003"
package = "foo"
date = "2099-01-01"
expect-deleted = true

[versions]
patched = []
""",
    )
    _write_advisory(
        db,
        "foo",
        "RUSTSEC-2099-0004.md",
        """
[advisory]
id = "RUSTSEC-2099-0004"
package = "foo"
date = "2099-01-01"
informational = "unmaintained"

[versions]
patched = []
""",
    )
    bad_dir = db / "crates" / "foo"
    (bad_dir / "RUSTSEC-2099-0005.md").write_text("sin bloque toml\n", encoding="utf-8")

    by_pkg, stats = ra.load_advisories(db, ["foo"])
    ids = {a.id: a for a in by_pkg["foo"]}
    assert "RUSTSEC-2099-0002" not in ids  # withdrawn se salta
    assert ids["RUSTSEC-2099-0003"].expect_deleted is True  # no se oculta
    assert ids["RUSTSEC-2099-0004"].informational == "unmaintained"
    assert stats["files"] == 5
    assert stats["withdrawn"] == 1
    assert stats["expect_deleted"] == 1
    assert len(stats["parse_errors"]) == 1


# --- Lógica de auditoría ----------------------------------------------------

def _fixture_db(tmp_path):
    db = tmp_path / "db"
    _write_advisory(
        db,
        "foo",
        "RUSTSEC-2099-0001.md",
        """
[advisory]
id = "RUSTSEC-2099-0001"
package = "foo"
date = "2099-01-01"
title = "foo vulnerable antes de 1.0.0"

[versions]
patched = [">= 1.0.0"]
""",
    )
    _write_advisory(
        db,
        "bar",
        "RUSTSEC-2099-0002.md",
        """
[advisory]
id = "RUSTSEC-2099-0002"
package = "bar"
date = "2099-01-01"
title = "bar vulnerable salvo < 0.5.0"

[versions]
patched = []
unaffected = ["< 0.5.0"]
""",
    )
    _write_advisory(
        db,
        "baz",
        "RUSTSEC-2099-0003.md",
        """
[advisory]
id = "RUSTSEC-2099-0003"
package = "baz"
date = "2099-01-01"
title = "baz sin mantenimiento"
informational = "unmaintained"

[versions]
patched = []
""",
    )
    return db


def test_audit_matches_versions_and_classifies(tmp_path):
    db = _fixture_db(tmp_path)
    packages = [
        ("foo", "0.9.0"),
        ("foo", "1.0.0"),
        ("bar", "0.4.0"),
        ("bar", "0.6.0"),
        ("baz", "0.1.0"),
    ]
    result = ra.audit(packages, db)
    assert result["errors"] == []
    vulns = [(f["package"], f["version"], f["advisory_id"]) for f in result["findings"] if not f["informational"]]
    infos = [(f["package"], f["version"], f["advisory_id"]) for f in result["findings"] if f["informational"]]
    assert vulns == [
        ("bar", "0.6.0", "RUSTSEC-2099-0002"),
        ("foo", "0.9.0", "RUSTSEC-2099-0001"),
    ]
    assert infos == [("baz", "0.1.0", "RUSTSEC-2099-0003")]


def test_audit_reports_bad_requirement_as_error_not_clean(tmp_path):
    db = tmp_path / "db"
    _write_advisory(
        db,
        "foo",
        "RUSTSEC-2099-0001.md",
        """
[advisory]
id = "RUSTSEC-2099-0001"
package = "foo"
date = "2099-01-01"
title = "requisito roto"

[versions]
patched = ["not-a-requirement"]
""",
    )
    result = ra.audit([("foo", "0.1.0")], db)
    assert result["errors"], "un requisito no parseable debe marcar auditoría incompleta"


# --- CLI check_vulns --------------------------------------------------------

def _run_cli(db: pathlib.Path, metadata: pathlib.Path, out: pathlib.Path, extra=()):
    return subprocess.run(
        [
            sys.executable,
            str(CHECK_VULNS),
            "--db-dir",
            str(db),
            "--metadata",
            str(metadata),
            "--json-out",
            str(out),
            "--no-clone",
            *extra,
        ],
        capture_output=True,
        text=True,
        timeout=30,
    )


def test_check_vulns_cli_exit_codes_and_json(tmp_path):
    db = _fixture_db(tmp_path)
    meta = tmp_path / "meta.json"
    meta.write_text(json.dumps({"packages": [{"name": "foo", "version": "0.9.0"}]}), encoding="utf-8")
    out = tmp_path / "findings.json"
    proc = _run_cli(db, meta, out)
    assert proc.returncode == 1, proc.stdout + proc.stderr
    assert "Vulnerabilidades: 1" in proc.stdout
    findings = json.loads(out.read_text(encoding="utf-8"))
    assert findings[0]["advisory_id"] == "RUSTSEC-2099-0001"

    # Versión parcheada -> limpio (exit 0, lista vacía).
    meta.write_text(json.dumps({"packages": [{"name": "foo", "version": "1.0.0"}]}), encoding="utf-8")
    proc = _run_cli(db, meta, out)
    assert proc.returncode == 0, proc.stdout + proc.stderr
    assert json.loads(out.read_text(encoding="utf-8")) == []

    # Solo informativo -> exit 0 pero con el hallazgo informativo listado.
    meta.write_text(json.dumps({"packages": [{"name": "baz", "version": "0.1.0"}]}), encoding="utf-8")
    proc = _run_cli(db, meta, out)
    assert proc.returncode == 0
    assert "informativos (unsound/unmaintained/notice): 1" in proc.stdout
    findings = json.loads(out.read_text(encoding="utf-8"))
    assert findings[0]["informational"] == "unmaintained"


def test_check_vulns_cli_reports_incomplete_without_db(tmp_path):
    meta = tmp_path / "meta.json"
    meta.write_text(json.dumps({"packages": [{"name": "foo", "version": "0.1.0"}]}), encoding="utf-8")
    out = tmp_path / "findings.json"
    proc = _run_cli(tmp_path / "missing-db", meta, out)
    assert proc.returncode == 2
    assert "INCOMPLETO" in proc.stderr
    assert not out.exists(), "no debe escribir un falso resultado limpio"


# --- SBOM -------------------------------------------------------------------

def test_build_sbom_deduplicates_and_marks_root():
    packages = [
        {"name": "lai", "version": "0.1.0", "source": None},
        {"name": "serde", "version": "1.0.200", "source": "registry+https://github.com/rust-lang/crates.io-index"},
        {"name": "serde", "version": "1.0.200", "source": "registry+https://github.com/rust-lang/crates.io-index"},
    ]
    sbom = gs.build_sbom(packages)
    assert sbom["bomFormat"] == "CycloneDX"
    assert sbom["specVersion"] == "1.5"
    refs = [c["bom-ref"] for c in sbom["components"]]
    assert refs == ["pkg:cargo/lai@0.1.0", "pkg:cargo/serde@1.0.200"]
    assert sbom["metadata"]["component"]["version"] == "0.1.0"
