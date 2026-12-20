"""Tests del desbloqueador anti-excusas y de minería (Reglas 15, 31)."""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "unblocker.py"


def _load():
    spec = importlib.util.spec_from_file_location("unblocker", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_diagnose_oom_and_gpu():
    u = _load()
    oom = u.diagnose("CUDA out of memory")
    assert oom.action == "retry_qlora" and oom.can_retry
    assert len(oom.alternatives) >= 2
    cpu = u.diagnose("no usable GPU found")
    assert cpu.code == "no_gpu"
    assert any("CPU" in item for item in cpu.alternatives)


def test_excuse_without_evidence_is_rejected():
    u = _load()
    result = u.challenge("no se puede entrenar el 3B", [])
    assert result["verdict"] == "excusa_rechazada"
    assert "knowledge_plan" in result
    assert len(result["knowledge_plan"]["steps"]) >= 4


def test_retries_alone_are_not_enough():
    u = _load()
    result = u.challenge(
        "no se puede mejorar el modelo", ["reintenté lo mismo", "esperé más"]
    )
    assert result["verdict"] == "excusa_rechazada"
    assert "innovación" in result["message"] or "conocimiento" in result["message"]


def test_knowledge_mining_attempt_allows_escalation():
    u = _load()
    result = u.challenge(
        "no se puede mejorar el modelo",
        [
            "reintenté con otra semilla y falló igual",
            "minería: revisé lecciones y mediciones previas, formulé la hipótesis H y "
            "pre-registré una variante nueva; el resultado fue negativo pero medido",
        ],
    )
    assert result["verdict"] == "escalada_valida"
    assert result["quality_attempts"]


def test_non_excuse_claim_is_not_punished():
    u = _load()
    result = u.challenge("el servicio tarda 12 minutos por ciclo", ["medido con 3 ciclos"])
    assert result["verdict"] == "no_es_excusa"


def test_kpi_snapshot_reads_registry(tmp_path):
    u = _load()
    (tmp_path / "registry.jsonl").write_text(
        json.dumps({"cycle": 1, "accepted": True}) + "\n"
        + json.dumps({"cycle": 2, "accepted": False}) + "\n"
        + json.dumps({"type": "error", "cycle": 3, "error": "x"}) + "\n",
        encoding="utf-8",
    )
    (tmp_path / "dataset.jsonl").write_text("{}\n{}\n{}\n", encoding="utf-8")
    kpis = u.kpi_snapshot(tmp_path)
    assert kpis["cycles"] == 2
    assert kpis["accepted"] == 1 and kpis["rejected"] == 1
    assert kpis["acceptance_rate"] == 0.5
    assert kpis["dataset_rows"] == 3
    assert kpis["errors_24h"] == 0
    assert kpis["errors"] == 1

def test_kpis_include_research_state(tmp_path):
    u = _load()
    (tmp_path / "knowledge_preregistry").mkdir()
    (tmp_path / "knowledge_preregistry" / "h1.md").write_text("x", encoding="utf-8")
    (tmp_path / "knowledge.jsonl").write_text(
        json.dumps({"hypothesis_id": "h1", "outcome": "a_favor"}) + "\n", encoding="utf-8"
    )
    kpis = u.kpi_snapshot(tmp_path)
    assert kpis["preregistries"] == 1
    assert kpis["knowledge_entries"] == 1
    assert isinstance(kpis["pending_hypotheses"], int)
