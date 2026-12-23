"""Tests de la matriz de evidencia (Reglas 15 y 22)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check_claims.py"


def _load():
    spec = importlib.util.spec_from_file_location("check_claims", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def _base(tmp_path: Path) -> dict:
    source = tmp_path / "source.md"
    source.write_text("evidencia", encoding="utf-8")
    prereg = tmp_path / "prereg.md"
    prereg.write_text("pre-registro", encoding="utf-8")
    return {
        "schema": 1,
        "updated": "2026-12-23",
        "statuses": [
            "concedida",
            "criterio_cumplido",
            "nominal",
            "invalidada",
            "no_medida",
            "refutada",
        ],
        "claims": [
            {
                "id": "claim-1",
                "claim": "Una afirmación verificable",
                "scope": "prueba",
                "source": "source.md",
                "prereg": "prereg.md",
                "n": 30,
                "estimate": "29/30",
                "ci95": "[-1; +1]",
                "p_value": "1,0",
                "criterion": "criterio",
                "status": "criterio_cumplido",
                "notes": "",
            }
        ],
    }


def test_valid_ledger_passes(tmp_path):
    checker = _load()
    assert checker.validate_ledger(_base(tmp_path), tmp_path) == []


def test_duplicate_id_fails(tmp_path):
    checker = _load()
    data = _base(tmp_path)
    data["claims"].append(dict(data["claims"][0]))
    errors = checker.validate_ledger(data, tmp_path)
    assert any("duplicado" in error for error in errors)


def test_missing_source_fails(tmp_path):
    checker = _load()
    data = _base(tmp_path)
    data["claims"][0]["source"] = "no-existe.md"
    errors = checker.validate_ledger(data, tmp_path)
    assert any("no existe" in error for error in errors)


def test_state_requires_n_and_criterion(tmp_path):
    checker = _load()
    data = _base(tmp_path)
    data["claims"][0]["n"] = None
    data["claims"][0]["criterion"] = ""
    errors = checker.validate_ledger(data, tmp_path)
    assert any("exige n" in error for error in errors)
    assert any("exige criterion" in error for error in errors)


def test_duplicate_statuses_fail(tmp_path):
    checker = _load()
    data = _base(tmp_path)
    data["statuses"].append("refutada")
    errors = checker.validate_ledger(data, tmp_path)
    assert any("sin duplicados" in error for error in errors)


def test_non_string_claim_fails(tmp_path):
    checker = _load()
    data = _base(tmp_path)
    data["claims"][0]["claim"] = ["no", "es", "texto"]
    errors = checker.validate_ledger(data, tmp_path)
    assert any("claim debe ser texto" in error for error in errors)


def test_invalid_state_is_rejected(tmp_path):
    checker = _load()
    data = _base(tmp_path)
    data["claims"][0]["status"] = "confirmada"
    errors = checker.validate_ledger(data, tmp_path)
    assert any("estado no permitido" in error for error in errors)


def test_real_ledger_is_valid():
    checker = _load()
    data = checker.read_ledger(checker.DEFAULT_LEDGER)
    assert checker.validate_ledger(data) == []
