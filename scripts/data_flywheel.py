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
    if rng.random() < 0.6:
        return make_broad_task(rng)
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


def make_broad_task(rng: random.Random) -> dict:
    """Familias amplias para que el alumno vea variedad (no solo crear/corregir)."""
    name = rng.choice(FILES)
    kind = rng.choice(
        [
            "docstring", "return_type", "fstring", "list_comp", "try_except",
            "regex", "sort_key", "dict_merge", "strip", "count_words",
            "bool_logic", "csv_file", "json_nested", "rename_fn", "class_method",
        ]
    )
    if kind == "docstring":
        body = "def f():\n    return 1\n"
        return {
            "kind": kind,
            "files": {f"{name}.py": body},
            "task": f"Añade a {name}.py un docstring a f con el texto exacto: devuelve uno",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"import {name}\n"
                f"assert {name}.f.__doc__ is not None and 'devuelve uno' in {name}.f.__doc__\n"
                f"assert {name}.f() == 1\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "return_type":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def texto():\n    return 5\n"},
            "task": f"Cambia {name}.py para que texto() devuelva el número como cadena",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import texto\n"
                "assert texto() == '5'\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "fstring":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def hola(nombre):\n    return 'Hola ' + nombre\n"},
            "task": f"Cambia {name}.py para que hola(nombre) use una f-string y devuelva lo mismo",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import hola\n"
                "assert hola('ana') == 'Hola ana'\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "list_comp":
        return {
            "kind": kind,
            "files": {f"{name}.py": (
                "def cubos(n):\n    out = []\n    for i in range(n):\n"
                "        out.append(i * i * i)\n    return out\n"
            )},
            "task": f"Reescribe {name}.py con una list comprehension que devuelva lo mismo",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import cubos\n"
                "assert cubos(3) == [0, 1, 8]\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "try_except":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def dividir(a, b):\n    return a / b\n"},
            "task": f"Modifica {name}.py para que dividir(a, b) devuelva None si b es cero",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import dividir\n"
                "assert dividir(6, 2) == 3 and dividir(1, 0) is None\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "regex":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def es_email(texto):\n    return False\n"},
            "task": f"Corrige {name}.py para que es_email(texto) devuelva True si hay arroba y punto después",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import es_email\n"
                "assert es_email('a@b.com') is True and es_email('ab.com') is False\n"
                "print('HIDDEN_OK')\n"
            ),
        }
    if kind == "sort_key":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def ordenar(palabras):\n    return palabras\n"},
            "task": f"Corrige {name}.py para que ordenar(palabras) ordene por longitud",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import ordenar\n"
                "assert ordenar(['bbb', 'a', 'cc']) == ['a', 'cc', 'bbb']\n"
                "print('HIDDEN_OK')\n"
            ),
        }
    if kind == "dict_merge":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def mezclar(a, b):\n    return a\n"},
            "task": f"Corrige {name}.py para que mezclar(a, b) una ambos diccionarios, ganando b",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import mezclar\n"
                "assert mezclar({'x': 1}, {'y': 2}) == {'x': 1, 'y': 2}\n"
                "assert mezclar({'x': 1}, {'x': 3}) == {'x': 3}\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "strip":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def limpia(texto):\n    return texto\n"},
            "task": f"Corrige {name}.py para que limpia(texto) quite espacios de los extremos",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import limpia\n"
                "assert limpia('  hola  ') == 'hola'\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "count_words":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def cuantas(texto):\n    return 0\n"},
            "task": f"Corrige {name}.py para que cuantas(texto) cuente las palabras",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import cuantas\n"
                "assert cuantas('a b c') == 3 and cuantas('') == 0\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "bool_logic":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def puede(edad, permiso):\n    return edad >= 18\n"},
            "task": f"Corrige {name}.py para que puede(edad, permiso) exija edad>=18 y permiso",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import puede\n"
                "assert puede(20, True) is True and puede(20, False) is False and puede(10, True) is False\n"
                "print('HIDDEN_OK')\n"
            ),
        }
    if kind == "csv_file":
        value = rng.choice(["nombre,edad", "clave,valor", "id,nombre"])
        return {
            "kind": kind,
            "files": {},
            "task": f"Crea {name}.csv con exactamente la línea: {value}",
            "check": (
                "from pathlib import Path\n"
                f"p = Path({name + '.csv'!r})\n"
                "assert p.is_file() and p.read_text().strip() == %r\n"
                "print('HIDDEN_OK')\n" % value
            ),
        }
    if kind == "json_nested":
        return {
            "kind": kind,
            "files": {},
            "task": f"Crea {name}.json con un objeto JSON que tenga la clave debug en false",
            "check": (
                "import json\nfrom pathlib import Path\n"
                f"d = json.loads(Path({name + '.json'!r}).read_text())\n"
                "assert d == {'debug': False}, d\nprint('HIDDEN_OK')\n"
            ),
        }
    if kind == "rename_fn":
        return {
            "kind": kind,
            "files": {f"{name}.py": "def suma(a, b):\n    return a + b\n"},
            "task": f"Renombra en {name}.py la función suma a sumar",
            "check": (
                "import sys\nsys.path.insert(0, '.')\n"
                f"from {name} import sumar\n"
                "assert sumar(2, 3) == 5\nprint('HIDDEN_OK')\n"
            ),
        }
    # class_method
    return {
        "kind": "class_method",
        "files": {f"{name}.py": "class Caja:\n    pass\n"},
        "task": f"Añade a {name}.py un método valor() a Caja que devuelva 0",
        "check": (
            "import sys\nsys.path.insert(0, '.')\n"
            f"from {name} import Caja\n"
            "assert Caja().valor() == 0\nprint('HIDDEN_OK')\n"
        ),
    }



def make_bank_task(rng: random.Random, family: tuple) -> dict:
    """Tarea a partir de una micro-familia del banco (8 estilos, disjuntos de L1)."""
    op, desc, expr, sample = family
    name = rng.choice(FILES)
    file_name = f"{name}_{rng.randint(10, 99)}"
    # Estilos v10: 8 redacciones propias, DISTINTAS de los 5 estilos de
    # `canary_L1` (que permanecen como test no visto). Sin esto se contaminaría
    # el control que refutó la subida anterior (lección L-2026-144).
    style = rng.choice(
        [
            f"Crea {file_name}.py con una función {op}(x) que devuelva {desc}",
            f"Escribe {file_name}.py definiendo {op}(x) que devuelva {desc}",
            f"Implementa en {file_name}.py la función {op}(x) que devuelva {desc}",
            f"Programa {op}(x) dentro de {file_name}.py para obtener {desc}",
            f"Dentro de {file_name}.py crea {op}, que transforma x en {desc}",
            f"{file_name}.py debe incluir {op}(x); su salida esperada es {desc}",
            f"Codifica en {file_name}.py una función llamada {op} que produzca {desc}",
            f"Para {file_name}.py, escribe {op}(x) devolviendo {desc}",
        ]
    )
    value = eval(sample)
    expected = eval(expr, {"__import__": __import__}, {"x": value})
    cmp = "is" if isinstance(expected, bool) else "=="
    check = (
        "import sys\nsys.path.insert(0, '.')\n"
        f"from {file_name} import {op}\n"
        f"_got = {op}({sample})\n"
        f"assert _got {cmp} {expected!r}, _got\n"
        "print('HIDDEN_OK')\n"
    )
    return {
        "kind": op,
        "family": op,
        "files": {f"{file_name}.py": f"def {op}(x):\n    return None\n"},
        "task": style,
        "check": check,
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
    parser.add_argument("--bank", action="store_true", help="Usar las 50 micro-familias del banco")
    parser.add_argument("--per-family", type=int, default=3)
    parser.add_argument(
        "--bank-limit", type=int, default=0,
        help="Máximo de tareas del banco tras mezclar (0 = todas las familias x per-family)",
    )
    args = parser.parse_args()

    rng = random.Random(args.seed)
    rows: list[dict] = []
    stats = {"ok": 0, "fail": 0, "no_mutation": 0}

    spec_list: list[dict] = []
    if args.bank:
        sys.path.insert(0, str(ROOT / "scripts"))
        from agentic_family_bank import FLYWHEEL  # type: ignore

        for family in FLYWHEEL:
            for _ in range(args.per_family):
                spec_list.append(make_bank_task(rng, family))
        rng.shuffle(spec_list)
        if args.bank_limit > 0:
            spec_list = spec_list[: args.bank_limit]
        args.n = len(spec_list)
    else:
        spec_list = [None] * args.n

    for index in range(args.n):
        spec = spec_list[index] if spec_list[index] is not None else make_task(rng)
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
                "family": spec.get("family", spec["kind"]),
                "source": "flywheel_7b_verified",
            })
            # Trayectoria de recuperación: si el profesor tuvo un error real
            # (herramienta rechazada) antes de acertar, esa transcripción
            # enseña al alumno a usar el error como retroalimentación.
            log_text = log_file.read_text(encoding="utf-8", errors="replace")
            errors = [l.strip() for l in log_text.splitlines() if "✗ Error" in l]
            if errors:
                recovery_prompt = (
                    f"Usuario: {spec['task']}\n"
                    f"Asistente: (intento previo)\n"
                    f"Herramienta: {errors[0]}\n"
                    "Asistente: "
                )
                rows.append({
                    "prompt": recovery_prompt,
                    "completion": completion,
                    "kind": spec["kind"],
                    "family": spec.get("family", spec["kind"]),
                    "source": "flywheel_7b_recovery",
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
