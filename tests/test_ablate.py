"""Tests del runner de ablaciones (Fase 6).

Comprueban que el McNemar pareado y el parseo de variantes son correctos, y que
el árbol congelado se calcula de forma estable. Un runner que no puede fallar no
serviría (Regla 15).
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "ablate.py"


def load():
    import sys

    spec = importlib.util.spec_from_file_location("ablate", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    # dataclasses necesita el módulo en sys.modules durante la ejecución.
    sys.modules["ablate"] = mod
    spec.loader.exec_module(mod)
    return mod


ablate = load()


class TestParseVariant:
    def test_base_variant_has_no_env(self):
        name, env = ablate.parse_variant("base=")
        assert name == "base"
        assert env == {}

    def test_single_env(self):
        name, env = ablate.parse_variant("landlock=LAI_LANDLOCK=1")
        assert name == "landlock"
        assert env == {"LAI_LANDLOCK": "1"}

    def test_multiple_env(self):
        name, env = ablate.parse_variant("x=A=1,B=2")
        assert env == {"A": "1", "B": "2"}

    def test_missing_name_is_an_error(self):
        with pytest.raises(SystemExit):
            ablate.parse_variant("=A=1")

    def test_malformed_pair_is_an_error(self):
        with pytest.raises(SystemExit):
            ablate.parse_variant("x=NOVALUE")


class TestMcNemar:
    def test_identical_results_are_not_significant(self):
        a = {"t1": True, "t2": False}
        assert ablate.mcnemar(a, dict(a))["p_value"] == 1.0

    def test_only_base_succeeds(self):
        a = {"t1": True, "t2": True}
        b = {"t1": False, "t2": False}
        r = ablate.mcnemar(a, b)
        assert r["a_only"] == 2
        assert r["b_only"] == 0
        # 2 discordantes: p = 2*(C(2,0))/2^2 = 0.5
        assert r["p_value"] == pytest.approx(0.5)

    def test_only_variant_succeeds(self):
        a = {"t1": False, "t2": False}
        b = {"t1": True, "t2": True}
        r = ablate.mcnemar(a, b)
        assert r["b_only"] == 2
        assert r["a_only"] == 0

    def test_strong_separation_is_significant(self):
        a = {f"t{i}": False for i in range(10)}
        b = {f"t{i}": True for i in range(10)}
        r = ablate.mcnemar(a, b)
        assert r["b_only"] == 10
        # 2*(C(10,0))/2^10 = 2/1024 ≈ 0.00195
        assert r["p_value"] < 0.01

    def test_no_common_tasks_returns_none(self):
        assert ablate.mcnemar({"a": True}, {"b": True}) is None

    def test_discordant_count(self):
        a = {"t1": True, "t2": False, "t3": True}
        b = {"t1": True, "t2": True, "t3": False}
        r = ablate.mcnemar(a, b)
        assert r["n_discordant"] == 2


class TestFrozenTree:
    def test_frozen_tree_sha_is_stable_and_hex(self):
        first = ablate.frozen_tree_sha()
        second = ablate.frozen_tree_sha()
        assert first == second, "el hash del árbol congelado debe ser estable"
        assert len(first) == 64
        int(first, 16)  # es hex

    def test_head_commit_looks_like_a_sha(self):
        commit = ablate.head_commit()
        assert len(commit) == 40
        int(commit, 16)

class TestVerifyPathIsAbsolute:
    """Regresión: `verify.sh` se ejecutaba con cwd = directorio temporal, así que
    una ruta relativa de tarea no existía y TODA verificación fallaba en falso
    (0/5 falsos en la corrida del 2026-12-07)."""

    def test_relative_task_path_still_verifies(self, tmp_path, monkeypatch):
        parent = tmp_path / "tasks"
        task = parent / "t1"
        task.mkdir(parents=True)
        (task / "task.txt").write_text("haz algo", encoding="utf-8")
        # verify.sh comprueba que el "agente" creó marker.txt en el workdir.
        (task / "verify.sh").write_text(
            "#!/bin/bash\nset -e\ntest -f marker.txt\n", encoding="utf-8"
        )

        if sys.platform == "win32":
            stub = tmp_path / "stub-lai.cmd"
            stub.write_text(
                "@echo off\r\necho x> marker.txt\r\n"
                "echo prompt 1 tokens, completion 1 tokens\r\n",
                encoding="utf-8",
            )
        else:
            stub = tmp_path / "stub-lai"
            stub.write_text(
                "#!/bin/bash\nprintf 'x' > marker.txt\n"
                "echo 'prompt 1 tokens, completion 1 tokens'\n",
                encoding="utf-8",
            )
            stub.chmod(0o755)
        monkeypatch.setattr(ablate, "LAI_BIN", stub)

        # Proceso con cwd distinto de la raíz: la tarea se pasa como ruta relativa,
        # exactamente como la usa el Makefile (`scripts/tasks_compare/...`).
        monkeypatch.chdir(tmp_path)
        ok, _dur, inp, _outp, note = ablate.run_task(
            Path("tasks/t1"), {}, "fake-model", timeout=30
        )
        assert ok, f"la verificación debió pasar; nota: {note}"
        assert inp == 1

class TestIncrementalPersistence:
    def test_roundtrip(self, tmp_path):
        path = tmp_path / "abl.json"
        meta = {"commit": "x", "tree_sha": "y", "binary_sha": "z", "model": "m", "variants": {}}
        out = [ablate.TaskOutcome("base", "t1", True, 1.0, 10, 2, "")]
        ablate.write_json_atomic(path, meta, out)
        assert ablate.load_existing_outcomes(path) == out
        assert not path.with_suffix(".json.tmp").exists()

    def test_corrupt_file_starts_from_scratch(self, tmp_path, capsys):
        path = tmp_path / "abl.json"
        path.write_text("nope{", encoding="utf-8")
        assert ablate.load_existing_outcomes(path) == []
        assert "no se pudo leer" in capsys.readouterr().err

    def test_missing_file_is_empty(self, tmp_path):
        assert ablate.load_existing_outcomes(tmp_path / "nope.json") == []

    def test_resume_skips_measured_pairs(self, tmp_path, monkeypatch, capsys):
        tasks = tmp_path / "tasks" / "t1"
        tasks.mkdir(parents=True)
        (tasks / "task.txt").write_text("haz algo", encoding="utf-8")
        (tasks / "verify.sh").write_text("#!/bin/bash\nset -e\ntest -f marker.txt\n", encoding="utf-8")

        sentinel = tmp_path / "ran"
        stub = tmp_path / "stub-lai"
        stub.write_text(
            f"#!/bin/bash\ntouch {sentinel}\nprintf 'x' > marker.txt\n"
            "echo 'prompt 1 tokens, completion 1 tokens'\n",
            encoding="utf-8",
        )
        stub.chmod(0o755)
        monkeypatch.setattr(ablate, "LAI_BIN", stub)
        monkeypatch.setattr(ablate, "frozen_tree_sha", lambda: "a" * 64)
        monkeypatch.setattr(ablate, "head_commit", lambda: "b" * 40)
        monkeypatch.setattr(
            ablate.subprocess,
            "run",
            _fake_git_run(ablate.subprocess.run),
        )

        json_path = tmp_path / "abl.json"
        ablate.write_json_atomic(
            json_path, {"variants": {}}, [ablate.TaskOutcome("base", "t1", True, 1.0, 1, 1, "")]
        )
        rc = ablate.main(
            ["--tasks", str(tmp_path / "tasks"), "--variant", "base=", "--json", str(json_path)]
        )
        assert rc == 0
        assert "ya medido" in capsys.readouterr().out
        assert not sentinel.exists(), "no debió reejecutar una corrida ya medida"


def _fake_git_run(real_run):
    """`git status --porcelain` debe devolver limpio aunque el árbol real no lo esté."""

    def run(cmd, *a, **kw):
        if isinstance(cmd, list) and cmd[:3] == ["git", "status", "--porcelain"]:
            class R:
                stdout = ""
                returncode = 0

            return R()
        return real_run(cmd, *a, **kw)

    return run

class TestEstimateRunIdResolution:
    """Regresión: `estimate.py --run-id` fallaba porque el run_id del registro
    (Regla 13) no coincide con el directorio de evaluación (<timestamp>-<modelo>).
    Debe resolverse por `source_report` del registro."""

    def test_resolves_via_source_report(self, tmp_path, monkeypatch):
        import json

        script = Path(__file__).resolve().parent.parent / "swebench" / "estimate.py"
        import importlib.util
        import sys

        spec = importlib.util.spec_from_file_location("estimate_mod", script)
        mod = importlib.util.module_from_spec(spec)
        sys.modules["estimate_mod"] = mod
        spec.loader.exec_module(mod)

        # Estructura real: <raíz>/swebench/data/evaluation/<run>/report.json
        report_dir = tmp_path / "swebench" / "data" / "evaluation" / "20261207-000000-model"
        report_dir.mkdir(parents=True)
        report = report_dir / "report.json"
        report.write_text(json.dumps({"run": {"model": "m"}}), encoding="utf-8")

        registry = tmp_path / "registry.jsonl"
        registry.write_text(
            json.dumps({"run_id": "rid-1", "source_report": "swebench/data/evaluation/20261207-000000-model/report.json"})
            + "\n",
            encoding="utf-8",
        )

        monkeypatch.setattr(mod, "HERE", tmp_path / "swebench")
        monkeypatch.setattr(mod, "EVALUATION", tmp_path / "swebench" / "data" / "evaluation")
        monkeypatch.setattr(mod, "REGISTRY", registry)

        resolved = mod._report_from_registry("rid-1")
        assert resolved is not None and resolved.exists()
        assert mod._report_from_registry("no-existe") is None


class TestIncompleteTokenTotals:
    """Regresión: el informe sumaba solo las corridas con tokens y lo presentaba
    como total. Con 4/5 sin datos, «42226» parecía un total real (era 1 corrida)."""

    def test_partial_token_data_is_marked_incomplete(self):
        meta = {"commit": "c", "tree_sha": "t", "binary_sha": "b", "model": "m", "variants": {}}
        outs = [
            ablate.TaskOutcome("v", "t1", True, 10.0, 100, 5, ""),
            ablate.TaskOutcome("v", "t2", True, 10.0, None, None, ""),
        ]
        md = ablate.render(outs, meta)
        assert "incompleto: 1/2" in md, md

    def test_complete_data_shows_the_total(self):
        meta = {"commit": "c", "tree_sha": "t", "binary_sha": "b", "model": "m", "variants": {}}
        outs = [
            ablate.TaskOutcome("v", "t1", True, 10.0, 100, 5, ""),
            ablate.TaskOutcome("v", "t2", True, 10.0, 200, 5, ""),
        ]
        md = ablate.render(outs, meta)
        assert "300" in md and "incompleto" not in md, md
