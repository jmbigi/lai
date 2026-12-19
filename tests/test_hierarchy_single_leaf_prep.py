"""Tests puros del arnés jerárquico de 1 hoja (#16, Reglas 15/18/22)."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent.parent
SCRIPT = HERE / "scripts" / "hierarchy_single_leaf_run.py"


def load_module():
    spec = importlib.util.spec_from_file_location("hierarchy_single_leaf_run", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


hs = load_module()


def sample_tree_and_plan():
    def node(id_, parent, depth, name, desc, children=None, cls="general"):
        return {
            "id": id_,
            "parent_id": parent,
            "depth": depth,
            "name": name,
            "description": desc,
            "task_class": cls,
            "estimated_tokens": 2000,
            "risk_level": "medium",
            "verification": {"in_scope": ["UnitTests"]},
            "routing": {
                "request": {
                    "task_class": "general",
                    "constraint": "open_ended",
                    "risk": "medium",
                    "estimated_prompt_tokens": 2000,
                    "estimated_completion_tokens": 500,
                    "requires_reasoning": True,
                },
                "selected": {
                    "id": "qwen3:8b",
                    "endpoint": "http://127.0.0.1:11434/v1",
                    "model": "qwen3:8b",
                    "parameter_count_b": 8.0,
                    "context_window": 32768,
                    "max_output_tokens": 4096,
                    "task_classes": ["general", "extraction"],
                    "measured": False,
                },
            },
            "decomposition": {"status": "leaf"},
            "children": children or [],
        }
    leaf1 = node("step-1", "phase-1", 2, "Analyze", "Read key files")
    leaf3 = node("step-3", "phase-3", 2, "Implement: Task completed", "Implement criterion")
    leaf4 = node("step-4", "phase-3", 2, "Implement: No regressions", "Implement criterion")
    ph1 = node("phase-1", "root", 1, "Fase 1", "Ola 1", [leaf1])
    ph3 = node("phase-3", "root", 1, "Fase 3", "Ola 3", [leaf3, leaf4])
    root = node("root", None, 0, "Plan", "Tarea original", [ph1, ph3])
    tree = {
        "version": 1,
        "plan_id": "plan-x",
        "task_description": "Tarea original",
        "policy": {"max_depth": 4, "max_children": 8},
        "root": root,
        "total_estimated_tokens": 9999,
        "max_depth_reached": 2,
        "node_count": 7,
        "warnings": [],
    }
    step_template = {
        "id": "step-3",
        "name": "Implement: Task completed",
        "description": "Implement criterion",
        "tool": None,
        "arguments": {},
        "depends_on": ["step-2"],
        "verification_scope": {"in_scope": ["UnitTests"]},
        "estimated_tokens": 2000,
        "risk_level": "medium",
        "contract": ["Task completed successfully"],
    }
    plan = {
        "id": "plan-x",
        "task_description": "Tarea original",
        "steps": [copy_plan_step(step_template)],
        "total_estimated_tokens": 2000,
        "status": "Pending",
    }
    return tree, plan


def copy_plan_step(step):
    return json.loads(json.dumps(step))


class TestPruneToSingleLeaf:
    def test_prunes_to_three_nodes_one_leaf_and_updates_routing(self):
        tree, plan = sample_tree_and_plan()
        new_tree, new_plan = hs.prune_to_single_leaf(
            tree,
            plan,
            "Corrige app.py para que value(1) devuelva 100",
            "qwen2.5-coder:7b",
            "http://127.0.0.1:11434/v1",
            8192,
            2048,
        )
        assert tree["node_count"] == 7 and tree["root"]["id"] == "root"
        assert new_tree["node_count"] == 3
        assert new_tree["max_depth_reached"] == 2
        assert new_tree["plan_id"] == "plan-x"
        root = new_tree["root"]
        assert root["id"] == "root" and root["parent_id"] is None
        assert len(root["children"]) == 1
        phase = root["children"][0]
        assert phase["id"] == "phase-1" and phase["parent_id"] == "root"
        assert phase["depth"] == 1 and len(phase["children"]) == 1
        leaf = phase["children"][0]
        assert leaf["id"] == "step-1" and leaf["parent_id"] == "phase-1"
        assert leaf["depth"] == 2 and leaf["children"] == []
        assert leaf["task_class"] == "code_edit"
        assert "value(1) devuelva 100" in leaf["description"]
        for n in (root, phase, leaf):
            sel = n["routing"]["selected"]
            assert sel["model"] == "qwen2.5-coder:7b"
            assert sel["endpoint"].endswith("/v1")
            assert sel["context_window"] == 8192
            assert "code_edit" in sel["task_classes"]
        assert len(new_plan["steps"]) == 1
        step = new_plan["steps"][0]
        assert step["id"] == "step-1"
        assert step["depends_on"] == []
        assert "value(1) devuelva 100" in step["description"]
        assert new_plan["total_estimated_tokens"] == 2000

    def test_rejects_tree_without_leaves(self):
        tree, plan = sample_tree_and_plan()
        tree["root"]["children"] = []
        with pytest.raises(ValueError, match="hoja podable"):
            hs.prune_to_single_leaf(
                tree,
                plan,
                "x",
                "m",
                "http://127.0.0.1:11434/v1",
                8192,
                2048,
            )

    def test_success_line_parser(self):
        good = (
            "Plan execute (con descomposición): success=true "
            "state=Completed completed=1/1\n"
        )
        assert hs.parse_plan_execute_success(good) is True
        assert hs.parse_plan_execute_success(
            "Plan execute (con descomposición): success=false state=Failed completed=0/1"
        ) is False
        assert hs.parse_plan_execute_success("") is False

    def test_extra_test_files_ignores_pycache(self, tmp_path):
        (tmp_path / "__pycache__").mkdir()
        (tmp_path / "__pycache__" / "test_ghost.py").write_text("x=1\n")
        assert hs.extra_test_files(tmp_path) == []
        (tmp_path / "test_app.py").write_text("x=1\n")
        assert hs.extra_test_files(tmp_path) == []
        (tmp_path / "test_extra.py").write_text("x=1\n")
        (tmp_path / "conftest.py").write_text("x=1\n")
        assert hs.extra_test_files(tmp_path) == ["conftest.py", "test_extra.py"]
