"""Auditoría independiente de las corridas del benchmark.

No confía en `results.jsonl` ni en el runner. Para cada corrida:

1. parte del fixture original,
2. **reproduce** las operaciones de escritura registradas en el log del agente
   (los tool calls que el propio agente emitió),
3. compara el resultado con los archivos que quedaron en el directorio de corrida.

Si coinciden, el estado final lo produjo el agente y nadie tocó nada por fuera.
Si no coinciden, la corrida es NO VERIFICABLE y se marca como sospechosa.

Uso:
    python benchmarks/harness_compare/audit_runs.py
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FIXTURES = ROOT / "fixtures"
RESULTS = ROOT / "results.jsonl"
import os
import tempfile
RUNS = Path(
    os.environ.get("LAI_BENCH_RUNS")
    or (Path(tempfile.gettempdir()) / "lai_harness_compare" / "runs")
)

# Herramientas que escriben y sabemos reproducir.
LAI_OPS = {"write_file", "replace_lines", "edit", "create_file"}
OC_OPS = {"write", "edit", "patch"}

LAI_CALL_RE = re.compile(r"^\s*→\s+(\w+)\s+\((.*)\)\s*$")

ARTIFACT_PARTS = {
    "target",
    "node_modules",
    ".pytest_cache",
    "__pycache__",
    ".lai",
    ".benchmarks",
    ".git",
}
ARTIFACT_SUFFIXES = (".pyc", ".rlib", ".rmeta")


def is_artifact(rel: str) -> bool:
    parts = set(rel.split("/"))
    return bool(parts & ARTIFACT_PARTS) or rel.endswith(ARTIFACT_SUFFIXES)


def seed_from_fixture(task: str) -> dict[str, str]:
    """Estado inicial = contenido exacto del fixture."""
    base = FIXTURES / task
    files: dict[str, str] = {}
    for src in base.rglob("*"):
        if src.is_file():
            rel = src.relative_to(base).as_posix()
            if is_artifact(rel):
                continue
            files[rel] = src.read_text(encoding="utf-8", errors="replace")
    return files


def apply_write(files: dict[str, str], path: str, content: str) -> None:
    files[path.replace("\\", "/")] = content


def apply_replace_lines(files: dict[str, str], path: str, start: int, end: int, new: str) -> None:
    key = path.replace("\\", "/")
    lines = files.get(key, "").split("\n")
    # start/end son 1-based e inclusivos.
    lines[start - 1 : end] = new.split("\n")
    files[key] = "\n".join(lines)


def apply_edit(files: dict[str, str], path: str, old: str, new: str) -> None:
    key = path.replace("\\", "/")
    cur = files.get(key)
    if cur is None:
        raise KeyError(f"edit sobre archivo no leído: {key}")
    if old not in cur:
        raise ValueError(f"oldString ausente en {key}")
    files[key] = cur.replace(old, new, 1)


def relativize(path: str, rundir: Path) -> str:
    p = Path(path)
    if p.is_absolute():
        try:
            return p.relative_to(rundir).as_posix()
        except ValueError:
            return p.as_posix()
    return path.replace("\\", "/")


def replay_lai(log_text: str, rundir: Path, seed: dict[str, str]) -> tuple[dict[str, str], list[str]]:
    """Devuelve (archivos escritos, avisos)."""
    files: dict[str, str] = dict(seed)
    warnings: list[str] = []
    for line in log_text.splitlines():
        m = LAI_CALL_RE.match(line)
        if not m:
            continue
        name, raw = m.group(1), m.group(2)
        try:
            args = json.loads(raw)
        except json.JSONDecodeError:
            warnings.append(f"JSON ilegible en {name}")
            continue
        path = relativize(args.get("path", ""), rundir)
        try:
            if name == "write_file":
                apply_write(files, path, args.get("content", ""))
            elif name == "replace_lines":
                apply_replace_lines(
                    files,
                    path,
                    int(args["start_line"]),
                    int(args["end_line"]),
                    args.get("new_content", ""),
                )
            elif name == "edit":
                apply_edit(files, path, args["old_string"], args["new_string"])
            elif name == "apply_patch":
                warnings.append("apply_patch no reproducible (se omite)")
        except (KeyError, ValueError, TypeError) as exc:
            warnings.append(f"{name} no aplicable: {exc}")
    return files, warnings


def replay_opencode(log_text: str, rundir: Path, seed: dict[str, str]) -> tuple[dict[str, str], list[str]]:
    files: dict[str, str] = dict(seed)
    warnings: list[str] = []
    for line in log_text.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            ev = json.loads(line)
        except json.JSONDecodeError:
            continue
        if ev.get("type") != "tool_use":
            continue
        part = ev.get("part", {})
        tool = part.get("tool")
        if tool not in OC_OPS:
            continue
        inp = part.get("state", {}).get("input", {}) or {}
        path = relativize(inp.get("path", ""), rundir)
        try:
            if tool == "write":
                apply_write(files, path, inp.get("content", ""))
            elif tool == "edit":
                apply_edit(files, path, inp.get("oldString", ""), inp.get("newString", ""))
            elif tool == "patch":
                warnings.append("patch no reproducible (se omite)")
        except (KeyError, ValueError, TypeError) as exc:
            warnings.append(f"{tool} no aplicable: {exc}")
    return files, warnings


def main() -> int:
    rows = [
        json.loads(l)
        for l in RESULTS.read_text(encoding="utf-8").splitlines()
        if l.strip()
    ]
    ok = suspicious = 0
    print(f"{'run':42} {'replay':10} {'en disco':10} resultado")
    print("-" * 88)
    for r in rows:
        run_id = r["run_id"]
        rundir = RUNS / run_id
        log = Path(r["log"])
        if not log.is_absolute():
            log = ROOT / log
        if not rundir.exists():
            print(f"{run_id:42} {'-':10} {'-':10} DIRECTORIO AUSENTE")
            suspicious += 1
            continue
        if not log.exists():
            print(f"{run_id:42} {'-':10} {'-':10} LOG AUSENTE")
            suspicious += 1
            continue

        text = log.read_text(encoding="utf-8", errors="replace")
        seed = seed_from_fixture(r["task"])
        if r["harness"] == "lai":
            replayed, warns = replay_lai(text, rundir, seed)
        else:
            replayed, warns = replay_opencode(text, rundir, seed)

        # Sólo se comparan los archivos que el replay efectivamente modificó.
        changed = {k: v for k, v in replayed.items() if seed.get(k) != v}
        mismatches = []
        for rel, content in changed.items():
            disk = rundir / rel
            if not disk.exists():
                mismatches.append(f"{rel}: falta en disco")
            elif disk.read_text(encoding="utf-8", errors="replace") != content:
                mismatches.append(f"{rel}: contenido distinto")

        # Además: ningún archivo fuente del directorio de corrida puede quedar
        # sin explicación. Si aparece un archivo que ni el fixture ni el log
        # justifican, alguien escribió por fuera del agente.
        explained = set(replayed)
        for disk in rundir.rglob("*"):
            if not disk.is_file():
                continue
            rel = disk.relative_to(rundir).as_posix()
            if is_artifact(rel):
                continue
            if rel in explained:
                continue
            mismatches.append(f"{rel}: presente en disco y no explicado por el log")

        status = "VERIFICADA" if not mismatches else "NO COINCIDE"
        if mismatches:
            suspicious += 1
        else:
            ok += 1
        print(f"{run_id:42} {len(changed):<10} {len(mismatches):<10} {status}")
        for m in mismatches:
            print(f"{'':42}   ↳ {m}")
        for w in warns[:3]:
            print(f"{'':42}   ! {w}")

    print("-" * 88)
    print(f"verificadas: {ok}/{len(rows)}   sospechosas: {suspicious}/{len(rows)}")
    return 0 if suspicious == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
