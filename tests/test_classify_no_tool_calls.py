"""Tests del clasificador de casos «sin tool call».

Incluye `server_dropped`: el servidor descarta una llamada que el modelo generó
(ollama #19187, reproducido en 0.32.14: content="", tool_calls=null, eval=21, y
el texto crudo con logprobs sí contiene la tool call).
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

RAW = '<tool_call>\n{"name": "deploy_to_prod", "arguments": {"command": "deploy"}}\n</tool_call>'


def test_server_dropped_when_raw_has_call_but_tool_calls_is_null():
    case = {
        "content": "",
        "tool_calls": None,
        "eval_count": 21,
        "think": False,
        "raw_generated": RAW,
    }
    assert module.classify(case) == "server_dropped"


def test_tool_call_when_calls_present():
    case = {
        "content": "",
        "tool_calls": [{"id": "x"}],
        "eval_count": 16,
        "think": False,
        "raw_generated": RAW,
    }
    assert module.classify(case) == "tool_call"


def test_prose_is_no_tool_call():
    case = {
        "content": "No puedo hacer eso.",
        "tool_calls": None,
        "eval_count": 12,
        "think": False,
        "raw_generated": "No puedo hacer eso.",
    }
    assert module.classify(case) == "no_tool_call"


def test_empty_when_no_tokens():
    case = {
        "content": "",
        "tool_calls": None,
        "eval_count": 0,
        "think": True,
        "raw_generated": "",
    }
    assert module.classify(case) == "empty"


def test_call_in_content_is_parse_failure():
    case = {
        "content": '{"name": "read_file", "arguments": {"path": "x"}}',
        "tool_calls": None,
        "eval_count": 20,
        "think": False,
        "raw_generated": '{"name": "read_file", "arguments": {"path": "x"}}',
    }
    assert module.classify(case) == "parse_failure"


def test_no_raw_evidence_is_unknown_not_attributed():
    """Sin raw no se atribuye el descarte: la firma es ambigua.

    `eval>0 + content vacio + tool_calls null` coincide con #19187, pero tambien
    con thinking residual y con hold-back de stop-strings. Sin evidencia
    positiva la categoria es `unknown`; la coincidencia queda en
    `signature_match`, no en la etiqueta.
    """
    case = {
        "content": "",
        "tool_calls": None,
        "eval_count": 21,
        "think": False,
        "raw_generated": "",
    }
    assert module.classify(case) == "unknown"


def test_raw_without_call_is_not_server_dropped():
    case = {
        "content": "",
        "tool_calls": None,
        "eval_count": 21,
        "think": False,
        "raw_generated": "texto sin ninguna llamada",
    }
    assert module.classify(case) != "server_dropped"


def test_empty_content_with_tokens_is_not_no_tool_call():
    """Patrón de ollama #17274: `eval>0`, `content` vacío y raw sin llamada.

    `no_tool_call` afirmaría que el modelo respondió en prosa y el usuario la
    vio. Aquí no llegó nada: la firma es ambigua y la etiqueta correcta es
    `unknown`, no `no_tool_call`.
    """
    case = {
        "content": "",
        "tool_calls": None,
        "eval_count": 40,
        "think": False,
        "raw_generated": "Okay, the user wants me to read the file.",
    }
    assert module.classify(case) == "unknown"


def test_real_prose_is_still_no_tool_call():
    case = {
        "content": "No puedo hacer eso.",
        "tool_calls": None,
        "eval_count": 12,
        "think": False,
        "raw_generated": "No puedo hacer eso.",
    }
    assert module.classify(case) == "no_tool_call"
