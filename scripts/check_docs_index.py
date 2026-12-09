#!/usr/bin/env python3
"""Check that the documentation index and the module list stay complete.

Why this exists (Reglas 15 y 17): `DOCS/` grew to 117 markdown files while
`DOCS/README.md` indexed 56, and `AGENTS.md` listed 45 of the 64 Rust modules.
Nothing failed, because no check covered it. Hand-maintained inventories rot
silently; this script makes the rot loud.

Checks
------
1. Every `DOCS/*.md` (except `README.md` itself) is linked from `DOCS/README.md`.
2. Every `pub mod X` declared in `lai_rust/src/lib.rs` is mentioned in `AGENTS.md`.
3. Every relative markdown link in `DOCS/*.md`, `.docs/**/*.md`, `AGENTS.md`
   and the root `README.md` resolves to an existing path.

Exit codes: 0 = complete, 1 = missing entries or broken links.

Use `--fix` only for check 3 (it cannot invent descriptions); checks 1 and 2
are reported so a human writes the description.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "DOCS"
INDEX = DOCS / "README.md"
AGENTS = ROOT / "AGENTS.md"
LIB_RS = ROOT / "lai_rust" / "src" / "lib.rs"

LINK_RE = re.compile(r"\[[^\]]*\]\(([^)]+)\)")
MOD_RE = re.compile(r"^pub mod ([a-z_][a-z0-9_]*)", re.MULTILINE)

errors: list[str] = []
checks = 0


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="ignore")


def check_index() -> None:
    """1. Every DOCS/*.md must appear in the index."""
    global checks
    checks += 1
    text = read(INDEX)
    linked = set()
    for raw in LINK_RE.findall(text):
        target = raw.split("#")[0].strip()
        if not target or target.startswith(("http://", "https://", "mailto:")):
            continue
        # Normalise to the file name as it appears inside DOCS/.
        name = Path(target).name
        linked.add(name)

    missing = []
    for path in sorted(DOCS.glob("*.md")):
        if path.name == INDEX.name:
            continue
        if path.name not in linked:
            missing.append(path.name)

    if missing:
        errors.append(
            f"DOCS/README.md no indexa {len(missing)} documento(s): "
            + ", ".join(missing)
        )
    else:
        print(f"[OK]   DOCS/README.md indexa los {len(list(DOCS.glob('*.md'))) - 1} documentos")


def check_modules() -> None:
    """2. Every `pub mod` in lib.rs must be mentioned in AGENTS.md."""
    global checks
    checks += 1
    if not LIB_RS.is_file():
        errors.append(f"Falta {LIB_RS.relative_to(ROOT)}")
        return
    modules = sorted(set(MOD_RE.findall(read(LIB_RS))))
    agents = read(AGENTS)
    missing = [m for m in modules if not re.search(rf"\b{re.escape(m)}\b", agents)]
    if missing:
        errors.append(
            f"AGENTS.md no menciona {len(missing)} módulo(s) de lib.rs: "
            + ", ".join(missing)
        )
    else:
        print(f"[OK]   AGENTS.md menciona los {len(modules)} módulos de lib.rs")


def check_root_docs() -> None:
    """4. Every root-level *.md must be reachable from README.md."""
    global checks
    checks += 1
    readme = ROOT / "README.md"
    text = read(readme)
    linked = {Path(raw.split("#")[0].strip()).name for raw in LINK_RE.findall(text)}
    missing = [
        path.name
        for path in sorted(ROOT.glob("*.md"))
        if path.name != "README.md" and path.name not in linked
    ]
    if missing:
        errors.append(
            f"README.md no enlaza {len(missing)} documento(s) de la raíz: "
            + ", ".join(missing)
        )
    else:
        print(f"[OK]   README.md enlaza los {len(list(ROOT.glob('*.md'))) - 1} documentos de la raíz")


def check_links() -> None:
    """3. Every relative markdown link must resolve."""
    global checks
    checks += 1
    sources = (
        sorted(DOCS.glob("*.md"))
        + sorted((ROOT / ".docs").rglob("*.md"))
        + [AGENTS, ROOT / "README.md"]
    )
    broken: list[str] = []
    for path in sources:
        if not path.is_file():
            continue
        for raw in LINK_RE.findall(read(path)):
            target = raw.split("#")[0].strip()
            if not target or target.startswith(("http://", "https://", "mailto:", "tel:")):
                continue
            resolved = (path.parent / target).resolve()
            if not resolved.exists():
                broken.append(f"{path.relative_to(ROOT)} -> {target}")
    if broken:
        for item in broken:
            errors.append(f"Enlace roto: {item}")
    else:
        print(f"[OK]   {len(sources)} documentos sin enlaces relativos rotos")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--fix",
        action="store_true",
        help="Reservado: no reescribe descripciones; informa igual que sin --fix",
    )
    parser.parse_args()

    check_index()
    check_modules()
    check_root_docs()
    check_links()

    if errors:
        print(f"\nRESULTADO: FALLÓ ({len(errors)} problema(s), {checks} comprobaciones)")
        for error in errors:
            print(f"  - {error}")
        return 1
    print(f"\nRESULTADO: OK ({checks} comprobaciones)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
