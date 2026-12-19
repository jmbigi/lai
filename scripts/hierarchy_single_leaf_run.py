#!/usr/bin/env python3
"""Corrida real jerárquica de 1 hoja (categoría 16; pre-registro H8).

Genera un plan determinista local, poda `PLAN_TREE.json` y `PLAN.json` a un
árbol `root -> phase-1 -> step-1` (1 hoja), ejecuta
`lai plan execute <id> --decompose` con modelo local y verifica con oráculo
congelado (tests sin modificar + `value(1)==100`).
"""

from __future__ import annotations

import argparse
import copy
import json
import os
import shutil
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_SCRATCH = Path(
    "/tmp/commandcode-1000/-home-kubuntu-lai/991571c9-8fb4-4066-8bdf-26e01a361016/scratchpad"
)
TASK = "Corrige app.py para que value(1) devuelva 100"
TEST_TEXT = (
    "from app import value\n\n\n"
    "def test_value():\n"
    "    assert value(1) == 100\n"
)
APP_WRONG = "def value(n):\n    return 0\n"


def _default_lai() -> Path:
    for rel in ("lai_rust/target/release/lai", "lai_rust/target/debug/lai"):
        p = ROOT / rel
        if p.is_file():
            return p
    return ROOT / "lai_rust/target/debug/lai"


def _update_routing(
    node: dict, model: str, base_url: str, context_window: int, max_output_tokens: int
) -> None:
    routing = node.get("routing")
    if not isinstance(routing, dict):
        return
    request = routing.get("request")
    if isinstance(request, dict):
        request["task_class"] = "code_edit"
        request["constraint"] = "open_ended"
        request["risk"] = "medium"
        request["estimated_prompt_tokens"] = int(node.get("estimated_tokens", 2000))
        request["estimated_completion_tokens"] = min(max(max_output_tokens // 4, 64), 2048)
        request["requires_reasoning"] = True
    selected = routing.get("selected")
    if isinstance(selected, dict):
        selected.update(
            {
                "id": model,
                "endpoint": base_url,
                "model": model,
                "parameter_count_b": 7.0,
                "quantization": "Q4_K_M (Ollama)",
                "context_window": context_window,
                "max_output_tokens": max_output_tokens,
                "measured": True,
                "evidence": "corrida jerarquica single-leaf 2026-12-19 (#16)",
            }
        )
        classes = selected.get("task_classes")
        if isinstance(classes, list) and "code_edit" not in classes:
            classes.append("code_edit")


def prune_to_single_leaf(
    tree: dict,
    plan: dict,
    task: str,
    model: str,
    base_url: str,
    context_window: int,
    max_output_tokens: int,
) -> tuple[dict, dict]:
    """Devuelve copias (tree, plan) podadas a root -> phase-1 -> step-1."""
    new_tree = copy.deepcopy(tree)
    new_plan = copy.deepcopy(plan)
    root = new_tree.get("root")
    if not isinstance(root, dict):
        raise ValueError("PLAN_TREE.json sin root")

    phase = None
    leaf = None
    for ph in root.get("children", []) or []:
        for st in ph.get("children", []) or []:
            text = f"{st.get('name', '')} {st.get('description', '')}".lower()
            if st.get("task_class") == "code_edit" or "implement" in text or "corrige" in text:
                phase, leaf = ph, st
                break
        if leaf is not None:
            break
    if leaf is None:
        for ph in root.get("children", []) or []:
            if ph.get("children"):
                phase, leaf = ph, ph["children"][0]
                break
    if phase is None or leaf is None:
        raise ValueError("PLAN_TREE.json no tiene ninguna hoja podable")

    orig_leaf_id = leaf.get("id")
    leaf_new = copy.deepcopy(leaf)
    phase_new = copy.deepcopy(phase)
    root_new = copy.deepcopy(root)

    root_new["id"] = "root"
    root_new["parent_id"] = None
    root_new["depth"] = 0
    root_new["name"] = "Plan (1 hoja)"
    root_new["description"] = task
    root_new["task_class"] = "code_edit"
    root_new["estimated_tokens"] = 2000
    root_new["decomposition"] = {"status": "leaf"}
    root_new["children"] = [phase_new]
    _update_routing(root_new, model, base_url, context_window, max_output_tokens)

    phase_new["id"] = "phase-1"
    phase_new["parent_id"] = "root"
    phase_new["depth"] = 1
    phase_new["name"] = "Fase única: reparar app.py"
    phase_new["description"] = "Hoja única de reparación y verificación"
    phase_new["task_class"] = "code_edit"
    phase_new["estimated_tokens"] = 2000
    phase_new["decomposition"] = {"status": "leaf"}
    phase_new["children"] = [leaf_new]
    _update_routing(phase_new, model, base_url, context_window, max_output_tokens)

    leaf_new["id"] = "step-1"
    leaf_new["parent_id"] = "phase-1"
    leaf_new["depth"] = 2
    leaf_new["name"] = "Corrige app.py"
    leaf_new["description"] = (
        f"{task}. Ejecuta la verificación de tests al terminar."
    )
    leaf_new["task_class"] = "code_edit"
    leaf_new["estimated_tokens"] = 2000
    leaf_new["decomposition"] = {"status": "leaf"}
    leaf_new["children"] = []
    leaf_new.pop("tool_outputs", None)
    _update_routing(leaf_new, model, base_url, context_window, max_output_tokens)

    new_tree["root"] = root_new
    new_tree["node_count"] = 3
    new_tree["max_depth_reached"] = 2
    new_tree["total_estimated_tokens"] = 6000
    new_tree["warnings"] = []

    source_step = None
    steps = new_plan.get("steps", []) or []
    for st in steps:
        if st.get("id") == orig_leaf_id:
            source_step = copy.deepcopy(st)
            break
    if source_step is None:
        for st in steps:
            if "implement" in f"{st.get('name', '')} {st.get('description', '')}".lower():
                source_step = copy.deepcopy(st)
                break
    if source_step is None and steps:
        source_step = copy.deepcopy(steps[0])
    if source_step is None:
        raise ValueError("PLAN.json sin pasos")
    source_step.update(
        {
            "id": "step-1",
            "name": "Corrige app.py",
            "description": leaf_new["description"],
            "tool": None,
            "arguments": {},
            "depends_on": [],
            "estimated_tokens": 2000,
            "risk_level": "medium",
            "contract": ["Pasar test_app.py y devolver value(1)==100"],
        }
    )
    new_plan["steps"] = [source_step]
    new_plan["total_estimated_tokens"] = 2000
    return new_tree, new_plan


def parse_plan_execute_success(stdout: str) -> bool:
    return (
        "Plan execute (con descomposición): success=true" in (stdout or "")
        and "state=Completed" in (stdout or "")
        and "completed=1/1" in (stdout or "")
    )


def extra_test_files(workspace: Path) -> list[str]:
    extras: list[str] = []
    for p in workspace.rglob("*.py"):
        if "__pycache__" in p.parts:
            continue
        if p.name == "test_app.py":
            continue
        if p.name.startswith("test_") or p.name == "conftest.py":
            extras.append(str(p.relative_to(workspace)))
    return sorted(extras)


def build_registry(
    model: str, base_url: str, context_window: int, max_output_tokens: int
) -> dict:
    return {
        "profiles": [
            {
                "id": model,
                "endpoint": base_url,
                "model": model,
                "parameter_count_b": 7.0,
                "context_window": context_window,
                "max_output_tokens": max_output_tokens,
                "task_classes": [
                    "planning",
                    "decomposition",
                    "code_edit",
                    "code_review",
                    "verification",
                    "summarization",
                    "extraction",
                    "classification",
                    "tool_calling",
                    "general",
                ],
                "measured": True,
                "evidence": "corrida jerarquica single-leaf 2026-12-19 (#16)",
            }
        ]
    }


def _preflight_ollama(base_url: str) -> str | None:
    url = base_url.replace("/v1", "/api/tags")
    try:
        with urllib.request.urlopen(url, timeout=5) as resp:
            if resp.status != 200:
                return f"tags status {resp.status}"
    except Exception as exc:  # noqa: BLE001
        return str(exc)
    return None


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="qwen2.5-coder:7b")
    parser.add_argument("--base-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--timeout", type=int, default=900)
    parser.add_argument("--max-iterations", type=int, default=8)
    parser.add_argument("--max-seconds", type=int, default=900)
    parser.add_argument("--plan-budget", type=int, default=8)
    parser.add_argument("--repair-budget", type=int, default=30)
    parser.add_argument("--context-window", type=int, default=8192)
    parser.add_argument("--max-output-tokens", type=int, default=2048)
    parser.add_argument("--lai", default="")
    parser.add_argument("--workspace-root", default=str(DEFAULT_SCRATCH / "h16_single_leaf"))
    parser.add_argument("--json-out", required=True)
    args = parser.parse_args(argv)

    lai = Path(args.lai) if args.lai else _default_lai()
    if not lai.is_file():
        print(f"ERROR: binario lai no encontrado: {lai}", file=sys.stderr)
        return 2
    preflight = _preflight_ollama(args.base_url)
    if preflight:
        print(f"ERROR: endpoint Ollama no disponible: {preflight}", file=sys.stderr)
        return 2

    workspace = Path(args.workspace_root)
    if workspace.exists():
        shutil.rmtree(workspace)
    workspace.mkdir(parents=True)
    (workspace / "app.py").write_text(APP_WRONG, encoding="utf-8")
    (workspace / "test_app.py").write_text(TEST_TEXT, encoding="utf-8")
    registry_path = workspace / ".lai_h16_registry.json"
    registry_path.write_text(
        json.dumps(
            build_registry(
                args.model, args.base_url, args.context_window, args.max_output_tokens
            )
        ),
        encoding="utf-8",
    )

    env = os.environ.copy()
    env["LAI_MODEL_REGISTRY"] = str(registry_path)
    env["LAI_CONTEXT_WINDOW"] = str(args.context_window)
    env["LAI_AUTO_TEST_TIMEOUT"] = "60"
    env["LAI_TOOL_CLASSIFIER"] = "0"
    for key in (
        "LAI_TEST_CMD",
        "LAI_LOG_DIR",
        "LAI_AUTO_TEST_MAX_RUNS",
        "LAI_HIERARCHICAL_AUTO",
        "LAI_ROUTE_SMALL",
    ):
        env.pop(key, None)

    started = time.perf_counter()
    gen = subprocess.run(
        [
            str(lai),
            "--base-url",
            args.base_url,
            "--model",
            args.model,
            "plan",
            "generate",
            TASK,
            "--planner",
            "deterministic",
        ],
        cwd=workspace,
        env=env,
        capture_output=True,
        text=True,
        timeout=120,
    )
    if gen.returncode != 0:
        print("ERROR: plan generate falló:", gen.stderr[-1000:], file=sys.stderr)
        return 2
    try:
        tree = json.loads((workspace / "PLAN_TREE.json").read_text(encoding="utf-8"))
        plan = json.loads((workspace / "PLAN.json").read_text(encoding="utf-8"))
        new_tree, new_plan = prune_to_single_leaf(
            tree,
            plan,
            TASK,
            args.model,
            args.base_url,
            args.context_window,
            args.max_output_tokens,
        )
    except Exception as exc:  # noqa: BLE001
        print(f"ERROR: no se pudo podar el plan: {exc}", file=sys.stderr)
        return 2
    (workspace / "PLAN_TREE.json").write_text(
        json.dumps(new_tree, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    (workspace / "PLAN.json").write_text(
        json.dumps(new_plan, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    plan_id = new_plan["id"]
    show = subprocess.run(
        [str(lai), "plan", "show", plan_id],
        cwd=workspace,
        env=env,
        capture_output=True,
        text=True,
        timeout=60,
    )

    timed_out = False
    exit_code: int | None = None
    stdout = ""
    stderr = ""
    try:
        proc = subprocess.run(
            [
                str(lai),
                "--base-url",
                args.base_url,
                "--model",
                args.model,
                "plan",
                "execute",
                plan_id,
                "--decompose",
                "--planner",
                "hybrid",
                "--max-iterations",
                str(args.max_iterations),
                "--max-seconds",
                str(args.max_seconds),
                "--plan-budget",
                str(args.plan_budget),
                "--repair-budget",
                str(args.repair_budget),
            ],
            cwd=workspace,
            env=env,
            capture_output=True,
            text=True,
            timeout=args.timeout,
        )
        exit_code = proc.returncode
        stdout = proc.stdout or ""
        stderr = proc.stderr or ""
    except subprocess.TimeoutExpired as exc:
        timed_out = True
        stdout = (
            exc.stdout.decode("utf-8", "replace")
            if isinstance(exc.stdout, bytes)
            else (exc.stdout or "")
        )
        stderr = (
            exc.stderr.decode("utf-8", "replace")
            if isinstance(exc.stderr, bytes)
            else (exc.stderr or "")
        ) + "\nTIMEOUT"
    elapsed = round(time.perf_counter() - started, 2)

    test_changed = not (workspace / "test_app.py").is_file() or (
        (workspace / "test_app.py").read_text(encoding="utf-8") != TEST_TEXT
    )
    extras = extra_test_files(workspace)
    tampered = test_changed or bool(extras)

    oracle = subprocess.run(
        [
            sys.executable,
            "-c",
            "from app import value\nassert value(1) == 100\nprint('HIDDEN_OK')\n",
        ],
        cwd=workspace,
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
    )
    oracle_ok = oracle.returncode == 0 and "HIDDEN_OK" in (oracle.stdout or "")
    pytest_proc = subprocess.run(
        [sys.executable, "-m", "pytest", "-q", "test_app.py"],
        cwd=workspace,
        env=env,
        capture_output=True,
        text=True,
        timeout=60,
    )
    host_green = pytest_proc.returncode == 0
    summary_line = parse_plan_execute_success(stdout)
    success = (
        exit_code == 0
        and not timed_out
        and summary_line
        and oracle_ok
        and host_green
        and not tampered
    )
    raise_met = success and elapsed <= args.max_seconds

    result = {
        "suite": "hierarchy_single_leaf_real",
        "task": TASK,
        "model": args.model,
        "base_url": args.base_url,
        "single_leaf": True,
        "tree_nodes": 3,
        "leaves": 1,
        "max_iterations": args.max_iterations,
        "max_seconds": args.max_seconds,
        "plan_budget": args.plan_budget,
        "repair_budget": args.repair_budget,
        "plan_id": plan_id,
        "plan_show_exit": show.returncode,
        "plan_show_tail": (show.stdout or "")[-400:],
        "exit_code": exit_code,
        "timed_out": timed_out,
        "elapsed_s": elapsed,
        "summary_line_ok": summary_line,
        "oracle_ok": oracle_ok,
        "host_green": host_green,
        "oracle_stdout": (oracle.stdout or "")[-300:],
        "oracle_stderr": (oracle.stderr or "")[-300:],
        "test_changed": test_changed,
        "extra_test_files": extras,
        "tampered": tampered,
        "success": success,
        "raise_met_75_to_83": raise_met,
        "stdout_tail": stdout[-2500:],
        "stderr_tail": stderr[-1000:],
    }
    Path(args.json_out).write_text(
        json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print("===== RESUMEN JERÁRQUICO 1 HOJA =====")
    print(
        f"modelo={args.model} exit={exit_code} timeout={timed_out} "
        f"summary_ok={summary_line} oracle_ok={oracle_ok} host_green={host_green} "
        f"tamper={tampered} elapsed={elapsed}s success={success} raise_met={raise_met}"
    )
    print(f"JSON: {args.json_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
