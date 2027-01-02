#!/usr/bin/env python3
"""Prueba local reproducible de la Regla 39: crear y editar `hola.py` con el modelo local entrenado por el proyecto + el arnés de lai.

Flujo:
  1. Levanta `scripts/serve_local_adapter.py` (base qwen2.5-coder-0.5b + LoRA
     v13 flywheel) en loopback:8080 y espera `/health`.
  2. Crea un workspace VACÍO y ejecuta:
       lai --model <m> --base-url http://127.0.0.1:8080/v1 --no-native-tools \
           auto "Crea hola.py que imprima: hola"
     Comprueba que `hola.py` existe, ejecuta e imprime exactamente `hola`.
  3. Ejecuta:
       lai ... auto "Edita hola.py para que imprima: hola desde lai"
     Comprueba que la salida cambió a `hola desde lai`.
  4. Escribe `regla39_result.json` (modelo, adaptador+sha256, arnés, fecha,
     intentos, veredicto) y apaga el servidor. Exit 0 = CUMPLE.

Reglas: 0/4 (loopback, sin nube), 10 (registro), 12 (medición), 14 (tokens
acotados), 22/24 (evidencia local honesta), 39 (suelo mínimo de archivos).

NO está en `make check` por coste (minutos de CPU); se invoca on-demand:
    venv/Scripts/python.exe scripts/check_regla39_hola.py
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
import time
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DEFAULT_VENV_PY = REPO / "venv" / "Scripts" / "python.exe"
DEFAULT_LAI = REPO / "lai_rust" / "target" / "debug" / "lai.exe"
BASE_MODEL = REPO / "models" / "qwen2.5-coder-0.5b-instruct"
ADAPTER = REPO / "experiments" / "especializacion" / "adapter-v13-flywheel"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def wait_health(port: int, timeout_s: float) -> bool:
    deadline = time.time() + timeout_s
    url = f"http://127.0.0.1:{port}/health"
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(url, timeout=2) as resp:
                if resp.status == 200:
                    return True
        except Exception:  # noqa: BLE001 - el servidor aún no levantó
            time.sleep(1.0)
    return False


def parse_iterations(log: str) -> int | None:
    nums = re.findall(r"(?i)iteraci[oó]n\s*(\d+)", log)
    return max(int(n) for n in nums) if nums else None


def run_lai(lai: Path, base_url: str, model: str, task: str, workspace: Path,
            max_iterations: int, log_path: Path, timeout_s: int) -> dict:
    cmd = [
        str(lai),
        "--model", model,
        "--base-url", base_url,
        "--no-native-tools",
        "auto", task,
        "--max-iterations", str(max_iterations),
    ]
    started = time.time()
    try:
        proc = subprocess.run(
            cmd, cwd=str(workspace), capture_output=True, text=True,
            encoding="utf-8", errors="replace", timeout=timeout_s,
        )
        exit_code = proc.returncode
        out = (proc.stdout or "") + "\n" + (proc.stderr or "")
    except subprocess.TimeoutExpired as exc:
        exit_code = -9
        out = (exc.stdout or "") + "\nTIMEOUT\n" + (exc.stderr or "")
        if isinstance(out, bytes):
            out = out.decode("utf-8", errors="replace")
    log_path.write_text(f"$ {' '.join(cmd)}\n\n{out}", encoding="utf-8")
    return {
        "task": task,
        "exit_code": exit_code,
        "seconds": round(time.time() - started, 1),
        "iterations": parse_iterations(out),
        "log": str(log_path),
    }


OUTPUT_MARKERS = (
    "que imprima:",
    "que imprime:",
    "para imprimir:",
    "que muestre por pantalla:",
    "con print del mensaje:",
    "imprima:",
    "imprime:",
    "imprimir:",
)


def derive_task_target(task: str, default_file: str = "hola.py") -> tuple[str, str | None]:
    """Deriva (archivo.py, salida_esperada) de la tarea.

    Permite variantes de generalización (p. ej. saludo.py / buenos dias) sin
    hardcodear el nombre ni el mensaje. Sin marcador de salida devuelve None.
    """
    files = re.findall(r"[A-Za-z0-9_\-]+\.py", task)
    file_name = files[0] if files else default_file
    lower = task.lower()
    expected: str | None = None
    for marker in OUTPUT_MARKERS:
        pos = lower.find(marker)
        if pos != -1:
            raw = task[pos + len(marker):].splitlines()[0].strip()
            raw = raw.rstrip(".;").strip()
            if raw:
                expected = raw
            break
    return file_name, expected


def run_python(workspace: Path, script: str) -> str:
    proc = subprocess.run(
        [sys.executable, script], cwd=str(workspace), capture_output=True,
        text=True, encoding="utf-8", errors="replace", timeout=60,
    )
    if proc.returncode != 0:
        return f"<exit {proc.returncode}: {proc.stderr.strip()[:200]}>"
    return proc.stdout.strip()


def main() -> int:
    parser = argparse.ArgumentParser(description="Regla 39: hola.py con modelo local entrenado")
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument("--max-iterations", type=int, default=4)
    parser.add_argument("--server-timeout", type=int, default=300)
    parser.add_argument("--run-timeout", type=int, default=900)
    parser.add_argument("--workdir", default=None, help="Directorio de trabajo (default: temporal)")
    parser.add_argument("--task-create", default="Crea hola.py que imprima: hola",
                        help="Tarea del paso A (Regla 39: crear hola.py)")
    parser.add_argument("--task-edit", default="Edita hola.py para que imprima: hola desde lai",
                        help="Tarea del paso B (Regla 39: editar hola.py)")
    parser.add_argument("--adapter", default=str(ADAPTER),
                        help="Directorio del adaptador LoRA a servir")
    args = parser.parse_args()
    adapter = Path(args.adapter)

    py_server = DEFAULT_VENV_PY if DEFAULT_VENV_PY.exists() else Path(sys.executable)
    lai = DEFAULT_LAI
    if not lai.exists():
        print(f"[regla39] falta binario de lai: {lai}", file=sys.stderr)
        return 2
    if not adapter.exists() or not (adapter / "adapter_model.safetensors").exists():
        print(f"[regla39] falta adaptador: {adapter}", file=sys.stderr)
        return 2
    if not BASE_MODEL.exists():
        print(f"[regla39] falta base: {BASE_MODEL}", file=sys.stderr)
        return 2

    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    workdir = Path(args.workdir) if args.workdir else Path.cwd() / f"regla39_tmp_{stamp}"
    workdir.mkdir(parents=True, exist_ok=True)
    workspace = workdir / "workspace"
    if workspace.exists():
        shutil.rmtree(workspace)
    workspace.mkdir()

    server_log = (workdir / "server.log").open("w", encoding="utf-8")
    server_cmd = [
        str(py_server), str(REPO / "scripts" / "serve_local_adapter.py"),
        "--base", str(BASE_MODEL), "--adapter", str(adapter),
        "--port", str(args.port), "--verbose",
    ]
    print(f"[regla39] servidor: {' '.join(server_cmd)}")
    server = subprocess.Popen(server_cmd, cwd=str(REPO), stdout=server_log,
                              stderr=subprocess.STDOUT)
    result: dict = {
        "regla": 39,
        "fecha_utc": stamp,
        "modelo_base": str(BASE_MODEL.relative_to(REPO)),
        "adaptador": str(adapter.relative_to(REPO)) if adapter.is_relative_to(REPO) else str(adapter),
        "adaptador_sha256": sha256_file(adapter / "adapter_model.safetensors"),
        "arnes": "lai auto --no-native-tools",
        "lai_bin": str(lai.relative_to(REPO)),
        "endpoint": f"http://127.0.0.1:{args.port}/v1",
        "pasos": [],
        "veredicto": "NO_CUMPLE",
    }
    try:
        if not wait_health(args.port, args.server_timeout):
            print("[regla39] el servidor no respondió /health", file=sys.stderr)
            return 1
        print("[regla39] servidor listo")

        file_a, expected_a = derive_task_target(args.task_create)
        file_b, expected_b = derive_task_target(args.task_edit, default_file=file_a)
        result["archivo_paso_a"] = file_a
        result["archivo_paso_b"] = file_b

        # Paso A: creación
        print(f"[regla39] paso A: crear {file_a}")
        step_a = run_lai(lai, result["endpoint"], "lai-adapter-local",
                         args.task_create, workspace,
                         args.max_iterations, workdir / "lai_create.log",
                         args.run_timeout)
        target_a = workspace / file_a
        out_a = run_python(workspace, file_a) if target_a.exists() else f"<no existe {file_a}>"
        step_a["archivo"] = file_a
        step_a["archivo_existe"] = target_a.exists()
        step_a["salida_python"] = out_a
        step_a["salida_esperada"] = expected_a
        step_a["ok"] = target_a.exists() and expected_a is not None and out_a == expected_a
        result["pasos"].append(step_a)
        print(f"[regla39] paso A: ok={step_a['ok']} salida={out_a!r}")

        # Paso B: edición
        print(f"[regla39] paso B: editar {file_b}")
        step_b = run_lai(lai, result["endpoint"], "lai-adapter-local",
                         args.task_edit,
                         workspace, args.max_iterations, workdir / "lai_edit.log",
                         args.run_timeout)
        target_b = workspace / file_b
        out_b = run_python(workspace, file_b) if target_b.exists() else f"<no existe {file_b}>"
        step_b["archivo"] = file_b
        step_b["salida_python"] = out_b
        step_b["salida_esperada"] = expected_b
        step_b["ok"] = target_b.exists() and expected_b is not None and out_b == expected_b
        result["pasos"].append(step_b)
        print(f"[regla39] paso B: ok={step_b['ok']} salida={out_b!r}")

        if step_a["ok"] and step_b["ok"]:
            result["veredicto"] = "CUMPLE"
        (workdir / "regla39_result.json").write_text(
            json.dumps(result, indent=2, ensure_ascii=False), encoding="utf-8")
        print(f"[regla39] veredicto: {result['veredicto']}")
        print(f"[regla39] registro: {workdir / 'regla39_result.json'}")
        return 0 if result["veredicto"] == "CUMPLE" else 1
    finally:
        server.terminate()
        try:
            server.wait(timeout=10)
        except subprocess.TimeoutExpired:
            server.kill()
        server_log.close()
        # El workdir se conserva siempre: contiene regla39_result.json (Regla 10/12).


if __name__ == "__main__":
    sys.exit(main())
