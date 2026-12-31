"""Tests del fingerprint de shards del modelo base (Regla 15)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parent.parent / "experiments" / "especializacion" / "train_lora.py"


pytest.importorskip("datasets", reason="extras de entrenamiento LoRA no instalados (experiments/especializacion/requirements-train.txt); en Windows nativo correr en WSL2/Docker (Regla 30)")


def _load():
    spec = importlib.util.spec_from_file_location("train_lora", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_fingerprint_covers_all_shards_and_is_order_independent(tmp_path):
    tl = _load()
    (tmp_path / "model-00002-of-00002.safetensors").write_bytes(b"bbbb")
    (tmp_path / "model-00001-of-00002.safetensors").write_bytes(b"aaaa")
    combined, files = tl.model_fingerprint(tmp_path)
    assert len(files) == 2
    assert combined == tl.model_fingerprint(tmp_path)[0]
    (tmp_path / "model-00001-of-00002.safetensors").write_bytes(b"cccc")
    assert tl.model_fingerprint(tmp_path)[0] != combined


def test_fingerprint_fails_without_shards(tmp_path):
    tl = _load()
    with pytest.raises(SystemExit, match="no hay safetensors"):
        tl.model_fingerprint(tmp_path)
