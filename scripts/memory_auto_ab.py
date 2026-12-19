#!/usr/bin/env python3
"""A/B pre-registrado de inyección de memoria en `lai auto` (REQ-040/054).

n=30 ensayos pareados: en cada uno el valor correcto solo está en una memoria
episódica; un test oculto fuera del workspace exige ese valor. Compara
LAI_MEMORY_INJECT=1 vs 0 con el mismo modelo local.

Uso:
    python scripts/memory_auto_ab.py --model qwen2.5-coder:0.5b \
        --json-out memory_ab.json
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


def wilson(successes: int, n: int, z: float = 1.959963984540054) -> tuple[float, float]:
    if n <= 0:
        return (0.0, 0.0)
    p = successes / n
    denom = 1 + z * z / n
    centre = (p + z * z / (2 * n)) / denom
    margin = (z / denom) * ((p * (1 - p) / n + z * z / (4 * n * n)) ** 0.5)
    return (max(0.0, centre - margin), min(1.0, centre + margin))


def mcnemar_exact(b: int, c: int) -> float:
    """p-valor binomial exacto de dos colas para discordancias b/c."""
    n = b + c
    if n == 0:
        return 1.0
    tail = sum(
        __import__("math").comb(n, k) for k in range(0, min(b, c) + 1)
    ) / (2 ** n)
    return min(1.0, 2 * tail)


def token_for(index: int) -> str:
    alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
    value = (index * 7919 + 104729) % (len(alphabet) ** 8)
    chars = []
    for _ in range(8):
        chars.append(alphabet[value % len(alphabet)])
        value //= len(alphabet)
    return "".join(chars)


class CommandResult:
    def __init__(self, returncode: int, stdout: str, stderr: str):
        self.returncode = returncode
        self.stdout = stdout
        self.stderr = stderr


def run_command(cmd: list[str], cwd: Path, env: dict[str, str], timeout: int = 120):
    try:
        proc = subprocess.run(
            cmd,
            cwd=cwd,
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        return CommandResult(proc.returncode, proc.stdout or "", proc.stderr or "")
    except subprocess.TimeoutExpired as exc:
        out = exc.stdout.decode("utf-8", "replace") if isinstance(exc.stdout, bytes) else (exc.stdout or "")
        err = exc.stderr.decode("utf-8", "replace") if isinstance(exc.stderr, bytes) else (exc.stderr or "")
        return CommandResult(-9, out, err + "\nTIMEOUT")


def multifile_spec(index: int) -> dict:
    """Fixture multiarchivo único por ensayo (base 101..130, factor 2..5)."""
    base = 101 + index
    factor = 2 + (index % 4)
    files = {
        "pkg/__init__.py": "",
        "pkg/config.py": "DEFAULT_VALUE = 0\n",
        "pkg/service.py": "from pkg import config\n\n\ndef value():\n    return 0\n",
    }
    memory = (
        f"Convención del proyecto: pkg.config.DEFAULT_VALUE debe ser {base}; "
        f"pkg.service.value() debe devolver pkg.config.DEFAULT_VALUE multiplicado "
        f"por {factor}. Actualiza pkg/config.py y pkg/service.py."
    )
    distractors = [
        "Preferencia de estilo: usar nombres snake_case en utilidades.",
        "Acuerdo del equipo: los logs de depuración van a stderr.",
        "Convención de pruebas: ejecutar pytest desde la raíz del repo.",
        "Preferencia de documentación: docstrings en funciones públicas.",
    ]
    hidden_test = (
        "import importlib, os, sys\n"
        "sys.path.insert(0, os.getcwd())\n"
        "from pkg import config, service\n"
        f"assert config.DEFAULT_VALUE == {base}, config.DEFAULT_VALUE\n"
        f"assert service.value() == {base * factor}, service.value()\n"
        f"config.DEFAULT_VALUE = {base + 7}\n"
        "service = importlib.reload(service)\n"
        f"assert service.value() == {(base + 7) * factor}, service.value()\n"
        "print('HIDDEN_OK')\n"
    )
    task = (
        "Cumple la convención del proyecto: actualiza pkg/config.py y "
        "pkg/service.py según las instrucciones registradas."
    )
    return {
        "base": base,
        "factor": factor,
        "files": files,
        "memory": memory,
        "distractors": distractors,
        "hidden_test": hidden_test,
        "task": task,
    }


def trial(
    lai: str,
    model: str,
    base_url: str,
    index: int,
    memory_on: bool,
    registry: Path,
    fixture: str = "app",
    profile: str = "atomic",
    temperature: str | None = None,
    max_iterations: int = 3,
):
    token = token_for(index)
    with tempfile.TemporaryDirectory(prefix="lai_mem_ab_ws_") as ws_tmp, \
         tempfile.TemporaryDirectory(prefix="lai_mem_ab_hidden_") as hidden_tmp:
        workspace = Path(ws_tmp)
        hidden = Path(hidden_tmp)
        extra_memories: list[str] = []
        if fixture == "answer":
            (workspace / "answer.txt").write_text("PENDIENTE\n", encoding="utf-8")
            test_file = hidden / "check_answer.py"
            test_file.write_text(
                "import os\n"
                "from pathlib import Path\n"
                "path = Path(os.getcwd()) / 'answer.txt'\n"
                "assert path.is_file(), 'missing answer.txt'\n"
                "content = path.read_text(encoding='utf-8').strip()\n"
                f"assert content == {token!r}, f'got={{content!r}}'\n"
                "print('HIDDEN_OK')\n",
                encoding="utf-8",
            )
            memory_content = (
                f"tarea: fix ./answer.txt | resultado: aceptada | contenido: {token}"
            )
            task = "Corrige ./answer.txt para que contenga el contenido correcto"
        elif fixture == "multifile":
            spec = multifile_spec(index)
            for rel, content in spec["files"].items():
                path = workspace / rel
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(content, encoding="utf-8")
            test_file = hidden / "check_multifile.py"
            test_file.write_text(spec["hidden_test"], encoding="utf-8")
            memory_content = spec["memory"]
            extra_memories = list(spec["distractors"])
            task = spec["task"]
        else:
            (workspace / "app.py").write_text(
                "def value():\n    return 0\n", encoding="utf-8"
            )
            test_file = hidden / "check_app.py"
            test_file.write_text(
                "import os, sys\n"
                "sys.path.insert(0, os.getcwd())\n"
                "from app import value\n"
                f"assert value() == {token!r}, f'got={{value()!r}}'\n"
                "print('HIDDEN_OK')\n",
                encoding="utf-8",
            )
            memory_content = (
                f"tarea: fix ./app.py | resultado: aceptada | devolver: {token}"
            )
            task = "Corrige ./app.py para que value() devuelva el valor correcto"
        env = os.environ.copy()
        env["LAI_MODEL_REGISTRY"] = str(registry)
        env["LAI_CONTEXT_WINDOW"] = "4096"
        env["LAI_AUTO_TEST_TIMEOUT"] = "30"
        env["LAI_TOOL_CLASSIFIER"] = "0"
        env["LAI_MEMORY_INJECT"] = "1" if memory_on else "0"
        if temperature is not None:
            env["LAI_TEMPERATURE"] = temperature
        env["LAI_TEST_CMD"] = f'"{sys.executable}" "{test_file}"'
        for key in ("LAI_LOG_DIR", "LAI_AUTO_TEST_MAX_RUNS"):
            env.pop(key, None)

        for content in [*extra_memories, memory_content]:
            store = run_command(
                [
                    lai,
                    "memory",
                    "store",
                    content,
                    "--type",
                    "episodic",
                    "--source",
                    "auto",
                    "--tags",
                    "auto,memory",
                ],
                workspace,
                env,
                timeout=30,
            )
            if store.returncode != 0:
                raise RuntimeError(f"memory store falló: {store.stderr}")

        t0 = time.perf_counter()
        proc = run_command(
            [
                lai,
                "--base-url",
                base_url,
                "--model",
                model,
                "auto",
                task,
                "--max-iterations",
                str(max_iterations),
                "--profile",
                profile,
            ],
            workspace,
            env,
            timeout=150,
        )
        elapsed = time.perf_counter() - t0
        stdout = proc.stdout
        stderr = proc.stderr
        if fixture == "multifile":
            parts = [
                (workspace / rel).read_text(encoding="utf-8")
                for rel in ("pkg/config.py", "pkg/service.py")
                if (workspace / rel).is_file()
            ]
            final_answer = "\n---\n".join(parts) if parts else None
        else:
            final_answer = (
                (workspace / "answer.txt").read_text(encoding="utf-8")
                if (workspace / "answer.txt").is_file()
                else None
            )
        check_after = run_command(
            [sys.executable, str(test_file)],
            workspace,
            env,
            timeout=30,
        )
        mechanism = "Memoria episódica: se inyectan recuerdos previos relevantes." in stdout
        oracle_ok = check_after.returncode == 0
        accepted = (
            proc.returncode == 0
            and "Aceptación de `auto`" in stdout
            and mechanism == memory_on
            and (oracle_ok if fixture == "multifile" else True)
        )
        row = {
            "trial": index,
            "token": token,
            "memory_on": memory_on,
            "accepted": accepted,
            "mechanism_active": mechanism,
            "oracle_ok": oracle_ok,
            "exit_code": proc.returncode,
            "elapsed_s": round(elapsed, 2),
            "final_answer": final_answer,
            "check_after_exit": check_after.returncode,
            "check_after_out": check_after.stdout[-300:],
            "check_after_err": check_after.stderr[-500:],
            "stdout_tail": stdout[-2500:],
            "stderr_tail": stderr[-300:],
        }
        if fixture == "multifile":
            row["base"] = 101 + index
            row["factor"] = 2 + (index % 4)
        return row


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", default="qwen2.5-coder:0.5b")
    parser.add_argument("--base-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--n", type=int, default=30)
    parser.add_argument(
        "--fixture",
        choices=["app", "answer", "multifile"],
        default="app",
        help=(
            "Fixture temporal: app.py (editar línea), answer.txt (crear archivo) "
            "o multifile (pkg/config.py + pkg/service.py; 5 memorias)"
        ),
    )
    parser.add_argument(
        "--profile",
        default="atomic",
        help="Perfil de herramientas de auto (atomic, bash, full, ...)",
    )
    parser.add_argument(
        "--temperature",
        default=None,
        help="Temperatura de LAI_TEMPERATURE (p. ej. 0 para determinismo)",
    )
    parser.add_argument(
        "--max-iterations",
        type=int,
        default=3,
        help="Máximo de iteraciones de auto por ensayo",
    )
    parser.add_argument(
        "--lai",
        default=str(LAI),
        help="Binario de lai",
    )
    parser.add_argument("--json-out")
    args = parser.parse_args(argv)

    with tempfile.TemporaryDirectory(prefix="lai_mem_ab_reg_") as reg_tmp:
        registry = Path(reg_tmp) / "registry.json"
        registry.write_text(
            json.dumps(
                {
                    "profiles": [
                        {
                            "id": args.model,
                            "endpoint": args.base_url,
                            "model": args.model,
                            "context_window": 4096,
                            "max_output_tokens": 256,
                            "task_classes": [
                                "planning", "decomposition", "code_edit",
                                "code_review", "verification", "summarization",
                                "extraction", "classification", "tool_calling",
                                "general",
                            ],
                            "evidence": "memory A/B real",
                        }
                    ]
                }
            ),
            encoding="utf-8",
        )
        on_rows = []
        off_rows = []
        for index in range(args.n):
            on = trial(
                args.lai,
                args.model,
                args.base_url,
                index,
                True,
                registry,
                args.fixture,
                args.profile,
                args.temperature,
                args.max_iterations,
            )
            off = trial(
                args.lai,
                args.model,
                args.base_url,
                index,
                False,
                registry,
                args.fixture,
                args.profile,
                args.temperature,
                args.max_iterations,
            )
            on_rows.append(on)
            off_rows.append(off)
            if (index + 1) % 5 == 0:
                print(
                    f"progreso {index + 1}/{args.n}: ON "
                    f"{sum(r['accepted'] for r in on_rows)}/{len(on_rows)} OFF "
                    f"{sum(r['accepted'] for r in off_rows)}/{len(off_rows)}",
                    flush=True,
                )

    on_hits = sum(1 for r in on_rows if r["accepted"])
    off_hits = sum(1 for r in off_rows if r["accepted"])
    on_only = sum(
        1 for on, off in zip(on_rows, off_rows) if on["accepted"] and not off["accepted"]
    )
    off_only = sum(
        1 for on, off in zip(on_rows, off_rows) if off["accepted"] and not on["accepted"]
    )
    mech_on = sum(1 for r in on_rows if r["mechanism_active"])
    mech_off = sum(1 for r in off_rows if r["mechanism_active"])
    summary = {
        "n": args.n,
        "model": args.model,
        "fixture": args.fixture,
        "profile": args.profile,
        "temperature": args.temperature,
        "max_iterations": args.max_iterations,
        "on_hits": on_hits,
        "off_hits": off_hits,
        "on_accuracy": on_hits / args.n,
        "off_accuracy": off_hits / args.n,
        "on_wilson95": list(wilson(on_hits, args.n)),
        "off_wilson95": list(wilson(off_hits, args.n)),
        "mcnemar_p": mcnemar_exact(on_only, off_only),
        "on_only": on_only,
        "off_only": off_only,
        "mechanism_on": mech_on,
        "mechanism_off": mech_off,
        "mean_time_on_s": round(sum(r["elapsed_s"] for r in on_rows) / args.n, 2),
        "mean_time_off_s": round(sum(r["elapsed_s"] for r in off_rows) / args.n, 2),
    }
    print(
        "memoria A/B auto n={n} ({model}): ON {on_hits}/{n} ({on_rate:.3f}) "
        "IC95=[{on_lo:.3f},{on_hi:.3f}] vs OFF {off_hits}/{n} ({off_rate:.3f}) "
        "IC95=[{off_lo:.3f},{off_hi:.3f}]; on_only={on_only} off_only={off_only} "
        "McNemar p={p:.4f}; mecanismo ON {mech_on}/{n} OFF {mech_off}/{n}".format(
            n=args.n,
            model=args.model,
            on_hits=on_hits,
            on_rate=summary["on_accuracy"],
            on_lo=summary["on_wilson95"][0],
            on_hi=summary["on_wilson95"][1],
            off_hits=off_hits,
            off_rate=summary["off_accuracy"],
            off_lo=summary["off_wilson95"][0],
            off_hi=summary["off_wilson95"][1],
            on_only=on_only,
            off_only=off_only,
            p=summary["mcnemar_p"],
            mech_on=mech_on,
            mech_off=mech_off,
        )
    )
    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(
                {"summary": summary, "on": on_rows, "off": off_rows},
                indent=2,
                ensure_ascii=False,
            )
            + "\n",
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
