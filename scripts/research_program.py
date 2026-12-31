#!/usr/bin/env python3
"""Programa de investigación avanzada para la automejora de lai (Reglas 18/21/22/24/27/28/31/32).

No es un generador de excusas ni un chat: es un bucle determinista con
pre-registro, registro inmutable, evidencia y validación.

Fuentes locales:
- tablero de 20 categorías (`DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`);
- lecciones (`.docs/lessons/2026.yaml`);
- mediciones y cambios (`DOCS/MEDICION_*.md`, `DOCS/CAMBIOS_*.md`);
- registro del programa (`experiments/research/registry.jsonl`).

Uso:
    python3 scripts/research_program.py --status
    python3 scripts/research_program.py --next 8
    python3 scripts/research_program.py --report
    python3 scripts/research_program.py --check
    python3 scripts/research_program.py --register --category 13 --title ... \
        --question ... --hypothesis ... --prediction ... --falsation ... \
        --metric pass@1 --n 96 --experiment experiments/ai_advanced \
        --preregistration DOCS/PREREGISTRO_IA_AVANZADA_2026-12-23.md
    python3 scripts/research_program.py --result RP-2026-001 --result-status confirmed \
        --result-text "..." --evidence DOCS/MEDICION_....md
"""

from __future__ import annotations

import argparse
import datetime as dt
import importlib.util
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "DOCS"
SCOREBOARD = DOCS / "PUNTAJES_PROGRAMACION_AUTONOMA.md"
LESSONS = ROOT / ".docs" / "lessons" / "2026.yaml"
REGISTRY = ROOT / "experiments" / "research" / "registry.jsonl"
REPORT_DIR = DOCS

REGISTERED = "registered"
RESULT = "result"
STATUSES = {
    "proposed",
    "preregistered",
    "running",
    "confirmed",
    "refuted",
    "inconclusive",
    "archived",
}
FINAL = {"confirmed", "refuted", "inconclusive"}
REQUIRED_REGISTER = (
    "id",
    "created_at",
    "category",
    "title",
    "question",
    "hypothesis",
    "prediction",
    "falsation",
    "metric",
    "n",
    "experiment",
    "preregistration",
    "status",
)


def now() -> str:
    return dt.datetime.now(dt.timezone.utc).isoformat()


def read_jsonl(path: Path) -> list[dict]:
    if not path.exists():
        return []
    rows = []
    for line_no, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError as exc:
            raise ValueError(f"{path}:{line_no}: JSON inválido: {exc}") from exc
    return rows


def load_checker():
    path = ROOT / "scripts" / "check_autonomy_scores.py"
    spec = importlib.util.spec_from_file_location("check_autonomy_scores", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def scoreboard_rows() -> list[dict]:
    checker = load_checker()
    text = SCOREBOARD.read_text(encoding="utf-8")
    section = checker.table_section(text)
    rows = []
    for cells in checker.parse_rows(section):
        number, name, score, evidence, reason, next_step = cells
        rows.append(
            {
                "n": int(number),
                "name": name,
                "score": int(score),
                "evidence": evidence,
                "reason": reason,
                "next": next_step,
            }
        )
    return rows


def load_lessons() -> list[dict]:
    if not LESSONS.exists():
        return []
    try:
        import yaml

        parsed = yaml.safe_load(LESSONS.read_text(encoding="utf-8"))
        if isinstance(parsed, list):
            return [x for x in parsed if isinstance(x, dict) and x.get("id")]
    except (ImportError, ValueError):
        pass
    return []


def fold_events(events: list[dict]) -> dict[str, dict]:
    """Pliega el registro append-only en registros actuales."""
    records: dict[str, dict] = {}
    for event in events:
        kind = event.get("type")
        if kind == REGISTERED:
            rid = event.get("id")
            if not rid:
                raise ValueError("evento registered sin id")
            records[rid] = dict(event)
        elif kind == RESULT:
            rid = event.get("id")
            if rid not in records:
                raise ValueError(f"resultado para id no registrado: {rid}")
            records[rid]["result_event"] = dict(event)
            records[rid]["status"] = event.get("status", "inconclusive")
        else:
            raise ValueError(f"tipo de evento desconocido: {kind!r}")
    return records


def next_id(events: list[dict], year: int | None = None) -> str:
    year = year or dt.date.today().year
    prefix = f"RP-{year}-"
    numbers = []
    for event in events:
        rid = event.get("id", "")
        if event.get("type") == REGISTERED and rid.startswith(prefix):
            try:
                numbers.append(int(rid.rsplit("-", 1)[1]))
            except ValueError:
                pass
    return f"{prefix}{max(numbers, default=0) + 1:03d}"


def build_fronts(
    rows: list[dict],
    lessons: list[dict],
    records: dict[str, dict] | None = None,
    limit: int = 10,
) -> list[dict]:
    """Prioriza brechas del tablero y lecciones, marcando registros abiertos."""
    records = records or {}
    open_by_category = {
        record.get("category"): record
        for record in records.values()
        if record.get("status") not in FINAL | {"archived"}
    }
    fronts: list[dict] = []
    for row in rows:
        if row["score"] >= 80:
            continue
        priority = 100 - row["score"]
        if "bloqueo" in row["reason"].casefold():
            priority += 5
        covered = open_by_category.get(row["n"])
        fronts.append(
            {
                "kind": "score",
                "priority": priority,
                "category": row["n"],
                "title": row["name"],
                "score": row["score"],
                "gap": 100 - row["score"],
                "reason": row["reason"][:800],
                "next": row["next"][:800],
                "covered_by": covered.get("id") if covered else None,
                "source": "DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md",
            }
        )
    for lesson in lessons:
        category = str(lesson.get("categoria", "")).casefold()
        if category not in {"metodologia", "estrategia", "transferencia", "integridad"}:
            continue
        fronts.append(
            {
                "kind": "lesson",
                "priority": 35,
                "category": None,
                "title": f"Lección {lesson.get('id')}: {lesson.get('fase', '')}".strip(),
                "score": None,
                "gap": None,
                "reason": str(lesson.get("problema", ""))[:500],
                "next": str(lesson.get("recomendacion", ""))[:500],
                "source": ".docs/lessons/2026.yaml",
            }
        )
    seen = set()
    unique = []
    for front in sorted(fronts, key=lambda x: (-x["priority"], x["title"])):
        key = (front.get("category"), front["title"].casefold())
        if key in seen:
            continue
        seen.add(key)
        unique.append(front)
    return unique[:limit]


def validate_events(events: list[dict], root: Path = ROOT) -> list[str]:
    errors: list[str] = []
    try:
        records = fold_events(events)
    except ValueError as exc:
        return [str(exc)]
    seen_ids: set[str] = set()
    for event in events:
        if event.get("type") != REGISTERED:
            continue
        rid = event.get("id")
        if rid in seen_ids:
            errors.append(f"id duplicado: {rid}")
        seen_ids.add(rid)
        for field in REQUIRED_REGISTER:
            if field not in event or event[field] in (None, ""):
                errors.append(f"{rid}: falta {field}")
        status = event.get("status")
        if status not in STATUSES:
            errors.append(f"{rid}: estado inválido {status!r}")
        for field in ("preregistration", "experiment"):
            value = event.get(field)
            if value and not (root / value).exists():
                errors.append(f"{rid}: no existe {field}={value}")
        if not isinstance(event.get("n"), int) or event.get("n") < 1:
            errors.append(f"{rid}: n debe ser entero >=1")
    for rid, record in records.items():
        result_event = record.get("result_event")
        if not result_event:
            continue
        if result_event.get("status") not in FINAL:
            errors.append(f"{rid}: resultado con estado no final")
        if not result_event.get("result"):
            errors.append(f"{rid}: resultado sin texto")
        evidence = result_event.get("evidence") or []
        if not evidence:
            errors.append(f"{rid}: resultado sin evidencia")
        for path in evidence:
            if not (root / path).exists():
                errors.append(f"{rid}: no existe evidencia {path}")
        score_change = result_event.get("score_change")
        if score_change:
            match = re.fullmatch(r"(\d{1,2}):\s*(\d{1,3})\s*->\s*(\d{1,3})", score_change)
            if not match:
                errors.append(f"{rid}: score_change debe ser 'N: viejo -> nuevo'")
            elif result_event.get("status") != "confirmed":
                errors.append(f"{rid}: score_change exige estado confirmed")
    return errors


def cmd_status(events: list[dict]) -> int:
    rows = scoreboard_rows()
    records = fold_events(events)
    open_records = [r for r in records.values() if r.get("status") not in FINAL | {"archived"}]
    final_records = [r for r in records.values() if r.get("status") in FINAL]
    print("Programa de investigación avanzada — estado")
    print(f"Tablero: {len(rows)} categorías; media descriptiva {sum(r['score'] for r in rows)/len(rows):.1f}")
    print(f"Brechas <80: {sum(1 for r in rows if r['score'] < 80)}")
    print(f"Registros: {len(records)}; abiertos {len(open_records)}; finales {len(final_records)}")
    for record in sorted(records.values(), key=lambda x: x["id"]):
        print(f"  {record['id']} [{record.get('status')}] cat={record.get('category')} {record.get('title')}")
    if final_records:
        print("Últimos resultados:")
        for record in final_records[-3:]:
            event = record.get("result_event", {})
            print(f"  {record['id']} {event.get('status')}: {event.get('result', '')[:120]}")
    return 0


def cmd_next(events: list[dict], limit: int) -> int:
    rows = scoreboard_rows()
    records = fold_events(events)
    fronts = build_fronts(rows, load_lessons(), records=records, limit=limit)
    print(json.dumps({"fronts": fronts}, indent=2, ensure_ascii=False))
    return 0


def cmd_register(events: list[dict], args: argparse.Namespace, registry: Path) -> int:
    if args.json_file:
        payload = json.loads(Path(args.json_file).read_text(encoding="utf-8"))
    else:
        payload = {}
    def value(name: str, default=None):
        return getattr(args, name, None) if getattr(args, name, None) is not None else default
    record = {
        "type": REGISTERED,
        "id": payload.get("id") or next_id(events),
        "created_at": payload.get("created_at") or now(),
        "category": payload.get("category", value("category")),
        "title": payload.get("title", value("title")),
        "question": payload.get("question", value("question")),
        "hypothesis": payload.get("hypothesis", value("hypothesis")),
        "prediction": payload.get("prediction", value("prediction")),
        "falsation": payload.get("falsation", value("falsation")),
        "metric": payload.get("metric", value("metric")),
        "n": payload.get("n", value("n")),
        "baseline": payload.get("baseline", value("baseline", "")),
        "experiment": payload.get("experiment", value("experiment")),
        "preregistration": payload.get("preregistration", value("preregistration")),
        "status": payload.get("status", value("record_status", "preregistered")),
        "sources": payload.get("sources", []),
    }
    missing = [field for field in REQUIRED_REGISTER if record.get(field) in (None, "")]
    if missing:
        print(f"Faltan campos: {', '.join(missing)}", file=sys.stderr)
        return 2
    errors = validate_events(events + [record])
    if errors:
        print("No se registra: " + "; ".join(errors), file=sys.stderr)
        return 2
    registry.parent.mkdir(parents=True, exist_ok=True)
    with registry.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(record, ensure_ascii=False) + "\n")
    print(record["id"])
    return 0


def cmd_result(events: list[dict], args: argparse.Namespace, registry: Path) -> int:
    records = fold_events(events)
    if args.id not in records:
        print(f"No existe {args.id}", file=sys.stderr)
        return 2
    event = {
        "type": RESULT,
        "id": args.id,
        "measured_at": now(),
        "status": args.result_status,
        "result": args.result_text,
        "evidence": args.evidence or [],
        "score_change": args.score_change,
    }
    errors = validate_events(events + [event])
    if errors:
        print("No se registra resultado: " + "; ".join(errors), file=sys.stderr)
        return 2
    with registry.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(event, ensure_ascii=False) + "\n")
    print(f"{args.id} -> {args.result_status}")
    return 0


def cmd_check(events: list[dict]) -> int:
    errors = validate_events(events)
    if errors:
        print("Programa de investigación: FALLÓ")
        for error in errors:
            print(f"  - {error}")
        return 1
    print(f"Programa de investigación: OK ({len(events)} eventos)")
    return 0


def cmd_report(events: list[dict]) -> int:
    rows = scoreboard_rows()
    records = fold_events(events)
    fronts = build_fronts(rows, load_lessons(), records=records, limit=12)
    date = dt.date.today().isoformat()
    path = REPORT_DIR / f"INVESTIGACION_AUTOMEJORA_{date}.md"
    lines = [
        f"# Investigación avanzada para automejora — {date}",
        "",
        "**Reglas:** 17, 18, 21, 22, 24, 25, 27, 28, 31, 32. ",
        "**Fuente:** `scripts/research_program.py` (determinista, local).",
        "",
        "## 1. Frentes priorizados",
        "",
    ]
    for front in fronts:
        lines += [
            f"### {front['title']}",
            f"- Tipo: `{front['kind']}`; prioridad {front['priority']}",
            f"- Categoría: {front.get('category') or 'metodología'}; nota: {front.get('score') or 'n/a'}",
            f"- Registro abierto: {front.get('covered_by') or 'ninguno'}",
            f"- Causa/límite: {front['reason']}",
            f"- Siguiente mejora: {front['next']}",
            "",
        ]
    lines += ["## 2. Registros abiertos", ""]
    open_records = [r for r in records.values() if r.get("status") not in FINAL | {"archived"}]
    if not open_records:
        lines.append("Sin registros abiertos.")
    for record in sorted(open_records, key=lambda x: x["id"]):
        lines += [
            f"- **{record['id']}** [{record.get('status')}] cat {record.get('category')}: "
            f"{record.get('title')}",
            f"  - Pregunta: {record.get('question')}",
            f"  - Predicción: {record.get('prediction')}",
            f"  - Falsación: {record.get('falsation')}",
            f"  - Métrica/n: {record.get('metric')} / {record.get('n')}",
            f"  - Pre-registro: `{record.get('preregistration')}`",
            f"  - Experimento: `{record.get('experiment')}`",
        ]
    lines += ["", "## 3. Resultados finales", ""]
    final_records = [r for r in records.values() if r.get("status") in FINAL]
    if not final_records:
        lines.append("Sin resultados finales registrados.")
    for record in sorted(final_records, key=lambda x: x["id"]):
        event = record.get("result_event", {})
        lines += [
            f"- **{record['id']}** [{event.get('status')}] {record.get('title')}",
            f"  - Resultado: {event.get('result')}",
            f"  - Evidencia: {', '.join(f'`{p}`' for p in event.get('evidence', []))}",
        ]
        if event.get("score_change"):
            lines.append(f"  - Cambio de nota: {event['score_change']}")
    lines += [
        "",
        "## 4. Protocolo obligatorio",
        "",
        "1. Toda hipótesis se registra **antes** de medir, con predicción numérica y falsación.",
        "2. Un resultado exige evidencia local verificable; sin evidencia no hay nota.",
        "3. Un negativo se publica y no se reutiliza el mismo test para confirmar.",
        "4. Las notas del tablero solo cambian con evidencia y decisión humana registrada.",
        "5. Sin cloud obligatorio, API keys ni datos personales (Regla 0).",
        "",
        "## 5. Comandos",
        "",
        "```bash",
        "python3 scripts/research_program.py --status",
        "python3 scripts/research_program.py --next 8",
        "python3 scripts/research_program.py --check",
        "python3 scripts/research_program.py --report",
        "```",
        "",
        "Assisted-by: DeepSeek V4.1 Flash (opencode)",
    ]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(path)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--registry", type=Path, default=REGISTRY)
    parser.add_argument("--status", action="store_true")
    parser.add_argument("--next", type=int, nargs="?", const=8, default=None)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--report", action="store_true")
    parser.add_argument("--register", action="store_true")
    parser.add_argument("--json-file", type=Path, default=None)
    parser.add_argument("--id", default=None)
    parser.add_argument("--category", type=int, default=None)
    parser.add_argument("--title", default=None)
    parser.add_argument("--question", default=None)
    parser.add_argument("--hypothesis", default=None)
    parser.add_argument("--prediction", default=None)
    parser.add_argument("--falsation", default=None)
    parser.add_argument("--metric", default=None)
    parser.add_argument("--n", type=int, default=None)
    parser.add_argument("--baseline", default=None)
    parser.add_argument("--experiment", default=None)
    parser.add_argument("--preregistration", default=None)
    parser.add_argument("--record-status", default=None)
    parser.add_argument("--result", action="store_true")
    parser.add_argument("--result-text", default=None)
    parser.add_argument("--evidence", action="append", default=None)
    parser.add_argument("--score-change", default=None)
    parser.add_argument("--result-status", default=None)
    args = parser.parse_args(argv)
    try:
        events = read_jsonl(args.registry)
    except ValueError as exc:
        print(exc, file=sys.stderr)
        return 2
    if args.register:
        return cmd_register(events, args, args.registry)
    if args.result:
        if not args.id or not args.result_status or not args.result_text:
            print("--result exige --id, --result-status y --result-text", file=sys.stderr)
            return 2
        return cmd_result(events, args, args.registry)
    if args.check:
        return cmd_check(events)
    if args.report:
        return cmd_report(events)
    if args.next is not None:
        return cmd_next(events, args.next)
    return cmd_status(events)


if __name__ == "__main__":
    raise SystemExit(main())
