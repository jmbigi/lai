#!/usr/bin/env python3
"""Check that documented CLI stats match the real binary and tool schemas.

The counts are derived from artifacts, never typed by hand:

* subcommands: ``lai --help`` (the auto-generated ``help`` command is excluded)
* tools: ``ToolSchema`` entries in ``lai_rust/src/tools.rs``

Each tracked document must contain a generated block delimited by
``<!-- GENERATED:STATS:START -->`` / ``<!-- GENERATED:STATS:END -->``.
Use ``--fix`` to rewrite the block after an intentional CLI change; the
default mode is check-only and fails on any drift.

Exit codes: 0 = in sync, 1 = drift or missing marker, 2 = cannot measure.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ("README.md", "AGENTS.md")
TOOLS_RS = ROOT / "lai_rust" / "src" / "tools.rs"
START = "<!-- GENERATED:STATS:START -->"
END = "<!-- GENERATED:STATS:END -->"


def find_binary() -> Path | None:
    """Return a built lai binary without triggering a build when possible."""
    override = os.environ.get("LAI_BIN")
    candidates = [
        Path(override) if override else None,
        # `make check` builds the debug profile; prefer it over a potentially
        # stale release binary left behind by an older checkout.
        ROOT / "lai_rust" / "target" / "debug" / "lai",
        ROOT / "lai_rust" / "target" / "debug" / "lai.exe",
        ROOT / "lai_rust" / "target" / "release" / "lai",
        ROOT / "lai_rust" / "target" / "release" / "lai.exe",
    ]
    for candidate in candidates:
        if candidate and candidate.is_file() and os.access(candidate, os.X_OK):
            return candidate
    return None


def help_output(binary: Path | None) -> str:
    if binary is not None:
        return subprocess.check_output(
            [str(binary), "--help"], text=True, cwd=ROOT, timeout=30
        )
    # Last resort: build/run through cargo. This is slower but keeps the
    # check usable on a fresh checkout.
    return subprocess.check_output(
        ["cargo", "run", "--quiet", "--bin", "lai", "--", "--help"],
        text=True,
        cwd=ROOT / "lai_rust",
        timeout=600,
    )


def parse_subcommands(output: str) -> list[str]:
    lines = output.splitlines()
    try:
        start = next(
            index for index, line in enumerate(lines) if line.strip() == "Commands:"
        )
    except StopIteration as exc:
        raise SystemExit("cannot find 'Commands:' in lai --help") from exc

    commands: list[str] = []
    for line in lines[start + 1 :]:
        if not line.startswith("  ") or not line.strip():
            break
        token = line.strip().split()[0]
        if token == "help":
            continue
        commands.append(token)

    if not commands:
        raise SystemExit("lai --help listed no subcommands")
    duplicates = sorted({name for name in commands if commands.count(name) > 1})
    if duplicates:
        raise SystemExit(f"duplicate subcommands in lai --help: {duplicates}")
    return commands


def parse_tools() -> list[str]:
    source = TOOLS_RS.read_text(encoding="utf-8")
    # ToolSchema names are the only ``name: "<snake_case>".into()`` fields in
    # tools.rs. Keep the pattern strict so unrelated structs do not leak in.
    names = re.findall(r'name:\s*"([a-z_]+)"\.into\(\)', source)
    if not names:
        raise SystemExit(f"no ToolSchema names found in {TOOLS_RS}")
    duplicates = sorted({name for name in names if names.count(name) > 1})
    if duplicates:
        raise SystemExit(f"duplicate tool names in {TOOLS_RS}: {duplicates}")
    return names


def render_block(subcommands: int, tools: int) -> str:
    return "\n".join(
        [
            START,
            "| Métrica | Valor |",
            "|---|---|",
            f"| Subcomandos Rust | {subcommands} |",
            f"| Herramientas del agente | {tools} |",
            END,
        ]
    )


def replace_block(content: str, block: str, doc: Path) -> str:
    pattern = re.compile(
        re.escape(START) + r".*?" + re.escape(END), re.DOTALL
    )
    if not pattern.search(content):
        raise SystemExit(f"{doc.relative_to(ROOT)}: missing GENERATED:STATS markers")
    return pattern.sub(block, content, count=1)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--fix",
        action="store_true",
        help="rewrite the generated block in README.md and AGENTS.md",
    )
    args = parser.parse_args()

    binary = find_binary()
    subcommands = parse_subcommands(help_output(binary))
    tools = parse_tools()
    block = render_block(len(subcommands), len(tools))

    failed = False
    for name in DOCS:
        doc = ROOT / name
        if not doc.is_file():
            print(f"FAIL: {name} is missing")
            failed = True
            continue
        content = doc.read_text(encoding="utf-8")
        try:
            updated = replace_block(content, block, doc)
        except SystemExit as exc:
            print(f"FAIL: {exc}")
            failed = True
            continue
        if updated == content:
            print(f"OK: {name} stats in sync")
        elif args.fix:
            doc.write_text(updated, encoding="utf-8")
            print(f"FIXED: {name}")
        else:
            print(f"FAIL: {name} stats are stale; run --fix")
            failed = True

    print(
        f"Stats: {len(subcommands)} subcommands, {len(tools)} tools "
        f"(source: {binary or 'cargo run'})"
    )
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
