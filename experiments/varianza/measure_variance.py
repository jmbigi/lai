#!/usr/bin/env python3
"""Mide la varianza del arnés de evaluación antes de ampliar la muestra.

Motivo (medido el 2026-12-07): dos corridas idénticas del A/B clásico vs
jerárquico dieron 4/5 vs 2/5 y luego 2/5 vs 3/5 con el MISMO binario y la MISMA
muestra. La variabilidad del modelo es mayor que la diferencia entre variantes.
Sin estimar esa varianza, correr 30 tareas nuevas es adivinar cuántas
repeticiones hacen falta (Regla 12: n y contexto explícitos).

Qué hace:
- Repite la misma muestra `--repeats` veces por variante.
- Reporta, por variante: tasa media, desviación típica entre repeticiones y el
  rango observado.
- Estima cuántas repeticiones harían falta para detectar una diferencia de
  `--mde` puntos porcentuales con la varianza observada.

No declara superioridad: su salida es un dato de diseño experimental.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from dataclasses import asdict, dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
# experiments/varianza/ -> raíz del repositorio (dos niveles arriba).
REPO = HERE.parent.parent
LAI_BIN = REPO / "lai_rust" / "target" / "release" / "lai"
BASE_URL = "http://127.0.0.1:11434/v1"


@dataclass
class Run:
    variant: str
    repeat: int
    task: str
    success: bool
    duration_s: float
    # Un run cuyo backend no respondía no es un fallo del modelo: es un error
    # del arnés y debe quedar fuera de las estadísticas (P1.19/P1.26).
    valid: bool = True
    # "ok" | "fail" | "timeout" | "invalid". Un timeout es un límite de recursos,
    # no un fallo de corrección: mezclarlos sesga la tasa a la baja.
    status: str = "fail"


def backend_alive(url: str, timeout: float = 5.0) -> bool:
    """Comprueba que el backend responde antes de gastar una corrida."""
    try:
        with urllib.request.urlopen(f"{url.rstrip('/')}/models", timeout=timeout) as resp:
            return 200 <= resp.status < 300
    except Exception:
        return False


def prepare_workdir(task: Path, dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    setup = task / "setup"
    if setup.is_dir():
        for item in setup.iterdir():
            if item.name == "__pycache__":
                continue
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
        subprocess.run(["git", *args], cwd=dest, check=False)


def run_task(
    task: Path,
    env_extra: dict[str, str],
    model: str,
    timeout: int,
    log_dir: Path | None = None,
    max_iterations: int = 6,
) -> tuple[str, float, bool]:
    """Devuelve (estado, duración, válido).

    `estado` es "ok", "fail", "timeout" o "invalid":
    - timeout: se agotó el límite de tiempo (recursos, no corrección).
    - invalid: el backend no respondió o el binario falló al arrancar; es un
      error del arnés y se excluye de las estadísticas.
    """
    prompt = (task / "task.txt").read_text(encoding="utf-8").strip()
    with tempfile.TemporaryDirectory(prefix="var-") as tmp:
        workdir = Path(tmp) / "repo"
        prepare_workdir(task, workdir)
        started = time.time()
        rc: int | None = None
        timed_out = False
        stdout = stderr = ""
        # Un timeout cuenta como límite de recursos, no como error del arnés.
        try:
            proc = subprocess.run(
                [str(LAI_BIN), "--model", model, "--base-url", BASE_URL,
                 "auto", prompt, "--max-iterations", str(max_iterations)],
                cwd=workdir, capture_output=True, text=True, timeout=timeout,
                env={**os.environ, **env_extra}, check=False,
            )
            rc = proc.returncode
            stdout, stderr = proc.stdout or "", proc.stderr or ""
        except subprocess.TimeoutExpired as exc:
            timed_out = True
            if log_dir is not None:
                stdout = (exc.stdout or b"").decode("utf-8", "replace") if isinstance(exc.stdout, bytes) else (exc.stdout or "")
                stderr = (exc.stderr or b"").decode("utf-8", "replace") if isinstance(exc.stderr, bytes) else (exc.stderr or "")
        duration = time.time() - started

        # Log por corrida: sin esto no se puede diagnosticar un fallo sin repetirlo.
        if log_dir is not None:
            log_dir.mkdir(parents=True, exist_ok=True)
            (log_dir / f"{task.name}.log").write_text(
                f"# task: {task.name}\n# env: {env_extra}\n# rc: {rc}\n"
                f"# timeout: {timed_out}\n# duration_s: {round(duration, 1)}\n\n"
                f"===== STDOUT =====\n{stdout}\n\n===== STDERR =====\n{stderr}\n",
                encoding="utf-8",
            )

        if timed_out:
            return "timeout", round(duration, 1), True

        # Sin tiempo real de trabajo no hay medición: el backend no respondió.
        valid = duration >= 1.0 and rc in (0, 1)
        if not valid:
            return "invalid", round(duration, 1), False

        verify = subprocess.run(
            ["bash", str((task / "verify.sh").resolve())],
            cwd=workdir, capture_output=True, text=True, check=False,
        )
        status = "ok" if verify.returncode == 0 else "fail"
        return status, round(duration, 1), True


def stats(values: list[float]) -> tuple[float, float, float, float]:
    """media, desviación típica muestral, mínimo, máximo."""
    n = len(values)
    if n == 0:
        return (0.0, 0.0, 0.0, 0.0)
    mean = sum(values) / n
    if n == 1:
        return (mean, 0.0, values[0], values[0])
    var = sum((v - mean) ** 2 for v in values) / (n - 1)
    return (mean, math.sqrt(var), min(values), max(values))


def required_repeats(sd: float, mde: float, z_alpha: float = 1.96, z_beta: float = 0.84) -> int | None:
    """Repeticiones necesarias para detectar `mde` (en fracción) con la SD dada.

    Aproximación normal para dos muestras pareadas de igual tamaño:
    n = ((z_a + z_b) * sd / mde)^2.
    """
    if mde <= 0:
        return None
    n = ((z_alpha + z_beta) * sd / mde) ** 2
    return max(2, math.ceil(n))


def sha256_file(path: Path) -> str | None:
    """SHA-256 de un archivo, o None si no se puede leer."""
    try:
        h = hashlib.sha256()
        with path.open("rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h.update(chunk)
        return h.hexdigest()
    except OSError:
        return None


def collect_context(args: argparse.Namespace, variants) -> dict:
    """Contexto de ejecución para que el resultado sea auditable (Regla 12)."""
    commit = None
    try:
        commit = subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=REPO, capture_output=True, text=True, check=False,
        ).stdout.strip() or None
    except OSError:
        pass
    return {
        "model": args.model,
        "backend": BASE_URL,
        # Ruta relativa al repo: los artefactos no deben llevar rutas personales.
        "lai_binary": str(LAI_BIN.relative_to(REPO)) if LAI_BIN.is_relative_to(REPO) else LAI_BIN.name,
        "lai_binary_sha256": sha256_file(LAI_BIN),
        "git_commit": commit,
        "temperature": args.temperature,
        "max_iterations": args.max_iterations,
        "timeout_s": args.timeout,
        "variants": {name: env for name, env in variants},
        "repeats": args.repeats,
        "mde": args.mde,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", required=True)
    parser.add_argument(
        "--binary",
        default=None,
        help="binario de lai a medir; si se pasa, se congela esa copia y el "
        "SHA-256 se verifica antes de cada corrida (Regla 18.3: una "
        "recompilación a mitad de medición mezclaría versiones)",
    )
    parser.add_argument("--model", default="qwen3:8b")
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=900)
    parser.add_argument(
        "--max-iterations",
        type=int,
        default=6,
        help="turnos por corrida; un plan jerárquico consume pasos de este mismo "
        "fondo, así que subirlo es requisito de equidad (Regla 18.2)",
    )
    parser.add_argument("--variant", action="append", required=True, help="nombre=K=V,K2=V2")
    parser.add_argument("--mde", type=float, default=0.20, help="diferencia a detectar (fracción)")
    parser.add_argument("--json", default=None)
    parser.add_argument("--out", default=None)
    parser.add_argument(
        "--keep-logs",
        action="store_true",
        help="guardar la salida del agente por corrida en --log-dir (P1.30)",
    )
    parser.add_argument(
        "--log-dir",
        default="experiments/varianza/logs",
        help="directorio para los logs cuando se usa --keep-logs",
    )
    parser.add_argument(
        "--temperature",
        default=os.environ.get("LAI_TEMPERATURE", "0.2"),
        help="temperatura del agente; se exporta como LAI_TEMPERATURE y se registra",
    )
    parser.add_argument(
        "--only-variant",
        action="append",
        default=None,
        help="ejecutar solo esta variante (repetible); útil para re-ejecutar una sola",
    )
    parser.add_argument(
        "--merge-json",
        default=None,
        help="fusionar los runs válidos de un JSON previo (por variante/repetición/tarea)",
    )
    args = parser.parse_args(argv)

    if args.binary:
        global LAI_BIN
        LAI_BIN = Path(args.binary).resolve()

    if not LAI_BIN.exists():
        print(f"falta el binario: {LAI_BIN}", file=sys.stderr)
        return 2

    if not backend_alive(BASE_URL):
        print(
            f"✗ Backend no responde en {BASE_URL}. Arranca el modelo local antes "
            "de medir: sin backend, cualquier cifra sería falsa.",
            file=sys.stderr,
        )
        return 3

    variants: list[tuple[str, dict[str, str]]] = []
    for spec in args.variant:
        name, _, rest = spec.partition("=")
        env = {}
        for pair in filter(None, (p.strip() for p in rest.split(","))):
            k, _, v = pair.partition("=")
            env[k.strip()] = v.strip()
        variants.append((name.strip(), env))

    # Temperatura explícita y uniforme: varianza y A/B deben medir la misma
    # configuración. Se exporta a cada variante y se registra en el JSON.
    for _name, env in variants:
        env.setdefault("LAI_TEMPERATURE", str(args.temperature))

    if args.only_variant:
        wanted = set(args.only_variant)
        unknown = wanted - {n for n, _ in variants}
        if unknown:
            print(f"variante desconocida: {sorted(unknown)}", file=sys.stderr)
            return 2
        variants = [(n, e) for n, e in variants if n in wanted]

    tasks = sorted(p for p in Path(args.tasks).resolve().iterdir() if (p / "task.txt").exists())
    if not tasks:
        print("no hay tareas", file=sys.stderr)
        return 2

    runs: list[Run] = []
    # Congelación lógica: si el binario cambia entre corridas, abortar. Una
    # medición que mezcla versiones no es una medición (Regla 18.3).
    expected_binary_sha = sha256_file(LAI_BIN)

    # Fusionar runs válidos de una medición anterior (p. ej. re-ejecutar solo una
    # variante sin tirar el trabajo ya hecho de la otra).
    if args.merge_json:
        previous = json.loads(Path(args.merge_json).read_text(encoding="utf-8"))
        seen = set()
        for raw in previous.get("runs", []):
            run = Run(
                variant=raw["variant"],
                repeat=raw["repeat"],
                task=raw["task"],
                success=raw["success"],
                duration_s=raw["duration_s"],
                valid=raw.get("valid", True),
                status=raw.get("status", "ok" if raw["success"] else "fail"),
            )
            # Los JSON antiguos no traían `valid`: un run de 0 s es un fallo de
            # arnés, no una medición.
            if run.duration_s < 1.0:
                run.valid = False
                run.status = "invalid"
            if run.valid:
                runs.append(run)
                seen.add((run.variant, run.repeat, run.task))
        print(f"Fusionados {len(runs)} runs válidos de {args.merge_json}", flush=True)
    else:
        seen = set()

    for name, env in variants:
        for repeat in range(1, args.repeats + 1):
            for task in tasks:
                if (name, repeat, task.name) in seen:
                    print(f"↷ {name} r{repeat} / {task.name} (ya medido, se omite)", flush=True)
                    continue
                # Nunca gastar una corrida con el backend caído: sería un
                # "fallo" ficticio del modelo (así se perdieron 14 runs).
                if not backend_alive(BASE_URL):
                    print(
                        f"\n✗ Backend no responde en {BASE_URL} antes de "
                        f"{name} r{repeat}/{task.name}. Abortando sin contaminar "
                        "las estadísticas.",
                        file=sys.stderr,
                    )
                    return 3
                if sha256_file(LAI_BIN) != expected_binary_sha:
                    print(
                        f"\n✗ El binario {LAI_BIN} cambió durante la medición. "
                        "Abortando: mezclar versiones invalidaría las cifras.",
                        file=sys.stderr,
                    )
                    return 4
                print(f"→ {name} r{repeat} / {task.name} …", flush=True)
                log_dir = (
                    Path(args.log_dir) / f"{name}_r{repeat}"
                    if args.keep_logs
                    else None
                )
                status, dur, valid = run_task(
                    task, env, args.model, args.timeout, log_dir, args.max_iterations
                )
                runs.append(Run(name, repeat, task.name, status == "ok", dur, valid, status))
                label = {
                    "ok": "OK",
                    "fail": "FALLO",
                    "timeout": "TIMEOUT",
                    "invalid": "INVÁLIDO (arnés)",
                }.get(status, status.upper())
                print(f"   {label} {dur}s", flush=True)

    lines = [
        "# Varianza del arnés (diseño experimental)",
        "",
        f"- **Modelo:** `{args.model}` · **Repeticiones:** {args.repeats} · **Tareas:** {len(tasks)}",
        f"- **Temperatura:** {args.temperature} · **Timeout:** {args.timeout} s · "
        f"**Iteraciones máx.:** {args.max_iterations}",
        "- **Propósito:** estimar cuánta dispersión hay entre corridas idénticas antes de",
        "  ampliar la muestra. No declara superioridad.",
        "",
        "## Tasa de éxito por repetición",
        "",
        "| Variante | " + " | ".join(f"r{i}" for i in range(1, args.repeats + 1)) + " | media | sd | rango |",
        "|---|" + "---|" * args.repeats + "---|---:|---|",
    ]
    summary = {}
    # Reportar todas las variantes presentes (pedidas o fusionadas).
    report_names: list[str] = []
    for name, _env in variants:
        if name not in report_names:
            report_names.append(name)
    for r in runs:
        if r.variant not in report_names:
            report_names.append(r.variant)

    for name in report_names:
        per_repeat = []
        per_repeat_completed = []
        for repeat in range(1, args.repeats + 1):
            # Solo cuentan los runs válidos: un backend caído no es un fallo
            # del modelo y sesgaría la tasa hacia abajo.
            rs = [
                r for r in runs
                if r.variant == name and r.repeat == repeat and r.valid
            ]
            per_repeat.append(sum(1 for r in rs if r.success) / len(rs) if rs else None)
        # Tasa entre corridas completadas: un timeout es un límite de recursos,
        # no un fallo de corrección, así que se reporta por separado.
        completed = [r for r in rs if r.status != "timeout"]
        per_repeat_completed.append(
            sum(1 for r in completed if r.success) / len(completed)
            if completed
            else None
        )
        valid_values = [p for p in per_repeat if p is not None]
        mean, sd, lo, hi = stats(valid_values)
        summary[name] = {
            "per_repeat": per_repeat,
            "per_repeat_completed": per_repeat_completed,
            "mean": mean,
            "sd": sd,
            "min": lo,
            "max": hi,
            "valid_repeats": len(valid_values),
            "invalid_runs": sum(
                1 for r in runs if r.variant == name and not r.valid
            ),
            "timeouts": sum(
                1 for r in runs if r.variant == name and r.status == "timeout"
            ),
        }
        cells = " | ".join(
            "sin datos" if p is None else f"{p * 100:.0f} %" for p in per_repeat
        )
        lines.append(
            f"| `{name}` | {cells} | {mean * 100:.1f} % | {sd * 100:.1f} pp | "
            f"{lo * 100:.0f}–{hi * 100:.0f} % |"
        )

    # Segunda tabla: excluye timeouts del denominador.
    lines += [
        "",
        "### Tasa entre corridas completadas (timeouts excluidos)",
        "",
        "Un timeout es un límite de recursos, no un fallo de corrección. Esta tabla",
        "responde a «cuando el agente termina, ¿acierta?».",
        "",
        "| Variante | " + " | ".join(f"r{i}" for i in range(1, args.repeats + 1))
        + " | timeouts |",
        "|---|" + "---|" * args.repeats + "---:|",
    ]
    for name in report_names:
        s = summary[name]
        cells = " | ".join(
            "sin datos" if p is None else f"{p * 100:.0f} %"
            for p in s["per_repeat_completed"]
        )
        lines.append(f"| `{name}` | {cells} | {s['timeouts']} |")

    lines += ["", "## Repeticiones necesarias", ""]
    for name, s in summary.items():
        if s["valid_repeats"] < 2:
            lines.append(
                f"- `{name}`: sin repeticiones válidas suficientes "
                f"({s['valid_repeats']}); no se estima n."
            )
            continue
        n = required_repeats(s["sd"], args.mde)
        lines.append(
            f"- `{name}`: sd = {s['sd'] * 100:.1f} pp → **{n}** repeticiones por variante "
            f"para detectar {args.mde * 100:.0f} pp de diferencia (α=0.05, potencia 0.8)."
        )

    invalid = [r for r in runs if not r.valid]
    if invalid:
        lines += [
            "",
            "## Runs inválidos (excluidos)",
            "",
            f"**{len(invalid)}** runs no se ejecutaron realmente (el backend no "
            "respondía o el binario terminó en < 1 s). Se excluyen de las "
            "estadísticas; no se cuentan como fallo del modelo.",
            "",
        ]
        by_variant: dict[str, int] = {}
        for r in invalid:
            by_variant[r.variant] = by_variant.get(r.variant, 0) + 1
        for name, count in sorted(by_variant.items()):
            lines.append(f"- `{name}`: {count}")

    lines += [
        "",
        "> Si la sd entre repeticiones es del mismo orden que la diferencia buscada,",
        "> ninguna corrida corta puede decidir nada. Ese es el dato que este informe aporta.",
        "",
    ]
    md = "\n".join(lines)
    print()
    print(md)
    if args.out:
        Path(args.out).write_text(md, encoding="utf-8")
    if args.json:
        Path(args.json).write_text(
            json.dumps(
                {
                    "context": collect_context(args, variants),
                    "runs": [asdict(r) for r in runs],
                    "summary": summary,
                },
                indent=2,
            ),
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
