"""Tests del analizador de logs de tool calling (métrica estricta vs equivalencias)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPT = HERE.parent / "scripts" / "analyze_toolcall_log.py"

spec = importlib.util.spec_from_file_location("analyze_toolcall_log", SCRIPT)
module = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(module)


def test_alias_rescues_equivalent_tools():
    log = "\n".join(
        [
            'MISS expected=bash got=run_command prompt="x"',
            'MISS expected=git_rollback got=git_undo prompt="y"',
        ]
    )
    result = module.analyze(log, 10)
    assert result["strict_hits"] == 8
    assert result["alias_hits"] == 10
    assert result["alias_rescued"] == 2


def test_real_miss_is_not_rescued():
    log = 'MISS expected=edit got=grep prompt="z"'
    result = module.analyze(log, 10)
    assert result["strict_hits"] == 9
    assert result["alias_hits"] == 9
    assert result["alias_misses"] == [("edit", "grep")]


def test_no_call_counts_against_both():
    log = 'NO-CALL expected=apply_patch prompt="w"'
    result = module.analyze(log, 10)
    assert result["no_calls"] == 1
    assert result["strict_hits"] == 9
    assert result["alias_hits"] == 9


def test_clean_log_is_full_score():
    result = module.analyze("todo verde\n", 105)
    assert result["strict_hits"] == 105
    assert result["alias_hits"] == 105
    assert result["no_calls"] == 0
