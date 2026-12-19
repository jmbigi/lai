"""Tests del fixture multiarchivo de memoria episódica (categoría 11)."""

from __future__ import annotations

import importlib.util
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / "scripts" / "memory_auto_ab.py"


def load_module():
    spec = importlib.util.spec_from_file_location("memory_auto_ab", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ma = load_module()


class TestMultifileSpec:
    def test_thirty_unique_multifile_specs(self):
        specs = [ma.multifile_spec(i) for i in range(30)]
        assert len({(s["base"], s["factor"]) for s in specs}) == 30
        assert [s["base"] for s in specs] == list(range(101, 131))
        assert {s["factor"] for s in specs} == {2, 3, 4, 5}
        for spec in specs:
            assert set(spec["files"]) == {
                "pkg/__init__.py",
                "pkg/config.py",
                "pkg/service.py",
            }
            for name, content in spec["files"].items():
                compile(content, name, "exec")
            assert str(spec["base"]) in spec["memory"]
            assert str(spec["factor"]) in spec["memory"]
            assert "pkg/config.py" in spec["task"]
            assert "pkg/service.py" in spec["task"]
            assert len(spec["distractors"]) == 4
            assert all(str(spec["base"]) not in d for d in spec["distractors"])
            compile(spec["hidden_test"], "hidden_check.py", "exec")
            assert f"DEFAULT_VALUE == {spec['base']}" in spec["hidden_test"]
            assert (
                f"DEFAULT_VALUE = {spec['base'] + 7}" in spec["hidden_test"]
            )

    def test_hidden_oracle_accepts_correct_and_rejects_wrong_multifile(self, tmp_path):
        spec = ma.multifile_spec(0)
        base, factor = spec["base"], spec["factor"]

        def build(root_name: str, service_body: str) -> Path:
            root = tmp_path / root_name
            (root / "pkg").mkdir(parents=True)
            (root / "pkg" / "__init__.py").write_text("", encoding="utf-8")
            (root / "pkg" / "config.py").write_text(
                f"DEFAULT_VALUE = {base}\n", encoding="utf-8"
            )
            (root / "pkg" / "service.py").write_text(
                "from pkg import config\n\n\ndef value():\n    "
                f"{service_body}\n",
                encoding="utf-8",
            )
            check = root / "check.py"
            check.write_text(spec["hidden_test"], encoding="utf-8")
            return check

        good = build("good", f"return config.DEFAULT_VALUE * {factor}")
        ok = subprocess.run(
            [sys.executable, str(good)], cwd=good.parent, capture_output=True, text=True
        )
        assert ok.returncode == 0 and "HIDDEN_OK" in ok.stdout, ok.stderr

        bad = build("bad", "return config.DEFAULT_VALUE")
        ko = subprocess.run(
            [sys.executable, str(bad)], cwd=bad.parent, capture_output=True, text=True
        )
        assert ko.returncode != 0

    def test_legacy_fixture_functions_preserved(self):
        assert ma.token_for(0) and ma.token_for(0) == ma.token_for(0)
        assert ma.token_for(1) != ma.token_for(0)
        assert "Aceptación de `auto`" in SCRIPT.read_text(encoding="utf-8")
