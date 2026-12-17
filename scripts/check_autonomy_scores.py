#!/usr/bin/env python3
"""Verifica el tablero de puntajes de programación autónoma (Regla 21).

# REQ-054: tablero de 20 categorías, notas 0-100, evidencia y justificación
#           de notas bajas, con fecha de revisión no mayor de 30 días.

Uso:
    python3 scripts/check_autonomy_scores.py
    python3 scripts/check_autonomy_scores.py --doc DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md
    python3 scripts/check_autonomy_scores.py --today 2026-12-15

Sale con código 1 si el documento no tiene exactamente 20 categorías, si una
nota no es un entero 0-100, si falta evidencia, si una nota < 80 no justifica
la causa y la siguiente mejora, o si la revisión está vencida.
"""

from __future__ import annotations

import argparse
import datetime as dt
import re
import sys
from contextlib import suppress
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_DOC = ROOT / "DOCS" / "PUNTAJES_PROGRAMACION_AUTONOMA.md"
EXPECTED_ROWS = 20
LOW_SCORE = 80
VERY_LOW_SCORE = 60
MAX_AGE_DAYS = 30
MIN_EVIDENCE_CHARS = 30
MIN_REASON_CHARS = 30
MIN_NEXT_CHARS = 20

DATE_RE = re.compile(r"\*\*Última actualización:\*\*\s*(\d{4}-\d{2}-\d{2})")
SECTION_RE = re.compile(r"(?m)^##\s+2\.\s+Tablero")


def configure_stdout() -> None:
    """Evita UnicodeEncodeError en consolas Windows antiguas."""
    with suppress(AttributeError, OSError):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace")


def table_section(text: str) -> str:
    match = SECTION_RE.search(text)
    if not match:
        return ""
    start = match.end()
    next_section = re.search(r"(?m)^##\s+", text[start:])
    end = start + next_section.start() if next_section else len(text)
    return text[start:end]


def parse_rows(section: str) -> list[list[str]]:
    rows: list[list[str]] = []
    for line in section.splitlines():
        stripped = line.strip()
        if not stripped.startswith("|"):
            continue
        cells = [cell.strip() for cell in stripped.strip("|").split("|")]
        if len(cells) != 6 or not cells[0].isdigit():
            continue
        rows.append(cells)
    return rows


def parse_date(text: str) -> dt.date | None:
    match = DATE_RE.search(text)
    if not match:
        return None
    try:
        return dt.date.fromisoformat(match.group(1))
    except ValueError:
        return None


def check(text: str, today: dt.date, max_age_days: int) -> list[str]:
    errors: list[str] = []

    if "**Regla:** 21" not in text:
        errors.append("Falta la declaración **Regla:** 21")
    if "20 categorías" not in text:
        errors.append("Falta la declaración explícita de 20 categorías")
    if "Bloqueos declarados" not in text:
        errors.append("Falta la sección de bloqueos para notas bajas")

    updated = parse_date(text)
    if updated is None:
        errors.append("Falta **Última actualización:** YYYY-MM-DD o la fecha es inválida")
    else:
        age = (today - updated).days
        if age < 0:
            errors.append(f"La fecha de actualización {updated} está en el futuro")
        elif age > max_age_days:
            errors.append(
                f"El tablero tiene {age} días (máximo {max_age_days}); "
                "actualiza la evidencia y la fecha"
            )

    section = table_section(text)
    if not section:
        errors.append("No se encontró la sección '## 2. Tablero'")
        return errors

    rows = parse_rows(section)
    if len(rows) != EXPECTED_ROWS:
        errors.append(f"Se esperaban {EXPECTED_ROWS} categorías y hay {len(rows)}")
        return errors

    seen_categories: set[str] = set()
    scores: list[int] = []
    for expected, cells in enumerate(rows, 1):
        number, category, raw_score, evidence, reason, next_step = cells
        if int(number) != expected:
            errors.append(f"Fila {expected}: número {number}, se esperaba {expected}")
        normalized = category.casefold()
        if normalized in seen_categories:
            errors.append(f"Fila {expected}: categoría duplicada '{category}'")
        seen_categories.add(normalized)

        try:
            score = int(raw_score)
        except ValueError:
            errors.append(f"Fila {expected}: nota '{raw_score}' no es un entero")
            continue
        if not 0 <= score <= 100:
            errors.append(f"Fila {expected}: nota {score} fuera de 0-100")
        scores.append(score)

        if len(evidence) < MIN_EVIDENCE_CHARS:
            errors.append(f"Fila {expected}: evidencia demasiado corta o ausente")
        if not reason:
            errors.append(f"Fila {expected}: falta 'Por qué no sube / límite'")
        if not next_step:
            errors.append(f"Fila {expected}: falta 'Siguiente mejora'")
        if score < LOW_SCORE:
            if len(reason) < MIN_REASON_CHARS:
                errors.append(
                    f"Fila {expected}: nota {score} < {LOW_SCORE} sin causa raíz suficiente"
                )
            if len(next_step) < MIN_NEXT_CHARS:
                errors.append(
                    f"Fila {expected}: nota {score} < {LOW_SCORE} sin condición de subida suficiente"
                )
        if score < VERY_LOW_SCORE and "bloqueo" not in reason.casefold():
            # La sección global declara los bloqueos; la fila debe apuntar a uno.
            errors.append(
                f"Fila {expected}: nota {score} < {VERY_LOW_SCORE} sin bloqueo declarado en la fila"
            )

    if scores and sum(scores) == 0:
        errors.append("Todas las notas son 0: el tablero no es informativo")

    return errors


def main() -> int:
    configure_stdout()
    parser = argparse.ArgumentParser(description="Verifica el tablero de autonomía (Regla 21)")
    parser.add_argument("--doc", type=Path, default=DEFAULT_DOC, help="Documento a verificar")
    parser.add_argument("--today", type=dt.date.fromisoformat, default=dt.date.today())
    parser.add_argument("--max-age-days", type=int, default=MAX_AGE_DAYS)
    args = parser.parse_args()

    print("Verificador del tablero de programación autónoma (Regla 21)")
    print(f"Documento: {args.doc}")
    print(f"Fecha de referencia: {args.today}")
    print()

    if not args.doc.is_file():
        print(f"[FAIL] No existe {args.doc}")
        print("RESULTADO: FALLÓ (1 error)")
        return 1

    errors = check(read_text(args.doc), args.today, args.max_age_days)
    if errors:
        for error in errors:
            print(f"[FAIL] {error}")
        print()
        print(f"RESULTADO: FALLÓ ({len(errors)} error(es))")
        return 1

    print("[OK] 20 categorías con nota entera 0-100")
    print("[OK] Evidencia, causa y siguiente mejora presentes")
    print("[OK] Notas < 80 justificadas; notas < 60 con bloqueo")
    print("[OK] Fecha de revisión vigente")
    print()
    print("RESULTADO: OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
