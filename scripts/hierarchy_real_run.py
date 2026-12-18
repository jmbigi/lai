#!/usr/bin/env python3
"""Corrida real pre-registrada de ejecución jerárquica (REQ-008/010/011).

Crea un workspace temporal con app.py + test_app.py, ejecuta
`lai auto --structured-planning --planner deterministic` contra Ollama local y
registra salida, peticiones, tiempo y resultado de tests.

Uso:
    python scripts/hierarchy_real_run.py \
        --model qwen2.5-coder:3b --json-out hierarchy_real.json
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LAI = ROOT / "lai_rust" / "target" / "debug" / "lai.exe"
if not LAI.is_file():
    LAI = ROOT / "lai_rust" / "target" / "debug" / "lai"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="qwen2.5-coder:3b")
    parser.add_argument("--base-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--timeout", type=int, default=900)
    parser.add_argument("--context-window", type=int, default=8192)
    parser.add_argument("--max-output-tokens", type=int, default=2048)
    parser.add_argument("--lai", default=str(LAI))
    parser.add_argument("--json-out")
    args = parser.parse_args(argv)

    with tempfile.TemporaryDirectory(prefix="lai_hier_real_") as tmp:
        tmp_path = Path(tmp)
        workspace = tmp_path / "proj"
        workspace.mkdir()
        (workspace / "app.py").write_text(
            "def value(n):\n    return 0\n", encoding="utf-8"
        )
        (workspace / "test_app.py").write_text(
            "from app import value\n\n\ndef test_value():\n"
            "    assert value(1) == 100\n\n\n"
            "if __name__ == '__main__':\n"
            "    test_value()\n    print('TESTS_OK')\n",
            encoding="utf-8",
        )
        registry = tmp_path / "registry.json"
        registry.write_text(
            json.dumps(
                {
                    "profiles": [
                        {
                            "id": args.model,
                            "endpoint": args.base_url,
                            "model": args.model,
                            "parameter_count_b": 3.0,
                            "context_window": args.context_window,
                            "max_output_tokens": args.max_output_tokens,
                            "task_classes": [
                                "planning", "decomposition", "code_edit",
                                "code_review", "verification", "summarization",
                                "extraction", "classification", "tool_calling",
                                "general",
                            ],
                            "measured": True,
                            "evidence": "hierarchy real run 2026-12-17",
                        }
                    ]
                }
            ),
            encoding="utf-8",
        )
        env = os.environ.copy()
        env["LAI_MODEL_REGISTRY"] = str(registry)
        env["LAI_CONTEXT_WINDOW"] = str(args.context_window)
        env["LAI_AUTO_TEST_TIMEOUT"] = "60"
        env["LAI_TOOL_CLASSIFIER"] = "0"
        for key in ("LAI_LOG_DIR", "LAI_HIERARCHICAL_AUTO", "LAI_TEST_CMD"):
            env.pop(key, None)

        command = [
            args.lai,
            "--base-url",
            args.base_url,
            "--model",
            args.model,
            "auto",
            "Corrige app.py para que value(1) devuelva 100",
            "--structured-planning",
            "--planner",
            "deterministic",
            "--max-iterations",
            "8",
            "--profile",
            "atomic",
        ]
        start = time.perf_counter()
        try:
            proc = subprocess.run(
                command,
                cwd=workspace,
                env=env,
                capture_output=True,
                text=True,
                timeout=args.timeout,
            )
            exit_code = proc.returncode
            stdout = proc.stdout or ""
            stderr = proc.stderr or ""
            timed_out = False
        except subprocess.TimeoutExpired as exc:
            exit_code = -9
            stdout = exc.stdout.decode("utf-8", "replace") if isinstance(exc.stdout, bytes) else (exc.stdout or "")
            stderr = (exc.stderr.decode("utf-8", "replace") if isinstance(exc.stderr, bytes) else (exc.stderr or "")) + "\nTIMEOUT"
            timed_out = True
        elapsed = time.perf_counter() - start

        test_proc = subprocess.run(
            [sys.executable, "test_app.py"],
            cwd=workspace,
            capture_output=True,
            text=True,
            timeout=30,
        )
        tests_ok = (
            test_proc.returncode == 0
            and "TESTS_OK" in (test_proc.stdout or "")
        )
        # Medida honesta (2026-12-18): el árbol jerárquico solo cuenta como
        # mecanismo limpio si NO hubo que reparar con el ejecutor secuencial o
        # el bucle clásico. Antes el único marcador era "se reintenta con el
        # ejecutor secuencial"; el camino de plan estructurado usa otros
        # mensajes ("Plan estructurado no completado", "Se repara con el bucle
        # clásico") y una hoja fallida imprime "el llamador puede reintentar...".
        combined = (stdout + "\n" + stderr).lower()
        fallback_markers = (
            "se reintenta con el ejecutor secuencial",
            "el llamador puede reintentar con el ejecutor secuencial",
            "se repara con el bucle clásico",
            "plan estructurado no completado",
        )
        fell_back = any(marker in combined for marker in fallback_markers)
        mechanism = (
            "Ejecutando el árbol jerárquico" in stdout
            and "PLAN_STATUS:" in stdout
            and not fell_back
        )
        plan_lines = [line for line in stdout.splitlines() if "PLAN_STATUS:" in line]

        def _status_value(line: str) -> str:
            return line.split("PLAN_STATUS:", 1)[1].strip().lower()

        def _is_success_status(status: str) -> bool:
            # "incomplete" contiene el substring "complet": no debe contar como
            # éxito (falso positivo medido el 2026-12-18). Estados terminales de
            # fallo tampoco. `completed_verified` y `completed_no_tests` sí son
            # estados completados; la aceptación final exige además tests_ok.
            if status.startswith("incomplete") or "failed" in status or "error" in status:
                return False
            return status.startswith("completed") or status in ("success", "ok")

        plan_ok = any(_is_success_status(_status_value(line)) for line in plan_lines)
        success = exit_code == 0 and tests_ok and mechanism and plan_ok and not timed_out
        summary = {
            "model": args.model,
            "n": 1,
            "exit_code": exit_code,
            "timed_out": timed_out,
            "elapsed_s": round(elapsed, 2),
            "tests_ok": tests_ok,
            "hierarchy_mechanism": mechanism,
            "plan_status_lines": plan_lines,
            "plan_ok": plan_ok,
            "accepted": success,
            "stdout_tail": stdout[-2500:],
            "stderr_tail": stderr[-800:],
        }
        print(
            f"jerárquico real n=1 ({args.model}): accepted={success} "
            f"exit={exit_code} tests_ok={tests_ok} mechanism={mechanism} "
            f"plan_ok={plan_ok} t={elapsed:.1f}s timeout={timed_out}"
        )
        if plan_lines:
            print("  " + " | ".join(plan_lines[:3]))
        if args.json_out:
            Path(args.json_out).write_text(
                json.dumps(summary, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
        return 0 if success else 1


if __name__ == "__main__":
    sys.exit(main())
