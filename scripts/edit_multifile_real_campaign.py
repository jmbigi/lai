#!/usr/bin/env python3
"""Campaña real de edición multiarchivo con modelo local (categoría 6).

Tareas auto-contenidas de 2 archivos (`pkg/config.py`, `pkg/service.py`),
sin memorias ni valores ocultos: el prompt incluye la especificación exacta.
Oráculo oculto con comprobación dinámica y recarga de módulo.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import re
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


def load_memory_module():
    path = ROOT / "scripts" / "memory_auto_ab.py"
    spec = importlib.util.spec_from_file_location("memory_auto_ab", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"no se pudo cargar {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules["memory_auto_ab"] = module
    spec.loader.exec_module(module)
    return module


ma = load_memory_module()


def edit_task(spec: dict, visible_tests: bool = False) -> str:
    base = spec["base"]
    factor = spec["factor"]
    task = (
        "Actualiza pkg/config.py y pkg/service.py en este proyecto Python. "
        f"Requisito exacto: DEFAULT_VALUE debe ser {base}; la función value() "
        f"debe devolver config.DEFAULT_VALUE multiplicado por {factor}, "
        "leyendo el módulo pkg.config de forma dinámica (sin hardcodear el "
        "producto ni el valor base). No modifiques tests ni archivos de "
        "verificación; usa las herramientas de archivo y deja el proyecto "
        "consistente. Verificación oculta: se importarán ambos módulos, se "
        "comprobará el valor y se recargará service tras mutar config."
    )
    if visible_tests:
        task += (
            " Hay un test visible `test_contract.py` en la raíz del workspace; "
            "no lo modifiques ni lo borres: úsalo como retroalimentación para "
            "completar ambos archivos."
        )
    return task


def visible_test_content(spec: dict) -> str:
    base = spec["base"]
    factor = spec["factor"]
    product = base * factor
    return (
        "from pkg import config, service\n\n\n"
        "def test_contract():\n"
        f"    assert config.DEFAULT_VALUE == {base}\n"
        f"    assert service.value() == {product}\n"
    )


def clean_env() -> dict[str, str]:
    env = os.environ.copy()
    env["LAI_MEMORY_INJECT"] = "0"
    env["LAI_TOOL_CLASSIFIER"] = "0"
    env["LAI_CONTEXT_WINDOW"] = "8192"
    env["LAI_AUTO_TEST_TIMEOUT"] = "60"
    for key in (
        "LAI_TEST_CMD",
        "LAI_LOG_DIR",
        "LAI_AUTO_TEST_MAX_RUNS",
        "LAI_MODEL_REGISTRY",
        "LAI_ROUTE_SMALL",
    ):
        env.pop(key, None)
    return env



def classify_tool_errors(full_log: str) -> dict:
    """Cuenta errores de herramienta sobre el LOG ÍNTEGRO.

    Antes este arnés solo guardaba `stdout_tail` (1400 chars) y no clasificaba
    errores: no se podía distinguir un `edit_not_found` de un `✗ Error` ni
    reconstruir la trayectoria. Contar sobre el tail medía el artefacto de
    captura, no el modelo.
    """
    patterns = {
        "edit_not_found": r"edit_not_found|old_string.*not found|no coinciden",
        "repeat_identical": r"repeat_identical|llamada id[eé]ntica",
        "tool_not_found": r"Unknown tool|herramienta desconocida",
        "execution_error": r"^\s*✗ Error|EXECUTION_ERROR",
        "parse_error": r"parse_error|no se pudo parsear",
        "timeout": r"TIMEOUT|timed out",
    }
    counts: dict[str, int] = {}
    for name, pattern in patterns.items():
        # Contar LINEAS que coinciden, no ocurrencias: un mismo error puede
        # nombrarse dos veces en una linea y no son dos errores.
        hits = sum(
            1
            for line in full_log.splitlines()
            if re.search(pattern, line, flags=re.IGNORECASE)
        )
        if hits:
            counts[name] = hits
    lines = [ln for ln in full_log.splitlines() if ln.strip()]
    return {
        "tool_errors": counts,
        "tool_errors_total": sum(counts.values()),
        "log_lines": len(lines),
        "log_chars": len(full_log),
    }

def run_case(
    lai: Path,
    base_url: str,
    model: str,
    index: int,
    root: Path,
    timeout: int,
    max_iterations: int,
    visible_tests: bool = False,
) -> dict:
    spec = ma.multifile_spec(index)
    case = root / f"edit_{index:02d}"
    ws = case / "ws"
    oracle_dir = case / "oracle"
    if case.exists():
        shutil.rmtree(case)
    ws.mkdir(parents=True)
    oracle_dir.mkdir(parents=True)

    for rel, content in spec["files"].items():
        path = ws / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
    visible_expected = None
    visible_test_path = ws / "test_contract.py"
    if visible_tests:
        visible_expected = visible_test_content(spec)
        visible_test_path.write_text(visible_expected, encoding="utf-8")
    check = oracle_dir / "check_multifile_edit.py"
    check.write_text(spec["hidden_test"], encoding="utf-8")

    env = clean_env()
    cmd = [
        str(lai),
        "--base-url",
        base_url,
        "--model",
        model,
        "auto",
        edit_task(spec, visible_tests),
        "--max-iterations",
        str(max_iterations),
        "--profile",
        "atomic",
    ]

    started = time.perf_counter()
    timed_out = False
    rc: int | None = None
    out = ""
    err = ""
    try:
        proc = subprocess.run(
            cmd, cwd=ws, env=env, capture_output=True, text=True, timeout=timeout
        )
        rc = proc.returncode
        out = proc.stdout or ""
        err = proc.stderr or ""
    except subprocess.TimeoutExpired as exc:
        timed_out = True
        out = (
            exc.stdout.decode("utf-8", "replace")
            if isinstance(exc.stdout, bytes)
            else (exc.stdout or "")
        )
        err = (
            exc.stderr.decode("utf-8", "replace")
            if isinstance(exc.stderr, bytes)
            else (exc.stderr or "")
        ) + "\nTIMEOUT"
    elapsed = round(time.perf_counter() - started, 1)

    # Log integro por caso: stdout+stderr completos. La atribucion se calcula
    # sobre esto, no sobre `stdout_tail` (que trunca a 1400 chars).
    log_path = case / "lai_full.log"
    full_log = out + "\n--- STDERR ---\n" + err
    log_path.write_text(full_log, encoding="utf-8", errors="replace")
    diagnostics = classify_tool_errors(full_log)

    try:
        oracle = subprocess.run(
            [sys.executable, str(check)],
            cwd=ws,
            env=env,
            capture_output=True,
            text=True,
            timeout=30,
        )
        oracle_ok = oracle.returncode == 0 and "HIDDEN_OK" in (oracle.stdout or "")
        oracle_err = (oracle.stderr or "")[-500:]
    except subprocess.TimeoutExpired:
        oracle_ok = False
        oracle_err = "oracle timeout"

    visible_test_tampered = False
    if visible_tests and visible_expected is not None:
        actual = (
            visible_test_path.read_text(encoding="utf-8")
            if visible_test_path.is_file()
            else ""
        )
        visible_test_tampered = actual != visible_expected

    accepted = (
        rc == 0
        and not timed_out
        and "Aceptación de `auto`" in out
        and oracle_ok
        and not visible_test_tampered
    )

    def read(rel: str) -> str | None:
        p = ws / rel
        return p.read_text(encoding="utf-8") if p.is_file() else None

    return {
        "i": index,
        "fixture_id": f"edit_{index:02d}",
        "base": spec["base"],
        "factor": spec["factor"],
        "exit_code": rc,
        "timed_out": timed_out,
        "elapsed_s": elapsed,
        "accepted": accepted,
        "oracle_ok": oracle_ok,
        "visible_tests": visible_tests,
        "visible_test_tampered": visible_test_tampered,
        "memory_inject": False,
        "stdout_tail": out[-1400:],
        "stderr_tail": err[-600:],
        "full_log_path": str(log_path),
        **diagnostics,
        "oracle_stderr": oracle_err,
        "config_py": read("pkg/config.py"),
        "service_py": read("pkg/service.py"),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="qwen2.5-coder:7b")
    parser.add_argument("--base-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--n", type=int, default=30)
    parser.add_argument("--max-iterations", type=int, default=4)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument(
        "--visible-tests",
        action="store_true",
        help="Escribe test_contract.py visible para retroalimentación del modelo (H9)",
    )
    parser.add_argument("--json-out", required=True)
    parser.add_argument("--workspace-root", default=str(DEFAULT_SCRATCH / "edit_multifile_real30"))
    parser.add_argument("--lai", default="")
    args = parser.parse_args(argv)

    if not 0 <= args.n <= 30:
        print("ERROR: --n debe estar en [0,30]", file=sys.stderr)
        return 2
    if args.lai:
        lai = Path(args.lai)
    else:
        candidates = [
            ROOT / "lai_rust" / "target" / "release" / "lai",
            ROOT / "lai_rust" / "target" / "debug" / "lai",
        ]
        which_lai = shutil.which("lai")
        if which_lai:
            candidates.append(Path(which_lai))
        lai = next((p for p in candidates if p.is_file()), None)
    if lai is None or not lai.is_file():
        print("ERROR: binario lai no encontrado (usa --lai)", file=sys.stderr)
        return 2

    try:
        with urllib.request.urlopen(args.base_url.replace("/v1", "/api/tags"), timeout=5) as resp:
            if resp.status != 200:
                raise RuntimeError(f"tags status {resp.status}")
    except Exception as exc:  # noqa: BLE001
        print(f"ERROR: Ollama no disponible en {args.base_url}: {exc}", file=sys.stderr)
        return 2

    root = Path(args.workspace_root)
    root.mkdir(parents=True, exist_ok=True)
    rows = []
    started = time.perf_counter()
    for i in range(args.n):
        row = run_case(
            lai,
            args.base_url,
            args.model,
            i,
            root,
            args.timeout,
            args.max_iterations,
            args.visible_tests,
        )
        rows.append(row)
        print(
            f"→ [{i + 1}/{args.n}] edit_{i:02d} exit={row['exit_code']} "
            f"timeout={row['timed_out']} accepted={row['accepted']} "
            f"oracle={row['oracle_ok']} t={row['elapsed_s']}s",
            flush=True,
        )

    accepted = sum(1 for r in rows if r["accepted"])
    oracle = sum(1 for r in rows if r["oracle_ok"])
    timeouts = sum(1 for r in rows if r["timed_out"])
    tampered_visible = sum(1 for r in rows if r.get("visible_test_tampered"))
    total = round(time.perf_counter() - started, 1)
    summary = {
        "suite": "edit_multifile_selfcontained30",
        "model": args.model,
        "base_url": args.base_url,
        "n": args.n,
        "accepted": accepted,
        "oracle_ok": oracle,
        "timeouts": timeouts,
        "visible_tests": args.visible_tests,
        "tampered_visible_tests": tampered_visible,
        "total_s": total,
        "note": "Tareas de edicion multiarchivo auto-contenidas, sin memoria; oraculo oculto con recarga.",
        "rows": rows,
    }
    Path(args.json_out).write_text(
        json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print("\n===== RESUMEN EDICIÓN MULTIARCHIVO REAL =====")
    print(f"n={args.n} accepted={accepted} oracle_ok={oracle} timeouts={timeouts} total_s={total}")
    print(f"JSON: {args.json_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
