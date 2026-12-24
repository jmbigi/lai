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


def test_related_context_uses_same_repo_without_target_or_tests(tmp_path):
    pkg = tmp_path / "pkg"
    pkg.mkdir()
    (pkg / "core.py").write_text("def alpha():\n    return 1\n", encoding="utf-8")
    (pkg / "helper.py").write_text("def alpha_helper():\n    return 2\n", encoding="utf-8")
    tests = tmp_path / "tests"
    tests.mkdir()
    (tests / "test_alpha.py").write_text("def test_alpha():\n    assert True\n", encoding="utf-8")
    related = ar.related_context(tmp_path, ["alpha"], "pkg/core.py")
    assert any("helper.py" in item for item in related)
    assert not any("test_alpha.py" in item or "core.py" in item for item in related)


def test_is_meaningful_edit_rejects_cosmetic_changes():
    """Solo espacios/lineas en blanco no arregla un bug (Dev6, 2026-12-24)."""
    assert not ar.is_meaningful_edit("        bins : int", "        bins : int\n")
    assert not ar.is_meaningful_edit("a   b", "a b")
    assert not ar.is_meaningful_edit("x", "")


def test_is_meaningful_edit_accepts_real_change():
    assert ar.is_meaningful_edit("x = 1", "x = 2")
    assert ar.is_meaningful_edit(
        "hist_kwargs = dict(density=density)", "hist_kwargs['density'] = density"
    )
