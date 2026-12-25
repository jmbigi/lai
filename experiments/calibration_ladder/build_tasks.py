#!/usr/bin/env python3
"""Construye la escalera de dificultad calibrada (Regla 35).

Idea: tareas de reparación **reales** sobre código público del proyecto, con
tests **públicos** (nada de tests ocultos de SWE-bench), generadas por mutación
determinista y validadas:

    1. el original pasa el test;
    2. el mutante lo hace fallar (test con capacidad de detección);
    3. la dificultad se gradúa por número de mutaciones y contexto revelado.

Niveles:
    L1  1 mutación  + función mutada + mensaje de fallo
    L2  2 mutaciones + test público completo
    L3  3 mutaciones + cabecera del módulo (imports/constantes)

El resultado (`tasks.jsonl`) es un banco de DESARROLLO: no sustituye la puerta
SWE de 29 tareas ni sube la nota 14. Sirve para encontrar un nivel donde la
referencia acierte ~50 % y medir ahí el modelo local (Regla 35).

Uso:
    python3 experiments/calibration_ladder/build_tasks.py --out experiments/calibration_ladder/tasks.jsonl
"""

from __future__ import annotations

import argparse
import ast
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
IGNORE = shutil.ignore_patterns(
    ".git", ".venv", "__pycache__", "node_modules", "target", "sessions", "*.gguf", "data"
)
# Copia mínima: el repo completo incluye repos de Django (~10 GB) y adaptadores
# y agota /tmp. Solo se necesitan los módulos bajo prueba, sus tests y la config.
SUBSET_DIRS = ("scripts", "tests", "swebench", "DOCS", ".docs")
SUBSET_FILES = (
    "pyproject.toml",
    "conftest.py",
    "pytest.ini",
    "setup.cfg",
    "tox.ini",
    "DOCUMENTACION_REGLAS.md",
    "CHECKLIST_ENTREGA.md",
    "AGENTS.md",
    "README.md",
    "CHANGELOG.md",
    "Makefile",
    "ESTADO_ACTUAL.md",
    "ROADMAP_STATUS_TABLE.md",
)


def copy_subset(dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    for name in SUBSET_DIRS:
        src = ROOT / name
        if src.is_dir():
            shutil.copytree(
                src,
                dest / name,
                ignore=shutil.ignore_patterns(
                    "__pycache__", "*.pyc", "bin", "data", "logs", "target", "*.gguf"
                ),
            )
    for name in SUBSET_FILES:
        src = ROOT / name
        if src.is_file():
            shutil.copy2(src, dest / name)

TARGETS: list[tuple[str, str, str]] = [
    ("scripts/check_metarules.py", "reference_threshold_errors", "tests/test_reference_threshold.py"),
    ("scripts/check_tests.py", "early_return_before_assert", "tests/test_check_tests.py"),
    ("scripts/check_tests.py", "function_body", "tests/test_check_tests.py"),
    ("scripts/paired_power.py", "reject_threshold", "tests/test_paired_power.py"),
    ("scripts/paired_power.py", "power_at", "tests/test_paired_power.py"),
    ("scripts/paired_power.py", "n_required", "tests/test_paired_power.py"),
    ("scripts/ood_confirm.py", "wilson", "tests/test_ood_confirm.py"),
    ("scripts/ood_confirm.py", "family_of", "tests/test_ood_confirm.py"),
    ("scripts/merge_ab_arms.py", "merge", "tests/test_merge_ab_arms.py"),
    ("scripts/evaluate_localizer.py", "wilson_interval", "tests/test_evaluate_localizer.py"),
    ("scripts/evaluate_localizer.py", "rank_of_first_gold", "tests/test_evaluate_localizer.py"),
    ("scripts/osv_audit.py", "chunked", "tests/test_osv_audit.py"),
    ("scripts/osv_audit.py", "build_queries", "tests/test_osv_audit.py"),
    ("scripts/progress_review.py", "score_deltas", "tests/test_progress_review.py"),
]

MUTATIONS: list[tuple[re.Pattern[str], str]] = [
    (re.compile(r"(?<![<>=!])=="), "!="),
    (re.compile(r"!="), "=="),
    (re.compile(r"<="), "<"),
    (re.compile(r">="), ">"),
    (re.compile(r"(?<=\s)and(?=\s)"), " or "),
    (re.compile(r"(?<=\s)or(?=\s)"), " and "),
    (re.compile(r"\bTrue\b"), "False"),
    (re.compile(r"(?<![\w.])(\d+)(?![\w.])"), None),  # None = n+1
]


def run_test(root: Path, test_file: str) -> int:
    proc = subprocess.run(
        [sys.executable, "-m", "pytest", test_file, "-q", "--no-header", "-x"],
        cwd=str(root),
        capture_output=True,
        text=True,
        timeout=300,
    )
    return proc.returncode


def test_output(root: Path, test_file: str) -> str:
    proc = subprocess.run(
        [sys.executable, "-m", "pytest", test_file, "-q", "--no-header", "-x"],
        cwd=str(root),
        capture_output=True,
        text=True,
        timeout=300,
    )
    return (proc.stdout + proc.stderr)[-1200:]


def function_span(code: str, name: str) -> tuple[int, int]:
    tree = ast.parse(code)
    for node in tree.body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name == name:
            assert node.lineno and node.end_lineno
            return node.lineno, node.end_lineno
    raise SystemExit(f"función {name} no encontrada")


def function_text(code: str, name: str) -> str:
    start, end = function_span(code, name)
    return "\n".join(code.splitlines()[start - 1 : end])


def candidates(fn_src: str) -> list[tuple[int, int, str]]:
    """Sitios de mutación válidos (no tocan comentarios ni cadenas)."""
    protected: list[tuple[int, int]] = []
    try:
        ast.parse(fn_src)
    except SyntaxError:
        return []
    # Protege comentarios y literales de cadena por línea.
    lines = fn_src.splitlines()
    offset = 0
    for line in lines:
        stripped = line.lstrip()
        if stripped.startswith("#"):
            protected.append((offset, offset + len(line)))
        for match in re.finditer(r"'[^']*'|\"[^\"]*\"", line):
            protected.append((offset + match.start(), offset + match.end()))
        offset += len(line) + 1

    def blocked(pos: int) -> bool:
        return any(start <= pos < end for start, end in protected)

    sites: list[tuple[int, int, str]] = []
    for pattern, replacement in MUTATIONS:
        for match in pattern.finditer(fn_src):
            if blocked(match.start()):
                continue
            if replacement is None:
                try:
                    new = str(int(match.group(1)) + 1)
                except ValueError:
                    continue
            else:
                new = replacement
            if new == match.group(0):
                continue
            sites.append((match.start(), match.end(), new))
    return sites


def apply_mutations(fn_src: str, picks: list[tuple[int, int, str]]) -> str:
    result = fn_src
    for start, end, new in sorted(picks, key=lambda item: item[0], reverse=True):
        result = result[:start] + new + result[end:]
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", default=str(Path(__file__).with_name("tasks.jsonl")))
    parser.add_argument("--workdir", default="")
    args = parser.parse_args()

    work = Path(args.workdir) if args.workdir else Path(tempfile.mkdtemp(prefix="ladder_"))
    if work.exists():
        shutil.rmtree(work)
    print(f"copiando subconjunto a {work} ...", flush=True)
    copy_subset(work)

    tasks: list[dict] = []
    original_text: dict[str, str] = {}
    try:
        for module_rel, fn_name, test_rel in TARGETS:
            module_path = work / module_rel
            original = module_path.read_text(encoding="utf-8")
            original_text[module_rel] = original
            if run_test(work, test_rel) != 0:
                print(f"SKIP {module_rel}::{fn_name}: el test no pasa en el original", file=sys.stderr)
                continue
            fn_src = function_text(original, fn_name)
            sites = candidates(fn_src)
            if not sites:
                print(f"SKIP {module_rel}::{fn_name}: sin sitios de mutación", file=sys.stderr)
                continue
            # Solo se usan mutaciones que el test público DETECTA (capacidad real).
            killing: list[tuple[int, int, str]] = []
            for site in sites:
                mutant = apply_mutations(fn_src, [site])
                try:
                    ast.parse(mutant)
                except SyntaxError:
                    continue
                module_path.write_text(original.replace(fn_src, mutant, 1), encoding="utf-8")
                try:
                    detected = run_test(work, test_rel) != 0
                finally:
                    module_path.write_text(original, encoding="utf-8")
                if detected:
                    killing.append(site)
            if not killing:
                print(f"SKIP {module_rel}::{fn_name}: ningún mutante detectado", file=sys.stderr)
                continue
            for level in (1, 2, 3):
                picks = killing[:level]
                if len(picks) < level:
                    continue
                mutant = apply_mutations(fn_src, picks)
                try:
                    ast.parse(mutant)
                except SyntaxError:
                    continue
                module_path.write_text(original.replace(fn_src, mutant, 1), encoding="utf-8")
                try:
                    failing = run_test(work, test_rel) != 0
                    tail = test_output(work, test_rel) if failing else ""
                finally:
                    module_path.write_text(original, encoding="utf-8")
                if not failing:
                    print(f"SKIP {module_rel}::{fn_name} L{level}: combinación no detectada", file=sys.stderr)
                    continue
                header_lines = original.splitlines()[: function_span(original, fn_name)[0] - 1]
                tasks.append(
                    {
                        "id": f"{Path(module_rel).stem}-{fn_name}-L{level}",
                        "level": level,
                        "module": module_rel,
                        "function": fn_name,
                        "test_file": test_rel,
                        "mutant_function": mutant,
                        "gold_function": fn_src,
                        "failure_tail": tail,
                        "module_header": "\n".join(header_lines),
                        "test_source": (work / test_rel).read_text(encoding="utf-8")[:4000],
                    }
                )
                print(f"OK  {module_rel}::{fn_name} L{level} ({len(picks)} mutaciones)", flush=True)
    finally:
        shutil.rmtree(work, ignore_errors=True)

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8", newline="\n") as handle:
        for task in tasks:
            handle.write(json.dumps(task, ensure_ascii=False) + "\n")
    counts: dict[int, int] = {}
    for task in tasks:
        counts[task["level"]] = counts.get(task["level"], 0) + 1
    print(f"tareas: {len(tasks)}  niveles: {counts}  -> {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
