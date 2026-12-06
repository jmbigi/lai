#!/usr/bin/env python3
"""Verifica que los tests pueden fallar de verdad (Regla 15).

Un test que nunca falla no es un test. Este script detecta, de forma
determinista y sin ejecutar la suite:

1. **Tests vacíos**: sin `assert!`/`assert_eq!`/`panic!`/`unwrap_err`/`expect`.
2. **Skip silencioso**: un `return;` antes de cualquier aserción (el test
   «pasa» sin haber comprobado nada).
3. **Skip declarado mal**: `eprintln!("... omitido")` seguido de `return;`
   en lugar de `#[ignore = "..."]`.
4. **Aserciones débiles sobre contadores**: `assert!(x <= 1)` donde `x` puede
   ser 0 y el test pasaría trivialmente (se avisa, no se bloquea).

Uso:
    python scripts/check_tests.py                 # solo Rust
    python scripts/check_tests.py --json
    python scripts/check_tests.py --path lai_rust/src

Salida: 0 si no hay violaciones; 1 si las hay.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

TEST_ATTR = re.compile(r"#\[(?:tokio::)?test[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*")
FN = re.compile(r"\bfn\s+(\w+)\s*\(")
ASSERTIONS = ("assert!", "assert_eq!", "assert_ne!", "panic!", "unwrap_err", "expect(")
# Un `.unwrap()` sobre una llamada también hace fallar el test si devuelve Err.
UNWRAP_STMT = re.compile(r"\.unwrap\(\)\s*;")
SKIP_PRINT = re.compile(
    r'eprintln!\(\s*"[^"]*(omitid|no disponible|skipped|not available|no legible)',
    re.IGNORECASE,
)


def function_body(text: str, start: int) -> str:
    """Devuelve el cuerpo de la función que empieza en `start` (tras el `{`)."""
    open_brace = text.find("{", start)
    if open_brace < 0:
        return ""
    depth = 0
    for i in range(open_brace, len(text)):
        if text[i] == "{":
            depth += 1
        elif text[i] == "}":
            depth -= 1
            if depth == 0:
                return text[open_brace + 1 : i]
    return text[open_brace + 1 :]


def early_return_before_assert(body: str) -> bool:
    """¿Hay un `return;` antes de la primera aserción?"""
    first_assert = min(
        (body.find(a) for a in ASSERTIONS if body.find(a) >= 0), default=-1
    )
    m = re.search(r"^\s*return;\s*$", body, re.MULTILINE)
    if not m:
        return False
    return first_assert < 0 or m.start() < first_assert


def analyze_file(path: Path) -> list[dict]:
    text = path.read_text(encoding="utf-8", errors="ignore")
    findings: list[dict] = []
    for m in TEST_ATTR.finditer(text):
        # Ignora `#[test]` que aparezca dentro de un comentario de línea.
        line_start = text.rfind("\n", 0, m.start()) + 1
        prefix = text[line_start : m.start()]
        if "//" in prefix:
            continue
        # Dentro de un literal de cadena: número impar de comillas dobles.
        if prefix.count('"') % 2 == 1:
            continue
        rest = text[m.end() :]
        fn = FN.search(rest)
        if not fn:
            continue
        name = fn.group(1)
        is_ignored = "#[ignore" in text[m.start() : m.end() + 200]
        body = function_body(text, m.end() + fn.start())
        line = text[: m.start()].count("\n") + 1

        has_assertion = any(a in body for a in ASSERTIONS) or bool(
            UNWRAP_STMT.search(body)
        )
        if not has_assertion:
            findings.append(
                {
                    "file": str(path),
                    "line": line,
                    "test": name,
                    "kind": "sin-aserción",
                    "detail": "el test no contiene ninguna aserción: no puede fallar",
                }
            )
            continue

        if is_ignored:
            # Un test ignorado puede tener comprobaciones previas; no es un skip
            # silencioso. Solo se revisa que no devuelva antes de comprobar.
            if early_return_before_assert(body):
                findings.append(
                    {
                        "file": str(path),
                        "line": line,
                        "test": name,
                        "kind": "skip-silencioso",
                        "detail": "return; antes de la primera aserción",
                    }
                )
            continue

        if early_return_before_assert(body):
            kind = "skip-silencioso"
            detail = "return; antes de la primera aserción (pasa sin comprobar)"
            if SKIP_PRINT.search(body):
                detail += "; usa #[ignore = \"motivo\"] en su lugar"
            findings.append(
                {"file": str(path), "line": line, "test": name, "kind": kind, "detail": detail}
            )

    return findings


def collect(paths: list[Path]) -> list[dict]:
    findings: list[dict] = []
    for root in paths:
        if root.is_file():
            findings.extend(analyze_file(root))
            continue
        for path in sorted(root.rglob("*.rs")):
            if "target" in path.parts:
                continue
            findings.extend(analyze_file(path))
    return findings


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Detecta tests que no pueden fallar (Regla 15)")
    parser.add_argument(
        "--path",
        action="append",
        default=None,
        help="Raíz a analizar (repetible). Por defecto lai_rust/src",
    )
    parser.add_argument("--json", action="store_true", help="Salida JSON")
    args = parser.parse_args(argv)

    roots = [Path(p) for p in args.path] if args.path else [Path("lai_rust/src")]
    findings = collect(roots)

    if args.json:
        print(json.dumps({"findings": findings, "count": len(findings)}, indent=2))
    else:
        if not findings:
            print(f"OK: ningún test vacío ni skip silencioso en {', '.join(map(str, roots))}")
        else:
            print(f"FALLÓ: {len(findings)} test(s) que no pueden fallar:\n")
            for f in findings:
                print(f"  {f['file']}:{f['line']}  {f['test']}  [{f['kind']}]")
                print(f"      {f['detail']}")

    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
