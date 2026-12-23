"""Tests offline de la comprobación CPU de especialización."""

from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("lai_cpu_readiness", HERE / "cpu_readiness.py")
cpu_readiness = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cpu_readiness)


class CpuReadinessTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.root = Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def write(self, relative: str, content: str) -> Path:
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        return path

    def test_jsonl_accepts_prompt_completion_and_counts_rows(self):
        path = self.write(
            "data/train.jsonl",
            json.dumps({"prompt": "hola", "completion": "mundo"}) + "\n\n"
            + json.dumps({"prompt": "dos", "completion": "tres"}) + "\n",
        )

        result = cpu_readiness.check_jsonl(path)

        self.assertTrue(result["exists"])
        self.assertEqual(result["rows"], 2)
        self.assertEqual(result["problems"], [])

    def test_jsonl_rejects_missing_fields_and_empty_values(self):
        path = self.write(
            "data/bad.jsonl",
            '{"prompt": "solo"}\n{"prompt": "", "completion": "x"}\n',
        )

        result = cpu_readiness.check_jsonl(path)

        self.assertEqual(result["rows"], 0)
        self.assertEqual(len(result["problems"]), 2)

    def test_model_requires_config_weights_and_tokenizer(self):
        model_dir = self.root / "model"
        model_dir.mkdir()
        (model_dir / "config.json").write_text("{}", encoding="utf-8")
        (model_dir / "model.safetensors").write_text("", encoding="utf-8")
        (model_dir / "tokenizer.json").write_text("{}", encoding="utf-8")

        result = cpu_readiness.check_model(model_dir)

        self.assertTrue(result["exists"])
        self.assertEqual(result["problems"], [])

    def test_missing_model_is_reported_not_crashed(self):
        result = cpu_readiness.check_model(self.root / "missing")

        self.assertFalse(result["exists"])
        self.assertIn("modelo no encontrado", result["problems"])


if __name__ == "__main__":
    unittest.main()
