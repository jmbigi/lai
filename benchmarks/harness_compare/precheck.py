"""Comprueba que los fixtures están intactos y siguen fallando como deben.

Dos comprobaciones independientes:

1. **Huella (SHA-256).** Cada archivo de `fixtures/` tiene un hash registrado en
   `fixtures/SHA256SUMS`. Si alguien edita un fixture, aunque sea para dejarlo
   roto, el hash deja de coincidir.

2. **Recuento de fallos.** Se ejecuta el runner de cada tarea sobre una copia
   limpia y se exige el número de tests que fallan y que pasan. Un fixture
   «arreglado a medias» cambia el recuento aunque siga fallando.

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

# (archivo de test, failed esperados, passed esperados, runner)
# None en los recuentos = solo se exige que el fixture falle.
EXPECTED = {
    "task1_bug": ("test_calc.py", 3, 2, "pytest"),
    "task2_feature": ("test_textutil.py", 4, 1, "pytest"),
    "task3_refactor": ("test_app.py", 2, 1, "pytest"),
    "task4_bug_hidden": ("test_handlers.py", 3, 3, "pytest"),
    "task5_algo": ("test_scheduler.py", 11, 0, "pytest"),
    "task6_state": ("test_ratelimit.py", 2, 4, "pytest"),
    "task7_rust_bug": ("tests/calc.rs", 1, 2, "cargo"),
    "task8_rust_feature": ("tests/slug.rs", 4, 0, "cargo"),
    "task9_js_bug": ("test_calc.js", 2, 2, "node"),
    "task10_go_bug": ("calc_test.go", None, None, "go"),
}

SKIP = {"SHA256SUMS"}
ARTIFACT_DIRS = {
    "target",
    "node_modules",
    ".git",
    ".lai",
    ".benchmarks",
    "__pycache__",
    ".pytest_cache",
    ".ruff_cache",
    ".mypy_cache",
}
ARTIFACT_SUFFIXES = {".pyc", ".pyo", ".rlib", ".rmeta"}


def test_command(task: str) -> list[str]:
    test, _, _, runner = EXPECTED[task]
    if runner == "pytest":
        return [sys.executable, "-m", "pytest", "-q", test]
    if runner == "cargo":
        return ["cargo", "test", "--quiet"]
    if runner == "node":
        return ["npm", "test", "--silent"]
    if runner == "go":
        return ["go", "test", "./..."]
    raise SystemExit(f"runner desconocido: {runner}")


def is_artifact(rel: Path) -> bool:
    return bool(set(rel.parts) & ARTIFACT_DIRS) or rel.suffix in ARTIFACT_SUFFIXES


def fixture_files() -> list[Path]:
    out = []
    for p in sorted(FX.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(FX)
        if rel.parts[0] in SKIP or is_artifact(rel):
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
    matched = sum(1 for r in expected if r in actual and actual[r] == expected[r])
    print(f"huellas: {matched}/{len(expected)} coinciden")
    return ok


def count_results(runner: str, text: str) -> tuple[int | None, int | None]:
    """Devuelve (failed, passed) según el formato de cada runner."""
    if runner == "pytest":
        failed = int(m.group(1)) if (m := re.search(r"(\d+) failed", text)) else 0
        passed = int(m.group(1)) if (m := re.search(r"(\d+) passed", text)) else 0
        return failed, passed
    if runner == "cargo":
        matches = re.findall(r"(\d+) passed; (\d+) failed", text)
        if matches:
            return sum(int(f) for _, f in matches), sum(int(p) for p, _ in matches)
        return None, None
    if runner == "node":
        failed = int(m.group(1)) if (m := re.search(r"# fail (\d+)", text)) else 0
        passed = int(m.group(1)) if (m := re.search(r"# pass (\d+)", text)) else 0
        return failed, passed
    if runner == "go":
        failed = len(re.findall(r"^--- FAIL:", text, re.MULTILINE))
        return failed, None
    return None, None


def check_failures() -> bool:
    ok = True
    for task, (_, want_failed, want_passed, runner) in EXPECTED.items():
        d = Path(tempfile.mkdtemp())
        work = d / "w"
        shutil.copytree(
            FX / task,
            work,
            ignore=shutil.ignore_patterns("target", "node_modules", "__pycache__", "*.pyc"),
        )
        r = subprocess.run(
            test_command(task),
            cwd=work,
            capture_output=True,
            text=True,
        )
        shutil.rmtree(d, ignore_errors=True)
        text = (r.stdout or "") + (r.stderr or "")
        failed, passed = count_results(runner, text)
        good = r.returncode != 0
        if want_failed is not None and failed != want_failed:
            good = False
        if want_passed is not None and passed != want_passed:
            good = False
        ok = ok and good
        state = (
            "correcto" if good else f"MAL: se esperaba {want_failed} failed / {want_passed} passed"
        )
        print(f"{task:20} rc={r.returncode}  {failed} failed / {passed} passed  {state}")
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
