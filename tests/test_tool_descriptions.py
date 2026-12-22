"""Las descripciones del catálogo deben distinguir herramientas confundibles.

Medido 2026-12-21: `git_status`/`git_add`/`git_commit`/`git_diff` tenían
descripciones de dos palabras ("Git add") y el modelo elegía la equivocada en
5/14 casos. Este test falla si alguien las vuelve a dejar genéricas.
"""

from __future__ import annotations

import re
from pathlib import Path

TOOLS_RS = Path(__file__).resolve().parent.parent / "lai_rust" / "src" / "tools.rs"


def _descriptions() -> dict[str, str]:
    text = TOOLS_RS.read_text(encoding="utf-8")
    return {
        name: desc
        for name, desc in re.findall(
            r'name:\s*"([a-z_]+)"\.into\(\),\s*\n\s*description:\s*"(.*?)"\.into\(\)',
            text,
            re.S,
        )
    }


def test_git_tool_descriptions_are_not_two_words():
    descriptions = _descriptions()
    for name in ("git_add", "git_commit", "git_status", "git_diff"):
        desc = descriptions[name]
        assert len(desc.split()) >= 12, f"{name} demasiado corta: {desc!r}"


def test_git_add_and_commit_are_distinguishable():
    descriptions = _descriptions()
    add = descriptions["git_add"].lower()
    commit = descriptions["git_commit"].lower()
    assert "stage" in add and "next commit" in add, add
    assert "staged" in commit and "git_add" in commit, commit
    assert add != commit


def test_edit_tools_say_they_perform_the_change():
    descriptions = _descriptions()
    for name in ("edit", "replace_lines"):
        assert "do not stop at reading" in descriptions[name].lower(), name
