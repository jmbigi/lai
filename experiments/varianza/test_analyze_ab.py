#!/usr/bin/env python3
"""Tests del analizador del A/B de varianza (experiments/varianza/analyze_ab.py).

Cubren la estadística y el formateo, no la ejecución del modelo. Cada test
puede fallar: si `stats` o `required_repeats` se rompen, estos fallan.
"""

from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import analyze_ab  # noqa: E402


def test_stats_mean_and_sample_sd():
    mean, sd, lo, hi = analyze_ab.stats([0.4, 0.6, 0.5])
    assert mean == pytest.approx(0.5)
    # sd muestral (n-1), no poblacional.
    assert sd == pytest.approx(0.1, abs=1e-9)
    assert (lo, hi) == (0.4, 0.6)


def test_stats_single_value_has_zero_sd():
    mean, sd, lo, hi = analyze_ab.stats([0.8])
    assert (mean, sd, lo, hi) == (0.8, 0.0, 0.8, 0.8)


def test_stats_empty_is_all_zero():
    assert analyze_ab.stats([]) == (0.0, 0.0, 0.0, 0.0)


def test_required_repeats_grows_with_sd():
    # Con mde fijo, más dispersión exige más repeticiones.
    assert analyze_ab.required_repeats(0.10, 0.20) < analyze_ab.required_repeats(0.23, 0.20)


def test_required_repeats_matches_formula():
    # n = ((1.96 + 0.84) * sd / mde)^2 ; sd=0.231, mde=0.20 -> ceil(10.46) = 11
    assert analyze_ab.required_repeats(0.231, 0.20) == 11


def test_required_repeats_never_below_two():
    assert analyze_ab.required_repeats(0.0, 0.20) == 2


def test_required_repeats_rejects_nonpositive_mde():
    assert analyze_ab.required_repeats(0.2, 0.0) is None
    assert analyze_ab.required_repeats(0.2, -0.1) is None


def test_compare_payload_keys_are_task_and_repeat():
    rows = [
        {"task": "t1", "repeat": 1, "success": True},
        {"task": "t1", "repeat": 2, "success": False},
    ]
    payload = analyze_ab.as_compare_payload(rows)
    ids = [i["instance_id"] for i in payload["instances"]]
    assert ids == ["t1#1", "t1#2"]
    assert payload["instances"][0]["resolved"] is True


def _run(variant, repeat, task, success, status="ok", valid=True, duration=10.0):
    return {
        "variant": variant,
        "repeat": repeat,
        "task": task,
        "success": success,
        "status": status,
        "valid": valid,
        "duration_s": duration,
    }


def _write_json(runs, tmp: Path) -> Path:
    p = tmp / "runs.json"
    p.write_text(
        json.dumps(
            {
                "context": {
                    "model": "test-model",
                    "temperature": "0.2",
                    "timeout_s": 1200,
                    "max_iterations": 6,
                    "lai_binary_sha256": "abc123def456",
                    "git_commit": "deadbeefcafe",
                },
                "runs": runs,
            }
        ),
        encoding="utf-8",
    )
    return p


def test_report_excludes_invalid_and_counts_timeouts():
    runs = [
        _run("clasico", 1, "t1", True),
        _run("clasico", 1, "t2", False, status="timeout"),
        _run("clasico", 1, "t3", False, status="invalid", valid=False),
        _run("jerarquico", 1, "t1", False),
        _run("jerarquico", 1, "t2", False, status="timeout"),
        _run("jerarquico", 1, "t3", True),
    ]
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp = Path(tmpdir)
        src = _write_json(runs, tmp)
        out = tmp / "report.md"
        rc = analyze_ab.main(["--json", str(src), "--out", str(out)])
        assert rc == 0
        text = out.read_text(encoding="utf-8")

    # Los inválidos no cuentan como run válido.
    assert "| `clasico` | 1 | 2 | 50.0 %" in text
    # El timeout se desglosa aparte.
    assert "| `clasico` | 1 | 0 | 1 | 1 |" in text
    # La tabla de completadas excluye el timeout: solo t1 cuenta (1/1).
    assert "| `clasico` | 1 | 1 | 100.0 %" in text
    # Contexto visible para auditoría (el commit se muestra a 7 caracteres).
    assert "abc123def456" in text and "deadbee" in text


def test_report_flags_non_significant_when_no_discordance():
    runs = [
        _run("clasico", 1, "t1", True),
        _run("jerarquico", 1, "t1", True),
        _run("clasico", 1, "t2", False),
        _run("jerarquico", 1, "t2", False),
    ]
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp = Path(tmpdir)
        src = _write_json(runs, tmp)
        out = tmp / "report.md"
        assert analyze_ab.main(["--json", str(src), "--out", str(out)]) == 0
        text = out.read_text(encoding="utf-8")
    assert "No significativo" in text


def test_report_flags_significant_with_strong_discordance():
    # jerarquico acierta 6 que clasico falla; clasico ninguno al revés.
    # McNemar exacto con 6 discordantes en un solo sentido: p = 2/64 = 0.03125 < 0.05.
    runs = []
    for i in range(6):
        runs.append(_run("clasico", 1, f"t{i}", False))
        runs.append(_run("jerarquico", 1, f"t{i}", True))
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp = Path(tmpdir)
        src = _write_json(runs, tmp)
        out = tmp / "report.md"
        assert analyze_ab.main(["--json", str(src), "--out", str(out)]) == 0
        text = out.read_text(encoding="utf-8")
    assert "Significativo" in text
    assert "a favor de `jerarquico`" in text


def test_empty_runs_exits_with_error():
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp = Path(tmpdir)
        src = _write_json([], tmp)
        assert analyze_ab.main(["--json", str(src)]) == 2
