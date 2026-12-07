"""Tests del runner de ablaciones (Fase 6).

Comprueban que el McNemar pareado y el parseo de variantes son correctos, y que
el árbol congelado se calcula de forma estable. Un runner que no puede fallar no
serviría (Regla 15).
"""

from __future__ import annotations

import importlib.util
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

        stub = tmp_path / "stub-lai"
        stub.write_text(
            "#!/bin/bash\nprintf 'x' > marker.txt\necho 'prompt 1 tokens, completion 1 tokens'\n",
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
