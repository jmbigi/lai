#!/usr/bin/env python3
"""Tests de la auditoría de validez S0 (sin Docker)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(HERE))

import validity_audit as va  # noqa: E402


def _result(
    *,
    resolved: bool = True,
    status: str = "evaluated",
    scored: bool = True,
    f2p_success: list[str] | None = None,
    f2p_failure: list[str] | None = None,
    p2p_success: list[str] | None = None,
    p2p_failure: list[str] | None = None,
    exit_code: int | None = 0,
) -> dict:
    return {
        "resolved": resolved,
        "status": status,
        "scored": scored,
        "resolution": "RESOLVED_FULL" if resolved else "RESOLVED_NO",
        "test_exit_code": exit_code,
        "FAIL_TO_PASS": {
            "success": f2p_success or [],
            "failure": f2p_failure or [],
        },
        "PASS_TO_PASS": {
            "success": p2p_success or [],
            "failure": p2p_failure or [],
        },
    }


def test_sample_hash_and_size_match_frozen_file() -> None:
    sample, ids = va.load_sample(va.DEFAULT_SAMPLE)
    assert len(ids) == 30
    assert va.canonical_sha256(sample["instances"]) == sample["instances_sha256"]


def test_diff_paths_and_gold_test_disjoint_on_sample() -> None:
    sample, ids = va.load_sample(va.DEFAULT_SAMPLE)
    instances = {
        row["instance_id"]: row for row in va.load_jsonl(va.DEFAULT_INSTANCES)
    }
    for iid in ids:
        instance = instances[iid]
        patch_paths = va.diff_paths(instance.get("patch") or "")
        test_paths = va.diff_paths(instance.get("test_patch") or "")
        assert patch_paths, iid
        assert test_paths, iid
        assert not set(patch_paths) & set(test_paths), iid


def test_gold_stable_requires_same_sets() -> None:
    first = _result(f2p_success=["a", "b"])
    assert va.gold_stable(first, dict(first))
    changed = _result(f2p_success=["a"], f2p_failure=["b"])
    assert not va.gold_stable(first, changed)
    assert not va.gold_stable(first, _result(resolved=False))


def test_noop_requires_zero_f2p_success_and_no_p2p_failure() -> None:
    good = _result(
        resolved=False,
        f2p_success=[],
        f2p_failure=["a"],
        p2p_success=["b"],
        p2p_failure=[],
        exit_code=1,
    )
    assert va.noop_is_valid(good)
    assert not va.noop_is_valid({**good, "resolved": True})
    assert not va.noop_is_valid({**good, "FAIL_TO_PASS": {"success": ["a"], "failure": []}})
    assert not va.noop_is_valid(
        {**good, "PASS_TO_PASS": {"success": [], "failure": ["b"]}}
    )
    assert not va.noop_is_valid({**good, "status": "infra_error", "scored": False})


def test_audit_checks_all_conditions() -> None:
    gold = _result(f2p_success=["a"], p2p_success=["b"])
    noop = _result(
        resolved=False,
        f2p_success=[],
        f2p_failure=["a"],
        p2p_success=["b"],
        p2p_failure=[],
        exit_code=1,
    )
    checks = va.audit_checks(
        gold_first=gold,
        gold_second=dict(gold),
        noop=noop,
        patch_paths=["pkg/mod.py"],
        test_paths=["tests/test_mod.py"],
        frozen=True,
    )
    assert all(checks.values()), checks

    bad = va.audit_checks(
        gold_first=gold,
        gold_second=dict(gold),
        noop=noop,
        patch_paths=["pkg/mod.py"],
        test_paths=["pkg/mod.py"],
        frozen=False,
    )
    assert not bad["sample_frozen"]
    assert not bad["patch_test_disjoint"]
    assert any(k for k, v in bad.items() if not v)


def test_load_jsonl_reads_sample() -> None:
    sample = json.loads(va.DEFAULT_SAMPLE.read_text(encoding="utf-8"))
    assert len(sample["instances"]) == 30
