"""Tests del cálculo de potencia/MDE pareado (Regla 15 y Regla 18).

Comprueban que el script puede fallar: con 4 discordancias el test exacto no
rechaza, con 6/6 sí, y el n* para MDE 10 pp es finito y mayor que 32.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "paired_power.py"


def _load():
    spec = importlib.util.spec_from_file_location("paired_power", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_exact_test_cannot_reject_with_four_discordances():
    pw = _load()
    assert pw.reject_threshold(4) is None
    assert pw.power_at(4, 4) == 0.0


def test_exact_test_rejects_on_unanimous_six():
    pw = _load()
    assert pw.reject_threshold(6) == 0
    assert pw.power_at(6, 6) > 0.99


def test_power_is_monotone_in_effect():
    pw = _load()
    powers = [pw.power_at(12, d) for d in range(0, 7)]
    assert powers == sorted(powers)


def test_n_required_for_ten_points_is_finite_and_above_observed_design():
    pw = _load()
    required = pw.n_required(10.0, 0.125)
    assert required is not None
    assert required > 32
    assert required < 200


def test_mde_none_when_no_discordances():
    pw = _load()
    assert pw.mde(32, 0.0) is None


def test_reject_threshold_returns_widest_region():
    """Regresión del bug 2026-12-19: devolvía 0 (el menor k) y subestimaba la potencia."""
    pw = _load()
    assert pw.reject_threshold(10) == 1
    assert pw.reject_threshold(20) == 5
    assert pw.reject_threshold(30) == 9
    assert pw.reject_threshold(64) == 23


def test_power_with_corrected_threshold_is_high_for_large_effect():
    pw = _load()
    # 31 discordancias netas de 52 (p_true=0,798) deben dar potencia alta.
    assert pw.power_at(52, 31) > 0.9


def test_n_required_for_six_points_matches_connor_order():
    pw = _load()
    # Connor (1987) con q=0,104 y delta=6 pp da ~216; el exacto pide ~167.
    required = pw.n_required(6.0, 0.104)
    assert required is not None
    assert 140 <= required <= 200
