#!/usr/bin/env python3
"""Suite held-out de generalización de la Regla 39 (creación + edición).

Reutiliza las utilidades deterministas de `scripts/check_regla39_hola.py`:
`derive_task_target`, `run_lai`, `run_python`, `wait_health`, `sha256_file`.
Levanta un servidor local loopback (sin nube), ejecuta cada par en su propio
workspace, registra pasos y pares con intervalos de Wilson 95% y devuelve
código 0 solo si todos los pares son ok (criterio pre-registrado).
"""
from __future__ import annotations

import argparse
import json
import math
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "scripts"))
import check_regla39_hola as hola  # noqa: E402

DEFAULT_SUITE = REPO / "experiments/especializacion/regla39_suite_generalizacion.json"
DEFAULT_ADAPTER = REPO / "experiments/especializacion/adapter-v15-stop"
DEFAULT_VENV_PY = hola.DEFAULT_VENV_PY
DEFAULT_LAI = hola.DEFAULT_LAI
BASE_MODEL = hola.BASE_MODEL


def rel(path: Path) -> str:
    try:
        return str(path.resolve().relative_to(REPO.resolve()))
    except ValueError:
        return str(path)


def wilson_interval(successes: int, n: int, z: float = 1.96) -> list[float | None]:
    if n <= 0:
        return [None, None]
    p = successes / n
    denom = 1.0 + z * z / n
    center = (p + z * z / (2.0 * n)) / denom
    half = z * math.sqrt(p * (1.0 - p) / n + z * z / (4.0 * n * n)) / denom
    return [round(max(0.0, center - half), 4), round(min(1.0, center + half), 4)]


def load_suite(path: Path) -> dict[str, Any]:
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise ValueError("la suite debe ser un objeto JSON")
    return data


def validate_suite(suite: dict[str, Any]) -> list[dict[str, Any]]:
    pairs = suite.get("pairs")
    if not isinstance(pairs, list) or not pairs:
        raise ValueError("la suite necesita una lista 'pairs' no vacía")
    seen_ids: set[str] = set()
    validated: list[dict[str, Any]] = []
    for idx, pair in enumerate(pairs, start=1):
        if not isinstance(pair, dict):
            raise ValueError(f"par #{idx} no es un objeto")
        pid = str(pair.get("id") or f"par{idx}")
        if pid in seen_ids:
            raise ValueError(f"id de par duplicado: {pid}")
        seen_ids.add(pid)
        create_task = str(pair.get("create_task") or "").strip()
        edit_task = str(pair.get("edit_task") or "").strip()
        if not create_task or not edit_task:
            raise ValueError(f"par {pid}: faltan create_task/edit_task")
        file_c, expected_c = hola.derive_task_target(create_task)
        file_e, expected_e = hola.derive_task_target(edit_task, default_file=file_c)
        if expected_c is None:
            raise ValueError(f"par {pid}: no se deriva salida esperada de create_task")
        if expected_e is None:
            raise ValueError(f"par {pid}: no se deriva salida esperada de edit_task")
        if file_c != file_e:
            raise ValueError(f"par {pid}: archivo creación {file_c} != edición {file_e}")
        validated.append(
            {
                "id": pid,
                "file": file_c,
                "create_task": create_task,
                "edit_task": edit_task,
                "create_expected": expected_c,
                "edit_expected": expected_e,
            }
        )
    return validated


def run_step(
    pair_dir: Path,
    log_path: Path,
    *,
    pair_id: str,
    phase: str,
    task: str,
    expected: str,
    file_name: str,
    lai: Path,
    base_url: str,
    max_iterations: int,
    timeout_s: int,
) -> dict[str, Any]:
    target = pair_dir / file_name
    run = hola.run_lai(
        lai,
        base_url,
        "lai-adapter-local",
        task,
        pair_dir,
        max_iterations,
        log_path,
        timeout_s,
    )
    exists = target.exists()
    output = hola.run_python(pair_dir, file_name) if exists else f"<no existe {file_name}>"
    ok = exists and output == expected
    return {
        "pair_id": pair_id,
        "phase": phase,
        "task": task,
        "archivo": file_name,
        "exit_code": run["exit_code"],
        "seconds": run["seconds"],
        "iterations": run["iterations"],
        "log": str(log_path),
        "archivo_existe": exists,
        "salida_python": output,
        "salida_esperada": expected,
        "ok": ok,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", type=Path, default=DEFAULT_SUITE)
    parser.add_argument("--adapter", type=Path, default=DEFAULT_ADAPTER)
    parser.add_argument("--lai", type=Path, default=None)
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument("--max-iterations", type=int, default=4)
    parser.add_argument("--server-timeout", type=float, default=300.0)
    parser.add_argument("--run-timeout", type=int, default=900)
    parser.add_argument("--workdir", type=Path, default=None)
    parser.add_argument("--result-out", type=Path, default=None)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    suite_path = args.suite if args.suite.is_absolute() else (REPO / args.suite)
    if not suite_path.exists():
        print(f"[regla39-suite] ERROR: no existe suite {suite_path}")
        return 1
    try:
        suite = load_suite(suite_path)
        pairs = validate_suite(suite)
    except (ValueError, json.JSONDecodeError) as exc:
        print(f"[regla39-suite] ERROR de suite: {exc}")
        return 1

    if args.dry_run:
        print(f"[regla39-suite] dry-run suite={rel(suite_path)} pares={len(pairs)} pasos={len(pairs)*2}")
        for p in pairs:
            print(
                f"  - {p['id']}: {p['file']} | create={p['create_expected']!r} "
                f"| edit={p['edit_expected']!r}"
            )
        return 0

    if args.lai is not None:
        lai = args.lai if args.lai.is_absolute() else (REPO / args.lai)
    else:
        lai = DEFAULT_LAI if DEFAULT_LAI.exists() else Path("lai_rust/target/debug/lai.exe")
    adapter = args.adapter if args.adapter.is_absolute() else (REPO / args.adapter)
    if not adapter.exists() or not (adapter / "adapter_model.safetensors").exists():
        print(f"[regla39-suite] ERROR: adaptador inválido o sin adapter_model.safetensors: {adapter}")
        return 1
    if not lai.exists():
        print(f"[regla39-suite] ERROR: no existe binario lai: {lai}")
        return 1
    if not BASE_MODEL.exists():
        print(f"[regla39-suite] ERROR: no existe modelo base: {BASE_MODEL}")
        return 1

    py_server = DEFAULT_VENV_PY if DEFAULT_VENV_PY.exists() else Path(sys.executable)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    workdir = args.workdir or (Path.cwd() / f"regla39_tmp_{stamp}")
    workdir = workdir.resolve()
    workspaces_dir = workdir / "workspaces"
    logs_dir = workdir / "logs"
    workspaces_dir.mkdir(parents=True, exist_ok=True)
    logs_dir.mkdir(parents=True, exist_ok=True)
    server_log_path = workdir / "server.log"
    server_log = server_log_path.open("w", encoding="utf-8")
    server_cmd = [
        str(py_server),
        str(REPO / "scripts/serve_local_adapter.py"),
        "--base",
        str(BASE_MODEL),
        "--adapter",
        str(adapter),
        "--port",
        str(args.port),
        "--verbose",
    ]
    print("[regla39-suite] servidor: " + " ".join(server_cmd))
    results: dict[str, Any] = {
        "schema": "lai.regla39.suite_result.v1",
        "regla": 39,
        "fecha_utc": stamp,
        "suite": rel(suite_path),
        "suite_sha256": hola.sha256_file(suite_path),
        "modelo_base": rel(BASE_MODEL),
        "adaptador": rel(adapter),
        "adaptador_sha256": hola.sha256_file(adapter / "adapter_model.safetensors"),
        "arnes": "lai auto --no-native-tools",
        "lai_bin": str(lai),
        "endpoint": f"http://127.0.0.1:{args.port}/v1",
        "max_iterations": args.max_iterations,
        "pasos": [],
        "pares": [],
        "veredicto": "NO_CUMPLE",
    }
    server = subprocess.Popen(
        server_cmd,
        cwd=str(REPO),
        stdout=server_log,
        stderr=subprocess.STDOUT,
    )
    try:
        if not hola.wait_health(args.port, args.server_timeout):
            print("[regla39-suite] ERROR: servidor local no respondió /health")
            results["error"] = "servidor local no respondió /health"
            result_path = workdir / "regla39_suite_result.json"
            result_path.write_text(
                json.dumps(results, indent=2, ensure_ascii=False), encoding="utf-8"
            )
            return 1
        print("[regla39-suite] servidor listo")
        for p in pairs:
            pid = p["id"]
            pair_dir = workspaces_dir / pid
            if pair_dir.exists():
                shutil.rmtree(pair_dir)
            pair_dir.mkdir(parents=True)
            print(f"[regla39-suite] par {pid}: crear {p['file']}")
            create_step = run_step(
                pair_dir,
                logs_dir / f"{pid}_create.log",
                pair_id=pid,
                phase="create",
                task=p["create_task"],
                expected=p["create_expected"],
                file_name=p["file"],
                lai=lai,
                base_url=results["endpoint"],
                max_iterations=args.max_iterations,
                timeout_s=args.run_timeout,
            )
            results["pasos"].append(create_step)
            print(
                f"[regla39-suite]   create ok={create_step['ok']} "
                f"salida={create_step['salida_python']!r} ({create_step['seconds']}s)"
            )
            print(f"[regla39-suite] par {pid}: editar {p['file']}")
            edit_step = run_step(
                pair_dir,
                logs_dir / f"{pid}_edit.log",
                pair_id=pid,
                phase="edit",
                task=p["edit_task"],
                expected=p["edit_expected"],
                file_name=p["file"],
                lai=lai,
                base_url=results["endpoint"],
                max_iterations=args.max_iterations,
                timeout_s=args.run_timeout,
            )
            results["pasos"].append(edit_step)
            print(
                f"[regla39-suite]   edit ok={edit_step['ok']} "
                f"salida={edit_step['salida_python']!r} ({edit_step['seconds']}s)"
            )
            pair_ok = bool(create_step["ok"] and edit_step["ok"])
            results["pares"].append(
                {
                    "id": pid,
                    "archivo": p["file"],
                    "create_ok": create_step["ok"],
                    "edit_ok": edit_step["ok"],
                    "ok": pair_ok,
                }
            )

        pairs_ok = sum(1 for p in results["pares"] if p["ok"])
        pairs_total = len(results["pares"])
        steps_ok = sum(1 for s in results["pasos"] if s["ok"])
        steps_total = len(results["pasos"])
        results["resumen"] = {
            "pares_ok": pairs_ok,
            "pares_total": pairs_total,
            "pasos_ok": steps_ok,
            "pasos_total": steps_total,
            "wilson95_pares": wilson_interval(pairs_ok, pairs_total),
            "wilson95_pasos": wilson_interval(steps_ok, steps_total),
            "preliminar": pairs_total < 30 or steps_total < 30,
            "nota": "n<30 PRELIMINAR (Regla 12); no extrapola a capacidad SWE ni generalización abierta",
        }
        results["veredicto"] = (
            "CUMPLE" if pairs_total > 0 and pairs_ok == pairs_total and steps_ok == steps_total else "NO_CUMPLE"
        )
        result_path = workdir / "regla39_suite_result.json"
        result_path.write_text(
            json.dumps(results, indent=2, ensure_ascii=False), encoding="utf-8"
        )
        if args.result_out:
            out_path = args.result_out if args.result_out.is_absolute() else (REPO / args.result_out)
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(
                json.dumps(results, indent=2, ensure_ascii=False), encoding="utf-8"
            )
            print(f"[regla39-suite] copia: {out_path}")
        summary = results["resumen"]
        print(
            f"[regla39-suite] pares={pairs_ok}/{pairs_total} "
            f"pasos={steps_ok}/{steps_total} "
            f"Wilson_pares={summary['wilson95_pares']} "
            f"Wilson_pasos={summary['wilson95_pasos']}"
        )
        print(f"[regla39-suite] veredicto: {results['veredicto']}")
        print(f"[regla39-suite] registro: {result_path}")
        return 0 if results["veredicto"] == "CUMPLE" else 1
    finally:
        server.terminate()
        try:
            server.wait(timeout=10)
        except subprocess.TimeoutExpired:
            server.kill()
        server_log.close()


if __name__ == "__main__":
    sys.exit(main())
