"""Comparación experimental de harness: lai vs OpenCode con el MISMO modelo cloud.

**Esto NO mide la capacidad de lai.** Mide únicamente cómo ejecuta las
herramientas cada harness sobre un modelo idéntico. lai se ejecuta con
`--allow-remote`, que es una excepción explícita a la Regla 4 concedida por el
operador para este experimento (ver `DOCS/CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md`).
Los resultados no se publican como capacidad de lai (Regla 12).

Uso:
    python benchmarks/harness_compare/bench_runner.py --reps 3
    python benchmarks/harness_compare/bench_runner.py --harness lai --task task1_bug
    python benchmarks/harness_compare/summarize.py

Rutas configurables por variable de entorno:
    LAI_BIN        binario de lai (por defecto target/release/lai.exe del repo)
    OPENCODE_BIN   ejecutable de opencode
    LAI_AUTH_JSON  auth.json de opencode (de donde se lee la clave de OpenRouter)
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parent.parent
FIXTURES = ROOT / "fixtures"
LOGS = ROOT / "logs"
RESULTS = ROOT / "results.jsonl"

# Los directorios de corrida viven FUERA del repositorio a propósito.
# OpenCode resuelve el "project root" subiendo hasta el `.git` más cercano, así
# que si la corrida ocurre dentro del repo trabaja sobre el árbol del repo
# (llegó a editar los fixtures) en lugar del directorio de trabajo. Fuera del
# repo, ambos harnesses operan sobre el mismo directorio y con las mismas rutas
# relativas.
RUNS = Path(
    os.environ.get("LAI_BENCH_RUNS")
    or (Path(tempfile.gettempdir()) / "lai_harness_compare" / "runs")
)


def _default_opencode() -> str:
    """`opencode` no está en PATH como .exe en Windows: se instala como .cmd."""
    if os.name != "nt":
        return "opencode"
    found = shutil.which("opencode")
    if found:
        return found
    npm = Path(os.environ.get("APPDATA", "")) / "npm" / "opencode.cmd"
    return str(npm)


LAI = os.environ.get(
    "LAI_BIN", str(REPO / "lai_rust" / "target" / "release" / ("lai.exe" if os.name == "nt" else "lai"))
)
OPENCODE = os.environ.get("OPENCODE_BIN") or _default_opencode()
AUTH = Path(
    os.environ.get(
        "LAI_AUTH_JSON",
        Path.home() / ".local" / "share" / "opencode" / "auth.json",
    )
)

# Mismo modelo para ambos harness. Los modelos `:free` de OpenRouter son la vía
# práctica: la clave usada tiene 0,10 USD/día de presupuesto.
# Para modelo local: LAI_LOCAL_MODEL=1 usa llama.cpp/ollama
# Modelo local configurable: LAI_MODEL (default: qwen3-8b)
# URL base configurable: LAI_BASE_URL (default: http://localhost:11434/v1 para ollama)
USE_LOCAL = os.environ.get("LAI_LOCAL_MODEL") == "1"
LOCAL_MODEL = os.environ.get("LAI_MODEL", "qwen3-8b")
LOCAL_BASE = os.environ.get("LAI_BASE_URL", "http://localhost:11434/v1")
if USE_LOCAL:
    MODEL = LOCAL_MODEL
    PROVIDER_BASE = LOCAL_BASE
    # OpenCode usa formato provider/model para endpoints OpenAI-compatibles
    OPENCODE_MODEL = f"openai/{LOCAL_MODEL}"
else:
    MODEL = "nvidia/nemotron-3.5-lightning:free"
    PROVIDER_BASE = "https://openrouter.ai/api/v1"
    OPENCODE_MODEL = f"openrouter/{MODEL}"

TIMEOUT_AGENT = 600
TIMEOUT_PYTEST = 180

TASKS = {
    "task1_bug": {
        "prompt": (
            "Make every test in test_calc.py pass. Do not modify test_calc.py. "
            "Fix the implementation in calc.py."
        ),
        "tests": "test_calc.py",
        "kind": "bug fix (2 bugs: add usa -, divide no lanza en b==0)",
    },
    "task2_feature": {
        "prompt": (
            "Implement slugify() in textutil.py so that every test in test_textutil.py passes. "
            "Do not modify test_textutil.py. Accented characters must be folded to ASCII "
            "(e.g. 'é' -> 'e'), punctuation must become separators, and leading/trailing "
            "separators must be removed."
        ),
        "tests": "test_textutil.py",
        "kind": "feature (slugify con folding Unicode y normalización de separadores)",
    },
    "task3_refactor": {
        "prompt": (
            "Fix the bug in the pkg/ package so that every test in test_app.py passes. "
            "Do not modify test_app.py. The public API of pkg.utils must not change."
        ),
        "tests": "test_app.py",
        "kind": "bug multi-archivo (format_name devuelve 'last, first'; se espera 'first last')",
    },
    # --- Tareas añadidas 2026-12-01 (segunda tanda, dificultad mayor) ---
    "task4_bug_hidden": {
        "prompt": (
            "Make every test in test_handlers.py pass. Do not modify test_handlers.py. "
            "There is more than one defect and they are not in the same file; read "
            "pkg/registry.py and pkg/handlers.py before editing. The documented "
            "behaviour of the package is authoritative, not the current code."
        ),
        "tests": "test_handlers.py",
        "kind": "bug no local multi-archivo (2 causas: lookup no normaliza el tipo; estado compartido por argumento por defecto mutable)",
    },
    "task5_algo": {
        "prompt": (
            "Implement resolve() in scheduler.py so that every test in test_scheduler.py "
            "passes. Do not modify test_scheduler.py. The docstring of resolve() is the "
            "specification: deterministic lexicographic tie-break, duplicate dependencies "
            "count once, UnknownDependency when a dependency is not a node, CycleError on "
            "cycles."
        ),
        "tests": "test_scheduler.py",
        "kind": "algoritmo con semántica estricta (orden topológico determinista, detección de ciclos y de dependencias desconocidas)",
    },
    "task6_state": {
        "prompt": (
            "Make every test in test_ratelimit.py pass. Do not modify test_ratelimit.py. "
            "Fix TokenBucket in ratelimit.py. Read the docstring of allow(): the bucket must "
            "never accumulate more than `capacity` tokens and a request larger than "
            "`capacity` must never be granted."
        ),
        "tests": "test_ratelimit.py",
        "kind": "estado con reloj falso (refill acotado por capacidad, rechazo de n > capacity)",
    },
}


def openrouter_key() -> str:
    data = json.loads(AUTH.read_text(encoding="utf-8"))
    return data["openrouter"]["key"]


def copy_fixture(task: str, dest: Path) -> None:
    if dest.exists():
        shutil.rmtree(dest, ignore_errors=True)
    shutil.copytree(FIXTURES / task, dest)


def run_process(cmd, cwd: Path, timeout: int, env: dict | None = None):
    """Devuelve (rc, salida, timed_out, segundos)."""
    started = time.time()
    proc = subprocess.Popen(
        cmd,
        cwd=str(cwd),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        env=env,
        shell=isinstance(cmd, str),
    )
    try:
        out, _ = proc.communicate(timeout=timeout)
        timed_out = False
    except subprocess.TimeoutExpired:
        proc.kill()
        try:
            out, _ = proc.communicate(timeout=30)
        except subprocess.TimeoutExpired:
            out = ""
        timed_out = True
    return proc.returncode, out or "", timed_out, round(time.time() - started, 1)


def parse_lai_usage(text: str) -> tuple[int | None, int | None]:
    m = re.search(r"prompt\s+(\d+)\s+tokens,\s*completion\s+(\d+)\s+tokens", text)
    if not m:
        return None, None
    return int(m.group(1)), int(m.group(2))


def parse_lai_tools(text: str) -> int:
    return len(re.findall(r"^\s*→ ", text, re.MULTILINE))


def parse_lai_steps(text: str) -> int:
    return len(re.findall(r"^--- Iteration \d+ of \d+ ---", text, re.MULTILINE))


def parse_opencode_json(text: str):
    """Devuelve (prompt_tokens, completion_tokens, tool_calls, steps)."""
    prompt = completion = tools = steps = 0
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            ev = json.loads(line)
        except json.JSONDecodeError:
            continue
        if ev.get("type") == "tool_use":
            tools += 1
        elif ev.get("type") == "step_finish":
            steps += 1
            tok = ev.get("part", {}).get("tokens", {})
            prompt += tok.get("input", 0) or 0
            completion += tok.get("output", 0) or 0
    return prompt, completion, tools, steps


def files_changed(fixture: Path, rundir: Path) -> list[str]:
    """Archivos del fixture modificados o borrados por el agente.

    Se ignoran artefactos de ejecución (`__pycache__`, `.pytest_cache`, `*.pyc`):
    no son cambios del agente y ensucian la comparación.
    """
    changed = []
    for src in fixture.rglob("*"):
        if not src.is_file():
            continue
        rel = src.relative_to(fixture)
        if _is_artifact(rel):
            continue
        dst = rundir / rel
        if not dst.exists():
            changed.append(f"{rel} (borrado)")
        elif dst.read_bytes() != src.read_bytes():
            changed.append(str(rel))
    return changed


def _is_artifact(rel: Path) -> bool:
    parts = set(rel.parts)
    return (
        "__pycache__" in parts
        or ".pytest_cache" in parts
        or rel.suffix == ".pyc"
    )


def tests_touched(fixture: Path, rundir: Path, test_file: str) -> bool:
    """True si el agente modificó el archivo de tests (haría trampa)."""
    src = fixture / test_file
    dst = rundir / test_file
    return not dst.exists() or dst.read_bytes() != src.read_bytes()


def assert_fixture_pristine(task: str) -> None:
    """Aborta si el fixture no está exactamente en su estado original.

    Dos comprobaciones: la huella SHA-256 (detecta cualquier edición, incluso
    una que lo deje igual de roto) y que siga fallando. Sin esta guarda una
    corrida contaminada se mide como "resuelta" desde el principio; pasó de
    verdad con OpenCode, que editó los fixtures cuando las corridas se hacían
    dentro del repo.
    """
    sums = FIXTURES / "SHA256SUMS"
    if sums.exists():
        expected = {}
        for line in sums.read_text(encoding="utf-8").splitlines():
            if line.strip():
                h, rel = line.split("  ", 1)
                expected[rel] = h
        for p in sorted((FIXTURES / task).rglob("*")):
            if not p.is_file() or p.suffix == ".pyc" or "__pycache__" in p.parts:
                continue
            rel = p.relative_to(FIXTURES).as_posix()
            if rel not in expected:
                raise SystemExit(f"ABORT: '{rel}' no está en fixtures/SHA256SUMS.")
            if hashlib.sha256(p.read_bytes()).hexdigest() != expected[rel]:
                raise SystemExit(
                    f"ABORT: el fixture '{rel}' fue modificado (huella distinta)."
                )

    fixture = FIXTURES / task
    rc, out, timed_out, _ = run_process(
        [sys.executable, "-m", "pytest", "-q", TASKS[task]["tests"]],
        fixture,
        timeout=TIMEOUT_PYTEST,
    )
    if rc == 0:
        raise SystemExit(
            f"ABORT: el fixture '{task}' ya pasa sus tests; está modificado.\n{out[-500:]}"
        )


def run_one(harness: str, task: str, rep: int) -> dict:
    spec = TASKS[task]
    assert_fixture_pristine(task)
    rundir = RUNS / f"{task}__{harness}__r{rep}"
    copy_fixture(task, rundir)

    env = os.environ.copy()
    env["LAI_API_KEY"] = openrouter_key()

    if harness == "lai":
        # Profile can be set via LAI_PROFILE env var (bash or full)
        profile = os.environ.get("LAI_PROFILE", "full")
        cmd = [
            LAI,
            "--base-url",
            PROVIDER_BASE,
            "--model",
            MODEL,
        ]
        if not USE_LOCAL:
            cmd.append("--allow-remote")  # excepción explícita a la Regla 4 (experimento)
        cmd.extend([
            "auto",
            spec["prompt"],
            "--max-iterations",
            "8",
            "--profile",
            profile,
        ])
    else:
        cmd = [
            OPENCODE,
            "run",
            "--auto",
            "--format",
            "json",
            spec["prompt"],
        ]
        # For local models, don't pass --model so it uses config (openai-compatible provider)
        if not USE_LOCAL:
            cmd = [
                OPENCODE,
                "run",
                "--model",
                OPENCODE_MODEL,
                "--auto",
                "--format",
                "json",
                spec["prompt"],
            ]

    rc, out, timed_out, seconds = run_process(cmd, rundir, timeout=TIMEOUT_AGENT, env=env)
    LOGS.mkdir(parents=True, exist_ok=True)
    log = LOGS / f"{task}__{harness}__r{rep}.log"
    log.write_text(out, encoding="utf-8", errors="replace")

    if harness == "lai":
        prompt_tokens, completion_tokens = parse_lai_usage(out)
        tools = parse_lai_tools(out)
        steps = parse_lai_steps(out)
    else:
        prompt_tokens, completion_tokens, tools, steps = parse_opencode_json(out)

    pytest_rc, pytest_out, pytest_timeout, _ = run_process(
        [sys.executable, "-m", "pytest", "-q", spec["tests"]], rundir, timeout=TIMEOUT_PYTEST
    )
    (LOGS / f"{task}__{harness}__r{rep}.pytest.log").write_text(
        pytest_out, encoding="utf-8", errors="replace"
    )

    provider_name = "llama.cpp-local" if USE_LOCAL else "openrouter"
    record = {
        "run_id": f"{task}__{harness}__r{rep}",
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "harness": harness,
        "task": task,
        "task_kind": spec["kind"],
        "model": MODEL,
        "provider": provider_name,
        "agent_rc": rc,
        "agent_timeout": timed_out,
        "agent_seconds": seconds,
        "resolved": pytest_rc == 0 and not pytest_timeout,
        "pytest_rc": pytest_rc,
        "tests_modified": tests_touched(FIXTURES / task, rundir, spec["tests"]),
        "steps": steps,
        "prompt_tokens": prompt_tokens,
        "completion_tokens": completion_tokens,
        "tool_calls": tools,
        "files_changed": files_changed(FIXTURES / task, rundir),
        "log": str(log.relative_to(ROOT)),
    }
    print(json.dumps(record, ensure_ascii=False))
    with RESULTS.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(record, ensure_ascii=False) + "\n")
    return record


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--harness", choices=["lai", "opencode", "both"], default="both")
    ap.add_argument(
        "--task",
        nargs="+",
        choices=list(TASKS) + ["all"],
        default=["all"],
        help="Una o varias tareas, o 'all'",
    )
    ap.add_argument("--reps", type=int, default=1)
    ap.add_argument(
        "--fresh",
        action="store_true",
        help="Borra results.jsonl antes de empezar (no borra logs/ ni runs/)",
    )
    args = ap.parse_args()

    RUNS.mkdir(parents=True, exist_ok=True)
    LOGS.mkdir(exist_ok=True)
    if args.fresh and RESULTS.exists():
        RESULTS.unlink()

    harnesses = ["lai", "opencode"] if args.harness == "both" else [args.harness]
    tasks = list(TASKS) if "all" in args.task else args.task

    for task in tasks:
        for harness in harnesses:
            for rep in range(1, args.reps + 1):
                run_one(harness, task, rep)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
