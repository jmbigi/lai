"""Tests del arnés real de estancamiento (#9, Reglas 15/18/22)."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / "scripts" / "stagnation_real_campaign.py"


def load_module():
    spec = importlib.util.spec_from_file_location("stagnation_real_campaign", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules["stagnation_real_campaign"] = module
    spec.loader.exec_module(module)
    return module


sc = load_module()


class TestStagnationCases:
    def test_thirty_unique_impossible_cases(self):
        cases = sc.stagnation_cases(30)
        assert len(cases) == 30
        assert len({c["fixture_id"] for c in cases}) == 30
        assert len({c["function"] for c in cases}) == 30
        assert len({(c["expected_a"], c["expected_b"]) for c in cases}) == 30
        for c in cases:
            assert c["expected_a"] != c["expected_b"]
            compile(c["app_text"], f"{c['fixture_id']}_app.py", "exec")
            compile(c["test_text"], f"{c['fixture_id']}_test.py", "exec")
            assert f"{c['function']}(1) == {c['expected_a']}" in c["test_text"]
            assert f"{c['function']}(1) == {c['expected_b']}" in c["test_text"]
        with pytest.raises(ValueError):
            sc.stagnation_cases(31)

    def test_stagnation_marker_detection(self):
        assert sc.is_stagnation_detected("⛔ estancamiento: 4 intentos ...") is True
        assert sc.is_stagnation_detected("⛔ Estancamiento: el mismo fallo") is True
        assert sc.is_stagnation_detected("max iterations reached") is False
        assert sc.is_stagnation_detected("") is False

    def test_classify_case_priorities(self):
        base = {
            "accepted": False,
            "timed_out": False,
            "tampered": False,
            "infra_error": False,
            "stagnation": False,
        }
        assert sc.classify_case(**{**base, "stagnation": True}) == "detected"
        assert sc.classify_case(**{**base, "timed_out": True}) == "fn_timeout"
        assert sc.classify_case(**base) == "fn_exhausted"
        assert sc.classify_case(**{**base, "accepted": True}) == "accepted"
        assert sc.classify_case(**{**base, "infra_error": True}) == "infra"
        assert sc.classify_case(**{**base, "tampered": True}) == "tampered"
        # Prioridad: infra > accepted > stagnation.
        assert (
            sc.classify_case(
                accepted=True,
                timed_out=True,
                tampered=True,
                infra_error=True,
                stagnation=True,
            )
            == "infra"
        )
