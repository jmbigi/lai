#!/usr/bin/env python3
"""Tests deterministas de scripts/check_regla37.py (Regla 15/38)."""
from __future__ import annotations

import json
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import check_regla37 as C  # noqa: E402


def _write_json(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")


def _make_c_fixture(root: Path, integrated: bool) -> Path:
    exp = root / "experiments" / "regla37"
    _write_json(
        exp / "routing_profile.json",
        {
            "schema": "regla37_routing_profile_v1",
            "status": "accepted_for_model_only",
            "accepted": {"model": "qwen2.5-coder:1.5b", "run_id": "H2_test"},
        },
    )
    _write_json(
        exp / "runs" / "F4_real_use.json",
        {
            "schema": "regla37_f4_real_use_v1",
            "summary": {"n": 3, "strict_successes": 3, "semantic_successes": 3},
            "rollback": {"tested": True},
        },
    )
    ledger = {
        "event": "real_use",
        "summary": {
            "n": 3,
            "strict_successes": 3,
            "semantic_successes": 3,
            "human_reviewed": True,
        },
        "model": "qwen2.5-coder:1.5b",
        "evidence": "experiments/regla37/runs/F4_real_use.json",
    }
    rollback = {"event": "rollback_test", "tested": True}
    (exp / "ledger.jsonl").write_text(
        json.dumps(ledger, ensure_ascii=False) + "\n" + json.dumps(rollback, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    profiles = [{"id": "regla37-qwen15-harness-v1"}] if integrated else [{"id": "other"}]
    _write_json(root / "lai_models.json", {"profiles": profiles})
    return exp


def test_process_c_reads_real_use_from_summary_and_integrated() -> None:
    with tempfile.TemporaryDirectory() as td:
        root = Path(td)
        exp = _make_c_fixture(root, integrated=True)
        p = C._process_c(root, exp, 30, None)
        assert p["status"] == "CUMPLE", p
        notes = " ".join(p["notes"])
        assert "n=3" in notes, notes
        assert "rollback probado: True" in notes, notes


def test_process_c_partial_without_router_integration() -> None:
    with tempfile.TemporaryDirectory() as td:
        root = Path(td)
        exp = _make_c_fixture(root, integrated=False)
        p = C._process_c(root, exp, 30, None)
        assert p["status"] == "PARCIAL", p
        assert any("n=3" in n for n in p["notes"]), p["notes"]


def test_fail_before_pass_after_usage_parsing_regla38() -> None:
    """Antes (codigo bug): event.get('n') no veia summary -> n_use=0; ahora ve 3."""
    event = {"event": "real_use", "summary": {"n": 3, "strict_successes": 3}}
    old_bug_value = int(event.get("n") or 0)
    assert old_bug_value == 0
    assert int(C._process_c.__globals__["_use_field"](event, "n") or 0) == 3


def test_process_a_blocked_env_and_b_cumple_on_real_repo() -> None:
    result = C.evaluate(REPO_ROOT)
    a = result["processes"]["a_servicio_kpis"]
    b = result["processes"]["b_evaluacion_real"]
    assert a["status"] == "BLOQUEADO", a
    assert b["status"] == "CUMPLE", b
    assert result["processes_ok"] < 5


def test_process_e_requires_test_and_integration() -> None:
    with tempfile.TemporaryDirectory() as td:
        root = Path(td)
        (root / "scripts").mkdir(parents=True)
        (root / "scripts" / "check_regla37.py").write_text("# x\n", encoding="utf-8")
        (root / "scripts" / "progress_review.py").write_text("# no integration\n", encoding="utf-8")
        exp = root / "experiments" / "regla37"
        exp.mkdir(parents=True)
        p0 = C._process_e(root, exp, 30, None)
        assert p0["status"] == "SIN_EVIDENCIA", p0
        (root / "scripts" / "test_check_regla37.py").write_text("# tests\n", encoding="utf-8")
        p1 = C._process_e(root, exp, 30, None)
        assert p1["status"] == "PARCIAL", p1
        (root / "scripts" / "progress_review.py").write_text("check_regla37\n", encoding="utf-8")
        (root / "DOCS").mkdir()
        (root / "DOCS" / "PLAN_REGLA37_test.md").write_text("# test\n", encoding="utf-8")
        p2 = C._process_e(root, exp, 30, None)
        assert p2["status"] == "CUMPLE", p2


def test_main_missing_root_returns_sin_evidencia_rc2() -> None:
    with tempfile.TemporaryDirectory() as td:
        rc = C.main(["--root", td, "--json"])
        assert rc == 2, rc
        rc2 = C.main(["--root", td, "--require-cumple"])
        assert rc2 == 2, rc2


def _run() -> int:
    failures = []
    for name, fn in sorted(globals().items()):
        if name.startswith("test_") and callable(fn):
            try:
                fn()
                print(f"PASS {name}")
            except Exception as exc:  # noqa: BLE001
                failures.append((name, exc))
                print(f"FAIL {name}: {type(exc).__name__}: {exc}")
    print(f"{len([k for k in globals() if k.startswith('test_')]) - len(failures)} passed, {len(failures)} failed")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(_run())
