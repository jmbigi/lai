"""Tests de `swebench/registry.py` (Regla 13).

Offline: usan informes sintéticos y un registro temporal. Comprueban que el
registro es inmutable por `run_id`, que lo desconocido queda en `null` y que la
tabla y el progreso se generan a partir de los datos guardados.
"""

import json
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

import registry  # noqa: E402


def make_report(
    model="qwen3-8b", resolved=2, attempted=10, scored=8, network="none", timeout_s=1800
):
    rows = []
    for index in range(attempted):
        repo = ("django", "sympy", "astropy")[index % 3]
        rows.append(
            {
                "instance_id": f"{repo}__{repo}-{index}",
                "model": model,
                "resolved": index < resolved,
                "scored": index < scored,
                "status": "evaluated" if index < scored else "empty_patch",
            }
        )
    return {
        "run": {
            "run_id": "run",
            "model": model,
            "network": network,
            "timeout_s": timeout_s,
            "started_at": "2026-11-28T10:00:00+00:00",
            "finished_at": "2026-11-28T11:00:00+00:00",
        },
        "summary": {
            "instances": attempted,
            "scored": scored,
            "resolved": resolved,
            "empty_patch": attempted - scored,
            "infra_errors": 0,
        },
        "instances": rows,
    }


@pytest.fixture()
def temp_registry(tmp_path, monkeypatch):
    """Redirige el registro a un directorio temporal."""
    monkeypatch.setattr(registry, "DATA_DIR", tmp_path)
    monkeypatch.setattr(registry, "REGISTRY", tmp_path / "registry.jsonl")
    monkeypatch.setattr(registry, "ARCHIVE", tmp_path / "archive")
    return tmp_path


def write_report(tmp_path: Path, name: str, report: dict) -> Path:
    path = tmp_path / name / "report.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(report), encoding="utf-8")
    return path


class TestRegister:
    def test_registers_a_run(self, temp_registry, tmp_path):
        report = write_report(tmp_path, "run-a", make_report())
        entry = registry.register("run-a", report_path=str(report))

        assert entry["run_id"] == "run-a"
        assert entry["model"] == "qwen3-8b"
        assert entry["attempted"] == 10
        assert entry["resolved"] == 2
        assert entry["end_to_end_rate"] == pytest.approx(0.2)
        assert entry["preliminary"] is True
        assert entry["schema"] == 1
        # network y timeout salen del propio informe.
        assert entry["config"]["network"] == "none"
        assert entry["config"]["timeout_s"] == 1800

    def test_unknown_config_is_null_not_zero(self, temp_registry, tmp_path):
        report = write_report(tmp_path, "run-a", make_report())
        entry = registry.register("run-a", report_path=str(report), config={})
        assert entry["config"]["context_window"] is None
        assert entry["config"]["ngl"] is None
        assert entry["config"]["hardware"] is None

    def test_supplied_config_is_preserved(self, temp_registry, tmp_path):
        report = write_report(tmp_path, "run-a", make_report())
        entry = registry.register(
            "run-a",
            report_path=str(report),
            config={"context_window": 16384, "ngl": "99", "quantization": "Q4_K_M"},
        )
        assert entry["config"]["context_window"] == 16384
        assert entry["config"]["ngl"] == "99"
        assert entry["config"]["quantization"] == "Q4_K_M"

    def test_run_id_is_unique_without_force(self, temp_registry, tmp_path):
        report = write_report(tmp_path, "run-a", make_report())
        registry.register("run-a", report_path=str(report))
        with pytest.raises(SystemExit):
            registry.register("run-a", report_path=str(report))

    def test_force_replaces_and_keeps_a_backup(self, temp_registry, tmp_path):
        first = write_report(tmp_path, "run-a", make_report(resolved=2))
        second = write_report(tmp_path, "run-b", make_report(resolved=5))
        registry.register("run-a", report_path=str(first))
        entry = registry.register("run-a", report_path=str(second), force=True)

        assert entry["resolved"] == 5
        assert len(registry.load_entries()) == 1
        backups = list((temp_registry / "archive").glob("registry-*.jsonl"))
        assert backups, "debe quedar copia del registro anterior"
        archived = json.loads(backups[0].read_text().splitlines()[0])
        assert archived["resolved"] == 2

    def test_entries_are_sorted_by_start(self, temp_registry, tmp_path):
        a = write_report(tmp_path, "a", make_report())
        b = write_report(tmp_path, "b", make_report())
        registry.register("z-run", report_path=str(b))
        registry.register("a-run", report_path=str(a))
        ids = [e["run_id"] for e in registry.load_entries()]
        # Mismo started_at: el desempate es por run_id.
        assert ids == sorted(ids)


class TestRendering:
    def test_empty_registry_message(self):
        text = registry.render_table([])
        assert "Aún no hay corridas" in text

    def test_table_has_one_row_per_entry(self, temp_registry, tmp_path):
        registry.register("run-a", report_path=str(write_report(tmp_path, "a", make_report())))
        registry.register(
            "run-b", report_path=str(write_report(tmp_path, "b", make_report(resolved=5)))
        )
        table = registry.render_table(registry.load_entries())
        assert table.count("\n| 2026-11-28") == 2
        assert "⚠ preliminar" in table

    def test_table_marks_reportable_at_thirty(self, temp_registry, tmp_path):
        report = make_report(resolved=6, attempted=30, scored=30)
        registry.register("big", report_path=str(write_report(tmp_path, "big", report)))
        table = registry.render_table(registry.load_entries())
        assert "✔ reportable" in table

    def test_progress_shows_deltas(self, temp_registry, tmp_path):
        registry.register(
            "run-a", report_path=str(write_report(tmp_path, "a", make_report(resolved=2)))
        )
        registry.register(
            "run-b", report_path=str(write_report(tmp_path, "b", make_report(resolved=5)))
        )
        text = registry.render_progress(registry.load_entries(), "qwen3-8b")
        assert "+30.0 pp" in text
        assert "run-a" in text and "run-b" in text

    def test_progress_unknown_model_lists_known(self, temp_registry, tmp_path):
        registry.register("run-a", report_path=str(write_report(tmp_path, "a", make_report())))
        text = registry.render_progress(registry.load_entries(), "otro")
        assert "No hay corridas" in text
        assert "qwen3-8b" in text

    def test_document_includes_table_and_rules(self, temp_registry, tmp_path):
        registry.register("run-a", report_path=str(write_report(tmp_path, "a", make_report())))
        doc = registry.render_markdown_document(registry.load_entries())
        assert "# Registro SWE de modelos locales" in doc
        assert "## Tabla histórica" in doc
        assert "## Reglas del registro" in doc
        assert "no editar a mano" in doc.lower()


class TestCli:
    def test_register_then_table(self, temp_registry, tmp_path, capsys):
        report = write_report(tmp_path, "a", make_report())
        assert (
            registry.main(["--register", "run-a", "--report", str(report), "--context", "16384"])
            == 0
        )
        capsys.readouterr()
        assert registry.main(["--table"]) == 0
        out = capsys.readouterr().out
        assert "run-a" not in out  # la tabla no muestra run_id, sí modelo y tasa
        assert "20.0 %" in out

    def test_json_output(self, temp_registry, tmp_path, capsys):
        report = write_report(tmp_path, "a", make_report())
        registry.main(["--register", "run-a", "--report", str(report)])
        capsys.readouterr()
        assert registry.main(["--json"]) == 0
        payload = json.loads(capsys.readouterr().out)
        assert payload[0]["run_id"] == "run-a"


class TestEmptyReasons:
    def test_aggregates_reasons_from_meta(self, temp_registry):
        preds = temp_registry / "predictions"
        preds.mkdir(parents=True, exist_ok=True)
        meta = {
            "a": {"status": "no_patch", "empty_reason": "tool_repeat_identical"},
            "b": {"status": "no_patch", "empty_reason": "tool_repeat_identical"},
            "c": {"status": "no_patch", "empty_reason": "finished_without_edit"},
            "d": {"status": "patched"},
        }
        (preds / "qwen3-8b.meta.json").write_text(json.dumps(meta), encoding="utf-8")

        counts = registry.aggregate_empty_reasons("qwen3-8b")
        assert counts == {"tool_repeat_identical": 2, "finished_without_edit": 1}

    def test_returns_none_without_meta(self, temp_registry):
        assert registry.aggregate_empty_reasons("no-existe") is None

    def test_returns_none_without_classified_reasons(self, temp_registry):
        preds = temp_registry / "predictions"
        preds.mkdir(parents=True, exist_ok=True)
        (preds / "m.meta.json").write_text(
            json.dumps({"a": {"status": "patched"}}), encoding="utf-8"
        )
        assert registry.aggregate_empty_reasons("m") is None

    def test_returns_none_for_missing_model(self, temp_registry):
        assert registry.aggregate_empty_reasons(None) is None

    def test_entry_includes_reasons(self, temp_registry, tmp_path):
        preds = temp_registry / "predictions"
        preds.mkdir(parents=True, exist_ok=True)
        (preds / "qwen3-8b.meta.json").write_text(
            json.dumps({"a": {"empty_reason": "loop_stopped"}}), encoding="utf-8"
        )
        report = write_report(tmp_path, "run-a", make_report())
        entry = registry.register("run-a", report_path=str(report))
        assert entry["empty_reasons"] == {"loop_stopped": 1}

    def test_document_has_reason_table(self, temp_registry, tmp_path):
        preds = temp_registry / "predictions"
        preds.mkdir(parents=True, exist_ok=True)
        (preds / "qwen3-8b.meta.json").write_text(
            json.dumps({"a": {"empty_reason": "tool_edit_not_found"}}), encoding="utf-8"
        )
        registry.register("run-a", report_path=str(write_report(tmp_path, "a", make_report())))
        doc = registry.render_markdown_document(registry.load_entries())
        assert "## Motivos de parche vacío" in doc
        assert "`tool_edit_not_found`" in doc
