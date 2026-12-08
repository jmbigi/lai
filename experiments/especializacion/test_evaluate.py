#!/usr/bin/env python3
"""Tests del arnés de evaluación de especialización.

No invocan ningún modelo: verifican la estadística, el emparejamiento y el
juez de casos ocultos. Un test que no puede fallar no es un test (Regla 15).
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import evaluate  # noqa: E402


def _outcome(task: str, model: str, run: int, success: bool, duration: float = 10.0):
    return evaluate.Outcome(task, model, run, success, duration, 0 if success else 1)


def test_wilson_known_interval():
    lo, hi = evaluate.wilson(8, 10)
    assert math.isclose(lo, 0.4902, abs_tol=0.001)
    assert math.isclose(hi, 0.9433, abs_tol=0.001)


def test_wilson_empty_sample_is_maximally_uncertain():
    assert evaluate.wilson(0, 0) == (0.0, 1.0)


def test_mcnemar_known_values():
    assert math.isclose(evaluate.mcnemar_exact(0, 5), 0.0625, abs_tol=1e-9)
    assert math.isclose(evaluate.mcnemar_exact(2, 8), 0.109375, abs_tol=1e-9)
    assert evaluate.mcnemar_exact(0, 0) == 1.0


def test_hidden_passes_on_correct_solution():
    task = {"id": "t", "hidden": ["f(2) == 4"]}
    assert evaluate.check_hidden(task, "def f(x):\n    return x * 2\n") is True


def test_hidden_fails_on_wrong_solution():
    task = {"id": "t", "hidden": ["f(2) == 4"]}
    assert evaluate.check_hidden(task, "def f(x):\n    return x\n") is False


def test_hidden_exception_counts_as_failure():
    task = {"id": "t", "hidden": ["f(2) == 4"]}
    assert evaluate.check_hidden(task, "def f(x):\n    raise RuntimeError('boom')\n") is False


def test_hidden_without_cases_is_not_applicable():
    assert evaluate.check_hidden({"id": "t"}, "def f(x):\n    return x\n") is None


def test_render_reports_repeats_and_mcnemar():
    outcomes = [
        _outcome("a", "big", 1, True),
        _outcome("a", "small", 1, False),
        _outcome("a", "big", 2, True),
        _outcome("a", "small", 2, True),
    ]
    md = evaluate.render(outcomes, ["big", "small"])
    assert "2/2" in md
    assert "1/2" in md
    assert "McNemar exacto" in md
    assert "PRELIMINAR" in md


def test_paired_summary_counts_discordant_pairs():
    outcomes = [
        _outcome("a", "A", 1, True),
        _outcome("a", "B", 1, False),
        _outcome("b", "A", 1, False),
        _outcome("b", "B", 1, True),
    ]
    lines = "\n".join(evaluate.paired_summary(outcomes, ["A", "B"]))
    assert "| `A` vs `B` | 1 | 1 |" in lines


def test_timeout_is_excluded_from_primary_rate():
    ok = _outcome("a", "m", 1, True)
    timeout = _outcome("a", "m", 2, False)
    timeout.status = "timeout"
    md = evaluate.render([ok, timeout], ["m"])
    # La tasa primaria es 1/1 (sin timeouts), no 1/2.
    assert "1/1" in md
    assert "100.0 %" in md
    assert "| 1 |" in md  # columna de timeouts


def test_mcnemar_ignores_timeouts():
    a = _outcome("t", "A", 1, True)
    b = _outcome("t", "B", 1, False)
    b.status = "timeout"
    lines = "\n".join(evaluate.paired_summary([a, b], ["A", "B"]))
    assert "| `A` vs `B` | 0 | 0 | 0 | 1.0000 |" in lines


def test_parse_model_urls_rejects_malformed():
    assert evaluate.parse_model_urls(["esp=http://127.0.0.1:8083/v1"]) == {
        "esp": "http://127.0.0.1:8083/v1"
    }
    try:
        evaluate.parse_model_urls(["sin-igual"])
    except SystemExit as exc:
        assert "modelo=url" in str(exc)
    else:
        raise AssertionError("un valor malformado debe abortar")


def test_resolve_base_url_per_model():
    overrides = {"esp": "http://127.0.0.1:8083/v1"}
    assert evaluate.resolve_base_url("esp", "http://ollama", overrides) == "http://127.0.0.1:8083/v1"
    assert evaluate.resolve_base_url("big", "http://ollama", overrides) == "http://ollama"


def test_median_iqr():
    med, iqr = evaluate._median_iqr([1, 2, 3, 4])
    assert med == 2.5
    assert iqr == 2.0
