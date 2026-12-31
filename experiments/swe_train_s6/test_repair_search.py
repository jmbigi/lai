#!/usr/bin/env python3
"""Smoke test del CLI de experimento: usa el núcleo canónico de `swebench` (Regla 15).

El comportamiento determinista se prueba en `swebench/test_scoped_repair.py`;
aquí solo se verifica que el CLI no duplique lógica y que el oráculo real
distingue bug de corrección a través del camino compartido.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / "swebench"))

import repair_search  # noqa: E402
import scoped_repair  # noqa: E402

TASK = next(
    json.loads(line)
    for line in (HERE / "test_tasks.jsonl").read_text(encoding="utf-8").splitlines()
    if line.strip()
)


def test_cli_reuses_canonical_core() -> None:
    assert repair_search.sr is scoped_repair


def test_issue_names_known_function_and_reference_passes() -> None:
    name = scoped_repair.target_name(TASK)
    reference = scoped_repair.extract_function(TASK["correct"], name)
    assert reference
    result = scoped_repair.score_candidate(TASK["buggy"], TASK, name, reference)
    assert result["ok"], result["output"][-300:]


def test_buggy_baseline_fails() -> None:
    root = scoped_repair.materialize(TASK, TASK["buggy"])
    ok, _passed, failed, _out = scoped_repair.run_tests(root, TASK["test_file"])
    assert not ok and failed > 0


def test_effective_budget_matches_mode() -> None:
    assert repair_search.effective_budget("single", 4, 3) == (1, 1)
    assert repair_search.effective_budget("retry", 4, 3) == (1, 2)
    assert repair_search.effective_budget("search", 4, 3) == (4, 3)
    try:
        repair_search.effective_budget("otro", 4, 3)
    except ValueError as exc:
        assert "modo" in str(exc)
    else:
        raise AssertionError("debió rechazar un modo desconocido")
