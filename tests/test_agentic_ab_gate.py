"""Tests del gate de preflight del A/B agéntico (Reglas 15 y 18).

El gate debe poder fallar: sin mutaciones válidas aborta, con un brazo muerto
aborta, y con actividad en ambos brazos deja seguir.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "agentic_ab.py"


def _load():
    spec = importlib.util.spec_from_file_location("agentic_ab", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def _summary(base_ok: int, adapted_ok: int, pairs: int = 4) -> dict:
    def arm(ok: int) -> dict:
        return {"n": pairs, "mutation_ok": ok, "mutations": max(ok, 1), "success": 0}

    return {"n_pairs": pairs, "base": arm(base_ok), "adapted": arm(adapted_ok)}


def test_gate_aborts_when_no_arm_can_mutate():
    ab = _load()
    ok, message = ab.preflight_verdict(_summary(0, 0), 4)
    assert ok is False
    assert "ningún brazo" in message


def test_gate_aborts_when_adapted_is_dead_and_base_acts():
    ab = _load()
    ok, message = ab.preflight_verdict(_summary(3, 0), 4)
    assert ok is False
    assert "adaptado" in message


def test_gate_passes_when_both_arms_mutate():
    ab = _load()
    ok, message = ab.preflight_verdict(_summary(2, 3), 4)
    assert ok is True
    assert "gate OK" in message


def test_gate_aborts_when_fewer_pairs_than_requested():
    ab = _load()
    ok, message = ab.preflight_verdict(_summary(1, 1, pairs=1), 4)
    assert ok is False
    assert "pares" in message


def test_gate_passes_for_single_arm_ablation_when_it_acts():
    """Ablación de un brazo (p. ej. solo 7b): basta con que ese brazo mute."""
    ab = _load()
    summary = _summary(2, 3)
    summary["adapted"] = {"n": 0, "mutation_ok": 0, "mutations": 0, "success": 0}
    ok, message = ab.preflight_verdict(summary, 4)
    assert ok is True
    assert "brazo único" in message


def test_gate_aborts_for_single_arm_without_mutations():
    ab = _load()
    summary = _summary(0, 0)
    summary["adapted"] = {"n": 0, "mutation_ok": 0, "mutations": 0, "success": 0}
    ok, message = ab.preflight_verdict(summary, 4)
    assert ok is False
    assert "brazo único" in message


def test_classify_tool_activity_counts_failed_mutation():
    ab = _load()
    stdout = (
        "  → write_file ({\"path\": \"a.txt\"})\n"
        "  ✗ Error: sin permisos\n"
        "  → edit ({\"path\": \"b.txt\"})\n"
        "  ✓ Done\n"
        "  → read_file ({\"path\": \"b.txt\"})\n"
    )
    mutations, errors = ab.classify_tool_activity(stdout)
    assert mutations == 2
    assert errors == 1
