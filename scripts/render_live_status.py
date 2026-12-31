#!/usr/bin/env python3
"""Genera o verifica el estado vivo del servicio de especialización.

# REQ-054 / Regla 30: el estado publicado no debe ser un snapshot manual que se
# desincroniza de state.json y kpis.json.

Uso:
    python3 scripts/render_live_status.py --check
    python3 scripts/render_live_status.py --write

El bloque generado vive entre los marcadores AUTO: service-status. `--check`
falla si el documento no coincide con los JSON; `--write` lo actualiza.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_STATE = ROOT / "experiments" / "especializacion" / "service" / "state.json"
DEFAULT_KPIS = ROOT / "experiments" / "especializacion" / "service" / "kpis.json"
DEFAULT_DOC = ROOT / "DOCS" / "ESTADO_VIVO_SERVICIO.md"
BEGIN = "<!-- BEGIN AUTO: service-status -->"
END = "<!-- END AUTO: service-status -->"


def read_json(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ValueError(f"no se pudo leer {path}: {exc}") from exc
    if not isinstance(data, dict):
        raise ValueError(f"{path} debe contener un objeto JSON")
    return data


def _value(value: object) -> str:
    if value is None:
        return "—"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (dict, list)):
        return json.dumps(value, ensure_ascii=False, sort_keys=True)
    return str(value)


def render_block(state: dict, kpis: dict) -> str:
    best = state.get("best") or {}
    lines = [
        BEGIN,
        "**Generado desde** `experiments/especializacion/service/state.json`"
        f" (`updated_at={_value(state.get('updated_at'))}`) y `kpis.json`"
        f" (`generated_at={_value(kpis.get('generated_at'))}`). No editar a mano.",
        "",
        "| Campo | Valor |",
        "|---|---|",
        f"| `phase` | {_value(state.get('phase'))} |",
        f"| `mode` | {_value(state.get('mode'))} |",
        f"| `cycle` | {_value(state.get('cycle'))} |",
        f"| `wait_reason` | {_value(state.get('wait_reason'))} |",
        f"| `accepted` / `rejected` | {_value(state.get('accepted'))} / {_value(state.get('rejected'))} |",
        f"| `stagnant_cycles` | {_value(state.get('stagnant_cycles'))} |",
        f"| `best` | ciclo {_value(best.get('cycle'))}; guard `{_value(best.get('guard'))}` |",
        f"| `last_error` | `{_value(state.get('last_error'))}` |",
        f"| `kpis.cycles` | {_value(kpis.get('cycles'))} |",
        f"| `kpis.accepted` / `rejected` | {_value(kpis.get('accepted'))} / {_value(kpis.get('rejected'))} |",
        f"| `kpis.acceptance_rate` | {_value(kpis.get('acceptance_rate'))} |",
        f"| `kpis.errors` / `errors_24h` | {_value(kpis.get('errors'))} / {_value(kpis.get('errors_24h'))} |",
        f"| `kpis.dataset_rows` | {_value(kpis.get('dataset_rows'))} |",
        f"| `kpis.pending_hypotheses` | {_value(kpis.get('pending_hypotheses'))} |",
        f"| `kpis.last_accepted_cycle` | {_value(kpis.get('last_accepted_cycle'))} |",
        END,
    ]
    return "\n".join(lines)


def replace_block(text: str, block: str) -> str:
    start = text.find(BEGIN)
    end = text.find(END)
    if start < 0 or end < 0 or end < start:
        raise ValueError(f"faltan los marcadores {BEGIN!r} / {END!r}")
    return text[:start] + block + text[end + len(END):]


def extract_block(text: str) -> str:
    start = text.find(BEGIN)
    end = text.find(END)
    if start < 0 or end < 0 or end < start:
        raise ValueError(f"faltan los marcadores {BEGIN!r} / {END!r}")
    return text[start:end + len(END)]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", default=str(DEFAULT_STATE))
    parser.add_argument("--kpis", default=str(DEFAULT_KPIS))
    parser.add_argument("--doc", default=str(DEFAULT_DOC))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--check", action="store_true", help="falla si el bloque publicado difiere")
    group.add_argument("--write", action="store_true", help="reescribe el bloque publicado")
    args = parser.parse_args(argv)

    state_path = Path(args.state)
    kpis_path = Path(args.kpis)
    if not args.write and (not state_path.is_file() or not kpis_path.is_file()):
        print("[SKIP] state.json/kpis.json no presentes; estado vivo no verificable en este checkout")
        return 0

    try:
        state = read_json(state_path)
        kpis = read_json(kpis_path)
        expected = render_block(state, kpis)
        doc = Path(args.doc)
        text = doc.read_text(encoding="utf-8")
        current = extract_block(text)
    except (OSError, ValueError) as exc:
        print(f"[FALLO] {exc}", file=sys.stderr)
        return 1

    if args.write:
        doc.write_text(replace_block(text, expected), encoding="utf-8")
        print(f"[OK] estado vivo actualizado en {doc}")
        return 0
    if current != expected:
        print(f"[FALLO] {doc} está desincronizado con state.json/kpis.json", file=sys.stderr)
        print("Ejecuta `python3 scripts/render_live_status.py --write` y revisa el diff.", file=sys.stderr)
        return 1
    print(f"[OK] estado vivo sincronizado en {doc}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
