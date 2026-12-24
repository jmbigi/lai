"""Tests de los arreglos deterministas de Agentless (Reglas 15/22)."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import agentless_repair as ar  # noqa: E402


def test_explicit_target_line_only_matches_target_file():
    problem = (
        "At django/db/models/sql/query.py in 745 line there is snippet:\n"
        "File D:\\Anaconda3\\envs\\django\\lib\\site-packages\\django\\db\\models\\query.py"
    )
    assert ar.explicit_target_line(problem, "django/db/models/sql/query.py") == 745
    assert ar.explicit_target_line(problem, "django/db/models/query.py") is None


def test_reindent_dedented_block():
    original = ["class A:", "    def f(self):", "        x = 1"]
    repaired = ar.reindent_dedented_block(original, 3, 3, "x = 2")
    assert repaired == "        x = 2"


def test_reindent_overindented_block():
    original = ["def f():", "    x = 1"]
    repaired = ar.reindent_dedented_block(original, 2, 2, "        x = 2")
    assert repaired == "    x = 2"


def test_reindent_keeps_already_aligned_block():
    original = ["def f():", "    x = 1"]
    assert ar.reindent_dedented_block(original, 2, 2, "    x = 2") is None
