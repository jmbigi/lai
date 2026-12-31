"""Test del flag --resume-adapter (Regla 15)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

pytest.importorskip("datasets", reason="extras de entrenamiento LoRA no instalados (experiments/especializacion/requirements-train.txt); en Windows nativo correr en WSL2/Docker (Regla 30)")


def test_parser_accepts_resume_adapter(monkeypatch):
    script = (
        Path(__file__).resolve().parent.parent
        / "experiments" / "especializacion" / "train_lora.py"
    )
    spec = importlib.util.spec_from_file_location("train_lora_resume", script)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    monkeypatch.setattr(
        "sys.argv",
        ["train_lora.py", "--resume-adapter", "/tmp/x", "--out", "/tmp/out"],
    )
    args = module.parse_args()
    assert args.resume_adapter == "/tmp/x"
