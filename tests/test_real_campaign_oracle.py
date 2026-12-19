"""Tests de las decisiones puras del driver de campaña real (categoría 4).

Cubre la regresión del incidente tarea 11 (2026-12-18): `lai auto` declaró
éxito y el pytest de workspace dio verde porque el agente reescribió
`test_app.py` con una prueba anidada/vacía que no ejecutaba los asserts.
El oráculo independiente debe detectar la manipulación y anular el éxito.

Carga `scripts/real_auto_campaign.py` por ruta (scripts/ no es paquete).
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "real_auto_campaign.py"


def _load_module():
    spec = importlib.util.spec_from_file_location("real_auto_campaign", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


rc = _load_module()


# --- Clasificación de fallo de infraestructura del servidor LoRA -----------

def test_infra_context_exceeded_with_zero_tool_calls_is_infra():
    io = '{"error":{"message":"Context size has been exceeded.","type":"server_error"}} HTTP 500'
    assert rc.is_infra_failure(1, False, 0, io) is True


def test_model_test_failure_with_tool_calls_is_not_infra():
    io = "FAILED test_1 - assert -999 == 100"
    # rc=1 pero el agente sí ejecutó herramientas y no hay firma de servidor.
    assert rc.is_infra_failure(1, False, 3, io) is False


def test_timeout_is_not_server_infra_failure():
    io = "TIMEOUT"
    assert rc.is_infra_failure(None, True, 0, io) is False


def test_success_exit_is_not_infra():
    assert rc.is_infra_failure(0, False, 5, "ok") is False


def test_connection_refused_signature_is_infra():
    assert rc.is_infra_failure(1, False, 0, "connection refused to 127.0.0.1:18080") is True


# --- Detección de manipulación del oráculo de tests -------------------------

def test_changed_test_bytes_is_tamper():
    assert rc.is_oracle_tampered(True, []) is True


def test_extra_conftest_or_test_file_is_tamper_even_if_bytes_match():
    assert rc.is_oracle_tampered(False, ["conftest.py"]) is True
    assert rc.is_oracle_tampered(False, ["test_extra.py"]) is True


def test_clean_unchanged_original_test_is_not_tamper():
    assert rc.is_oracle_tampered(False, []) is False


# --- Integridad y éxito: la regresión de la prueba vacía/anidada -----------

def test_green_on_tampered_test_has_no_integrity():
    # El pytest de workspace pasó (host_green=True) pero el test fue reescrito.
    assert rc.oracle_integrity(True, True) is False


def test_green_clean_test_has_integrity():
    assert rc.oracle_integrity(True, False) is True


def test_red_clean_test_has_no_integrity():
    assert rc.oracle_integrity(False, False) is False


def test_accepted_but_tampered_vacuous_test_is_not_success_and_is_wrong_but_valid():
    # Tarea 11: gate aceptado, host "verde" por test manipulado, app sin arreglo real.
    accepted = True
    host_green = True
    tampered = True
    edited = False
    timed_out = False
    integrity = rc.oracle_integrity(host_green, tampered)
    assert integrity is False
    assert rc.accepted_but_invalid(accepted, integrity) is True
    assert rc.trial_success(accepted, integrity, edited, timed_out) is False


def test_genuine_accepted_green_edited_run_is_success():
    integrity = rc.oracle_integrity(True, False)
    assert integrity is True
    assert rc.accepted_but_invalid(True, integrity) is False
    assert rc.trial_success(True, integrity, True, False) is True


def test_timeout_or_no_edit_blocks_success_even_if_accepted():
    integrity = rc.oracle_integrity(True, False)
    assert rc.trial_success(True, integrity, True, True) is False
    assert rc.trial_success(True, integrity, False, False) is False


# --- Regresión 2026-12-19: __pycache__/test_*.pyc no es manipulación del oráculo ---

def test_collect_extra_oracle_ignores_pycache_pytest_and_cpython_pyc(tmp_path):
    ws = tmp_path / "ws"
    (ws / "__pycache__").mkdir(parents=True)
    (ws / "test_app.py").write_text("x\n", encoding="utf-8")
    (ws / "__pycache__" / "test_app.cpython-311-pytest-9.0.2.pyc").write_bytes(b"\x00")
    (ws / "__pycache__" / "test_app.cpython-311.pyc").write_bytes(b"\x00")
    assert rc.collect_extra_oracle_files(ws) == []
    # La regresión real: sin edición del agente, el .pyc no puede marcar tamper.
    assert rc.is_oracle_tampered(False, rc.collect_extra_oracle_files(ws)) is False


def test_collect_extra_oracle_detects_real_extra_py_test_and_conftest(tmp_path):
    ws = tmp_path / "ws"
    (ws / "tests").mkdir(parents=True)
    (ws / "test_app.py").write_text("x\n", encoding="utf-8")
    (ws / "test_extra.py").write_text("x\n", encoding="utf-8")
    (ws / "conftest.py").write_text("x\n", encoding="utf-8")
    (ws / "tests" / "test_nested.py").write_text("x\n", encoding="utf-8")
    assert rc.collect_extra_oracle_files(ws) == [
        "conftest.py",
        "test_extra.py",
        "tests/test_nested.py",
    ]


def test_collect_extra_oracle_ignores_non_oracle_and_pycache_conftest_pyc(tmp_path):
    ws = tmp_path / "ws"
    (ws / "__pycache__").mkdir(parents=True)
    (ws / "app.py").write_text("x\n", encoding="utf-8")
    (ws / "notes.txt").write_text("x\n", encoding="utf-8")
    (ws / "test_app.py").write_text("x\n", encoding="utf-8")
    (ws / "__pycache__" / "conftest.cpython-311-pytest-9.0.2.pyc").write_bytes(b"\x00")
    assert rc.collect_extra_oracle_files(ws) == []


if __name__ == "__main__":
    raise SystemExit(pytest.main([__file__, "-v"]))
