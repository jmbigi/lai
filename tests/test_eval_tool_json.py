import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "experiments" / "especializacion"))

import eval_tool_json as ev


def test_extract_first_json_object_handles_prose_fences_and_braces():
    text = 'Aquí está:\n```json\n{"tool": "edit", "args": {"text": "a } b \\" c"}}\n```\nfin'
    obj = ev.extract_first_json_object(text)
    assert obj == {"tool": "edit", "args": {"text": 'a } b " c'}}


def test_extract_first_json_object_rejects_truncated_or_non_object():
    assert ev.extract_first_json_object('{"tool": "edit"') is None
    assert ev.extract_first_json_object("[1, 2]") is None
    assert ev.extract_first_json_object("sin json") is None


def test_canonical_calls_supports_single_and_tool_calls():
    single = {"tool": "edit", "args": {"path": "a.py"}}
    assert ev.canonical_calls(single) == [{"tool": "edit", "args": {"path": "a.py"}}]
    multi = {
        "tool_calls": [
            {"tool": "read_file", "args": {"path": "a.py"}},
            {"tool": "edit", "args": {"old": "x", "new": "y"}},
        ]
    }
    assert len(ev.canonical_calls(multi)) == 2
    assert ev.canonical_calls({"tool": "edit"}) is None
    assert ev.canonical_calls({"response": "hola"}) is None


def test_score_prediction_exact_tool_and_json_metrics():
    gold = json.dumps({"tool": "edit", "args": {"path": "a.py", "new": "x"}})
    exact = ev.score_prediction('```json\n' + gold + '\n```', gold)
    assert exact == {"json_ok": True, "tool_ok": True, "exact_ok": True}

    wrong_args = json.dumps({"tool": "edit", "args": {"path": "a.py", "new": "y"}})
    assert ev.score_prediction(wrong_args, gold) == {
        "json_ok": True,
        "tool_ok": True,
        "exact_ok": False,
    }

    wrong_tool = json.dumps({"tool": "write_file", "args": {"path": "a.py", "new": "x"}})
    assert ev.score_prediction(wrong_tool, gold) == {
        "json_ok": True,
        "tool_ok": False,
        "exact_ok": False,
    }

    assert ev.score_prediction("texto sin json", gold) == {
        "json_ok": False,
        "tool_ok": False,
        "exact_ok": False,
    }


def test_wilson_mcnemar_and_compare():
    low, high = ev.wilson(10, 20)
    assert 0 <= low < 0.5 < high <= 1
    assert ev.mcnemar_exact(0, 0) == 1.0
    assert abs(ev.mcnemar_exact(0, 5) - 0.0625) < 1e-12
    assert ev.mcnemar_exact(0, 6) < 0.05

    base = {
        "items": [
            {"id": "1", "exact_ok": True},
            {"id": "2", "exact_ok": False},
            {"id": "3", "exact_ok": False},
        ]
    }
    current = {
        "items": [
            {"id": "1", "exact_ok": True},
            {"id": "2", "exact_ok": True},
            {"id": "3", "exact_ok": False},
        ]
    }
    result = ev.compare(base, current)
    assert result["common_n"] == 3
    assert result["adapted_only"] == 1
    assert result["base_only"] == 0
    assert result["delta_pp"] == 33.33
