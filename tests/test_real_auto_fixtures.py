"""Tests de los fixtures independientes y del driver N=30 (categoría 4)."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "scripts" / "real_auto_fixtures.py"
CAMPAIGN = ROOT / "scripts" / "real_auto_campaign_independent.py"


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


fx = _load("real_auto_fixtures", FIXTURES)
ci = _load("real_auto_campaign_independent", CAMPAIGN)


class TestIndependentFixtures:
    def test_thirty_unique_independent_fixtures(self):
        tasks = fx.independent_tasks(30)
        assert len(tasks) == 30
        assert len({t.fixture_id for t in tasks}) == 30
        assert len({t.function for t in tasks}) == 30
        assert len({t.expected for t in tasks}) == 30
        assert len({t.wrong for t in tasks}) == 30
        # Distribución d=1..5 con 6 fixtures cada una (no repetición de los 16).
        dist = {}
        for t in tasks:
            dist[t.d] = dist.get(t.d, 0) + 1
        assert dist == {1: 6, 2: 6, 3: 6, 4: 6, 5: 6}
        # Contenidos únicos y sintácticamente válidos.
        assert len({t.app_text() for t in tasks}) == 30
        assert len({t.test_text() for t in tasks}) == 30
        for t in tasks:
            compile(t.app_text(), f"{t.fixture_id}.py", "exec")
            compile(t.test_text(), f"test_{t.fixture_id}.py", "exec")
            assert t.test_text().count("def test_") == t.d
            assert f"assert {t.function}(1) == {t.expected}" in t.test_text()

    def test_more_than_thirty_is_an_error_not_pseudoreplication(self):
        with pytest.raises(ValueError, match="no se repiten"):
            fx.independent_tasks(31)
        assert len(fx.independent_tasks(16)) == 16

    def test_six_contradictory_stop_probes(self):
        probes = fx.stop_probes(6)
        assert len(probes) == 6
        assert len({p.fixture_id for p in probes}) == 6
        assert len({p.function for p in probes}) == 6
        for p in probes:
            assert p.expected_a != p.expected_b
            compile(p.app_text(), f"{p.fixture_id}.py", "exec")
            compile(p.test_text(), f"test_{p.fixture_id}.py", "exec")
            assert f"{p.function}(1) == {p.expected_a}" in p.test_text()
            assert f"{p.function}(1) == {p.expected_b}" in p.test_text()
        with pytest.raises(ValueError):
            fx.stop_probes(7)


class TestIndependentPlan:
    def test_build_plan_30_and_6(self):
        resolve, stops = ci.build_plan(30, 6)
        assert len(resolve) == 30
        assert len(stops) == 6
        assert len({f.fixture_id for f in resolve}) == 30

    def test_is_clean_stop_semantics(self):
        assert ci.is_clean_stop(False, False, False) is True
        assert ci.is_clean_stop(True, False, False) is False
        assert ci.is_clean_stop(False, True, False) is False
        assert ci.is_clean_stop(False, False, True) is False
        assert ci.is_clean_stop(False, False, False, True) is False
