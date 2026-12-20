"""Tests de las suites multilingües del routing benchmark (Reglas 15/18)."""

from __future__ import annotations

import collections
import importlib.util
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / "scripts" / "routing_benchmark.py"


def load_module():
    spec = importlib.util.spec_from_file_location("routing_benchmark", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


rb = load_module()


class TestMultilingualClassification:
    def test_30_unique_messages_balanced_labels_six_languages(self):
        data = rb.MULTILINGUAL_CLASSIFICATION
        assert len(data) == 30
        assert len({text for text, _ in data}) == 30
        labels = collections.Counter(expected for _, expected in data)
        assert labels == {"facturacion": 10, "soporte": 10, "ventas": 10}
        # 6 bloques de 5 mensajes (ES/EN/PT/FR/DE/ZH)
        for start in range(0, 30, 5):
            assert len(data[start : start + 5]) == 5
        # Scripts no latinos presentes (chino) y acentos europeos.
        assert any(any("\u4e00" <= ch <= "\u9fff" for ch in text) for text, _ in data)
        assert any("é" in text or "ñ" in text for text, _ in data)

    def test_normalize_and_prompt_multilingual_classification(self):
        for _, expected in rb.MULTILINGUAL_CLASSIFICATION:
            assert rb.normalize(expected, "classification_multilingual") == expected
            assert rb.normalize(f" {expected}. ", "classification_multilingual") == expected
        prompt = rb.build_prompt(
            "classification_multilingual", "I was charged twice on my invoice"
        )
        assert "facturacion, soporte o ventas" in prompt
        assert "I was charged twice" in prompt


class TestMultilingualExtraction:
    def test_30_unique_codes_expected_match_normalize(self):
        data = rb.MULTILINGUAL_EXTRACTION
        assert len(data) == 30
        codes = [expected for _, expected in data]
        assert len(set(codes)) == 30
        assert all(code.startswith("P-9") and code[2:].isdigit() for code in codes)
        for text, expected in data:
            assert expected in text
            assert rb.normalize(expected, "extraction_multilingual") == expected
        prompt = rb.build_prompt(
            "extraction_multilingual", "客户李娜，订单 P-9126，加急"
        )
        assert "Extrae el codigo de pedido" in prompt
        assert "P-9126" in prompt

    def test_old_suites_unchanged_lengths(self):
        assert len(rb.CLASSIFICATION) == 30
        assert len(rb.CODE_REVIEW) == 30
        assert len(rb.EXTRACTION) == 30
        assert len(rb.EXTRACTION_H3) == 30
        assert len(rb.EXTRACTION_H4) == 30


class TestOllamaPayload:
    def test_thinking_disabled_for_reasoning_models(self):
        payload = rb.ollama_generate_payload("qwen3:1.7b", "hola")
        assert payload["think"] is False
        assert payload["stream"] is False
        assert payload["model"] == "qwen3:1.7b"
        assert payload["prompt"] == "hola"
        assert payload["options"] == {
            "temperature": 0,
            "seed": 42,
            "num_predict": 24,
        }
