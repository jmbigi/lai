"""Tests del estado vivo generado (Reglas 15, 22 y 30)."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "render_live_status.py"


def _load():
    spec = importlib.util.spec_from_file_location("render_live_status", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def _state() -> dict:
    return {
        "updated_at": "2026-12-23T00:00:00+00:00",
        "phase": "stopped",
        "mode": "train",
        "cycle": 30,
        "accepted": 2,
        "rejected": 19,
        "stagnant_cycles": 3,
        "wait_reason": None,
        "best": {"cycle": 9, "guard": {"id": 15}},
        "last_error": "error",
    }


def _kpis() -> dict:
    return {
        "generated_at": "2026-12-23T00:00:00+00:00",
        "cycles": 21,
        "accepted": 2,
        "rejected": 19,
        "acceptance_rate": 0.095,
        "errors": 7,
        "errors_24h": 4,
        "dataset_rows": 1603,
        "pending_hypotheses": 0,
        "last_accepted_cycle": 9,
    }


def test_render_and_replace_roundtrip(tmp_path):
    mod = _load()
    block = mod.render_block(_state(), _kpis())
    assert '"id": 15' in block
    assert "acceptance_rate" in block
    assert "errors_24h" in block
    assert "pending_hypotheses" in block
    doc = tmp_path / "status.md"
    doc.write_text(f"# Estado\n\n{mod.BEGIN}\n{mod.END}\n", encoding="utf-8")
    text = doc.read_text(encoding="utf-8")
    doc.write_text(mod.replace_block(text, block), encoding="utf-8")
    assert mod.extract_block(doc.read_text(encoding="utf-8")) == block


def test_check_skips_without_runtime_files(tmp_path):
    mod = _load()
    missing_state = tmp_path / "missing-state.json"
    missing_kpis = tmp_path / "missing-kpis.json"
    doc = tmp_path / "status.md"
    doc.write_text(f"{mod.BEGIN}\n{mod.END}\n", encoding="utf-8")
    assert mod.main([
        "--state", str(missing_state),
        "--kpis", str(missing_kpis),
        "--doc", str(doc),
        "--check",
    ]) == 0


def test_main_detects_drift(tmp_path):
    mod = _load()
    state = tmp_path / "state.json"
    kpis = tmp_path / "kpis.json"
    doc = tmp_path / "status.md"
    state.write_text(json.dumps(_state()), encoding="utf-8")
    kpis.write_text(json.dumps(_kpis()), encoding="utf-8")
    doc.write_text(f"{mod.BEGIN}\n{mod.END}\n", encoding="utf-8")
    assert mod.main(["--state", str(state), "--kpis", str(kpis), "--doc", str(doc), "--write"]) == 0
    assert mod.main(["--state", str(state), "--kpis", str(kpis), "--doc", str(doc), "--check"]) == 0
    changed = _state()
    changed["cycle"] = 31
    state.write_text(json.dumps(changed), encoding="utf-8")
    assert mod.main(["--state", str(state), "--kpis", str(kpis), "--doc", str(doc), "--check"]) == 1
