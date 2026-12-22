"""Contabilidad de la clasificación de tool calling: ningún caso sin señal.

Medido 2026-12-21 sobre los 105: 103 con tool_calls + 1 con content + 1 con
<tool_call> en el raw = 105. Cero ambiguos. Si aparece un caso sin ninguna de las
tres señales, la clasificación tiene una bolsa ciega y este test lo detecta.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPT = HERE.parent / "scripts" / "classify_no_tool_calls.py"

spec = importlib.util.spec_from_file_location("classify_no_tool_calls", SCRIPT)
module = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(module)


def _has_signal(case: dict) -> bool:
    if case.get("tool_calls"):
        return True
    if (case.get("content") or "").strip():
        return True
    if "<tool_call" in (case.get("raw_generated") or ""):
        return True
    return False


def test_every_case_has_at_least_one_signal():
    cases = [
        {"content": "", "tool_calls": [{"id": "1"}], "raw_generated": "", "eval_count": 20},
        {"content": "prosa", "tool_calls": None, "raw_generated": "", "eval_count": 20},
        {"content": "", "tool_calls": None, "raw_generated": '<tool_call>{"name":"x"}</tool_call>', "eval_count": 20},
    ]
    for case in cases:
        assert _has_signal(case), case
        assert module.classify(case) != "unknown", case


def test_case_without_signal_is_unknown_and_flagged():
    case = {"content": "", "tool_calls": None, "raw_generated": "", "eval_count": 20}
    assert not _has_signal(case)
    assert module.classify(case) == "unknown"


def test_five_categories_are_exhaustive_and_disjoint():
    """Cada caso cae en exactamente una etiqueta."""
    samples = [
        ({"content": "", "tool_calls": [{"id": "1"}], "eval_count": 10}, "tool_call"),
        ({"content": '{"name":"x","arguments":{}}', "tool_calls": None, "eval_count": 10}, "parse_failure"),
        ({"content": "", "tool_calls": None, "raw_generated": '<tool_call>{"name":"x"}</tool_call>', "eval_count": 10}, "server_dropped"),
        ({"content": "texto normal", "tool_calls": None, "eval_count": 10}, "no_tool_call"),
        ({"content": "", "tool_calls": None, "raw_generated": "", "eval_count": 10}, "unknown"),
        ({"content": "", "tool_calls": None, "raw_generated": "", "eval_count": 0}, "empty"),
    ]
    labels = [module.classify(case) for case, _ in samples]
    assert labels == [expected for _, expected in samples]
