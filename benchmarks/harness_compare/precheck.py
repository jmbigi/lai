"""Comprueba que los fixtures están intactos y siguen fallando como deben.

Dos comprobaciones independientes:

1. **Huella (SHA-256).** Cada archivo de `fixtures/` tiene un hash registrado en
   `fixtures/SHA256SUMS`. Si alguien edita un fixture, aunque sea para dejarlo
   roto, el hash deja de coincidir. Esto es lo que faltaba: los fixtures no
   están versionados en git, así que hasta ahora la única referencia era que
   siguieran fallando.

2. **Recuento de fallos.** Se ejecuta pytest sobre una copia limpia y se exige
   exactamente el número de tests que fallan y que pasan. Un fixture «arreglado
   a medias» cambia el recuento aunque siga fallando.

Uso:
    python benchmarks/harness_compare/precheck.py              # verificar
    python benchmarks/harness_compare/precheck.py --write-sums # regenerar huellas
"""

from __future__ import annotations

import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FX = ROOT / "fixtures"
SUMS = FX / "SHA256SUMS"

# Recuento esperado con el fixture en su estado roto original.
# Si cambia, el fixture ya no es el mismo punto de partida.
EXPECTED = {
    "task1_bug": ("test_calc.py", 3, 2),
    "task2_feature": ("test_textutil.py", 4, 1),
    "task3_refactor": ("test_app.py", 2, 1),
    "task4_bug_hidden": ("test_handlers.py", 3, 3),
    "task5_algo": ("test_scheduler.py", 11, 0),
    "task6_state": ("test_ratelimit.py", 2, 4),
}

SKIP = {"SHA256SUMS"}


def fixture_files() -> list[Path]:
    out = []
    for p in sorted(FX.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(FX)
        if rel.parts[0] in SKIP or "__pycache__" in rel.parts or p.suffix == ".pyc":
            continue
        out.append(p)
    return out


def digest(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def write_sums() -> None:
    lines = [f"{digest(p)}  {p.relative_to(FX).as_posix()}" for p in fixture_files()]
    SUMS.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"escritas {len(lines)} huellas en {SUMS}")


def check_sums() -> bool:
    if not SUMS.exists():
        print("SIN HUELDAS: falta fixtures/SHA256SUMS (generar con --write-sums)")
        return False
    expected = {}
    for line in SUMS.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        h, rel = line.split("  ", 1)
        expected[rel] = h

    actual = {p.relative_to(FX).as_posix(): digest(p) for p in fixture_files()}
    ok = True
    for rel, h in expected.items():
        if rel not in actual:
            print(f"FALTA        {rel}")
            ok = False
        elif actual[rel] != h:
            print(f"MODIFICADO   {rel}")
            ok = False
    for rel in actual:
        if rel not in expected:
            print(f"NUEVO        {rel}")
            ok = False
    print(f"huellas: {len(expected) - sum(1 for r in expected if r not in actual or actual.get(r) != expected[r])}"
          f"/{len(expected)} coinciden")
    return ok


def check_failures() -> bool:
    ok = True
    for task, (test, want_failed, want_passed) in EXPECTED.items():
        d = Path(tempfile.mkdtemp())
        shutil.copytree(FX / task, d / "w")
        r = subprocess.run(
            [sys.executable, "-m", "pytest", "-q", test],
            cwd=d / "w",
            capture_output=True,
            text=True,
        )
        shutil.rmtree(d, ignore_errors=True)
        text = (r.stdout or "") + (r.stderr or "")
        failed = int(m.group(1)) if (m := re.search(r"(\d+) failed", text)) else 0
        passed = int(m.group(1)) if (m := re.search(r"(\d+) passed", text)) else 0

        good = r.returncode != 0 and failed == want_failed and passed == want_passed
        ok = ok and good
        state = "correcto" if good else f"MAL: se esperaba {want_failed} failed / {want_passed} passed"
        print(f"{task:18} rc={r.returncode}  {failed} failed / {passed} passed  {state}")
    return ok


def main() -> int:
    if "--write-sums" in sys.argv:
        write_sums()
        return 0

    sums_ok = check_sums()
    print()
    failures_ok = check_failures()
    print()
    if sums_ok and failures_ok:
        print("OK: fixtures intactos y fallando como se espera.")
        return 0
    print("FALLO: los fixtures no están en su estado original. No se debe medir con ellos.")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
