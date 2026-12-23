"""Tests offline de swebench/locate_hint.py (sin Docker ni red)."""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("lai_swebench_locate_hint", HERE / "locate_hint.py")
locate_hint = importlib.util.module_from_spec(spec)
spec.loader.exec_module(locate_hint)

# `agentless_repair` importa `locate_hint` por nombre; se reutiliza el módulo
# ya cargado para que el test no dependa del directorio de trabajo.
sys.modules.setdefault("locate_hint", locate_hint)
repair_spec = importlib.util.spec_from_file_location(
    "lai_swebench_agentless_repair", HERE / "agentless_repair.py"
)
agentless_repair = importlib.util.module_from_spec(repair_spec)
repair_spec.loader.exec_module(agentless_repair)


class LocateHintTests(unittest.TestCase):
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

    def test_definition_is_shown_before_a_lexical_mention(self):
        self.write(
            "pkg/core.py",
            "# alpha appears in this comment\n"
            "def alpha_handler(x):\n"
            "    return x + 1\n"
            "\n"
            'VALUE = "alpha"\n',
        )
        self.write(
            "docs/alpha.md",
            "# alpha\n\nalpha alpha alpha\nalpha alpha alfa\n",
        )

        ranked = locate_hint.rank(self.root, ["alpha"])

        self.assertEqual(ranked[0][1], "pkg/core.py")
        snippets = ranked[0][2]
        self.assertTrue(any("def alpha_handler" in snippet for snippet in snippets))
        self.assertLessEqual(len(snippets), locate_hint.MAX_SNIPPETS)

    def test_best_snippets_prefers_definition_and_deduplicates(self):
        text = (
            "# keyword in a comment\n"
            "def keyword_function():\n"
            "    return 'keyword'\n"
            "def keyword_function():\n"
            "    return 'keyword'\n"
        )

        snippets = locate_hint.best_snippets(text, ["keyword"])

        self.assertIn("def keyword_function", snippets[0])
        # La misma línea repetida no debe aparecer dos veces.
        self.assertEqual(
            sum("def keyword_function" in snippet for snippet in snippets), 1
        )
        self.assertLessEqual(len(snippets), locate_hint.MAX_SNIPPETS)

    def test_missing_keywords_and_root_return_empty(self):
        self.assertEqual(locate_hint.rank(self.root, []), [])
        self.assertEqual(locate_hint.rank(self.root / "missing", ["alpha"]), [])

    def test_agentless_best_line_prefers_a_definition_over_a_comment(self):
        text = (
            "# alpha appears here first\n"
            "def alpha_handler(value):\n"
            "    return value\n"
        )
        self.assertEqual(agentless_repair.best_line(text, ["alpha"]), 2)

    def test_agentless_best_line_falls_back_to_the_first_line(self):
        self.assertEqual(agentless_repair.best_line("first\nsecond\n", ["missing"]), 1)


if __name__ == "__main__":
    unittest.main()
