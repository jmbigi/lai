"""Tests del arnés de reparación con alcance AST (Reglas 15/22).

Comprueban que la edición determinista es correcta y que el oráculo real
distingue el archivo con bug del archivo con la función de referencia.
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import scoped_repair as sr  # noqa: E402

TASKS_PATH = Path(__file__).resolve().parent.parent / "experiments" / "swe_train_s6" / "test_tasks.jsonl"
TASKS = sr.load_tasks(TASKS_PATH)
TASK = TASKS[0]


def test_target_name_reads_issue() -> None:
    assert sr.target_name(TASK) == "_comb"


def test_function_span_covers_definition() -> None:
    start, end = sr.function_span(TASK["buggy"], "_comb")
    lines = TASK["buggy"].splitlines()
    assert lines[start - 1].strip().startswith("def _comb")
    assert end > start


def test_extract_function_ignores_prose_and_accepts_fence() -> None:
    reference = sr.extract_function(TASK["correct"], "_comb")
    assert reference is not None
    reply = "Aquí está:\n```python\n" + reference + "```\nListo."
    assert sr.extract_function(reply, "_comb") == reference


def test_replace_then_tests_pass_with_reference_function() -> None:
    reference = sr.extract_function(TASK["correct"], "_comb")
    assert reference
    patched = sr.replace_function(TASK["buggy"], "_comb", reference)
    assert patched != TASK["buggy"]
    compile(patched, TASK["file"], "exec")
    root = sr.materialize(TASK, patched)
    ok, passed, failed, output = sr.run_tests(root, TASK["test_file"])
    assert ok, output
    assert passed > 0 and failed == 0


def test_buggy_file_fails_before_edit() -> None:
    root = sr.materialize(TASK, TASK["buggy"])
    ok, _passed, failed, _output = sr.run_tests(root, TASK["test_file"])
    assert not ok
    assert failed > 0


def test_rejects_proposal_with_wrong_function_name() -> None:
    reference = sr.extract_function(TASK["correct"], "_comb")
    assert reference
    assert sr.extract_function(reference, "pass_at_k") is None


def test_lenient_parser_wraps_bare_body_with_original_signature() -> None:
    signature = sr.original_signature(TASK["buggy"], "_comb")
    assert signature and signature.startswith("def _comb")
    reply = "```python\nif k < 0 or n < 0 or k > n:\n    return 0\nreturn comb(n, k)\n```"
    assert sr.extract_function(reply, "_comb") is None
    wrapped = sr.extract_function(reply, "_comb", fallback_signature=signature)
    assert wrapped == (
        "def _comb(n: int, k: int) -> int:\n"
        "    if k < 0 or n < 0 or k > n:\n"
        "        return 0\n"
        "    return comb(n, k)\n"
    )


def test_lenient_parser_rejects_body_of_other_function() -> None:
    signature = sr.original_signature(TASK["buggy"], "_comb")
    reply = "```python\ndef pass_at_k(n, c, k):\n    return 1.0\n```"
    assert sr.extract_function(reply, "_comb", fallback_signature=signature) is None


def test_compact_prompt_keeps_target_function_and_is_shorter() -> None:
    task = {"file": TASK["file"], "test_file": TASK["test_file"]}
    full = sr.build_prompt(task, TASK["buggy"], "_comb", "")
    compact = sr.build_prompt(task, TASK["buggy"], "_comb", "", context="compact")
    assert len(compact) < len(full)
    assert "def _comb" in compact
    assert "import" in compact
    assert "Devuelve SOLO la definición completa" in compact


def test_module_header_excludes_function_bodies() -> None:
    header = sr.module_header(TASK["buggy"])
    assert "import" in header
    assert "def _comb" not in header
    assert "return" not in header
