"""Tests del guardarraíl de autoría P1.13 (Reglas 15 y 31)."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "check_commit_trailers.py"


def _load():
    spec = importlib.util.spec_from_file_location("check_commit_trailers", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_ai_coauthor_is_rejected():
    cc = _load()
    message = "feat: x\n\nCo-authored-by: CommandCodeBot <noreply@commandcode.ai>\n"
    assert len(cc.violations(message)) == 1


def test_human_coauthor_is_allowed():
    cc = _load()
    message = "feat: x\n\nCo-authored-by: Ada Lovelace <ada@example.org>\n"
    assert cc.violations(message) == []


def test_assisted_by_is_not_a_coauthor_trailer():
    cc = _load()
    message = "feat: x\n\nAssisted-by: DeepSeek\nGenerated-by: DeepSeek\n"
    assert cc.violations(message) == []


def test_common_ai_names_are_detected():
    cc = _load()
    for value in (
        "Claude <noreply@anthropic.com>",
        "Copilot <copilot@github.com>",
        "gpt-4 <bot@openai.com>",
        "DeepSeek V4.1 <ai@example.com>",
    ):
        assert cc.is_ai_coauthor(value) is True, value


def test_cli_exit_codes(tmp_path):
    cc = _load()
    good = tmp_path / "good.txt"
    bad = tmp_path / "bad.txt"
    good.write_text("feat: x\n\nAssisted-by: X\n", encoding="utf-8")
    bad.write_text("feat: x\n\nCo-authored-by: CommandCodeBot <b@c.ai>\n", encoding="utf-8")
    assert cc.main(["--message-file", str(good)]) == 0
    assert cc.main(["--message-file", str(bad)]) == 1