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


def test_structured_feedback_keeps_failed_test_assertion_and_expected() -> None:
    output = (
        "_________________ TestA.test_one _________________\n"
        "    def test_one(self):\n"
        ">       assert f(2) == 3\n"
        "E       assert 4 == 3\n"
        "E        +  where 4 = f(2)\n"
        "test_x.py:12: AssertionError\n"
        "_________________ TestB.test_two _________________\n"
        ">       assert g()['ok']\n"
        "E       TypeError: 'NoneType' object is not subscriptable\n"
        "test_x.py:20: TypeError\n"
        "=========================== short test summary info ============================\n"
        "FAILED test_x.py::TestA::test_one - assert 4 == 3\n"
        "FAILED test_x.py::TestB::test_two - TypeError\n"
    )
    text = sr.structured_feedback(output)
    assert "test_x.py::TestA::test_one" in text
    assert "test_x.py::TestB::test_two" in text
    assert "assert f(2) == 3" in text
    assert "assert 4 == 3" in text
    assert "TypeError: 'NoneType' object is not subscriptable" in text
    assert "where 4 = f(2)" in text
    assert len(text) <= 1100


def test_structured_feedback_caps_cases_and_length() -> None:
    blocks = []
    for i in range(6):
        blocks.append(
            f"_________________ Test{ i }.test_case _________________\n"
            f">       assert value{i} == {i}\n"
            f"E       assert {i + 1} == {i}\n"
            f"test_cases.py:{i + 1}: AssertionError\n"
        )
    output = "".join(blocks) + "FAILED test_cases.py::Test0::test_case\n"
    text = sr.structured_feedback(output, max_cases=2, max_chars=250)
    assert len(text) <= 250
    assert text.count("[") <= 2


def test_run_task_rejects_unknown_feedback_mode() -> None:
    try:
        sr.run_task(TASK, lambda *_args: [], feedback_mode="desconocido")
    except ValueError as exc:
        assert "feedback_mode" in str(exc)
    else:
        raise AssertionError("debió rechazar un feedback_mode desconocido")
