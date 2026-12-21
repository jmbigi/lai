"""Tests del harness exploratorio de edición multiarchivo (#6)."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / "scripts" / "edit_multifile_real_campaign.py"


def load_module():
    spec = importlib.util.spec_from_file_location("edit_multifile_real_campaign", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys_modules = __import__("sys").modules
    sys_modules["edit_multifile_real_campaign"] = module
    spec.loader.exec_module(module)
    return module


em = load_module()


def test_edit_task_is_self_contained_and_mentions_both_files():
    spec = em.ma.multifile_spec(7)
    task = em.edit_task(spec)
    assert "pkg/config.py" in task
    assert "pkg/service.py" in task
    assert str(spec["base"]) in task
    assert str(spec["factor"]) in task
    assert "memoria" not in task.lower()
    assert "LAI_MEMORY" not in task


def test_clean_env_disables_memory_and_routing_registry(monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setenv("LAI_MEMORY_INJECT", "1")
    monkeypatch.setenv("LAI_MODEL_REGISTRY", "producer-registry.json")
    monkeypatch.setenv("LAI_ROUTE_SMALL", "1")
    env = em.clean_env()
    assert env["LAI_MEMORY_INJECT"] == "0"
    assert env["LAI_TOOL_CLASSIFIER"] == "0"
    assert "LAI_MODEL_REGISTRY" not in env
    assert "LAI_ROUTE_SMALL" not in env


def test_visible_test_content_and_prompt_contract():
    spec = em.ma.multifile_spec(4)
    content = em.visible_test_content(spec)
    assert "def test_contract" in content
    assert f"DEFAULT_VALUE == {spec['base']}" in content
    assert f"service.value() == {spec['base'] * spec['factor']}" in content

    prompt = em.edit_task(spec, visible_tests=True)
    assert "test_contract.py" in prompt
    assert "no lo modifiques" in prompt.lower()
    assert "memoria" not in prompt.lower()


def test_classify_tool_errors_counts_lines_not_occurrences():
    """El arnes antes solo guardaba stdout_tail (1400 chars) y no clasificaba
    errores: no se podia distinguir edit_not_found de un ✗ Error. Ahora se
    clasifica sobre el log integro y se cuentan lineas, no ocurrencias."""
    log = "\n".join(
        [
            "⏺ edit a.py",
            "✗ Error: edit_not_found: old_string no coincide",
            "⏺ repeat_identical: llamada idéntica (repeat_identical)",
            "⏺ read_file",
            "Unknown tool: inventada",
            "TIMEOUT",
        ]
    )
    result = em.classify_tool_errors(log)
    assert result["tool_errors"]["edit_not_found"] == 1
    # La linea menciona repeat_identical dos veces; es UN error, no dos.
    assert result["tool_errors"]["repeat_identical"] == 1
    assert result["tool_errors"]["tool_not_found"] == 1
    assert result["tool_errors"]["execution_error"] == 1
    assert result["tool_errors"]["timeout"] == 1
    assert result["tool_errors_total"] == 5
    assert result["log_lines"] == 6
    assert result["log_chars"] == len(log)


def test_classify_tool_errors_clean_log_is_zero():
    result = em.classify_tool_errors("todo bien\n✅ Aceptación de `auto`\n")
    assert result["tool_errors_total"] == 0
    assert result["tool_errors"] == {}
