"""Tests de minería de conocimiento integrada en el servicio (Reglas 15, 31)."""

from __future__ import annotations

import importlib.util
import json
import sys

import pytest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "research_miner.py"


def _load():
    spec = importlib.util.spec_from_file_location("research_miner", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_lessons_are_mined_from_real_sources():
    rm = _load()
    lessons = rm.mine_lessons()
    assert len(lessons) > 100
    assert all("id" in lesson for lesson in lessons)
    assert any(lesson["id"] == "L-2026-149" for lesson in lessons)


def test_hypotheses_have_single_variable_and_falsation():
    rm = _load()
    for key, spec in rm.RECIPES.items():
        assert key
        assert spec["variable"] and spec["prediction"] and spec["falsation"]
        assert isinstance(spec["knob"], dict) and spec["knob"]


def test_layer_and_module_wave_is_pre_registered():
    rm = _load()
    wave = rm.wave_recipes(3)
    assert "upper_layers_w3" in wave
    assert "attn_only_w3" in wave
    # Una variable por hipótesis: solo el eje de capas o el de módulos.
    assert wave["upper_layers_w3"]["knob"] == {"layers_to_transform": "12-23"}
    assert wave["attn_only_w3"]["knob"] == {
        "target_modules": "q_proj,k_proj,v_proj,o_proj"
    }
    for hypothesis in wave.values():
        assert len(hypothesis["knob"]) == 1


def test_open_questions_exclude_recorded_ones(tmp_path):
    rm = _load()
    first = rm.next_hypothesis(tmp_path)
    assert first is not None
    rm.record_result(tmp_path, {"hypothesis_id": first["hypothesis_id"], "outcome": "a_favor"})
    second = rm.next_hypothesis(tmp_path)
    assert second is not None
    assert second["hypothesis_id"] != first["hypothesis_id"]


def test_pre_register_writes_hypothesis_file(tmp_path):
    rm = _load()
    hypothesis = rm.next_hypothesis(tmp_path)
    info = rm.pre_register(tmp_path, hypothesis, cycle=1)
    path = Path(info["path"])
    assert path.exists()
    body = path.read_text(encoding="utf-8")
    assert hypothesis["variable"] in body
    assert hypothesis["falsation"] in body
    assert "L1/L2 no se usan" in body


def test_ledger_summary_counts_outcomes(tmp_path):
    rm = _load()
    rm.record_result(tmp_path, {"hypothesis_id": "a", "outcome": "a_favor"})
    rm.record_result(tmp_path, {"hypothesis_id": "b", "outcome": "en_contra"})
    summary = rm.ledger_summary(tmp_path)
    assert summary["entries"] == 2
    assert summary["by_outcome"] == {"a_favor": 1, "en_contra": 1}


def test_pre_register_is_idempotent_for_pending_hypothesis(tmp_path):
    rm = _load()
    hypothesis = rm.next_hypothesis(tmp_path)
    assert hypothesis is not None

    first = rm.pre_register(tmp_path, hypothesis, cycle=1)
    path = Path(first["path"])
    body1 = path.read_text(encoding="utf-8")

    second = rm.pre_register(tmp_path, hypothesis, cycle=2)
    body2 = path.read_text(encoding="utf-8")

    assert second["sha256"] == first["sha256"]
    assert second.get("already_preregistered") is True
    assert body1 == body2
    assert "Ciclo del servicio: 1" in body1

def test_guard_builder_detects_leakage(tmp_path):
    import importlib.util

    builder_path = Path(__file__).resolve().parent.parent / "scripts" / "build_service_guard.py"
    spec = importlib.util.spec_from_file_location("build_service_guard", builder_path)
    builder = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = builder
    spec.loader.exec_module(builder)
    data = tmp_path / "data.jsonl"
    data.write_text(json.dumps({"prompt": "Usuario: tarea filtrada"}) + "\n", encoding="utf-8")
    tasks = [{"id": "g1", "task": "tarea filtrada"}]
    with pytest.raises(SystemExit, match="fuga"):
        builder.assert_no_leakage(tasks, [data])
    builder.assert_no_leakage([{"id": "g2", "task": "otra tarea"}], [data])
