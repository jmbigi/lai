"""Tests del servicio de especialización (Regla 30, Reglas 15 y 18)."""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "training_service.py"


def _load():
    spec = importlib.util.spec_from_file_location("training_service", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_decide_accepts_strict_improvement_without_regression():
    ts = _load()
    accepted, _ = ts.decide({"id": 10, "style": 8, "ood": 4, "family": 9}, {"id": 11, "style": 8, "ood": 4, "family": 9})
    assert accepted is True
    accepted, _ = ts.decide({"id": 10, "style": 8, "ood": 4, "family": 9}, {"id": 10, "style": 9, "ood": 5, "family": 9})
    assert accepted is True


def test_decide_rejects_ties_and_regressions():
    ts = _load()
    best = {"id": 10, "style": 8, "ood": 5, "family": 9, "family_b": 5}
    for cand in (
        {"id": 10, "style": 8, "ood": 5, "family": 9},
        {"id": 9, "style": 9, "ood": 5},
        {"id": 12, "style": 7, "ood": 5},
        {"id": 12, "style": 9, "ood": 4},
    ):
        accepted, reason = ts.decide(best, cand)
        assert accepted is False
        assert "rechazado" in reason


def test_decide_accepts_only_without_ood_regression():
    ts = _load()
    best = {"id": 10, "style": 8, "ood": 5, "family": 9}
    assert ts.decide(best, {"id": 11, "style": 8, "ood": 5, "family": 9})[0] is True
    assert ts.decide(best, {"id": 11, "style": 9, "ood": 6, "family": 10})[0] is True


def test_policy_v2_rejects_small_noise_and_accepts_evidence():
    ts = _load()
    best = {"id": 9, "style": 0, "ood": 0, "family": 3, "family_b": 2}
    noise = {"id": 11, "style": 0, "ood": 0, "family": 8, "family_b": 2}  # +2 id, +5 family
    assert ts.decide(best, noise, {"id": 0.77, "family": 0.125}, "v2")[0] is False
    assert ts.decide(best, noise, {"id": 0.77, "family": 0.04}, "v2")[0] is True
    margin = {"id": 15, "style": 0, "ood": 0, "family": 3, "family_b": 2}  # +6 id
    assert ts.decide(best, margin, {"id": 0.9, "family": 0.2}, "v2")[0] is True
    regression = {"id": 11, "style": 0, "ood": 0, "family": 2, "family_b": 2}
    assert ts.decide(best, regression, {"id": 0.01, "family": 0.01}, "v2")[0] is False


def test_dedup_key_is_stable_and_separates_fields():
    ts = _load()
    row = {"prompt": "a", "completion": "b"}
    assert ts.dedup_key(row) == ts.dedup_key(dict(row))
    assert ts.dedup_key(row) != ts.dedup_key({"prompt": "ab", "completion": ""})


def test_atomic_write_json_roundtrip(tmp_path):
    ts = _load()
    path = tmp_path / "state.json"
    ts.atomic_write_json(path, {"a": 1})
    assert json.loads(path.read_text(encoding="utf-8")) == {"a": 1}
    assert not path.with_suffix(".json.tmp").exists()


def test_guard_is_frozen_disjoint_and_valid():
    manifest = json.loads((ROOT / "experiments" / "especializacion" / "service"
                           / "guard_manifest.json").read_text(encoding="utf-8"))
    assert manifest["n_id"] == 32 and manifest["n_style"] == 32
    sys.path.insert(0, str(ROOT / "scripts"))
    from agentic_family_bank import CANARY, CANARY2, FLYWHEEL

    fly = {item[0] for item in FLYWHEEL}
    tests = {item[0] for item in CANARY} | {item[0] for item in CANARY2}
    guard = set(manifest["families"])
    assert guard <= fly
    assert not (guard & tests)


def test_ensure_dataset_dedups_and_keeps_sources(tmp_path, monkeypatch):
    ts = _load()
    a = tmp_path / "a.jsonl"
    b = tmp_path / "b.jsonl"
    row = {"prompt": "p", "completion": "c"}
    a.write_text(json.dumps(row) + "\n", encoding="utf-8")
    b.write_text(json.dumps(row) + "\n" + json.dumps({"prompt": "q", "completion": "d"}) + "\n",
                 encoding="utf-8")
    monkeypatch.setattr(ts, "DATASET", tmp_path / "dataset.jsonl")
    monkeypatch.setattr(ts, "INITIAL_DATA", [a, b])
    monkeypatch.setattr(ts, "RECOVERY_DATA", tmp_path / "missing.jsonl")
    rows = ts.ensure_dataset()
    assert rows == 2
    again = ts.ensure_dataset()
    assert again == 2


def test_ensure_dataset_merges_existing_recovery_incrementally(tmp_path, monkeypatch):
    ts = _load()
    dataset = tmp_path / "dataset.jsonl"
    initial = tmp_path / "initial.jsonl"
    recovery = tmp_path / "recovery_v11.jsonl"
    existing = {"prompt": "p", "completion": "c"}
    duplicate_recovery = {"prompt": "p", "completion": "c"}
    new_recovery = {"prompt": "r", "completion": "e"}

    dataset.write_text(json.dumps(existing) + "\n", encoding="utf-8")
    initial.write_text("", encoding="utf-8")
    recovery.write_text(
        json.dumps(duplicate_recovery) + "\n" + json.dumps(new_recovery) + "\n",
        encoding="utf-8",
    )

    monkeypatch.setattr(ts, "DATASET", dataset)
    monkeypatch.setattr(ts, "INITIAL_DATA", [initial])
    monkeypatch.setattr(ts, "RECOVERY_DATA", recovery)

    rows = ts.ensure_dataset()
    assert rows == 2
    stored = [json.loads(line) for line in dataset.read_text(encoding="utf-8").splitlines()]
    assert stored == [existing, new_recovery]

    again = ts.ensure_dataset()
    assert again == 2
    stored_again = [json.loads(line) for line in dataset.read_text(encoding="utf-8").splitlines()]
    assert stored_again == stored


def test_knowledge_pack_combines_plan_and_local_mining(tmp_path):
    ts = _load()
    pack = ts.knowledge_pack(
        tmp_path,
        "fallo de entrenamiento LoRA",
        {"phase": "train", "cycle": 3, "diagnosis": "oom"},
    )
    assert pack["plan"]["steps"]
    assert len(pack["plan"]["steps"]) >= 4
    assert pack["mining"]["open_questions"]
    assert isinstance(pack["mining"]["lessons_found"], int)
    assert isinstance(pack["mining"]["recent_measurements"], list)
    assert pack["mining"]["ledger"]["entries"] == 0
    assert pack["context"]["cycle"] == 3

def test_timeout_rate_guard_rejects_contaminated_eval():
    ts = _load()
    clean = {"base": {"n": 32, "timeouts": 1}, "adapted": {"n": 32, "timeouts": 2}}
    assert ts.check_timeout_rate(clean) is None
    dirty = {"base": {"n": 32, "timeouts": 12}, "adapted": {"n": 32, "timeouts": 0}}
    assert "base" in ts.check_timeout_rate(dirty)


def test_calibration_appends_jsonl(tmp_path):
    ts = _load()
    import json

    original = ts.SERVICE_DIR
    ts.SERVICE_DIR = tmp_path
    try:
        ts.append_calibration({"cycle": 1, "accepted": True})
        ts.append_calibration({"cycle": 2, "accepted": False})
    finally:
        ts.SERVICE_DIR = original
    rows = [json.loads(line) for line in (tmp_path / "calibration.jsonl").read_text().splitlines()]
    assert [row["cycle"] for row in rows] == [1, 2]


def test_should_use_4bit_threshold():
    ts = _load()
    assert ts.should_use_4bit(2000) is True
    assert ts.should_use_4bit(6000) is False
    assert ts.should_use_4bit(None) is False


def test_policy_v3_requires_two_guard_banks():
    ts = _load()
    best = {"id": 9, "style": 0, "ood": 0, "family": 3, "family_b": 2}
    single = {"id": 15, "style": 0, "ood": 0, "family": 3, "family_b": 2}  # +6 solo id
    assert ts.decide(best, single, {"id": 0.9}, "v3")[0] is False
    two = {"id": 15, "style": 0, "ood": 0, "family": 3, "family_b": 8}  # +6 id y +6 family_b
    assert ts.decide(best, two, {"id": 0.9, "family_b": 0.9}, "v3")[0] is True
    significant = {"id": 11, "style": 0, "ood": 0, "family": 8, "family_b": 9}
    assert ts.decide(best, significant, {"id": 0.04, "family": 0.04}, "v3")[0] is True


def test_promote_copies_adapter_config_for_resume(tmp_path, monkeypatch):
    ts = _load()
    adapter_dir = tmp_path / "candidate"
    adapter_dir.mkdir()
    (adapter_dir / "adapter_model.safetensors").write_bytes(b"weights")
    (adapter_dir / "adapter_config.json").write_text("{}", encoding="utf-8")
    gguf = tmp_path / "adapter.gguf"
    gguf.write_bytes(b"gguf")
    monkeypatch.setattr(ts, "BEST_DIR", tmp_path / "best")
    record = ts.promote(adapter_dir, gguf, {"id": 1, "style": 0, "ood": 0,
                                             "family": 2, "family_b": 3}, 1, 10)
    assert (Path(record["adapter_dir"]) / "adapter_config.json").exists()
