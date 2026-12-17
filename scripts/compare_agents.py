#!/usr/bin/env python3
"""Comparación real lai vs opencode con el MISMO modelo local (Oleada 4.4).

Mide, sobre un conjunto de tareas idéntico y verificable:

- éxito (el `verify.sh` de la tarea sale con 0),
- tiempo de pared,
- tokens de entrada/salida (leídos de la salida real de cada agente),
- y si el agente tocó archivos.

Reglas que respeta:
- Regla 4: el modelo es local (Ollama en localhost).
- Regla 12: publica denominador, n y contexto; con n < 30 marca PRELIMINAR.
- Regla 15: cada tarea tiene un `verify.sh` que puede fallar de verdad.

Uso:
    python scripts/compare_agents.py --tasks DIR --model qwen2.5-coder:7b \
        --out DOCS/COMPARATIVA_AGENTES.md
    python scripts/compare_agents.py --tasks DIR --only lai
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, asdict
from functools import lru_cache
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
_BIN_NAME = "lai.exe" if sys.platform == "win32" else "lai"
LAI_BIN = HERE / "lai_rust" / "target" / "debug" / _BIN_NAME


@lru_cache(maxsize=1)
def resolve_bash() -> str:
    """intérprete bash que ejecuta de verdad (Git Bash en Windows).

    En Windows `shutil.which("bash")` puede apuntar al stub de WSL sin
    distribución; se sondea `bash -c "exit 0"` y se prefiere Git Bash.
    """
    override = os.environ.get("LAI_BASH")
    if override:
        return override
    candidates: list[str] = []
    if sys.platform == "win32":
        for candidate in (
            shutil.which("bash"),
            r"C:\Program Files\Git\bin\bash.exe",
            r"C:\Program Files\Git\usr\bin\bash.exe",
            r"C:\Program Files (x86)\Git\bin\bash.exe",
        ):
            if candidate and candidate not in candidates:
                candidates.append(candidate)
    else:
        candidates.append(shutil.which("bash") or "bash")
    for candidate in candidates:
        try:
            probe = subprocess.run(
                [candidate, "-c", "exit 0"], capture_output=True, timeout=10, check=False
            )
        except (OSError, subprocess.SubprocessError):
            continue
        if probe.returncode == 0:
            return candidate
    return "bash"


@dataclass
class RunResult:
    task: str
    agent: str
    success: bool
    duration_s: float
    input_tokens: int | None
    output_tokens: int | None
    files_changed: int
    exit_code: int
    note: str = ""
    changed: list[str] | None = None


def load_tasks(root: Path) -> list[Path]:
    # Case 1: root is a parent directory containing task subdirectories
    tasks = [p for p in sorted(root.iterdir()) if p.is_dir() and (p / "task.txt").exists()]
    
    # Case 2: root itself is a task directory
    if not tasks and (root / "task.txt").exists() and (root / "verify.sh").exists():
        tasks = [root]
    
    if not tasks:
        raise SystemExit(f"no hay tareas en {root} (cada una necesita task.txt y verify.sh)")
    for t in tasks:
        if not (t / "verify.sh").exists():
            raise SystemExit(f"{t} no tiene verify.sh")
    return tasks


def prepare_workdir(task: Path, dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    setup = task / "setup"
    if setup.is_dir():
        for item in setup.iterdir():
            if item.is_dir():
                shutil.copytree(item, dest / item.name)
            else:
                shutil.copy2(item, dest / item.name)
    subprocess.run(["git", "init", "-q"], cwd=dest, check=True)
    subprocess.run(["git", "config", "user.email", "t@example.com"], cwd=dest, check=True)
    subprocess.run(["git", "config", "user.name", "t"], cwd=dest, check=True)
    subprocess.run(["git", "add", "-A"], cwd=dest, check=True)
    # Una tarea sin archivos de partida necesita un commit vacío para tener HEAD.
    subprocess.run(
        ["git", "commit", "-q", "--allow-empty", "-m", "base"], cwd=dest, check=True
    )


def changed_list(workdir: Path) -> list[str]:
    out = subprocess.run(
        ["git", "status", "--porcelain"], cwd=workdir, capture_output=True, text=True
    )
    files = []
    for line in out.stdout.splitlines():
        if not line.strip():
            continue
        path = line[3:].strip()
        # `.lai/` es estado interno del agente, no una edición del usuario.
        if path == ".lai/" or path.startswith(".lai/"):
            continue
        files.append(path)
    return files


def changed_files(workdir: Path) -> int:
    return len(changed_list(workdir))


LAI_TOKENS = re.compile(r"prompt (\d+) tokens, completion (\d+) tokens")


def run_lai(task: Path, workdir: Path, model: str, timeout: int) -> RunResult:
    prompt = (task / "task.txt").read_text(encoding="utf-8").strip()
    started = time.time()
    proc = subprocess.run(
        [
            str(LAI_BIN),
            "--model",
            model,
            "--base-url",
            "http://127.0.0.1:11434/v1",
            "auto",
            prompt,
            "--max-iterations",
            "6",
        ],
        cwd=workdir,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    duration = time.time() - started
    combined = proc.stdout + proc.stderr
    m = LAI_TOKENS.search(combined)
    inp = int(m.group(1)) if m else None
    out = int(m.group(2)) if m else None
    return RunResult(
        task=task.name,
        agent="lai",
        success=False,
        duration_s=round(duration, 1),
        input_tokens=inp,
        output_tokens=out,
        files_changed=changed_files(workdir),
        exit_code=proc.returncode,
        note="" if m else "sin cifras de tokens en la salida",
        changed=changed_list(workdir),
    )


OC_TOKENS = re.compile(r'"input":(\d+),"output":(\d+)')


def run_opencode(task: Path, workdir: Path, model: str, timeout: int) -> RunResult:
    prompt = (task / "task.txt").read_text(encoding="utf-8").strip()
    started = time.time()
    proc = subprocess.run(
        [
            "opencode",
            "run",
            "-m",
            f"ollama/{model}",
            "--format",
            "json",
            prompt,
        ],
        cwd=workdir,
        capture_output=True,
        text=True,
        timeout=timeout,
        env={
            **os.environ,
            "OPENCODE_DISABLE_TELEMETRY": "1",
            # `opencode` resuelve el directorio de trabajo desde `$PWD` del
            # entorno, no desde `getcwd()`. Heredado de la shell, `$PWD` apunta
            # a /home/kubuntu/lai y el agente editaba el repo REAL en lugar del
            # workdir temporal (verificado: reescribió merge_intervals.py dos
            # veces). Hay que fijarlo al workdir de la corrida.
            "PWD": str(workdir),
        },
    )
    duration = time.time() - started
    inp = out = None
    # Suma de todos los step_finish (puede haber varios pasos por sesión).
    inputs = [int(a) for a, _ in OC_TOKENS.findall(proc.stdout)]
    outputs = [int(b) for _, b in OC_TOKENS.findall(proc.stdout)]
    if inputs:
        inp = sum(inputs)
        out = sum(outputs)
    return RunResult(
        task=task.name,
        agent="opencode",
        success=False,
        duration_s=round(duration, 1),
        input_tokens=inp,
        output_tokens=out,
        files_changed=changed_files(workdir),
        exit_code=proc.returncode,
        note="" if inputs else "sin cifras de tokens en la salida",
        changed=changed_list(workdir),
    )


def verify(task: Path, workdir: Path, timeout: int = 120) -> tuple[bool, str]:
    # La ruta debe ser absoluta: `cwd` es el directorio temporal de la corrida,
    # así que una ruta relativa como `scripts/tasks_compare/t1/verify.sh` no
    # existiría y TODA verificación fallaría en falso.
    proc = subprocess.run(
        [resolve_bash(), str((task / "verify.sh").resolve())],
        cwd=workdir,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    detail = (proc.stdout + proc.stderr).strip()
    return proc.returncode == 0, detail


def run_one(task: Path, agent: str, model: str, timeout: int) -> RunResult:
    with tempfile.TemporaryDirectory(prefix=f"cmp-{agent}-") as tmp:
        workdir = Path(tmp) / "repo"
        prepare_workdir(task, workdir)
        if agent == "lai":
            result = run_lai(task, workdir, model, timeout)
        elif agent == "opencode":
            result = run_opencode(task, workdir, model, timeout)
        else:
            raise SystemExit(f"agente desconocido: {agent}")
        ok, detail = verify(task, workdir)
        result.success = ok
        if not ok and detail:
            result.note = (result.note + " | " if result.note else "") + detail[:200]
        return result


def render_markdown(results: list[RunResult], model: str) -> str:
    agents = sorted({r.agent for r in results})
    tasks = sorted({r.task for r in results})
    lines = [
        "# Comparación lai vs opencode (mismo modelo local)",
        "",
        f"- **Modelo:** `{model}` (Ollama en `127.0.0.1:11434`, Regla 4)",
        f"- **Tareas:** {len(tasks)} · **Corridas:** {len(results)}",
        f"- **Fecha:** {time.strftime('%Y-%m-%d')}",
        "- **Verificación:** el `verify.sh` de cada tarea (puede fallar de verdad, Regla 15)",
        "",
        "## Resultado por tarea",
        "",
        "| Tarea | " + " | ".join(agents) + " |",
        "|---|" + "|".join(["---"] * len(agents)) + "|",
    ]
    for task in tasks:
        cells = []
        for agent in agents:
            r = next((x for x in results if x.task == task and x.agent == agent), None)
            if not r:
                cells.append("—")
            else:
                mark = "✅" if r.success else "❌"
                cells.append(f"{mark} {r.duration_s:.0f}s / {r.files_changed} arch")
        lines.append(f"| `{task}` | " + " | ".join(cells) + " |")

    lines += ["", "## Agregado", "", "| Métrica | " + " | ".join(agents) + " |"]
    lines.append("|---|" + "|".join(["---"] * len(agents)) + "|")
    for agent in agents:
        pass
    rows = [
        ("Éxito", lambda rs: f"{sum(r.success for r in rs)}/{len(rs)}"),
        (
            "Tiempo medio (s)",
            lambda rs: f"{sum(r.duration_s for r in rs) / len(rs):.0f}" if rs else "—",
        ),
        (
            "Tokens entrada (total)",
            lambda rs: (
                str(sum(r.input_tokens for r in rs if r.input_tokens is not None))
                if any(r.input_tokens is not None for r in rs)
                else "sin datos"
            ),
        ),
        (
            "Tokens salida (total)",
            lambda rs: (
                str(sum(r.output_tokens for r in rs if r.output_tokens is not None))
                if any(r.output_tokens is not None for r in rs)
                else "sin datos"
            ),
        ),
    ]
    for label, fn in rows:
        cells = [fn([r for r in results if r.agent == a]) for a in agents]
        lines.append(f"| {label} | " + " | ".join(cells) + " |")

    lines += [
        "",
        "## Limitaciones (declaradas)",
        "",
        "- `n` pequeño: con menos de 30 tareas el resultado es **PRELIMINAR** (Regla 12).",
        "- No mide calidad subjetiva del código, solo si pasa la verificación de la tarea.",
        "- opencode usa su propio prompt de sistema; su coste fijo de tokens no es",
        "  comparable línea a línea con el de lai.",
        "- El modelo es el mismo, pero cada agente elige temperatura y perfil de",
        "  herramientas de forma distinta: la diferencia mide el **agente**, no el modelo.",
        "- Un fallo de red o del runtime se registra con su nota, no se descarta.",
        "- **Tool calling nativo:** no todos los modelos lo soportan por igual.",
        "  `qwen2.5-coder:7b` devuelve el JSON como texto (ni lai ni opencode lo",
        "  ejecutan); `qwen3:8b` sí emite `tool_calls` nativos. Comparar agentes",
        "  con un modelo sin tool calling mide el modelo, no el agente.",
        "",
    ]
    return "\n".join(lines)


def write_json_atomic(path: Path, results: list[RunResult]) -> None:
    """Escribe el JSON de resultados de forma atómica.

    Se escribe a un temporal y se renombra con `os.replace`, para que un corte
    a mitad de escritura no deje un JSON truncado (que se leería como "no hay
    resultados" y repetiría trabajo ya hecho).
    """
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(
        json.dumps([asdict(r) for r in results], indent=2), encoding="utf-8"
    )
    tmp.replace(path)


def load_existing(path: Path) -> list[RunResult]:
    """Carga resultados previos de `--json` para reanudar.

    Si el archivo no existe o está corrupto se devuelve una lista vacía y se
    avisa por stderr: reanudar con datos ilegibles repetiría corridas, nunca
    mezclaría resultados a medias.
    """
    if not path.exists():
        return []
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, OSError) as e:
        print(f"aviso: no se pudo leer {path} ({e}); se empieza de cero", file=sys.stderr)
        return []
    if not isinstance(raw, list):
        print(f"aviso: {path} no es una lista; se empieza de cero", file=sys.stderr)
        return []
    out: list[RunResult] = []
    for item in raw:
        try:
            out.append(RunResult(**item))
        except TypeError as e:
            print(f"aviso: entrada inválida en {path} ({e}); se ignora", file=sys.stderr)
    return out


def repo_snapshot() -> str:
    """Estado del repo real (no del workdir temporal).

    Sirve de guarda: si un agente modifica el repo durante una corrida, algo va
    mal (p. ej. el bug de `$PWD` de opencode del 2026-12-07) y hay que parar en
    vez de seguir midiendo sobre un árbol corrupto.
    """
    proc = subprocess.run(
        ["git", "status", "--porcelain"],
        cwd=HERE,
        capture_output=True,
        text=True,
    )
    return proc.stdout


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", required=True, help="Directorio con las tareas")
    parser.add_argument("--model", default="qwen2.5-coder:7b", help="Modelo local (Ollama)")
    parser.add_argument("--only", action="append", choices=["lai", "opencode"], default=None)
    parser.add_argument("--timeout", type=int, default=900, help="Timeout por corrida (s)")
    parser.add_argument("--out", default=None, help="Escribir informe Markdown aquí")
    parser.add_argument("--json", default=None, help="Escribir resultados JSON aquí")
    parser.add_argument(
        "--force",
        action="store_true",
        help="Repetir también las corridas ya presentes en --json",
    )
    parser.add_argument(
        "--allow-repo-changes",
        action="store_true",
        help=(
            "No abortar si el repo real cambia durante la corrida. Por defecto se "
            "aborta: un cambio indica que el agente escribe fuera del workdir "
            "(bug de $PWD de opencode) y la medición dejaría de ser válida."
        ),
    )
    args = parser.parse_args(argv)

    tasks = load_tasks(Path(args.tasks).resolve())
    agents = args.only or ["lai", "opencode"]

    if not LAI_BIN.exists():
        print(f"falta el binario: {LAI_BIN} (cargo build)", file=sys.stderr)
        return 2

    json_path = Path(args.json) if args.json else None
    # Reanudación: se conserva lo ya medido salvo --force. El JSON se escribe
    # tras CADA corrida para que un corte no pierda el progreso.
    results: list[RunResult] = [] if (args.force or not json_path) else load_existing(json_path)
    done = {(r.task, r.agent) for r in results}
    if results:
        print(f"reanudando: {len(results)} corridas ya medidas en {json_path}", flush=True)

    for task in tasks:
        for agent in agents:
            if (task.name, agent) in done:
                print(f"↷ {task.name} / {agent} … ya medido", flush=True)
                continue
            print(f"→ {task.name} / {agent} …", flush=True)
            repo_before = repo_snapshot()
            try:
                results.append(run_one(task, agent, args.model, args.timeout))
            except subprocess.TimeoutExpired:
                results.append(
                    RunResult(
                        task=task.name,
                        agent=agent,
                        success=False,
                        duration_s=float(args.timeout),
                        input_tokens=None,
                        output_tokens=None,
                        files_changed=0,
                        exit_code=-1,
                        note="timeout",
                    )
                )
            if json_path:
                write_json_atomic(json_path, results)
            if repo_snapshot() != repo_before and not args.allow_repo_changes:
                print(
                    "ERROR: el repo real cambió durante la corrida "
                    f"({task.name}/{agent}). El agente está escribiendo fuera del "
                    "workdir; se aborta para no medir sobre un árbol corrupto.",
                    file=sys.stderr,
                )
                return 3

    md = render_markdown(results, args.model)
    print()
    print(md)

    if args.out:
        Path(args.out).write_text(md, encoding="utf-8")
        print(f"\nInforme escrito en {args.out}")
    if json_path:
        write_json_atomic(json_path, results)
        print(f"JSON escrito en {json_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
