#!/usr/bin/env python3
"""Valida que la batería agéntica v1 no sea vacua (Regla 15).

Para cada tarea se comprueba, en directorios temporales:
  1. con una solución de referencia el verificador oculto pasa (exit 0), y
  2. con el estado inicial (sin solución) el verificador falla (exit != 0).

Si un verificador pasara en ambos casos sería un test que nunca falla y el
script termina en error.

Uso: python3 scripts/validate_agentic_ab_tasks.py
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TASKS = ROOT / "experiments" / "agentic_ab" / "tasks_v1.json"


SOLUTIONS: dict[str, dict[str, str]] = {
    "a01": {"precio.txt": "34.75"},
    "a02": {"ciudad.txt": "Montevideo"},
    "a03": {"version.txt": "v2.3.1"},
    "a04": {"resumen.md": "# Resumen"},
    "a05": {"estado.txt": "en_progreso"},
    "a06": {"codigo.txt": "ZX-4821"},
    "b07": {"doble.py": "def duplicar(n):\n    return n * 2\n"},
    "b08": {"area.py": "def area_rect(base, altura):\n    return base * altura\n"},
    "b09": {"mayus.py": "def gritar(texto):\n    return texto.upper()\n"},
    "b10": {"resta.py": "def restar(a, b):\n    return a - b\n"},
    "b11": {"promedio.py": "def promedio(a, b):\n    return (a + b) / 2\n"},
    "b12": {"inverso.py": "def invertir(texto):\n    return texto[::-1]\n"},
    "b13": {"paridad.py": "def es_par(n):\n    return n % 2 == 0\n"},
    "b14": {"largo.py": "def largo(texto):\n    return len(texto)\n"},
    "c15": {"tiempo.py": "def minutos(horas):\n    return horas * 60\n"},
    "c16": {"descuento.py": "def precio_final(precio):\n    return precio * 0.85\n"},
    "c17": {"etiqueta.py": "def etiqueta(nombre):\n    return '# ' + nombre\n"},
    "c18": {"absoluto.py": "def absoluto(n):\n    return abs(n)\n"},
    "c19": {"maximo.py": "def mayor(a, b):\n    return max(a, b)\n"},
    "c20": {"conteo.py": "def palabras(texto):\n    return len(texto.split())\n"},
    "c21": {"inicial.py": "def inicial(nombre):\n    return nombre[0]\n"},
    "c22": {"unir.py": "def unir(a, b):\n    return a + ' ' + b\n"},
    "d23": {"puerto.txt": "9090"},
    "d24": {"origen.txt": "renovado"},
    "d25": {"limite.txt": "25"},
    "d26": {"tema.txt": "oscuro"},
    "e27": {"config.ini": "[app]\npuerto=7070\n"},
    "e28": {"secuencia.txt": "alfa\nbeta\ngamma\n"},
    "e29": {"guia.md": "# Guia\n\nPaso 1\n"},
    "e30": {"pares.txt": "uno\ndos\n"},
    "e31": {"constantes.py": "LIMITE = 17\n"},
    "e32": {"estado.json": '{"activo": true}\n'},
}


def run_check(check: str, workspace: Path) -> subprocess.CompletedProcess[str]:
    check_file = workspace.parent / (workspace.name + "__hidden.py")
    check_file.write_text(check, encoding="utf-8")
    try:
        return subprocess.run(
            [sys.executable, str(check_file)],
            cwd=workspace,
            capture_output=True,
            text=True,
            timeout=30,
        )
    finally:
        check_file.unlink(missing_ok=True)


def main() -> int:
    tasks = json.loads(TASKS.read_text(encoding="utf-8"))["tasks"]
    failures: list[str] = []
    for task in tasks:
        tid = task["id"]
        with tempfile.TemporaryDirectory(prefix=f"abval_{tid}_ok_") as ok_tmp, \
             tempfile.TemporaryDirectory(prefix=f"abval_{tid}_bad_") as bad_tmp:
            ok_ws = Path(ok_tmp)
            bad_ws = Path(bad_tmp)
            for name, content in task["files"].items():
                (ok_ws / name).write_text(content, encoding="utf-8")
                (bad_ws / name).write_text(content, encoding="utf-8")
            for name, content in SOLUTIONS[tid].items():
                (ok_ws / name).write_text(content, encoding="utf-8")

            ok = run_check(task["check"], ok_ws)
            bad = run_check(task["check"], bad_ws)
            if ok.returncode != 0 or "HIDDEN_OK" not in ok.stdout:
                failures.append(f"{tid}: la solución de referencia NO pasa: {ok.stderr[-300:]}")
            if bad.returncode == 0:
                failures.append(f"{tid}: el estado inicial también pasa (test vacuo)")
    if failures:
        print("FALLOS:")
        for failure in failures:
            print(" -", failure)
        return 1
    print(f"OK: {len(tasks)} tareas; referencia pasa y estado inicial falla en todas.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
