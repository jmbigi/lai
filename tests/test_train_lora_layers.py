"""Tests de la ablación de capas LoRA en train_lora (Regla 15/30)."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import pytest

SCRIPT = (
    Path(__file__).resolve().parent.parent
    / "experiments"
    / "especializacion"
    / "train_lora.py"
)


pytest.importorskip("datasets", reason="extras de entrenamiento LoRA no instalados (experiments/especializacion/requirements-train.txt); en Windows nativo correr en WSL2/Docker (Regla 30)")


def _load():
    spec = importlib.util.spec_from_file_location("train_lora", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_range_spec_covers_inclusive_bounds():
    tl = _load()
    assert tl.parse_layers("16-23") == list(range(16, 24))


def test_list_spec_is_sorted_and_deduplicated():
    tl = _load()
    assert tl.parse_layers("16,12,14,12") == [12, 14, 16]


def test_empty_spec_means_all_layers():
    tl = _load()
    assert tl.parse_layers("") is None
    assert tl.parse_layers("   ") is None


def test_lora_config_accepts_layer_selection():
    """PEFT debe aceptar los knobs que el servicio le pasa (sin GPU)."""
    tl = _load()
    from peft import LoraConfig, TaskType

    layers = tl.parse_layers("16-23")
    cfg = LoraConfig(
        task_type=TaskType.CAUSAL_LM,
        r=8,
        lora_alpha=16,
        target_modules=["q_proj", "k_proj"],
        layers_to_transform=layers,
        layers_pattern="layers",
    )
    assert cfg.layers_to_transform == list(range(16, 24))
    assert cfg.layers_pattern == "layers"


def test_invalid_specs_fail_closed():
    tl = _load()
    with pytest.raises(SystemExit):
        tl.parse_layers("23-16")
    with pytest.raises(SystemExit):
        tl.parse_layers("capa")
    with pytest.raises(SystemExit):
        tl.parse_layers("8,")


def test_eval_batch_size_default_is_one(monkeypatch):
    tl = _load()
    monkeypatch.setattr(sys, "argv", ["train_lora.py"])
    assert tl.parse_args().eval_batch_size == 1


def test_eval_batch_size_can_be_set(monkeypatch):
    tl = _load()
    monkeypatch.setattr(sys, "argv", ["train_lora.py", "--eval-batch-size", "2"])
    assert tl.parse_args().eval_batch_size == 2
