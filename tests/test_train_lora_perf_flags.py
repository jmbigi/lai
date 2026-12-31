"""Tests de los flags de rendimiento de train_lora (Regla 15)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

SCRIPT = (
    Path(__file__).resolve().parent.parent
    / "experiments"
    / "especializacion"
    / "train_lora.py"
)


def _load():
    spec = importlib.util.spec_from_file_location("train_lora_perf", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_perf_flags_default_to_safe_training(monkeypatch):
    monkeypatch.setattr("sys.argv", ["train_lora.py"])
    args = _load().parse_args()
    assert args.batch_size == 1
    assert args.no_gradient_checkpointing is False


def test_perf_flags_accept_batch_and_disable_checkpointing(monkeypatch):
    monkeypatch.setattr(
        "sys.argv",
        ["train_lora.py", "--batch-size", "4", "--no-gradient-checkpointing"],
    )
    args = _load().parse_args()
    assert args.batch_size == 4
    assert args.no_gradient_checkpointing is True
