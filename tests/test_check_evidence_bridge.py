"""Tests del puente matriz de evidencia ↔ registro de investigación."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check_evidence_bridge.py"


def _load():
    spec = importlib.util.spec_from_file_location("check_evidence_bridge", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def _ledger(*claims: dict) -> dict:
    return {
        "schema": 1,
        "updated": "2026-12-23",
        "research_registry": "research.jsonl",
        "claims": list(claims),
    }


def _claim(**overrides) -> dict:
    base = {
        "id": "claim-1",
        "claim": "afirmación",
        "scope": "prueba",
        "source": "source.md",
        "status": "concedida",
    }
    base.update(overrides)
    return base


def _event(rid: str = "RP-1", status: str = "running") -> dict:
    return {"type": "registered", "id": rid, "status": status}


def test_running_research_can_back_non_final_claim(tmp_path):
    bridge = _load()
    source = tmp_path / "source.md"
    source.write_text("ok", encoding="utf-8")
    ledger = _ledger(_claim(research_id="RP-1"))
    assert bridge.validate_bridge(ledger, [_event()], tmp_path) == []


def test_completed_claim_requires_final_research(tmp_path):
    bridge = _load()
    source = tmp_path / "source.md"
    source.write_text("ok", encoding="utf-8")
    ledger = _ledger(_claim(status="nominal", research_id="RP-1"))
    errors = bridge.validate_bridge(ledger, [_event()], tmp_path)
    assert any("exige resultado final" in error for error in errors)


def test_unknown_research_id_fails(tmp_path):
    bridge = _load()
    ledger = _ledger(_claim(research_id="RP-404"))
    errors = bridge.validate_bridge(ledger, [_event()], tmp_path)
    assert any("no registrado" in error for error in errors)


def test_result_requires_existing_evidence(tmp_path):
    bridge = _load()
    events = [
        _event(status="confirmed"),
        {
            "type": "result",
            "id": "RP-1",
            "status": "confirmed",
            "evidence": ["missing.md"],
            "score_change": "13: 60 -> 65",
        },
    ]
    errors = bridge.validate_bridge(_ledger(), events, tmp_path)
    assert any("no existe evidencia" in error for error in errors)


def test_score_change_requires_confirmed(tmp_path):
    bridge = _load()
    evidence = tmp_path / "ev.md"
    evidence.write_text("ok", encoding="utf-8")
    events = [
        _event(status="refuted"),
        {
            "type": "result",
            "id": "RP-1",
            "status": "refuted",
            "evidence": ["ev.md"],
            "score_change": "13: 60 -> 65",
        },
    ]
    errors = bridge.validate_bridge(_ledger(), events, tmp_path)
    assert any("score_change exige estado confirmed" in error for error in errors)


def test_main_skips_without_registry(tmp_path):
    bridge = _load()
    ledger = tmp_path / "ledger.json"
    ledger.write_text(json.dumps(_ledger()), encoding="utf-8")
    assert bridge.main(["--ledger", str(ledger), "--registry", str(tmp_path / "missing.jsonl")]) == 0
