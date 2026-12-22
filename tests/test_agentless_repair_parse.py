"""Tests del parser de respuestas de `swebench/agentless_repair.py`.

Regla 15: pueden fallar. Cubren los dos defectos medidos el 2026-12-21:

1. JSON anidado: el 7B devolvió `new_content` como objeto, y `str(dict)` lo
   convertía en su repr Python (no es código).
2. Extracción del JSON: se cortaba del primer `{` al último `}`, que no es un
   objeto válido si la respuesta contiene más de uno.
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPT = HERE.parent / "swebench" / "agentless_repair.py"

# Python 3.6-compatible: sin anotaciones modernas en el módulo.
# `agentless_repair` hace `import locate_hint` plano (corre dentro de la imagen
# SWE-bench), así que hay que dejar ese módulo importable primero.
_locate_spec = importlib.util.spec_from_file_location(
    "locate_hint", HERE.parent / "swebench" / "locate_hint.py"
)
_locate = importlib.util.module_from_spec(_locate_spec)
sys.modules["locate_hint"] = _locate
_locate_spec.loader.exec_module(_locate)

spec = importlib.util.spec_from_file_location("agentless_repair", SCRIPT)
module = importlib.util.module_from_spec(spec)
assert spec.loader is not None
sys.modules["agentless_repair"] = module
spec.loader.exec_module(module)


def test_extracts_single_object():
    data = module.extract_json_object('{"start_line": 1, "end_line": 2, "new_content": "x = 1"}')
    assert data == {"start_line": 1, "end_line": 2, "new_content": "x = 1"}


def test_extracts_object_inside_fence_with_prose():
    answer = 'Aquí tienes:\n```json\n{"start_line": 3, "end_line": 4, "new_content": "y"}\n```\n'
    data = module.extract_json_object(answer)
    assert data["start_line"] == 3


def test_two_objects_does_not_swallow_between_them():
    """El bug: del primer `{` al último `}` mezcla dos objetos y no parsea."""
    answer = '{"a": 1}\n{ "start_line": 1, "end_line": 1, "new_content": "z" }'
    data = module.extract_json_object(answer)
    assert data is not None
    assert data.get("new_content") == "z"


def test_braces_inside_string_do_not_break_balance():
    answer = '{"start_line": 1, "end_line": 1, "new_content": "d = {\\"k\\": 1}"}'
    data = module.extract_json_object(answer)
    assert data["new_content"] == 'd = {"k": 1}'


def test_nested_new_content_is_rejected_not_stringified():
    """`new_content` como objeto debe rechazarse, no convertirse en repr."""
    nested = {
        "start_line": 1,
        "end_line": 2,
        "new_content": {"start_line": 5, "end_line": 6, "new_content": "x"},
    }
    assert module._as_source_text(nested["new_content"]) is None


def test_list_of_lines_is_joined():
    assert module._as_source_text(["a = 1", "b = 2"]) == "a = 1\nb = 2"


def test_empty_and_oversized_content_are_rejected():
    assert module._as_source_text("   ") is None
    huge = "\n".join(str(i) for i in range(module.MAX_NEW_CONTENT_LINES + 1))
    assert module._as_source_text(huge) is None
