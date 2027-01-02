#!/usr/bin/env python3
"""Revisión de progreso, Roadmap y calificaciones (Regla 32).

Rutina determinista que revisa, contra el estado anterior:

1. El tablero oficial de 20 categorías (`PUNTAJES_PROGRAMACION_AUTONOMA.md`):
   - valida estructura y fecha con `check_autonomy_scores`;
   - **toda subida de nota exige evidencia reciente** (medición/AVANCES ≤ 7 días);
   - las bajadas se reportan para verificar la lección.
2. El Roadmap grande:
   - 26 temas en la tabla de estado y en la detallada;
   - recuentos de estado coherentes con el resumen declarado;
   - notas/probabilidades 0-100 y sin bloqueos obsoletos conocidos.
3. La metodología y el servicio:
   - Reglas 30/31 presentes en el corpus normativo;
   - KPIs del servicio (aceptación sin regresión, estancamiento, hipótesis).

Escribe `DOCS/REVISION_PROGRESO_<fecha>.md` y guarda el estado en
`DOCS/.progress_review_state.json` **solo si no hay violaciones**.

Uso:
    python3 scripts/progress_review.py
    python3 scripts/progress_review.py --today 2026-12-20
    python3 scripts/progress_review.py --check   # sin escribir informe ni estado
"""

from __future__ import annotations

import argparse
import datetime as dt
import importlib.util
import json
import re
import sys
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "DOCS"
SCOREBOARD = DOCS / "PUNTAJES_PROGRAMACION_AUTONOMA.md"
STATUS_TABLE = ROOT / "ROADMAP_STATUS_TABLE.md"
DETAILED_TABLE = ROOT / "ROADMAP_DETAILED_TABLE.md"
ROADMAP = ROOT / "ROADMAP.md"
AVANCES = DOCS / "AVANCES.md"
RULES = ROOT / "DOCUMENTACION_REGLAS.md"
AGENTS = ROOT / "AGENTS.md"
STATE = DOCS / ".progress_review_state.json"
MAX_EVIDENCE_AGE_DAYS = 7
EXPECTED_THEMES = 26

DATE_RE = re.compile(r"(\d{4}-\d{2}-\d{2})")

# Cobertura metodológica: cada categoría del tablero se corresponde con un área
# del Roadmap grande (harness, agente, modelos, metodología). Si una categoría no
# tiene área, no se puede revisar su progreso de forma trazable.
CATEGORY_AREAS = {
    1: ("comprension", "contexto", "localizacion", "repomap"),
    2: ("requisitos", "especificacion", "contrato"),
    3: ("planificacion", "descomposicion", "jerarquia"),
    4: ("bucle autonomo", "parada", "estancamiento"),
    5: ("tool calling", "herramientas", "tools"),
    6: ("edicion", "parche", "diff"),
    7: ("verificacion determinista", "oraculo", "acceptance"),
    8: ("reparacion", "rollback"),
    9: ("estancamiento", "recuperacion"),
    10: ("contexto", "tokens", "presupuesto"),
    11: ("memoria", "aprendizaje"),
    12: ("routing", "seleccion de modelo"),
    13: ("especializacion", "lora", "qlora"),
    14: ("swe", "resolucion"),
    15: ("inferencia activa", "eig"),
    16: ("jerarquia", "subagente"),
    17: ("sandbox", "aislamiento", "landlock"),
    18: ("verificacion formal", "dafny", "tlc", "z3"),
    19: ("observabilidad", "telemetria"),
    20: ("interoperabilidad", "salud", "trazabilidad", "mcp", "acp"),
}


def load_checker():
    path = ROOT / "scripts" / "check_autonomy_scores.py"
    spec = importlib.util.spec_from_file_location("check_autonomy_scores", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def load_state() -> dict:
    if STATE.exists():
        return json.loads(STATE.read_text(encoding="utf-8"))
    return {"schema": "lai.progress_review.v1", "scores": {}, "date": None}


def save_state(state: dict) -> None:
    STATE.write_text(json.dumps(state, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def parse_scores() -> list[dict]:
    checker = load_checker()
    text = SCOREBOARD.read_text(encoding="utf-8")
    section = checker.table_section(text)
    rows = checker.parse_rows(section)
    out: list[dict] = []
    for cells in rows:
        number, name, score, evidence, reason, next_step = cells
        out.append(
            {
                "n": int(number),
                "name": name,
                "score": int(score),
                "evidence": evidence,
                "reason": reason,
                "next": next_step,
            }
        )
    return out


def parse_status_table() -> dict:
    text = STATUS_TABLE.read_text(encoding="utf-8")
    themes: dict[int, dict] = {}
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped.startswith("|"):
            continue
        cells = [cell.strip() for cell in stripped.strip("|").split("|")]
        if len(cells) < 4:
            continue
        match = re.match(r"\*\*(\d+)\.", cells[0])
        if not match:
            continue
        themes[int(match.group(1))] = {"status": cells[2], "evidence": " | ".join(cells[3:])}
    counts = {"ok": 0, "partial": 0, "blocked": 0}
    for theme in themes.values():
        if "✅" in theme["status"]:
            counts["ok"] += 1
        elif "🟡" in theme["status"]:
            counts["partial"] += 1
        elif "🔴" in theme["status"]:
            counts["blocked"] += 1
    declared = {}
    for line in text.splitlines():
        if line.startswith("| ✅ **Completado**"):
            declared["ok"] = int(line.strip("|").split("|")[1].strip())
        elif line.startswith("| 🟡 **Parcial"):
            declared["partial"] = int(line.strip("|").split("|")[1].strip())
        elif line.startswith("| 🔴 **No iniciado"):
            declared["blocked"] = int(line.strip("|").split("|")[1].strip())
    return {"themes": themes, "counts": counts, "declared": declared}


def parse_detailed_table() -> dict:
    text = DETAILED_TABLE.read_text(encoding="utf-8")
    rows: dict[int, dict] = {}
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped.startswith("|"):
            continue
        cells = [cell.strip() for cell in stripped.strip("|").split("|")]
        if len(cells) < 7 or not cells[0].isdigit():
            continue
        number = int(cells[0])
        if not 1 <= number <= EXPECTED_THEMES:
            continue
        try:
            grade = int(cells[4])
            prob = int(cells[5].rstrip("%"))
        except ValueError:
            continue
        rows[number] = {
            "status": cells[3],
            "grade": grade,
            "prob": prob,
            "reason": " | ".join(cells[6:]),
        }
    return rows


def recent_avances(today: dt.date, days: int) -> list[tuple[dt.date, str]]:
    if not AVANCES.exists():
        return []
    out: list[tuple[dt.date, str]] = []
    for line in AVANCES.read_text(encoding="utf-8").splitlines():
        match = re.match(r"^\|\s*(\d{4}-\d{2}-\d{2})\s*\|(.*)$", line)
        if not match:
            continue
        try:
            date = dt.date.fromisoformat(match.group(1))
        except ValueError:
            continue
        if 0 <= (today - date).days <= days:
            out.append((date, line))
    return out


def score_deltas(previous: dict[str, int], current: list[dict]) -> list[dict]:
    deltas: list[dict] = []
    for row in current:
        key = str(row["n"])
        if key in previous and previous[key] != row["score"]:
            deltas.append(
                {
                    "n": row["n"],
                    "name": row["name"],
                    "before": previous[key],
                    "after": row["score"],
                    "delta": row["score"] - previous[key],
                    "evidence": row["evidence"],
                }
            )
    return deltas


def has_recent_evidence(row: dict, avances: list[tuple[dt.date, str]], today: dt.date) -> bool:
    for match in DATE_RE.finditer(row["evidence"]):
        try:
            date = dt.date.fromisoformat(match.group(1))
        except ValueError:
            continue
        if 0 <= (today - date).days <= MAX_EVIDENCE_AGE_DAYS:
            return True
    token_cat = f"categoría {row['n']}"
    token_name = row["name"].lower()
    for _, line in avances:
        low = line.lower()
        if token_cat.lower() in low or token_name in low:
            return True
    return False


def audit_deltas(
    deltas: list[dict], scores: list[dict], avances: list[tuple[dt.date, str]], today: dt.date
) -> tuple[list[str], list[str]]:
    """Subidas sin evidencia reciente = violación; bajadas = aviso."""
    violations: list[str] = []
    warnings: list[str] = []
    for delta in deltas:
        row = next(item for item in scores if item["n"] == delta["n"])
        if delta["delta"] > 0 and not has_recent_evidence(row, avances, today):
            violations.append(
                f"categoría {delta['n']} subió {delta['before']}→{delta['after']} sin "
                f"evidencia/AVANCES de los últimos {MAX_EVIDENCE_AGE_DAYS} días"
            )
        if delta["delta"] < 0:
            warnings.append(
                f"categoría {delta['n']} bajó {delta['before']}→{delta['after']}; "
                "verificar que la causa está documentada"
            )
    return violations, warnings


def _fold(text: str) -> str:
    return "".join(
        char for char in unicodedata.normalize("NFD", text.lower())
        if unicodedata.category(char) != "Mn"
    )


def coverage_report() -> dict:
    """Cada categoría debe tener un área del Roadmap con evidencia trazable."""
    roadmap_text = _fold(" ".join(
        path.read_text(encoding="utf-8")
        for path in (STATUS_TABLE, DETAILED_TABLE, ROADMAP)
        if path.exists()
    ))
    covered: dict[int, list[str]] = {}
    missing: list[int] = []
    for n, keys in CATEGORY_AREAS.items():
        hits = [key for key in keys if _fold(key) in roadmap_text]
        if hits:
            covered[n] = hits
        else:
            missing.append(n)
    violations = [
        f"categoría {n} sin área trazable en el Roadmap (claves {CATEGORY_AREAS[n]})"
        for n in missing
    ]
    return {"covered": covered, "missing": missing, "violations": violations}


def service_kpis(service_dir: Path) -> tuple[dict, list[str]]:
    """KPIs del servicio Regla 30 desde registry.jsonl/kpis.json (Reglas 24/32).

    Devuelve `(kpis, avisos)`. Sin registry.jsonl no se inventan KPIs: se
    devuelve `{}` y un aviso que declara la ausencia (el estado vive en la
    máquina Linux). Con registry se recalcula para no fiar de un kpis.json
    potencialmente obsoleto.
    """
    kpis: dict = {}
    warnings: list[str] = []
    kpi_path = service_dir / "kpis.json"
    registry_path = service_dir / "registry.jsonl"
    if registry_path.exists() or kpi_path.exists():
        if registry_path.exists():
            try:
                spec = importlib.util.spec_from_file_location(
                    "unblocker_for_review", ROOT / "scripts" / "unblocker.py"
                )
                module = importlib.util.module_from_spec(spec)
                assert spec.loader is not None
                sys.modules[spec.name] = module
                spec.loader.exec_module(module)
                kpis = module.kpi_snapshot(service_dir)
            except (ImportError, OSError, AssertionError):
                kpis = (
                    json.loads(kpi_path.read_text(encoding="utf-8"))
                    if kpi_path.exists()
                    else {}
                )
        else:
            warnings.append(
                "servicio: hay kpis.json pero no registry.jsonl en este host; "
                "KPIs no verificables (Regla 24)"
            )
        if kpis:
            if kpis.get("pending_hypotheses") == 0 and (kpis.get("cycles") or 0) > 0:
                warnings.append("el servicio agotó sus hipótesis; requiere revisión humana")
            if (kpis.get("cycles") or 0) > 0 and (kpis.get("accepted") or 0) == 0:
                warnings.append("el servicio no ha aceptado ningún candidato todavía")
            if (kpis.get("errors_24h") or 0) > 0:
                warnings.append(
                    f"el servicio registró {kpis['errors_24h']} error(es) en las últimas 24 h"
                )
    elif service_dir.exists():
        warnings.append(
            "servicio sin registry.jsonl ni kpis.json en este host "
            "(estado en la máquina Linux, Regla 30)"
        )
    return kpis, warnings


def review(today: dt.date, state: dict) -> dict:
    violations: list[str] = []
    warnings: list[str] = []
    checker = load_checker()
    text = SCOREBOARD.read_text(encoding="utf-8")
    violations.extend(checker.check(text, today, 30))

    scores = parse_scores()
    if len(scores) != 20:
        violations.append(f"el tablero tiene {len(scores)} filas, se esperan 20")
    previous = {str(k): int(v) for k, v in (state.get("scores") or {}).items()}
    deltas = score_deltas(previous, scores)
    avances = recent_avances(today, MAX_EVIDENCE_AGE_DAYS)
    delta_problems, delta_warnings = audit_deltas(deltas, scores, avances, today)
    violations.extend(delta_problems)
    warnings.extend(delta_warnings)

    coverage = coverage_report()
    violations.extend(coverage["violations"])

    status = parse_status_table()
    if len(status["themes"]) != EXPECTED_THEMES:
        violations.append(
            f"Roadmap status tiene {len(status['themes'])} temas, se esperan {EXPECTED_THEMES}"
        )
    for key, count in status["counts"].items():
        declared = status["declared"].get(key)
        if declared is not None and declared != count:
            violations.append(
                f"recuento del Roadmap incoherente en '{key}': declarado {declared}, real {count}"
            )

    detailed = parse_detailed_table()
    if len(detailed) != EXPECTED_THEMES:
        violations.append(
            f"Roadmap detallado tiene {len(detailed)} temas, se esperan {EXPECTED_THEMES}"
        )
    for number, theme in detailed.items():
        if not 0 <= theme["grade"] <= 100 or not 0 <= theme["prob"] <= 100:
            violations.append(f"tema {number}: nota/probabilidad fuera de 0-100")
    if 5 in detailed and "llama-finetune hace fine-tune completo" in detailed[5]["reason"]:
        violations.append("tema 5 sigue presentando el bloqueo obsoleto de llama-finetune")

    rules_text = RULES.read_text(encoding="utf-8") if RULES.exists() else ""
    agents_text = AGENTS.read_text(encoding="utf-8") if AGENTS.exists() else ""
    for rule in ("Regla 30", "Regla 31", "Regla 32"):
        if rule not in rules_text:
            violations.append(f"falta {rule} en DOCUMENTACION_REGLAS.md")
        if rule not in agents_text:
            violations.append(f"falta {rule} en AGENTS.md")

    kpis, kpi_warnings = service_kpis(
        ROOT / "experiments" / "especializacion" / "service"
    )
    warnings.extend(kpi_warnings)

    # Regla 37: estado operativo como aviso no bloqueante (Reglas 24/37).
    # El tablero no se altera aqui; solo se hace visible la brecha pendiente.
    try:
        import check_regla37

        r37 = check_regla37.evaluate(ROOT)
        if r37.get("verdict") != "CUMPLE":
            states = ", ".join(
                f"{name}={data.get('status')}"
                for name, data in r37.get("processes", {}).items()
            )
            warnings.append(
                "Regla 37: "
                f"{r37.get('verdict')} "
                f"({r37.get('processes_ok')}/{r37.get('total_processes')} CUMPLE; "
                f"{states})"
            )
    except Exception as exc:  # pragma: no cover - guardia de entorno
        warnings.append(
            f"Regla 37: no se pudo ejecutar check_regla37 ({type(exc).__name__}: {exc})"
        )

    return {
        "date": today.isoformat(),
        "verdict": "CUMPLE" if not violations else "NO CUMPLE",
        "violations": violations,
        "warnings": warnings,
        "deltas": deltas,
        "scores": {str(row["n"]): row["score"] for row in scores},
        "roadmap": {
            "themes": len(status["themes"]),
            "counts": status["counts"],
            "declared": status["declared"],
            "detailed": len(detailed),
        },
        "kpis": kpis,
        "evidence_recent": len(avances),
        "coverage": coverage,
        "covered_categories": len(coverage["covered"]),
        "score_stats": {
            "mean": round(sum(row["score"] for row in scores) / len(scores), 1),
            "min": min(row["score"] for row in scores),
            "max": max(row["score"] for row in scores),
            "below_80": [row["n"] for row in scores if row["score"] < 80],
            "below_60": [row["n"] for row in scores if row["score"] < 60],
        },
    }


def render(result: dict) -> str:
    lines = [
        f"# Revisión de progreso — {result['date']}",
        "",
        f"**Veredicto:** {result['verdict']}",
        "",
        "## Calificaciones",
        "",
    ]
    if result["deltas"]:
        lines += ["| Cat | Nombre | Antes | Ahora | Δ |", "|---:|---|---:|---:|---:|"]
        for delta in result["deltas"]:
            lines.append(
                f"| {delta['n']} | {delta['name']} | {delta['before']} | {delta['after']} | "
                f"{delta['delta']:+d} |"
            )
    else:
        lines.append("Sin cambios respecto a la revisión anterior.")
    stats = result["score_stats"]
    lines += [
        "",
        f"- Media {stats['mean']} · mín {stats['min']} · máx {stats['max']} · "
        f"<80: {len(stats['below_80'])} · <60: {len(stats['below_60'])}",
    ]
    if stats["below_60"]:
        lines.append(
            f"- Bloqueo declarado en categorías <60: {stats['below_60']} "
            "(cada una debe tener causa y condición de subida)."
        )
    lines += [
        "",
        "## Roadmap",
        "",
        f"- Categorías con área trazable: {result['covered_categories']} / 20",
        f"- Temas: {result['roadmap']['themes']} / 26 (detallado: {result['roadmap']['detailed']})",
        f"- Recuento real: {result['roadmap']['counts']}",
        f"- Recuento declarado: {result['roadmap']['declared']}",
        "",
        "## Servicio de especialización",
        "",
    ]
    if result["kpis"]:
        kpis = result["kpis"]
        lines += [
            f"- Ciclos: {kpis.get('cycles')} · aceptados: {kpis.get('accepted')} · "
            f"rechazados: {kpis.get('rejected')} · errores: {kpis.get('errors')}",
            f"- Dataset: {kpis.get('dataset_rows')} filas · hipótesis pendientes: "
            f"{kpis.get('pending_hypotheses')} · pre-registros: {kpis.get('preregistries')}",
        ]
    else:
        lines.append("Sin KPIs del servicio todavía.")
    if result["warnings"]:
        lines += ["", "## Avisos", ""] + [f"- {item}" for item in result["warnings"]]
    if result["violations"]:
        lines += ["", "## Violaciones (bloquean la entrega)", ""] + [
            f"- {item}" for item in result["violations"]
        ]
    lines += [
        "",
        "---",
        "",
        "Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.",
    ]
    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--today", default=None)
    parser.add_argument("--check", action="store_true", help="No escribe informe ni estado")
    parser.add_argument("--no-state", action="store_true", help="No actualiza el estado")
    args = parser.parse_args(argv)
    today = dt.date.fromisoformat(args.today) if args.today else dt.date.today()
    state = load_state()
    result = review(today, state)
    report = render(result)
    if not args.check:
        path = DOCS / f"REVISION_PROGRESO_{today.isoformat()}.md"
        path.write_text(report, encoding="utf-8")
        print(f"informe: {path}")
        if result["verdict"] == "CUMPLE" and not args.no_state:
            history = state.get("history") or []
            history.append(
                {
                    "date": today.isoformat(),
                    "mean": result["score_stats"]["mean"],
                    "below_80": len(result["score_stats"]["below_80"]),
                    "below_60": len(result["score_stats"]["below_60"]),
                    "roadmap_themes": result["roadmap"]["themes"],
                }
            )
            state.update(
                {
                    "scores": result["scores"],
                    "date": today.isoformat(),
                    "roadmap_themes": result["roadmap"]["themes"],
                    "history": history[-90:],
                }
            )
            save_state(state)
    print(f"VEREDICTO: {result['verdict']}")
    for item in result["violations"]:
        print(f"  ✗ {item}")
    for item in result["warnings"]:
        print(f"  ! {item}")
    return 0 if result["verdict"] == "CUMPLE" else 1


if __name__ == "__main__":
    raise SystemExit(main())