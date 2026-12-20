"""Tests del análisis OOD combinado (Reglas 15 y 18).

Comprueban que: (1) agrupa por familia, (2) excluye corridas marcadas como
inválidas, y (3) el McNemar pareado solo cuenta discordancias, no totales.
"""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path


SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "ood_confirm.py"


def _load():
    spec = importlib.util.spec_from_file_location("ood_confirm", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def _write_run(tmp_path: Path, name: str, rows: list[tuple[str, str, bool]], **extra) -> Path:
    path = tmp_path / f"{name}.json"
    payload = {
        "trials": [
            {"task": task, "arm": arm, "success": ok} for task, arm, ok in rows
        ],
        **extra,
    }
    path.write_text(json.dumps(payload), encoding="utf-8")
    return path


def test_family_of_strips_variant_suffix():
    oc = _load()
    assert oc.family_of("l05v2") == "l05"
    assert oc.family_of("m12v3") == "m12"
    assert oc.family_of("raro") == "raro"


def test_report_counts_only_paired_discordances(tmp_path):
    oc = _load()
    rows = [
        ("a01v1", "base", False), ("a01v1", "adapted", True),
        ("a01v2", "base", True), ("a01v2", "adapted", False),
        ("a02v1", "base", False), ("a02v1", "adapted", True),
        ("a02v2", "base", True), ("a02v2", "adapted", True),
    ]
    pairs, invalid = oc.load_pairs(_write_run(tmp_path, "run", rows))
    assert invalid is None
    result = oc.report(pairs, "test")
    assert result["n"] == 4
    assert result["families"] == 2
    assert result["base_only"] == 1
    assert result["adapted_only"] == 2
    # a01 y a02 tienen exito en ambos brazos: ninguna familia es solo-v10.
    assert result["families_adapted_only"] == 0
    assert result["diff_pp"] == 25.0


def test_invalid_runs_are_reported_and_excluded(tmp_path, capsys):
    oc = _load()
    good = _write_run(tmp_path, "good", [("a01v1", "base", False), ("a01v1", "adapted", True)])
    bad = _write_run(
        tmp_path,
        "bad",
        [("b01v1", "base", False), ("b01v1", "adapted", False)],
        invalid_reason="brazo base caido",
    )
    code = oc.main([str(good), str(bad)])
    captured = capsys.readouterr().out
    assert "OMITIDO" in captured
    assert "brazo base caido" in captured
    assert "COMBINADO" in captured
    assert code == 0
