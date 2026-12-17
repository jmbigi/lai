#!/usr/bin/env python3
"""Ablaciones E0–E8 con árbol congelado (Fase 6 del plan maestro).

El plan exige: una variable por experimento, comparación pareada por tarea,
registro del contexto y nada de conclusiones a partir de una sola corrida.

Este script:

1. **Congela** el árbol de `lai` (`git archive HEAD`) y registra el SHA-256, de
   modo que la corrida queda atada a un commit exacto y no al working tree.
2. Ejecuta el **mismo** conjunto de tareas para cada variante, cambiando solo
   las variables de entorno declaradas (una por variante).
3. Compara de forma **pareada** (McNemar) contra la variante base.
4. Publica denominador, n y aviso PRELIMINAR si n < 30 (Regla 12).

Uso:
    python scripts/ablate.py --tasks DIR --model qwen2.5-coder:7b \
        --variant base= --variant budget=LAI_DURABLE_BUDGET=1 \
        --variant landlock=LAI_LANDLOCK=1 --out DOCS/ABLACIONES.md
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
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
LAI_BIN = HERE / "lai_rust" / "target" / "release" / _BIN_NAME


@lru_cache(maxsize=1)
def resolve_bash() -> str:
    """intérprete bash que ejecuta de verdad (Git Bash en Windows)."""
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
class TaskOutcome:
    variant: str
    task: str
    success: bool
    duration_s: float
    input_tokens: int | None
    output_tokens: int | None
    note: str = ""


def frozen_tree_sha() -> str:
    """SHA-256 del árbol congelado en HEAD (no del working tree)."""
    proc = subprocess.run(
        ["git", "archive", "--format=tar", "HEAD"],
        cwd=HERE,
        capture_output=True,
        check=True,
    )
    return hashlib.sha256(proc.stdout).hexdigest()


def head_commit() -> str:
    return subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=HERE, capture_output=True, text=True, check=True
    ).stdout.strip()


def parse_variant(spec: str) -> tuple[str, dict[str, str]]:
    """`nombre=K=V,K2=V2` → (nombre, env). Sin env = línea base."""
    name, _, rest = spec.partition("=")
    name = name.strip()
    if not name:
        raise SystemExit(f"variante sin nombre: {spec!r}")
    env: dict[str, str] = {}
    for pair in filter(None, (p.strip() for p in rest.split(","))):
        if "=" not in pair:
            raise SystemExit(f"variable mal formada en {name}: {pair!r}")
        k, _, v = pair.partition("=")
        env[k.strip()] = v.strip()
    return name, env


def prepare_workdir(task: Path, dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    setup = task / "setup"
    if setup.is_dir():
        import shutil

        for item in setup.iterdir():
            if item.is_dir():
                shutil.copytree(item, dest / item.name)
            else:
                shutil.copy2(item, dest / item.name)
    for args in (
        ["init", "-q"],
        ["config", "user.email", "t@example.com"],
        ["config", "user.name", "t"],
        ["add", "-A"],
        ["commit", "-q", "--allow-empty", "-m", "base"],
    ):
        subprocess.run(["git", *args], cwd=dest, check=True)


def run_task(
    task: Path, env_extra: dict[str, str], model: str, timeout: int
) -> tuple[bool, float, int | None, int | None, str]:
    import re

    prompt = (task / "task.txt").read_text(encoding="utf-8").strip()
    with tempfile.TemporaryDirectory(prefix="abl-") as tmp:
        workdir = Path(tmp) / "repo"
        prepare_workdir(task, workdir)
        started = time.time()
        env = {**os.environ, **env_extra}
        try:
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
                env=env,
            )
            out = proc.stdout + proc.stderr
            note = ""
        except subprocess.TimeoutExpired:
            out = ""
            note = "timeout"
        duration = time.time() - started
        m = re.search(r"prompt (\d+) tokens, completion (\d+) tokens", out)
        inp = int(m.group(1)) if m else None
        outp = int(m.group(2)) if m else None

        # Ruta absoluta: `cwd` es el directorio temporal, así que una ruta
        # relativa no existiría y la verificación fallaría en falso.
        verify = subprocess.run(
            [resolve_bash(), str((task / "verify.sh").resolve())],
            cwd=workdir,
            capture_output=True,
            text=True,
        )
        ok = verify.returncode == 0
        if not ok and not note:
            note = (verify.stdout + verify.stderr).strip().splitlines()[-1:] and (
                verify.stdout + verify.stderr
            ).strip().splitlines()[-1][:160] or "verify falló"
        return ok, round(duration, 1), inp, outp, note


def mcnemar(a: dict[str, bool], b: dict[str, bool]) -> dict | None:
    """McNemar exacto sobre tareas comunes (b = variante, a = base)."""
    common = set(a) & set(b)
    if not common:
        return None
    b01 = sum(1 for t in common if not a[t] and b[t])  # base falla, variante acierta
    b10 = sum(1 for t in common if a[t] and not b[t])  # base acierta, variante falla
    n = b01 + b10
    if n == 0:
        return {"a_only": b10, "b_only": b01, "p_value": 1.0, "n_discordant": 0}
    # Binomial exacta de dos colas con p=0.5.
    from math import comb

    k = min(b01, b10)
    p = sum(comb(n, i) for i in range(0, k + 1)) * 2 / (2**n)
    return {
        "a_only": b10,
        "b_only": b01,
        "p_value": round(min(p, 1.0), 4),
        "n_discordant": n,
    }


def render(outcomes: list[TaskOutcome], meta: dict) -> str:
    variants = []
    for o in outcomes:
        if o.variant not in variants:
            variants.append(o.variant)
    tasks = sorted({o.task for o in outcomes})
    lines = [
        "# Ablaciones (Fase 6 del plan maestro)",
        "",
        f"- **Commit:** `{meta['commit'][:12]}` · **árbol congelado (SHA-256):** `{meta['tree_sha'][:16]}…`",
        f"- **Binario:** `sha256:{meta['binary_sha'][:16]}…`"
        + (" · **⚠ árbol de trabajo sucio: el binario NO coincide con el commit**" if meta.get("dirty") else ""),
        f"- **Modelo:** `{meta['model']}` (Ollama local, Regla 4)",
        f"- **Tareas:** {len(tasks)} · **Variantes:** {len(variants)}",
        f"- **Estado:** {'PRELIMINAR (n < 30)' if len(tasks) < 30 else 'reportable'} (Regla 12)",
        "",
        "## Éxito por variante",
        "",
        "| Variante | Variables | Éxito | Tiempo medio | Tokens entrada |",
        "|---|---|---|---|---|",
    ]
    for v in variants:
        rs = [o for o in outcomes if o.variant == v]
        ok = sum(o.success for o in rs)
        avg = sum(o.duration_s for o in rs) / len(rs) if rs else 0
        # Un total que suma solo las corridas que reportaron tokens es
        # engañoso: si 4 de 5 no los reportan, el «total» es el de una sola.
        with_data = [o for o in rs if o.input_tokens is not None]
        toks = sum(o.input_tokens for o in with_data)
        if not with_data:
            toks_cell = "sin datos"
        elif len(with_data) < len(rs):
            toks_cell = f"{toks} (incompleto: {len(with_data)}/{len(rs)} corridas)"
        else:
            toks_cell = str(toks)
        env = meta["variants"].get(v, {})
        envs = ", ".join(f"`{k}={val}`" for k, val in env.items()) or "—"
        lines.append(
            f"| `{v}` | {envs} | {ok}/{len(rs)} | {avg:.0f}s | {toks_cell} |"
        )

    base = variants[0]
    base_map = {o.task: o.success for o in outcomes if o.variant == base}
    lines += ["", f"## Comparación pareada contra `{base}`", "", "| Variante | solo base | solo variante | p (McNemar) |", "|---|---|---|---|"]
    for v in variants[1:]:
        m = mcnemar(base_map, {o.task: o.success for o in outcomes if o.variant == v})
        if m is None:
            lines.append(f"| `{v}` | — | — | sin tareas comunes |")
        else:
            lines.append(f"| `{v}` | {m['a_only']} | {m['b_only']} | {m['p_value']} |")

    lines += [
        "",
        "## Limitaciones",
        "",
        "- `n` pequeño ⇒ PRELIMINAR: no se declara superioridad con p > 0.05 ni con n < 30.",
        "- Cada variante cambia **una** variable de entorno; el código es el mismo",
        "  (árbol congelado por SHA-256).",
        "- El modelo es local y en CPU: los tiempos no son comparables con GPU.",
        "",
    ]
    return "\n".join(lines)


def write_json_atomic(path: Path, meta: dict, outcomes: list[TaskOutcome]) -> None:
    """Escribe el JSON de ablaciones de forma atómica (temporal + rename).

    Se llama tras CADA corrida: una ablación completa tarda decenas de minutos y
    un corte no debe perder el progreso ni dejar un JSON truncado.
    """
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(
        json.dumps(
            {"meta": meta, "outcomes": [asdict(o) for o in outcomes]}, indent=2
        ),
        encoding="utf-8",
    )
    tmp.replace(path)


def load_existing_outcomes(path: Path) -> list[TaskOutcome]:
    """Carga resultados previos para reanudar; vacío si no existe o es ilegible."""
    if not path.exists():
        return []
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, OSError) as e:
        print(f"aviso: no se pudo leer {path} ({e}); se empieza de cero", file=sys.stderr)
        return []
    items = raw.get("outcomes") if isinstance(raw, dict) else None
    if not isinstance(items, list):
        print(f"aviso: {path} no tiene 'outcomes'; se empieza de cero", file=sys.stderr)
        return []
    out: list[TaskOutcome] = []
    for item in items:
        try:
            out.append(TaskOutcome(**item))
        except TypeError as e:
            print(f"aviso: entrada inválida en {path} ({e}); se ignora", file=sys.stderr)
    return out


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", required=True)
    parser.add_argument("--model", default="qwen2.5-coder:7b")
    parser.add_argument("--variant", action="append", required=True, help="nombre=K=V,K2=V2")
    parser.add_argument("--timeout", type=int, default=1200)
    parser.add_argument("--out", default=None)
    parser.add_argument("--json", default=None)
    parser.add_argument(
        "--allow-dirty",
        action="store_true",
        help="Permite correr con el árbol de trabajo sucio (el binario no coincidiría con el commit congelado)",
    )
    parser.add_argument(
        "--force",
        action="store_true",
        help="Repetir también las corridas ya presentes en --json",
    )
    args = parser.parse_args(argv)

    if not LAI_BIN.exists():
        print(f"falta el binario: {LAI_BIN}", file=sys.stderr)
        return 2

    # El informe atribuye los resultados a un commit congelado. Si el árbol
    # tiene cambios sin commitear, el binario NO corresponde a ese commit y la
    # atribución sería falsa: se rechaza salvo autorización explícita.
    dirty = subprocess.run(
        ["git", "status", "--porcelain"], cwd=HERE, capture_output=True, text=True, check=True
    ).stdout.strip()
    if dirty and not args.allow_dirty:
        print(
            "árbol de trabajo sucio: el binario no corresponde al commit congelado.\n"
            "Commitea los cambios o usa --allow-dirty (el informe lo declarará).",
            file=sys.stderr,
        )
        return 2

    tasks = sorted(p for p in Path(args.tasks).resolve().iterdir() if (p / "task.txt").exists())
    if not tasks:
        print("no hay tareas", file=sys.stderr)
        return 2

    variants = [parse_variant(v) for v in args.variant]
    meta = {
        "commit": head_commit(),
        "tree_sha": frozen_tree_sha(),
        "binary_sha": hashlib.sha256(LAI_BIN.read_bytes()).hexdigest(),
        "dirty": bool(dirty),
        "model": args.model,
        "variants": {name: env for name, env in variants},
        "started_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
    }

    outcomes: list[TaskOutcome] = []
    json_path = Path(args.json) if args.json else None
    if json_path and not args.force:
        outcomes = load_existing_outcomes(json_path)
        if outcomes:
            print(
                f"reanudando: {len(outcomes)} corridas ya medidas en {json_path}",
                flush=True,
            )
    done = {(o.variant, o.task) for o in outcomes}

    for name, env in variants:
        for task in tasks:
            if (name, task.name) in done:
                print(f"↷ {name} / {task.name} … ya medido", flush=True)
                continue
            print(f"→ {name} / {task.name} …", flush=True)
            ok, dur, inp, outp, note = run_task(task, env, args.model, args.timeout)
            outcomes.append(TaskOutcome(name, task.name, ok, dur, inp, outp, note))
            if json_path:
                write_json_atomic(json_path, meta, outcomes)

    md = render(outcomes, meta)
    print(md)
    if args.out:
        Path(args.out).write_text(md, encoding="utf-8")
        print(f"\nInforme: {args.out}")
    if json_path:
        write_json_atomic(json_path, meta, outcomes)
        print(f"JSON: {json_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
