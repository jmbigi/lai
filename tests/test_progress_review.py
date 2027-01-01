"""Tests de la revisión de progreso (Regla 32, Reglas 15/18)."""

from __future__ import annotations

import importlib.util
import re
import sys
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "progress_review.py"


def _load():
    spec = importlib.util.spec_from_file_location("progress_review", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_review_passes_on_current_repo():
    pr = _load()
    import datetime as dt

    match = re.search(
        r"\*\*Última actualización:\*\*\s*(\d{4}-\d{2}-\d{2})",
        pr.SCOREBOARD.read_text(encoding="utf-8"),
    )
    assert match, "el tablero debe declarar su fecha de actualización"
    today = dt.date.fromisoformat(match.group(1))
    result = pr.review(today, {"scores": {}})
    assert result["verdict"] == "CUMPLE", result["violations"]
    assert result["roadmap"]["themes"] == 26
    assert result["roadmap"]["detailed"] == 26
    assert len(result["scores"]) == 20


def test_score_increase_without_recent_evidence_is_a_violation():
    pr = _load()
    import datetime as dt

    today = dt.date(2026, 12, 20)
    scores = [{"n": 14, "name": "SWE", "score": 45, "evidence": "medición 2026-01-01",
               "reason": "", "next": ""}]
    deltas = [{"n": 14, "name": "SWE", "before": 30, "after": 45, "delta": 15,
               "evidence": "medición 2026-01-01"}]
    violations, _ = pr.audit_deltas(deltas, scores, [], today)
    assert violations and "14" in violations[0]


def test_score_increase_with_recent_evidence_is_accepted():
    pr = _load()
    import datetime as dt

    today = dt.date(2026, 12, 20)
    scores = [{"n": 13, "name": "Especialización", "score": 60,
               "evidence": "medición 2026-12-19", "reason": "", "next": ""}]
    deltas = [{"n": 13, "name": "Especialización", "before": 50, "after": 60, "delta": 10,
               "evidence": "medición 2026-12-19"}]
    violations, warnings = pr.audit_deltas(deltas, scores, [], today)
    assert violations == [] and warnings == []


def test_score_decrease_is_reported_as_warning():
    pr = _load()
    import datetime as dt

    today = dt.date(2026, 12, 20)
    scores = [{"n": 13, "name": "Especialización", "score": 60,
               "evidence": "medición 2026-12-19", "reason": "", "next": ""}]
    deltas = [{"n": 13, "name": "Especialización", "before": 90, "after": 60, "delta": -30,
               "evidence": "medición 2026-12-19"}]
    violations, warnings = pr.audit_deltas(deltas, scores, [], today)
    assert violations == [] and warnings and "13" in warnings[0]


def test_roadmap_counts_are_parsed_and_coherent():
    pr = _load()
    status = pr.parse_status_table()
    assert len(status["themes"]) == 26
    assert status["counts"] == status["declared"]
    detailed = pr.parse_detailed_table()
    assert len(detailed) == 26
    assert all(0 <= theme["grade"] <= 100 for theme in detailed.values())


def test_has_recent_evidence_detects_dates_and_avances():
    pr = _load()
    import datetime as dt

    today = dt.date(2026, 12, 20)
    row = {"n": 13, "name": "Especialización", "evidence": "medición 2026-12-19"}
    assert pr.has_recent_evidence(row, [], today) is True
    old = {"n": 14, "name": "SWE", "evidence": "medición 2026-01-01"}
    assert pr.has_recent_evidence(old, [], today) is False

def test_every_category_has_traceable_roadmap_area():
    pr = _load()
    coverage = pr.coverage_report()
    assert coverage["missing"] == [], coverage["missing"]
    assert len(coverage["covered"]) == 20


def test_coverage_folds_accents():
    pr = _load()
    assert pr._fold("Planificación") == "planificacion"


def test_score_stats_are_computed():
    pr = _load()
    import datetime as dt

    result = pr.review(dt.date(2026, 12, 20), {"scores": {}})
    stats = result["score_stats"]
    assert 0 <= stats["min"] <= stats["mean"] <= stats["max"] <= 100
    assert stats["below_80"] == [n for n in range(1, 21) if result["scores"][str(n)] < 80]


def test_service_without_registry_reports_missing_kpis(tmp_path):
    """Regla 32: sin registry.jsonl/kpis.json se declara, no se inventan KPIs."""
    pr = _load()
    service = tmp_path / "service"
    service.mkdir()
    kpis, warnings = pr.service_kpis(service)
    assert kpis == {}
    assert any("registry.jsonl" in warning for warning in warnings)
    # kpis.json sin registry: tampoco se confía en él (Regla 24).
    (service / "kpis.json").write_text('{"cycles": 9}', encoding="utf-8")
    kpis, warnings = pr.service_kpis(service)
    assert kpis == {}
    assert any("no registry.jsonl" in warning for warning in warnings)


def test_kpis_are_recomputed_from_registry(tmp_path):
    """Regla 32: con registry.jsonl los KPIs se recalculan aunque falte kpis.json."""
    pr = _load()
    import json as _json

    service = tmp_path / "service"
    service.mkdir()
    from datetime import datetime, timezone

    stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S+00:00")
    rows = [
        {"type": "cycle", "cycle": 31, "accepted": True, "at": stamp},
        # fila sin "cycle": el snapshot no debe reventar (Regla 15)
        {"type": "cycle", "accepted": True, "at": stamp},
        {"type": "cycle", "cycle": 32, "accepted": False, "at": stamp},
        {"type": "error", "at": stamp},
    ]
    (service / "registry.jsonl").write_text(
        "\n".join(_json.dumps(row) for row in rows) + "\n", encoding="utf-8"
    )
    kpis, _warnings = pr.service_kpis(service)
    assert kpis["cycles"] == 3
    assert kpis["accepted"] == 2
    assert kpis["rejected"] == 1
    assert kpis["errors"] == 1
    assert kpis["errors_24h"] == 1
    assert kpis["last_accepted_cycle"] == 31
