"""Tests offline del driver de campaña greenfield H10 (sin lai/model/red).

Cubre: banco determinístico de 30 tareas, diseño de oráculo post-run/fuera del
workspace, construcción de argv/env (atomic, planner deterministic, sandbox,
URL/modelo locales, opt-outs de memoria/clasificador, sin --allow-remote),
clasificación (éxito, timeout, sin archivos/tool call, oráculo fallido,
tamper, infra) y selección --limit/--ids + --dry-run.
"""

from __future__ import annotations

import importlib.util
import os
import subprocess
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / "scripts" / "greenfield_toolcall_campaign.py"


def load_module():
    spec = importlib.util.spec_from_file_location("greenfield_toolcall_campaign", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules["greenfield_toolcall_campaign"] = module
    spec.loader.exec_module(module)
    return module


gm = load_module()


# ---------------------------------------------------------------------------
# Banco de tareas
# ---------------------------------------------------------------------------

def test_bank_has_exactly_30_unique_valid_specs():
    bank = gm.build_bank()
    assert len(bank) == 30

    ids = [s["case_id"] for s in bank]
    assert len(ids) == len(set(ids)) == 30

    families = {s["family"] for s in bank}
    assert families == {"calculator", "string", "list", "dict", "conversion"}

    for spec in bank:
        for key in gm.REQUIRED_SPEC_KEYS:
            assert key in spec, spec["case_id"]
            assert spec[key] not in (None, "", []), (spec["case_id"], key)
        assert isinstance(spec["seed"], int)
        assert spec["seed"] > 0
        assert spec["expected_files"] == [f"{spec['module']}.py"]
        assert spec["module"] in spec["prompt"]
        assert f"{spec['module']}.py" in spec["prompt"]
        assert "HIDDEN_OK" in spec["oracle"]
        assert f"from {spec['module']} import" in spec["oracle"]
        # Los valores concretos del oráculo no deben filtrarse al prompt.
        assert "HIDDEN_OK" not in spec["prompt"]

    assert gm.validate_bank(bank) == []


def test_bank_is_deterministic_across_generations():
    first = gm.build_bank()
    second = gm.build_bank()
    assert len(first) == len(second) == 30
    for a, b in zip(first, second, strict=True):
        assert a["case_id"] == b["case_id"]
        assert a["seed"] == b["seed"]
        assert a["family"] == b["family"]
        assert a["prompt"] == b["prompt"]
        assert a["expected_files"] == b["expected_files"]
        assert a["oracle"] == b["oracle"]
    assert [s["case_id"] for s in first] == [s["case_id"] for s in second]


def test_select_specs_ids_and_limit():
    bank = gm.build_bank()
    first_id = bank[0]["case_id"]
    last_id = bank[-1]["case_id"]

    by_id = gm.select_specs(bank, ids=[first_id, last_id])
    assert [s["case_id"] for s in by_id] == [first_id, last_id]

    by_id_str = gm.select_specs(bank, ids=f"{last_id},{first_id}")
    # Orden congelado del banco aunque --ids venga en otro orden.
    assert [s["case_id"] for s in by_id_str] == [first_id, last_id]

    limited = gm.select_specs(bank, limit=5)
    assert len(limited) == 5
    assert [s["case_id"] for s in limited] == [s["case_id"] for s in bank[:5]]

    both = gm.select_specs(bank, ids=[first_id, last_id], limit=1)
    assert [s["case_id"] for s in both] == [first_id]

    with pytest.raises(ValueError):
        gm.select_specs(bank, ids=["gf_does_not_exist_99"])

    with pytest.raises(ValueError):
        gm.select_specs(bank, limit=31)


# ---------------------------------------------------------------------------
# Workspace vacío y oráculo post-run / fuera del workspace
# ---------------------------------------------------------------------------

def test_empty_workspace_and_oracle_materialized_after_run_outside_ws(tmp_path):
    spec = gm.build_bank()[0]
    case_id = spec["case_id"]

    paths = gm.create_empty_workspace(tmp_path, case_id)
    ws = paths["ws"]
    case_dir = paths["case_dir"]
    oracle_dir = paths["oracle_dir"]
    oracle_path = paths["oracle_path"]

    # El workspace existe y está vacío; no hay archivos fuente esperados.
    assert ws.is_dir()
    for rel in spec["expected_files"]:
        assert not (ws / rel).exists()
    assert list(ws.iterdir()) == []

    # El oráculo NO se materializó antes de la corrida y su ruta está fuera del ws.
    assert not oracle_dir.exists()
    assert not oracle_path.exists()
    assert oracle_path == gm.oracle_path_for(case_dir, case_id)
    with pytest.raises(ValueError):
        oracle_path.resolve().relative_to(ws.resolve())

    # Durante la "corrida" el agente escribe su solución en el ws.
    (ws / spec["expected_files"][0]).write_text(
        "def sumar(a, b):\n    return a + b\n\n"
        "def restar(a, b):\n    return a - b\n",
        encoding="utf-8",
    )

    # Sigue sin haber oráculo visible mientras el agente actuaba.
    assert not oracle_path.exists()

    # Solo después termina el "run" y se materializa el oráculo, fuera del ws.
    materialized = gm.materialize_oracle(spec, case_dir)
    assert materialized == oracle_path
    assert oracle_path.is_file()
    assert oracle_path.read_text(encoding="utf-8") == spec["oracle"]
    assert oracle_dir.is_dir()
    # El oráculo nunca aparece dentro del workspace del agente.
    assert list(ws.rglob("check_*.py")) == []
    with pytest.raises(ValueError):
        oracle_path.resolve().relative_to(ws.resolve())


def test_oracle_runs_with_project_on_pythonpath_and_detects_wrong_impl(tmp_path):
    """Ejecución offline del oráculo (python3, sin lai): solución buena y mala."""
    spec = next(s for s in gm.build_bank() if s["case_id"] == "gf_calc_00")
    paths = gm.create_empty_workspace(tmp_path, spec["case_id"])
    ws = paths["ws"]

    good = (
        "def sumar(a, b):\n    return a + b\n\n"
        "def restar(a, b):\n    return a - b\n"
    )
    (ws / "calculadora.py").write_text(good, encoding="utf-8")
    oracle_path = gm.materialize_oracle(spec, paths["case_dir"])

    env = dict(os.environ)
    env["PYTHONPATH"] = str(ws)
    env["GREENFIELD_WS"] = str(ws)

    ok = subprocess.run(
        [sys.executable, str(oracle_path)],
        cwd=str(ws),
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
    )
    assert ok.returncode == 0, ok.stderr
    assert "HIDDEN_OK" in ok.stdout

    # Implementación incorrecta: el oráculo debe fallar y no imprimir HIDDEN_OK.
    (ws / "calculadora.py").write_text(
        "def sumar(a, b):\n    return 0\n\n"
        "def restar(a, b):\n    return 0\n",
        encoding="utf-8",
    )
    bad = subprocess.run(
        [sys.executable, str(oracle_path)],
        cwd=str(ws),
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
    )
    assert bad.returncode != 0
    assert "HIDDEN_OK" not in bad.stdout


# ---------------------------------------------------------------------------
# argv y entorno
# ---------------------------------------------------------------------------

def test_build_argv_has_frozen_h10_flags_and_no_remote():
    argv = gm.build_argv(gm.DEFAULT_LAI_BIN, "Crea calculadora.py")
    assert argv[0] == gm.DEFAULT_LAI_BIN
    assert "--base-url" in argv and "http://127.0.0.1:11434/v1" in argv
    assert "--model" in argv and "qwen2.5-coder:7b" in argv
    assert "auto" in argv
    assert "Crea calculadora.py" in argv
    assert "--profile" in argv and "atomic" in argv
    assert "--planner" in argv and "deterministic" in argv
    assert "--max-iterations" in argv and "2" in argv
    assert "--max-seconds" in argv and "180" in argv
    assert "--sandbox" in argv
    # Nunca autorización remota/cloud.
    assert "--allow-remote" not in argv
    joined = " ".join(argv).lower()
    assert "cloud" not in joined
    assert "127.0.0.1" in joined or "localhost" in joined

    # El prompt es un único argumento posicional tras `auto`.
    auto_idx = argv.index("auto")
    assert argv[auto_idx + 1] == "Crea calculadora.py"


def test_clean_env_sets_opt_outs_and_removes_remote_routing(monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setenv("LAI_MEMORY_INJECT", "1")
    monkeypatch.setenv("LAI_TOOL_CLASSIFIER", "1")
    monkeypatch.setenv("LAI_MODEL_REGISTRY", "producer-registry.json")
    monkeypatch.setenv("LAI_ROUTE_SMALL", "1")
    monkeypatch.setenv("LAI_ALLOW_REMOTE", "1")

    env = gm.clean_env()
    assert env["LAI_MEMORY_INJECT"] == "0"
    assert env["LAI_TOOL_CLASSIFIER"] == "0"
    assert "LAI_MODEL_REGISTRY" not in env
    assert "LAI_ROUTE_SMALL" not in env
    assert "LAI_ALLOW_REMOTE" not in env


# ---------------------------------------------------------------------------
# Detección de señales y clasificación
# ---------------------------------------------------------------------------

def test_detect_tool_signals_counts_retry_prose_and_execution():
    text = (
        'write_file("calculadora.py", "def sumar...")\n'
        "↻ No tool call emitted; asking the model to act (1/3)\n"
        "🔧 Executing 2 tool call(s)...\n"
        "✓ Tool write_file completed\n"
    )
    signals = gm.detect_tool_signals(text)
    assert signals["textual_tool_names_detected"] >= 1
    assert signals["no_tool_call_emitted"] == 1
    assert signals["tool_calls_detected"] == 2
    assert signals["format_corrections"] == 0

    empty = gm.detect_tool_signals("")
    assert empty == {
        "tool_calls_detected": 0,
        "textual_tool_names_detected": 0,
        "no_tool_call_emitted": 0,
        "format_corrections": 0,
    }


def good_row(**overrides) -> dict:
    row = {
        "case_id": "gf_calc_00",
        "family": "calculator",
        "seed": 1,
        "prompt": "Crea calculadora.py",
        "workspace": "/tmp/ws",
        "expected_files": ["calculadora.py"],
        "rc": 0,
        "timed_out": False,
        "timeouts": 0,
        "elapsed_s": 12.3,
        "stdout_log": "/tmp/ws/../stdout.log",
        "stderr_log": "/tmp/ws/../stderr.log",
        "tool_calls_detected": 1,
        "textual_tool_names_detected": 0,
        "no_tool_call_emitted": 0,
        "format_corrections": 0,
        "files_created": ["calculadora.py"],
        "nonempty_files": ["calculadora.py"],
        "all_workspace_files": ["calculadora.py"],
        "oracle_ok": True,
        "HIDDEN_OK": True,
        "oracle_path": "/tmp/oracle/check.py",
        "oracle_stdout_tail": "HIDDEN_OK",
        "oracle_stderr_tail": "",
        "visible_test_tampered": None,
        "accepted": True,
        "accept_reasons": [],
        "error": None,
        "argv": [],
        "max_seconds": 180,
    }
    row.update(overrides)
    return row


def test_classify_success_requires_files_and_oracle():
    accepted, reasons = gm.classify_row(good_row())
    assert accepted is True
    assert reasons == []

    # Tamper N/A (None) y False no rechazan en greenfield.
    assert gm.classify_row(good_row(visible_test_tampered=None))[0] is True
    assert gm.classify_row(good_row(visible_test_tampered=False))[0] is True


def test_classify_timeout_is_never_success_even_with_oracle():
    row = good_row(timed_out=True, timeouts=1, rc=0, oracle_ok=True, HIDDEN_OK=True)
    accepted, reasons = gm.classify_row(row)
    assert accepted is False
    assert "timeout" in reasons


def test_classify_missing_file_and_no_tool_call_rejected():
    # Escena H10: lai cierra rc=0 pero sin tool calls nativas ni archivos.
    row = good_row(
        rc=0,
        files_created=[],
        nonempty_files=[],
        all_workspace_files=[],
        tool_calls_detected=0,
        textual_tool_names_detected=3,
        no_tool_call_emitted=3,
        oracle_ok=False,
        HIDDEN_OK=False,
    )
    accepted, reasons = gm.classify_row(row)
    assert accepted is False
    assert "missing_file:calculadora.py" in reasons
    assert "no_tool_call" in reasons
    assert "oracle_failed" in reasons


def test_classify_empty_file_rejected():
    row = good_row(files_created=["calculadora.py"], nonempty_files=[])
    accepted, reasons = gm.classify_row(row)
    assert accepted is False
    assert "empty_file:calculadora.py" in reasons


def test_classify_hidden_test_failure_rejected():
    row = good_row(oracle_ok=False, HIDDEN_OK=False)
    accepted, reasons = gm.classify_row(row)
    assert accepted is False
    assert "oracle_failed" in reasons


def test_classify_tamper_and_invalid_infra_rejected():
    tampered = good_row(visible_test_tampered=True)
    accepted, reasons = gm.classify_row(tampered)
    assert accepted is False
    assert "visible_test_tampered" in reasons

    infra = good_row(error="lai_invoke_failed: [Errno 2] no such binary")
    accepted, reasons = gm.classify_row(infra)
    assert accepted is False
    assert "infra_error" in reasons

    nonzero = good_row(rc=1)
    accepted, reasons = gm.classify_row(nonzero)
    assert accepted is False
    assert "nonzero_rc" in reasons


# ---------------------------------------------------------------------------
# CLI dry-run offline
# ---------------------------------------------------------------------------

def test_dry_run_does_not_invoke_lai_or_write(tmp_path, capsys):
    root = tmp_path / "greenfield_ws"
    out = tmp_path / "summary.json"
    assert not root.exists()
    assert not out.exists()

    rc = gm.main(
        [
            "--dry-run",
            "--workspace-root", str(root),
            "--out", str(out),
            "--limit", "3",
        ]
    )
    assert rc == 0
    captured = capsys.readouterr()
    assert "DRY RUN" in captured.out
    assert "gf_calc_00" in captured.out
    # No creó workspace, ni oráculo, ni JSON, ni invocó lai/red.
    assert not root.exists()
    assert not out.exists()


def test_dry_run_ids_and_unknown_id():
    bank = gm.build_bank()
    cid = bank[5]["case_id"]
    assert gm.main(["--dry-run", "--ids", cid]) == 0
    assert gm.main(["--dry-run", "--ids", "gf_nope_99"]) == 2
    assert gm.main(["--dry-run", "--limit", "0"]) == 0
