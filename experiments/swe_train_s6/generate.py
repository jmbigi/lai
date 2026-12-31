#!/usr/bin/env python3
"""S6.1: repara bugs inyectados en módulos Python reales del repo.

Toma módulos con tests ejecutables, inyecta una mutación AST (operador,
comparación, constante, retorno o condición), ejecuta el test real y conserva
la tarea solo si el test falla y la referencia lo devuelve a verde.

Split por módulo: train usa estimate/compare/registry; held-out usa
bestof_metrics/locate_hint. No se entrena con SWE-bench.
"""

from __future__ import annotations

import ast
import copy
import difflib
import json
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
SWE = ROOT / "swebench"
OUT = Path(__file__).resolve().parent
sys.path.insert(0, str(SWE))

import scoped_repair  # noqa: E402  (núcleo probado en swebench/test_scoped_repair.py)

TRAIN_MODULES = [
    ("estimate.py", "test_estimate.py"),
    ("compare.py", "test_compare.py"),
    ("registry.py", "test_registry.py"),
]
HELD_MODULES = [
    ("bestof_metrics.py", "test_bestof_metrics.py"),
    ("locate_hint.py", "test_locate_hint.py"),
]


def copy_py(src: Path, dst: Path) -> None:
    for path in src.glob("*.py"):
        shutil.copy2(path, dst / path.name)


def run_test(tmp: Path, test_file: str, timeout: int = 20) -> tuple[bool, str]:
    proc = subprocess.run(
        [sys.executable, "-m", "pytest", "-x", "-q", test_file],
        cwd=tmp,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    return proc.returncode == 0, (proc.stdout + proc.stderr)[-500:]


def mutation_for(node: ast.AST):
    """Devuelve una copia mutada del nodo, o None si no es mutable."""
    if isinstance(node, ast.BinOp):
        ops = [ast.Add, ast.Sub, ast.Mult, ast.Div, ast.FloorDiv, ast.Mod, ast.Pow]
        current = type(node.op)
        candidates = [op for op in ops if op is not current]
        for op in candidates[:3]:
            new = copy.deepcopy(node)
            new.op = op()
            yield new
    elif isinstance(node, ast.Compare):
        if len(node.ops) != 1:
            return
        ops = [ast.Lt, ast.LtE, ast.Gt, ast.GtE, ast.Eq, ast.NotEq]
        current = type(node.ops[0])
        for op in [x for x in ops if x is not current][:3]:
            new = copy.deepcopy(node)
            new.ops = [op()]
            yield new
    elif isinstance(node, ast.BoolOp):
        new = copy.deepcopy(node)
        new.op = ast.Or() if isinstance(node.op, ast.And) else ast.And()
        yield new
    elif isinstance(node, ast.Constant):
        if isinstance(node.value, bool):
            new = copy.deepcopy(node)
            new.value = not node.value
            yield new
        elif isinstance(node.value, (int, float)):
            for delta in (1, -1):
                new = copy.deepcopy(node)
                new.value = node.value + delta
                yield new
        elif isinstance(node.value, str) and node.value:
            new = copy.deepcopy(node)
            new.value = node.value + "x"
            yield new
    elif isinstance(node, ast.Return):
        if node.value is not None:
            new = copy.deepcopy(node)
            new.value = ast.Constant(value=None)
            yield new


def splice_node(original: str, node: ast.AST, replacement: ast.AST) -> str | None:
    """Sustituye solo el segmento del nodo, conservando el resto del formato."""
    if not hasattr(node, "end_lineno") or node.end_lineno is None:
        return None
    lines = original.splitlines(True)
    start = sum(len(line) for line in lines[: node.lineno - 1]) + node.col_offset
    end = sum(len(line) for line in lines[: node.end_lineno - 1]) + node.end_col_offset
    new_text = ast.unparse(replacement)
    return original[:start] + new_text + original[end:]


def collect_nodes(tree: ast.AST):
    out = []
    for node in ast.walk(tree):
        if isinstance(node, (ast.BinOp, ast.Compare, ast.BoolOp, ast.Constant, ast.Return)):
            if isinstance(node, ast.Constant) and not isinstance(node.value, (bool, int, float, str)):
                continue
            out.append(node)
    return out


def enclosing_function(tree: ast.AST, lineno: int) -> tuple[str, int, int] | None:
    best = None
    for node in ast.walk(tree):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            start = node.lineno
            end = getattr(node, "end_lineno", start)
            if start <= lineno <= end:
                if best is None or start > best[1]:
                    best = (node.name, start, end)
    return best


def make_diff(buggy: str, correct: str, file_name: str) -> str:
    return "".join(
        difflib.unified_diff(
            buggy.splitlines(True),
            correct.splitlines(True),
            fromfile="a/" + file_name,
            tofile="b/" + file_name,
        )
    )


def function_source(code: str, name: str) -> str | None:
    """Devuelve el código de la función `name` dentro de `code` (con decoradores)."""
    tree = ast.parse(code)
    lines = code.splitlines(keepends=True)
    for node in tree.body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name == name:
            start = min([node.lineno] + [d.lineno for d in node.decorator_list])
            end = node.end_lineno or node.lineno
            return "".join(lines[start - 1 : end]).rstrip("\n") + "\n"
    return None


def scoped_row(
    task: dict, func: str, buggy: str, correct: str, family: str, context: str = "compact"
) -> dict | None:
    """Fila de entrenamiento con la MISMA granularidad que el arnés de inferencia.

    Prompt = `scoped_repair.build_prompt` (paridad exacta con evaluación);
    completion = función corregida completa.
    """
    completion = function_source(correct, func)
    if not completion:
        return None
    return {
        "prompt": scoped_repair.build_prompt(task, buggy, func, "", context=context),
        "completion": completion,
        "family": family,
        "context": context,
    }


def prompt_for(file_name: str, func: str, test_file: str, block: str) -> str:
    return (
        f"Repositorio: {file_name}\n"
        f"Issue: corrige la función `{func}`; el test `{test_file}` falla.\n\n"
        f"Código actual (fragmento):\n```python\n{block}```\n"
        "Devuelve SOLO un diff unified que corrija el issue, con cabeceras "
        f"`--- a/{file_name}` y `+++ b/{file_name}`. No expliques."
    )


def generate_for_module(
    module: str, test_file: str, cap: int, tmp: Path
) -> list[dict]:
    source_path = SWE / module
    target_path = tmp / module
    original = source_path.read_text(encoding="utf-8")
    target_path.write_text(original, encoding="utf-8")
    baseline_ok, baseline_out = run_test(tmp, test_file)
    if not baseline_ok:
        print(f"AVISO {module}: baseline no verde, se omite ({baseline_out[-120:]!r})", flush=True)
        return []
    tree = ast.parse(original)
    lines = original.splitlines()
    nodes = collect_nodes(tree)
    rows = []
    seen = set()
    for index, node in enumerate(nodes):
        func_info = enclosing_function(tree, getattr(node, "lineno", 10**9))
        if not func_info:
            continue
        func, start, end = func_info
        for replacement in mutation_for(node):
            mutated = splice_node(original, node, replacement)
            if mutated is None:
                continue
            try:
                ast.parse(mutated)
            except SyntaxError:
                continue
            if mutated == original or mutated in seen:
                continue
            seen.add(mutated)
            target_path.write_text(mutated, encoding="utf-8")
            try:
                passed, output = run_test(tmp, test_file)
            except subprocess.TimeoutExpired:
                passed, output = True, "timeout"
            finally:
                target_path.write_text(original, encoding="utf-8")
            if passed:
                continue
            block = "\n".join(lines[start - 1:end])
            diff = make_diff(mutated, original, module)
            if not diff:
                continue
            rows.append(
                {
                    "id": f"{module[:-3]}-{len(rows):03d}",
                    "family": module[:-3],
                    "file": module,
                    "func": func,
                    "test_file": test_file,
                    "prompt": prompt_for(module, func, test_file, block),
                    "diff": diff,
                    "buggy": mutated,
                    "correct": original,
                }
            )
            if len(rows) >= cap:
                return rows
    return rows


def main() -> int:
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--train-cap", type=int, default=20)
    parser.add_argument(
        "--train-modules",
        default=None,
        help="Lista 'modulo.py:test_modulo.py,...' (por defecto TRAIN_MODULES).",
    )
    parser.add_argument("--test-cap", type=int, default=10)
    parser.add_argument(
        "--scoped-out",
        default=None,
        help="Escribe train/val con granularidad de función (prompt del arnés, completion = función).",
    )
    parser.add_argument(
        "--skip-held",
        action="store_true",
        help="No regenera las tareas held-out (ya existen y no se deben tocar).",
    )
    args = parser.parse_args()
    all_train = []
    all_test = []
    with tempfile.TemporaryDirectory(prefix="s6gen_") as raw:
        tmp = Path(raw)
        copy_py(SWE, tmp)
        train_modules = TRAIN_MODULES
        if args.train_modules:
            train_modules = [tuple(x.split(":")) for x in args.train_modules.split(",") if x.strip()]
        for module, test_file in train_modules:
            rows = generate_for_module(module, test_file, args.train_cap, tmp)
            all_train.extend(rows)
            print(module, "tasks", len(rows), flush=True)
        if not args.skip_held:
            for module, test_file in HELD_MODULES:
                rows = generate_for_module(module, test_file, args.test_cap, tmp)
                all_test.extend(rows)
                print(module, "held-out tasks", len(rows), flush=True)
    # Guardar test con el repo real para poder aplicar el diff y ejecutar pytest.
    repo_files = {p.name: p.read_text(encoding="utf-8") for p in SWE.glob("*.py")}
    random.Random(20261223).shuffle(all_train)
    n_val = max(1, len(all_train) // 10)
    val, train = all_train[:n_val], all_train[n_val:]

    if args.scoped_out:
        def scoped_rows(rows: list[dict]) -> list[dict]:
            out = []
            for r in rows:
                task = {"file": r["file"], "test_file": r["test_file"]}
                row = scoped_row(task, r["func"], r["buggy"], r["correct"], r["family"])
                if row:
                    out.append(row)
            return out

        scoped_train = scoped_rows(train)
        scoped_val = scoped_rows(val)
        out_path = Path(args.scoped_out)
        if not out_path.is_absolute():
            out_path = OUT / out_path
        out_path.parent.mkdir(parents=True, exist_ok=True)
        (out_path.parent / (out_path.stem + "_train.jsonl")).write_text(
            "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in scoped_train), encoding="utf-8"
        )
        (out_path.parent / (out_path.stem + "_val.jsonl")).write_text(
            "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in scoped_val), encoding="utf-8"
        )
        print(f"scoped_train={len(scoped_train)} scoped_val={len(scoped_val)} -> {out_path.parent}")
    if args.scoped_out:
        # No se sobrescriben los ficheros de la campaña S6 original.
        return 0
    (OUT / "train.jsonl").write_text(
        "".join(
            json.dumps({"prompt": r["prompt"], "completion": r["diff"], "family": r["family"]}, ensure_ascii=False) + "\n"
            for r in train
        ),
        encoding="utf-8",
    )
    (OUT / "val.jsonl").write_text(
        "".join(
            json.dumps({"prompt": r["prompt"], "completion": r["diff"], "family": r["family"]}, ensure_ascii=False) + "\n"
            for r in val
        ),
        encoding="utf-8",
    )
    (OUT / "test_tasks.jsonl").write_text(
        "".join(
            json.dumps(
                {
                    "id": r["id"],
                    "family": r["family"],
                    "file": r["file"],
                    "prompt": r["prompt"],
                    "diff": r["diff"],
                    "buggy": r["buggy"],
                    "correct": r["correct"],
                    "test_file": r["test_file"],
                    "repo_files": repo_files,
                },
                ensure_ascii=False,
            )
            + "\n"
            for r in all_test
        ),
        encoding="utf-8",
    )
    print(f"train={len(train)} val={len(val)} test={len(all_test)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
