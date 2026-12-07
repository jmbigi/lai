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
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
LAI_BIN = HERE / "lai_rust" / "target" / "debug" / "lai"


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
        env={**os.environ, "OPENCODE_DISABLE_TELEMETRY": "1"},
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
        ["bash", str((task / "verify.sh").resolve())],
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


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", required=True, help="Directorio con las tareas")
    parser.add_argument("--model", default="qwen2.5-coder:7b", help="Modelo local (Ollama)")
    parser.add_argument("--only", action="append", choices=["lai", "opencode"], default=None)
    parser.add_argument("--timeout", type=int, default=900, help="Timeout por corrida (s)")
    parser.add_argument("--out", default=None, help="Escribir informe Markdown aquí")
    parser.add_argument("--json", default=None, help="Escribir resultados JSON aquí")
    args = parser.parse_args(argv)

    tasks = load_tasks(Path(args.tasks).resolve())
    agents = args.only or ["lai", "opencode"]

    if not LAI_BIN.exists():
        print(f"falta el binario: {LAI_BIN} (cargo build)", file=sys.stderr)
        return 2

    results: list[RunResult] = []
    for task in tasks:
        for agent in agents:
            print(f"→ {task.name} / {agent} …", flush=True)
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

    md = render_markdown(results, args.model)
    print()
    print(md)

    if args.out:
        Path(args.out).write_text(md, encoding="utf-8")
        print(f"\nInforme escrito en {args.out}")
    if args.json:
        Path(args.json).write_text(
            json.dumps([asdict(r) for r in results], indent=2), encoding="utf-8"
        )
        print(f"JSON escrito en {args.json}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
