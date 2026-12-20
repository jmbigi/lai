"""Tests del generador de recuperación fail→fix (Reglas 15 y 18)."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "recovery_flywheel.py"


def _load():
    spec = importlib.util.spec_from_file_location("recovery_flywheel", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_generate_specs_respects_n_and_bank():
    rf = _load()
    specs = rf.generate_specs(20261220, 60)
    assert len(specs) == 60
    families = {spec["family"] for spec in specs}
    assert families <= {family[0] for family in rf.FLYWHEEL}


def test_generate_specs_is_deterministic():
    rf = _load()
    first = rf.generate_specs(7, 20)
    second = rf.generate_specs(7, 20)
    assert [spec["task"] for spec in first] == [spec["task"] for spec in second]


def test_recovery_prompt_contains_real_failure():
    rf = _load()
    prompt = rf.build_recovery_prompt(
        "Crea a.py con suma(x)", "a.py", "def suma(x):\n    return None\n",
        "AssertionError: None",
    )
    assert "Crea a.py" in prompt
    assert "def suma(x)" in prompt
    assert "AssertionError: None" in prompt
    assert prompt.rstrip().endswith("Asistente:")


def test_first_mutation_parses_log(tmp_path):
    rf = _load()
    log = tmp_path / "log.txt"
    log.write_text(
        "→ read_file ({\"path\": \"a.py\"})\n"
        "→ write_file ({\"path\": \"a.py\", \"content\": \"x\"})\n",
        encoding="utf-8",
    )
    mutation = rf.first_mutation(log)
    assert mutation is not None
    assert mutation[0] == "write_file"
    assert json.loads(json.dumps(mutation[1]))["path"] == "a.py"


def test_append_unique_writes_once_and_flushes(tmp_path):
    rf = _load()
    out = tmp_path / "rec.jsonl"
    seen: set[str] = set()
    row = {"prompt": "p", "completion": "c"}
    assert rf.append_unique(out, row, seen) is True
    assert rf.append_unique(out, row, seen) is False
    assert len(out.read_text(encoding="utf-8").splitlines()) == 1


def test_row_key_is_stable_and_distinct():
    rf = _load()
    a = {"prompt": "p", "completion": "c"}
    b = {"prompt": "p", "completion": "d"}
    assert rf.row_key(a) == rf.row_key(dict(a))
    assert rf.row_key(a) != rf.row_key(b)
