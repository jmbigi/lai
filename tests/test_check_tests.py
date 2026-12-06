"""Tests del verificador de tests (Regla 15).

El verificador también debe poder fallar: si no detecta un test vacío, no sirve.
Estos casos usan archivos temporales con el patrón problemático.
"""

from __future__ import annotations

import importlib.util
import subprocess
import sys
import textwrap
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / "scripts" / "check_tests.py"


def load_checker():
    spec = importlib.util.spec_from_file_location("check_tests", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


checker = load_checker()


def write_rs(tmp_path: Path, body: str) -> Path:
    path = tmp_path / "sample.rs"
    path.write_text(textwrap.dedent(body), encoding="utf-8")
    return path


class TestDetectsVacuousTests:
    def test_test_without_assertion_is_flagged(self, tmp_path):
        f = write_rs(
            tmp_path,
            """
            #[test]
            fn does_nothing() {
                let x = 1 + 1;
                let _ = x;
            }
            """,
        )
        findings = checker.analyze_file(f)
        assert len(findings) == 1
        assert findings[0]["kind"] == "sin-aserción"
        assert findings[0]["test"] == "does_nothing"

    def test_silent_skip_is_flagged(self, tmp_path):
        f = write_rs(
            tmp_path,
            """
            #[test]
            fn skips_when_unavailable() {
                if !something_available() {
                    return;
                }
                assert!(true);
            }
            """,
        )
        findings = checker.analyze_file(f)
        assert len(findings) == 1
        assert findings[0]["kind"] == "skip-silencioso"

    def test_ignore_with_strict_precondition_is_accepted(self, tmp_path):
        # Un test `#[ignore]` debe **exigir** la precondición, no devolver
        # temprano: si se pide con --ignored y falta el hardware, debe fallar.
        f = write_rs(
            tmp_path,
            """
            #[test]
            #[ignore = "requiere hardware"]
            fn needs_hardware() {
                assert!(hardware(), "hardware requerido");
            }
            """,
        )
        assert checker.analyze_file(f) == []

    def test_ignore_with_early_return_is_still_flagged(self, tmp_path):
        # Ignorar no exime de ser falsable.
        f = write_rs(
            tmp_path,
            """
            #[test]
            #[ignore = "requiere hardware"]
            fn needs_hardware() {
                if !hardware() {
                    return;
                }
                assert!(hardware());
            }
            """,
        )
        findings = checker.analyze_file(f)
        assert len(findings) == 1
        assert findings[0]["kind"] == "skip-silencioso"

    def test_real_assertion_is_accepted(self, tmp_path):
        f = write_rs(
            tmp_path,
            """
            #[test]
            fn works() {
                assert_eq!(2 + 2, 4);
            }
            """,
        )
        assert checker.analyze_file(f) == []

    def test_unwrap_counts_as_an_assertion(self, tmp_path):
        f = write_rs(
            tmp_path,
            """
            #[test]
            fn uses_unwrap() {
                let value = parse("42").unwrap();
                let _ = value;
            }
            """,
        )
        assert checker.analyze_file(f) == []

    def test_test_inside_a_string_is_not_a_test(self, tmp_path):
        f = write_rs(
            tmp_path,
            """
            fn data() -> &'static [&'static str] {
                &["#[test]", "#[cfg(test)]"]
            }
            """,
        )
        assert checker.analyze_file(f) == []


class TestCli:
    def test_clean_tree_exits_zero(self, tmp_path):
        write_rs(
            tmp_path,
            """
            #[test]
            fn ok() { assert!(true); }
            """,
        )
        out = subprocess.run(
            [sys.executable, str(SCRIPT), "--path", str(tmp_path)],
            capture_output=True,
            text=True,
        )
        assert out.returncode == 0, out.stdout + out.stderr

    def test_vacuous_tree_exits_one(self, tmp_path):
        write_rs(
            tmp_path,
            """
            #[test]
            fn vacuous() { let _ = 1; }
            """,
        )
        out = subprocess.run(
            [sys.executable, str(SCRIPT), "--path", str(tmp_path)],
            capture_output=True,
            text=True,
        )
        assert out.returncode == 1
        assert "no puede fallar" in out.stdout

    def test_json_output_lists_findings(self, tmp_path):
        write_rs(
            tmp_path,
            """
            #[test]
            fn vacuous() { let _ = 1; }
            """,
        )
        out = subprocess.run(
            [sys.executable, str(SCRIPT), "--path", str(tmp_path), "--json"],
            capture_output=True,
            text=True,
        )
        import json

        data = json.loads(out.stdout)
        assert data["count"] == 1
        assert data["findings"][0]["test"] == "vacuous"


@pytest.mark.parametrize(
    "body",
    [
        "#[test]\nfn a() { assert!(false); }",
        "#[tokio::test]\nasync fn b() { assert_eq!(1, 1); }",
    ],
)
def test_recognises_both_test_attributes(tmp_path, body):
    f = write_rs(tmp_path, body)
    assert checker.analyze_file(f) == []
