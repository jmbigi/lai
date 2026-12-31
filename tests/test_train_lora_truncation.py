"""Tests del omitido de filas truncadas en train_lora (Regla 15)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parent.parent / "experiments" / "especializacion" / "train_lora.py"


class FakeTokenizer:
    pad_token_id = 0

    def apply_chat_template(self, messages, **kwargs):  # noqa: ARG002
        text = messages[0]["content"]
        if len(messages) > 1:
            text += "\n" + messages[1]["content"]
        return text

    def __call__(self, text, **kwargs):  # noqa: ARG002
        return {"input_ids": [ord(char) % 50 for char in text]}


pytest.importorskip("datasets", reason="extras de entrenamiento LoRA no instalados (experiments/especializacion/requirements-train.txt); en Windows nativo correr en WSL2/Docker (Regla 30)")


def _load():
    spec = importlib.util.spec_from_file_location("train_lora", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_long_row_is_skipped_not_fatal():
    tl = _load()
    records = [
        {"prompt": "x" * 300, "completion": "corta"},
        {"prompt": "corta", "completion": "ok"},
    ]
    dataset = tl.TokenizedDataset(records, FakeTokenizer(), max_seq_len=64)
    assert len(dataset) == 1
    assert dataset.skipped_truncated == 1


def test_normal_rows_are_kept():
    tl = _load()
    records = [{"prompt": "p", "completion": "c"}, {"prompt": "q", "completion": "d"}]
    dataset = tl.TokenizedDataset(records, FakeTokenizer(), max_seq_len=256)
    assert len(dataset) == 2
    assert dataset.skipped_truncated == 0
