#!/usr/bin/env python3
"""Genera datos de recuperación reales (fallo del alumno -> corrección verificada).

Para cada tarea del banco de entrenamiento (familias de FLYWHEEL, disjuntas de
los bancos OOD L1/L2):

1. El alumno (v10) intenta resolverla. Si acierta, no hay nada que recuperar.
2. Si falla, se captura la salida real del test.
3. El profesor local recibe el proyecto roto y esa salida, y propone una
   corrección.
4. Solo si la corrección pasa el test oculto se guarda un ejemplo de
   recuperación (prompt con el fallo real + llamada verificada del profesor).

No se inventan fallos ni correcciones: cada fila está respaldada por una
ejecución real y un test que pasa.

Uso:
    python3 scripts/recovery_flywheel.py --n 60 \
      --out experiments/especializacion/data/recovery_v11.jsonl
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import random
import shlex
import shutil
import subprocess
import sys
import time
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from agentic_family_bank import FLYWHEEL  # noqa: E402
from data_flywheel import LAI, make_bank_task, tool_calls_from_log  # noqa: E402

MUTATION_TOOLS = ("write_file", "edit", "replace_lines")


def row_key(row: dict) -> str:
    return hashlib.sha256(
        (row.get("prompt", "") + "\0" + row.get("completion", "")).encode("utf-8")
    ).hexdigest()


def append_unique(path: Path, row: dict, seen: set[str]) -> bool:
    """Añade la fila al JSONL solo si no estaba; flush inmediato."""
    key = row_key(row)
    if key in seen:
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(row, ensure_ascii=False) + "\n")
        handle.flush()
    seen.add(key)
    return True


def lai_env(check: Path) -> dict[str, str]:
    env = os.environ.copy()
    env.update(
        {
            "LAI_CONTEXT_WINDOW": "16384",
            "LAI_AUTO_TEST_TIMEOUT": "30",
            "LAI_TOOL_CLASSIFIER": "0",
            "LAI_MEMORY_INJECT": "0",
            "LAI_TEMPERATURE": "0",
            "LAI_TEST_CMD": f"{shlex.quote(sys.executable)} {shlex.quote(str(check))}",
        }
    )
    return env


def run_lai(
    workspace: Path,
    check: Path,
    task: str,
    base_url: str,
    model: str,
    max_iterations: int,
    timeout: int,
    log_path: Path,
) -> bool:
    """Ejecuta `lai auto`; devuelve False si agota el timeout."""
    with log_path.open("w", encoding="utf-8") as handle:
        try:
            subprocess.run(
                [
                    str(LAI), "--base-url", base_url, "--model", model, "auto", task,
                    "--max-iterations", str(max_iterations), "--profile", "atomic",
                ],
                cwd=workspace,
                env=lai_env(check),
                stdout=handle,
                stderr=subprocess.STDOUT,
                timeout=timeout,
            )
        except subprocess.TimeoutExpired:
            return False
    return True


def run_test(workspace: Path, check: Path) -> tuple[bool, str]:
    proc = subprocess.run(
        [sys.executable, str(check)], cwd=workspace, capture_output=True, text=True, timeout=120
    )
    output = (proc.stdout + proc.stderr).strip()
    return (proc.returncode == 0 and "HIDDEN_OK" in proc.stdout), output


def first_mutation(log_path: Path):
    for name, args in tool_calls_from_log(log_path):
        if name in MUTATION_TOOLS:
            return name, args
    return None


def build_recovery_prompt(task: str, target: str, broken: str, failure: str) -> str:
    return (
        f"Usuario: {task}\n\n"
        f"Tu intento anterior dejó el archivo {target} así:\n{broken}\n\n"
        f"El test falló con:\n{failure}\n\n"
        "Corrige la implementación y escribe el archivo de nuevo.\n"
        "Asistente: "
    )


def generate_specs(seed: int, n: int) -> list[dict]:
    """Genera ``n`` tareas del banco FLYWHEEL (familias ya vistas en entrenamiento).

    Hay 50 familias; para n > 50 se repiten familias con otra muestra, sin tocar
    los bancos OOD L1/L2 (disjuntos por construcción).
    """
    rng = random.Random(seed)
    specs = [make_bank_task(rng, family) for family in FLYWHEEL]
    while len(specs) < n:
        specs.append(make_bank_task(rng, rng.choice(FLYWHEEL)))
    rng.shuffle(specs)
    return specs[:n]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--n", type=int, default=60)
    parser.add_argument("--seed", type=int, default=20261220)
    parser.add_argument("--student-url", default="http://127.0.0.1:18082/v1")
    parser.add_argument("--student-model", default="v10-0.5b")
    parser.add_argument("--teacher-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--teacher-model", default="qwen2.5-coder:7b")
    parser.add_argument("--max-iterations", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument(
        "--deadline-s", type=int, default=0,
        help="Corta la campaña tras N segundos y conserva las filas ya verificadas (0 = sin límite)",
    )
    parser.add_argument(
        "--out",
        default=str(ROOT / "experiments" / "especializacion" / "data" / "recovery_v11.jsonl"),
    )
    parser.add_argument(
        "--stats-out",
        default=str(ROOT / "experiments" / "especializacion" / "data" / "recovery_v11_stats.json"),
    )
    parser.add_argument("--dry-run", action="store_true", help="Solo genera y valida tareas")
    args = parser.parse_args()

    specs = generate_specs(args.seed, args.n)
    if args.dry_run:
        for spec in specs[:5]:
            print(spec["family"], "->", spec["task"][:60])
        print(f"dry-run OK: {len(specs)} tareas, {len({s['family'] for s in specs})} familias")
        return 0

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    existing: list[dict] = []
    if out.exists():
        existing = [
            json.loads(line) for line in out.read_text(encoding="utf-8").splitlines() if line.strip()
        ]
    seen = {row_key(row) for row in existing}

    rows: list[dict] = []
    stats = {
        "tasks": len(specs),
        "student_passed": 0,
        "student_timeout": 0,
        "teacher_failed": 0,
        "no_mutation": 0,
        "recovery_rows": 0,
    }

    started = time.monotonic()
    for index, spec in enumerate(specs, 1):
        if args.deadline_s and time.monotonic() - started > args.deadline_s:
            stats["deadline_hit"] = True
            print(f"deadline de {args.deadline_s}s alcanzado; se conservan las filas verificadas", flush=True)
            break
        with tempfile.TemporaryDirectory(prefix="rec_ws_") as ws_tmp, \
             tempfile.TemporaryDirectory(prefix="rec_h_") as hidden_tmp, \
             tempfile.TemporaryDirectory(prefix="rec_t_") as teacher_tmp:
            ws, hidden = Path(ws_tmp), Path(hidden_tmp)
            teacher_ws = Path(teacher_tmp)
            for name, content in spec["files"].items():
                (ws / name).write_text(content, encoding="utf-8")
            check = hidden / "check.py"
            check.write_text(spec["check"], encoding="utf-8")

            student_log = hidden / "student.log"
            completed = run_lai(
                ws, check, spec["task"], args.student_url, args.student_model,
                args.max_iterations, args.timeout, student_log,
            )
            if not completed:
                stats["student_timeout"] += 1
                print(f"{index}/{len(specs)} alumno timeout", flush=True)
                continue
            passed, failure = run_test(ws, check)
            if passed:
                stats["student_passed"] += 1
                print(f"{index}/{len(specs)} alumno ya acierta", flush=True)
                continue

            # El profesor trabaja sobre el proyecto roto que dejó el alumno.
            shutil.copytree(ws, teacher_ws, dirs_exist_ok=True)
            teacher_task = (
                f"{spec['task']}\n\n"
                "Un intento previo falló con esta salida del test:\n"
                f"{failure}\n"
                "Corrige la implementación y escribe el archivo de nuevo."
            )
            teacher_log = hidden / "teacher.log"
            teacher_completed = run_lai(
                teacher_ws, check, teacher_task, args.teacher_url, args.teacher_model,
                args.max_iterations, args.timeout, teacher_log,
            )
            if not teacher_completed:
                stats["teacher_failed"] += 1
                print(f"{index}/{len(specs)} profesor timeout", flush=True)
                continue
            teacher_passed, _ = run_test(teacher_ws, check)
            if not teacher_passed:
                stats["teacher_failed"] += 1
                print(f"{index}/{len(specs)} profesor no corrige", flush=True)
                continue
            mutation = first_mutation(teacher_log)
            if mutation is None:
                stats["no_mutation"] += 1
                print(f"{index}/{len(specs)} sin mutación", flush=True)
                continue
            name, mutation_args = mutation
            target = str(mutation_args.get("path") or next(iter(spec["files"])))
            broken_path = ws / target
            broken = broken_path.read_text(encoding="utf-8", errors="replace") if broken_path.is_file() else ""
            row = {
                "prompt": build_recovery_prompt(spec["task"], target, broken, failure),
                "completion": json.dumps({"tool": name, "args": mutation_args}, ensure_ascii=False),
                "kind": spec["kind"],
                "family": spec["family"],
                "source": "recovery_student_fail_teacher_fix",
            }
            if append_unique(out, row, seen):
                rows.append(row)
                stats["recovery_rows"] += 1
                print(f"{index}/{len(specs)} recuperación {stats['recovery_rows']}", flush=True)
            else:
                print(f"{index}/{len(specs)} duplicada, omitida", flush=True)

    stats_path = Path(args.stats_out)
    stats_path.write_text(json.dumps(stats, indent=2) + "\n", encoding="utf-8")
    print(f"filas de recuperación: {len(rows)} -> {out}")
    print(json.dumps(stats, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
