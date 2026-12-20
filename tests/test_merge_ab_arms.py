"""Tests del fusionador de brazos (Reglas 15 y 18)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "merge_ab_arms.py"


def _load():
    spec = importlib.util.spec_from_file_location("merge_ab_arms", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def _trial(task: str, arm: str, success: bool) -> dict:
    return {
        "task": task,
        "arm": arm,
        "success": success,
        "accepted": success,
        "artifact_ok": success,
        "false_positive": False,
        "timed_out": False,
        "elapsed_s": 10.0,
        "tool_calls": 2,
        "tool_errors": 0,
        "mutations": 1,
        "mutation_ok": 1 if success else 0,
    }


def _run(arm: str, successes: list[bool]) -> dict:
    return {
        "schema": "lai.agentic_ab.v1",
        "run_id": f"run-{arm}",
        "started_at": "2026-12-20T00:00:00Z",
        "tasks_file": "tasks.json",
        "tasks_sha256": "abc",
        "lai_binary": "lai",
        "lai_sha256": "def",
        "logs_dir": "logs",
        "config": {
            "only_arm": arm,
            "arms": {
                "base": {"base_url": "http://x", "model": "mb"},
                "adapted": {"base_url": "http://x", "model": "ma"},
            },
        },
        "summary": {},
        "trials": [
            _trial(f"t{index}", arm, ok) for index, ok in enumerate(successes)
        ],
    }


def test_merge_pairs_arms_and_recomputes_summary():
    m = _load()
    report = m.merge(
        _run("base", [False, True, False, False]),
        _run("adapted", [True, True, False, False]),
    )
    summary = report["summary"]
    assert summary["base"]["success"] == 1
    assert summary["adapted"]["success"] == 2
    assert summary["base_only"] == 0
    assert summary["adapted_only"] == 1
    assert summary["diff_pp"] == 25.0
    assert report["merged_from"] == ["run-base", "run-adapted"]


def test_merge_rejects_different_task_order():
    m = _load()
    adapted = _run("adapted", [True, False])
    adapted["trials"] = list(reversed(adapted["trials"]))
    with pytest.raises(SystemExit, match="mismas tareas"):
        m.merge(_run("base", [True, False]), adapted)
