"""Tests de calibración del servicio (Reglas 15 y 30)."""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "calibrate_service.py"


def _load():
    spec = importlib.util.spec_from_file_location("calibrate_service", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_parse_external_and_diff():
    cs = _load()
    ext = cs.parse_external(["cycle=2,base=11,adapted=24,n=96"])
    assert ext[2]["diff_pp"] == 13.54
    assert ext[2]["improved"] is True


def test_direction_agreement_detects_guard_signal():
    cs = _load()
    calibration = {
        2: {"accepted": True, "guard_base": {"id": 9, "family": 3},
            "guard_cand": {"id": 11, "family": 8}},
        3: {"accepted": False, "guard_base": {"id": 10, "family": 5},
            "guard_cand": {"id": 10, "family": 5}},
    }
    external = {
        2: {"base": 11, "adapted": 24, "n": 96, "diff_pp": 13.54, "improved": True},
        3: {"base": 20, "adapted": 18, "n": 96, "diff_pp": -2.08, "improved": False},
    }
    report = cs.analyse(calibration, external)
    assert report["matched_cycles"] == 2
    assert report["direction_agreement"] == 1.0


def test_load_calibration_skips_missing(tmp_path):
    cs = _load()
    assert cs.load_calibration(tmp_path / "missing.jsonl") == {}
    path = tmp_path / "c.jsonl"
    path.write_text(json.dumps({"cycle": 1, "accepted": True}) + "\n", encoding="utf-8")
    assert cs.load_calibration(path)[1]["accepted"] is True
