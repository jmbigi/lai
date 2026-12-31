import importlib.util
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent


def load_module():
    path = ROOT / "scripts" / "research_program.py"
    spec = importlib.util.spec_from_file_location("research_program", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def record(**overrides):
    base = {
        "type": "registered",
        "id": "RP-2026-001",
        "created_at": "2026-12-23T00:00:00+00:00",
        "category": 13,
        "title": "Currículo IA",
        "question": "¿Mejora el cierre?",
        "hypothesis": "El adaptador mejora",
        "prediction": "+10 pp",
        "falsation": "<= 0 pp",
        "metric": "pass@1",
        "n": 96,
        "experiment": "exp",
        "preregistration": "prereg.md",
        "status": "preregistered",
    }
    base.update(overrides)
    return base


def test_fold_events_rejects_result_before_register():
    rp = load_module()
    with pytest.raises(ValueError, match="no registrado"):
        rp.fold_events([{"type": "result", "id": "RP-2026-001"}])


def test_validate_accepts_complete_record(tmp_path):
    rp = load_module()
    (tmp_path / "exp").mkdir()
    (tmp_path / "prereg.md").write_text("pre", encoding="utf-8")
    assert rp.validate_events([record()], root=tmp_path) == []


def test_validate_rejects_result_without_evidence(tmp_path):
    rp = load_module()
    (tmp_path / "exp").mkdir()
    (tmp_path / "prereg.md").write_text("pre", encoding="utf-8")
    events = [
        record(),
        {
            "type": "result",
            "id": "RP-2026-001",
            "measured_at": "2026-12-23T01:00:00+00:00",
            "status": "confirmed",
            "result": "mejoró",
            "evidence": [],
        },
    ]
    errors = rp.validate_events(events, root=tmp_path)
    assert any("sin evidencia" in e for e in errors)


def test_validate_rejects_score_change_without_confirmation(tmp_path):
    rp = load_module()
    (tmp_path / "exp").mkdir()
    (tmp_path / "prereg.md").write_text("pre", encoding="utf-8")
    (tmp_path / "med.md").write_text("med", encoding="utf-8")
    events = [
        record(),
        {
            "type": "result",
            "id": "RP-2026-001",
            "measured_at": "2026-12-23T01:00:00+00:00",
            "status": "refuted",
            "result": "no mejoró",
            "evidence": ["med.md"],
            "score_change": "13: 60 -> 65",
        },
    ]
    errors = rp.validate_events(events, root=tmp_path)
    assert any("exige estado confirmed" in e for e in errors)


def test_next_id_increments():
    rp = load_module()
    events = [record(id="RP-2026-001"), record(id="RP-2026-003")]
    assert rp.next_id(events, year=2026) == "RP-2026-004"


def test_build_fronts_prioritizes_lowest_score():
    rp = load_module()
    rows = [
        {"n": 13, "name": "Especialización", "score": 60, "evidence": "e", "reason": "límite", "next": "n"},
        {"n": 14, "name": "SWE", "score": 45, "evidence": "e", "reason": "bloqueo", "next": "n"},
        {"n": 20, "name": "Salud", "score": 89, "evidence": "e", "reason": "ok", "next": "n"},
    ]
    fronts = rp.build_fronts(rows, [], limit=5)
    assert fronts[0]["category"] == 14
    assert all(f["score"] < 80 for f in fronts)


def test_build_fronts_marks_open_registry_record():
    rp = load_module()
    rows = [
        {"n": 13, "name": "Especialización", "score": 60, "evidence": "e", "reason": "límite", "next": "n"},
    ]
    records = {
        "RP-2026-001": {
            "id": "RP-2026-001",
            "category": 13,
            "status": "running",
        }
    }
    fronts = rp.build_fronts(rows, [], records=records, limit=5)
    assert fronts[0]["covered_by"] == "RP-2026-001"


def test_cli_result_writes_confirmed_event(tmp_path):
    rp = load_module()
    exp = tmp_path / "exp"
    exp.mkdir()
    prereg = tmp_path / "prereg.md"
    prereg.write_text("pre", encoding="utf-8")
    med = tmp_path / "med.md"
    med.write_text("med", encoding="utf-8")
    registry = tmp_path / "registry.jsonl"
    registry.write_text(
        json.dumps(
            record(
                experiment=str(exp),
                preregistration=str(prereg),
                status="running",
            ),
            ensure_ascii=False,
        )
        + "\n",
        encoding="utf-8",
    )
    code = rp.main(
        [
            "--registry",
            str(registry),
            "--result",
            "--id",
            "RP-2026-001",
            "--result-status",
            "confirmed",
            "--result-text",
            "ok",
            "--evidence",
            str(med),
            "--score-change",
            "13: 60 -> 65",
        ]
    )
    assert code == 0
    events = [json.loads(line) for line in registry.read_text(encoding="utf-8").splitlines()]
    assert events[-1]["type"] == "result"
    assert events[-1]["status"] == "confirmed"
    assert events[-1]["score_change"] == "13: 60 -> 65"
