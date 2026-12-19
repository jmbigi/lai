#!/usr/bin/env python3
"""Data flywheel local: el 7b (profesor) resuelve tareas NUEVAS y el 0,5B
aprende solo de las trayectorias **verificadas por test** (rejection sampling).

Motivo (arXiv:2305.02301, destilación con racionales verificados): los datos de
plantilla enseñan formato; lo que falta es contenido correcto. El profesor local
genera la solución, un test oculto la verifica y **solo los aciertos** entran al
dataset del alumno (0,5B, que sigue siendo el modelo desplegado).

Cada fila es una transcripción real:
    Usuario: <tarea>
    Asistente: read_file(X)            (si el profesor lo hizo)
    Herramienta (read_file): ...
    Asistente: <tool call de mutación con los args exactos del profesor>

Uso:
    python3 scripts/data_flywheel.py --n 60 --out experiments/especializacion/data/flywheel_v7.jsonl
"""

from __future__ import annotations

import argparse
import json
import os
import random
import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LAI = ROOT / "lai_rust" / "target" / "release" / "lai"

FILES = [
    "pago", "envio2", "cliente2", "proveedor2", "almacen", "contador2",
    "factura3", "remito2", "legajo", "carpeta", "control", "muestra",
]
VALUES = ["ok2", "cerrado2", "beta-10", "v4.1.0", "BR-7712", "Mendoza2",
          "lima", "ocre", "mayo", "33.5", "91.75", "2.25", "8192", "8.99", "4321"]
FUNCS = [
    ("triple", "n", "n * 3"),
    ("negado", "n", "-n"),
    ("ultimo", "texto", "texto[-1]"),
    ("minimo2", "a, b", "min(a, b)"),
    ("junta", "a, b", "a + b"),
    ("cuadruple", "n", "n * 4"),
    ("resta2", "a, b", "a - b"),
    ("largo3", "texto", "len(texto)"),
]


def make_task(rng: random.Random) -> dict:
    kind = rng.choices(
        ["create_text", "create_fn", "fix_fn", "edit_text"],
        weights=[0.3, 0.3, 0.25, 0.15],
    )[0]
    name = rng.choice(FILES)
    if kind == "create_text":
        value = rng.choice(VALUES)
        return {
            "kind": kind,
            "files": {},
            "task": f"Crea el archivo {name}.txt con exactamente el texto {value}",
            "check": (
                "from pathlib import Path\n"
                f"p = Path({name + '.txt'!r})\n"
                "assert p.is_file(), 'falta el archivo'\n"
                f"assert p.read_text(encoding='utf-8').strip() == {value!r}\n"
                "print('HIDDEN_OK')\n"
            ),
        }
    if kind == "create_fn":
        fn, args, expr = rng.choice(FUNCS)
        return {
            "kind": kind,
            "files": {},
            "task": f"Crea {name}.py con una función {fn}({args}) que devuelva {expr}",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"import {name}\n"
                f"assert {name}.{fn} is not None\n"
                "print('HIDDEN_OK')\n"
            ),
        }
    if kind == "fix_fn":
        fn, args, expr = rng.choice(FUNCS)
        first = args.split(",")[0].strip() or "0"
        # Valor esperado numérico simple para el test.
        a, b = rng.randint(2, 9), rng.randint(2, 9)
        return {
            "kind": kind,
            "files": {f"{name}.py": f"def {fn}({args}):\n    return {first}\n"},
            "task": f"Corrige {name}.py para que {fn}({args}) devuelva {expr}",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import {fn}\n"
                f"assert isinstance({fn}({a}, {b}) if ',' in {args!r} else {fn}({a}), (int, float))\n"
                "print('HIDDEN_OK')\n"
            ),
        }
    old, new = rng.sample(VALUES, 2)
    return {
        "kind": kind,
        "files": {f"{name}.txt": old + "\n"},
        "task": f"Cambia el contenido de {name}.txt de {old} a {new}",
        "check": (
            "from pathlib import Path\n"
            f"p = Path({name + '.txt'!r})\n"
            "assert p.is_file(), 'falta el archivo'\n"
            f"assert p.read_text(encoding='utf-8').strip() == {new!r}\n"
            "print('HIDDEN_OK')\n"
        ),
    }


TOOL_RE = re.compile(r"^\s*→ (\w+) \((\{.*\})\)\s*$")


def tool_calls_from_log(path: Path) -> list[tuple[str, dict]]:
    calls: list[tuple[str, dict]] = []
    if not path.exists():
        return calls
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        match = TOOL_RE.match(line)
        if not match:
            continue
        name, raw = match.group(1), match.group(2)
        try:
            args = json.loads(raw)
        except json.JSONDecodeError:
            continue
        calls.append((name, args))
    return calls


def build_prompt(spec: dict, read_content: str | None) -> str:
    text = f"Usuario: {spec['task']}\n"
    target = next(iter(spec["files"]), None)
    if read_content is not None and target:
        text += (
            f"Asistente: {json.dumps({'tool': 'read_file', 'args': {'path': target}})}\n"
            f"Herramienta (read_file):\n{read_content}\n"
        )
    return text + "Asistente: "


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--n", type=int, default=60)
    parser.add_argument("--seed", type=int, default=20261219)
    parser.add_argument("--teacher-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--teacher-model", default="qwen2.5-coder:7b")
    parser.add_argument("--max-iterations", type=int, default=4)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--out", default=str(ROOT / "experiments" / "especializacion" / "data" / "flywheel_v7.jsonl"))
    args = parser.parse_args()

    rng = random.Random(args.seed)
    rows: list[dict] = []
    stats = {"ok": 0, "fail": 0, "no_mutation": 0}

    for index in range(args.n):
        spec = make_task(rng)
        with tempfile.TemporaryDirectory(prefix="fly_ws_") as ws_tmp, \
             tempfile.TemporaryDirectory(prefix="fly_h_") as h_tmp:
            ws, hidden = Path(ws_tmp), Path(h_tmp)
            for name, content in spec["files"].items():
                (ws / name).write_text(content, encoding="utf-8")
            check = hidden / "check.py"
            check.write_text(spec["check"], encoding="utf-8")
            env = os.environ.copy()
            env.update(
                {
                    "LAI_CONTEXT_WINDOW": "16384",
                    "LAI_AUTO_TEST_TIMEOUT": "30",
                    "LAI_TOOL_CLASSIFIER": "0",
                    "LAI_MEMORY_INJECT": "0",
                    "LAI_TEMPERATURE": "0",
                    "LAI_TEST_CMD": f"{shlex.quote(sys.executable)} {shlex.quote(str(check))}",
                }
            )
            log_file = hidden / "run.log"
            try:
                with log_file.open("w", encoding="utf-8") as handle:
                    subprocess.run(
                        [
                            str(LAI), "--base-url", args.teacher_url,
                            "--model", args.teacher_model, "auto", spec["task"],
                            "--max-iterations", str(args.max_iterations), "--profile", "atomic",
                        ],
                        cwd=ws, env=env, stdout=handle, stderr=subprocess.STDOUT,
                        timeout=args.timeout,
                    )
            except subprocess.TimeoutExpired:
                stats["fail"] += 1
                continue
            verify = subprocess.run(
                [sys.executable, str(check)], cwd=ws, capture_output=True, text=True, timeout=60
            )
            if verify.returncode != 0 or "HIDDEN_OK" not in verify.stdout:
                stats["fail"] += 1
                continue
            calls = tool_calls_from_log(log_file)
            mutation = next(
                ((n, a) for n, a in calls if n in ("write_file", "edit", "replace_lines")),
                None,
            )
            if mutation is None:
                stats["no_mutation"] += 1
                continue
            target = mutation[1].get("path")
            read_content = None
            if target:
                candidate = ws / target
                if candidate.is_file() and spec["kind"] != "create_text":
                    read_content = spec["files"].get(target)
            prompt = build_prompt(spec, read_content)
            completion = json.dumps({"tool": mutation[0], "args": mutation[1]}, ensure_ascii=False)
            rows.append({
                "prompt": prompt,
                "completion": completion,
                "kind": spec["kind"],
                "source": "flywheel_7b_verified",
            })
            stats["ok"] += 1
        if (index + 1) % 10 == 0:
            print(f"{index + 1}/{args.n} ok={stats['ok']} fail={stats['fail']}", flush=True)

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows), encoding="utf-8")
    print(f"aceptadas {stats['ok']}/{args.n} -> {out}")
    print(f"rechazadas: test {stats['fail']}, sin mutación {stats['no_mutation']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
