"""Tests del arnés de comparación (Oleada 4.4).

Cubren dos defectos reales encontrados el 2026-12-07:

1. `verify.sh` se lanzaba con `cwd` en el directorio temporal y con una ruta
   relativa de tarea: no existía y TODA verificación fallaba en falso (el
   informe publicó 0/5 para ambos agentes sin que fuera un resultado real).
2. Los resultados solo se escribían al final: un corte a mitad perdía todo el
   progreso. Ahora se escribe tras cada corrida y se puede reanudar.

Un test que no puede fallar no sirve (Regla 15): cada caso se comprobó contra el
código defectuoso antes de dar el arreglo por bueno.
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parent.parent / "scripts" / "compare_agents.py"


def load():
    spec = importlib.util.spec_from_file_location("compare_agents", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["compare_agents"] = mod
    spec.loader.exec_module(mod)
    return mod


compare_agents = load()


def make_task(root: Path, name: str = "t1") -> Path:
    task = root / name
    task.mkdir(parents=True)
    (task / "task.txt").write_text("crea marker.txt", encoding="utf-8")
    (task / "verify.sh").write_text(
        "#!/bin/bash\nset -e\ntest -f marker.txt\necho ok\n", encoding="utf-8"
    )
    return task


def make_agent_stub(tmp_path: Path, name: str = "stub-lai", touch: Path | None = None) -> Path:
    """Stub ejecutable de agente, portable en POSIX y Windows (.cmd)."""
    if sys.platform == "win32":
        path = tmp_path / f"{name}.cmd"
        lines = ["@echo off"]
        if touch is not None:
            lines.append(f'type nul > "{touch}"')
        lines.extend(["echo x> marker.txt", "echo prompt 1 tokens, completion 1 tokens"])
        path.write_text("\r\n".join(lines) + "\r\n", encoding="utf-8")
        return path
    path = tmp_path / name
    body = "#!/bin/bash\n"
    if touch is not None:
        body += f"touch {touch}\n"
    body += "printf 'x' > marker.txt\necho 'prompt 1 tokens, completion 1 tokens'\n"
    path.write_text(body, encoding="utf-8")
    path.chmod(0o755)
    return path


class TestVerifyPathIsAbsolute:
    def test_relative_task_path_still_verifies(self, tmp_path, monkeypatch):
        make_task(tmp_path / "tasks")
        workdir = tmp_path / "work"
        workdir.mkdir()
        (workdir / "marker.txt").write_text("x", encoding="utf-8")

        monkeypatch.chdir(tmp_path)
        ok, detail = compare_agents.verify(Path("tasks/t1"), workdir)
        assert ok, f"la verificación debió pasar; detalle: {detail}"

    def test_verify_fails_when_the_task_did_nothing(self, tmp_path):
        task = make_task(tmp_path / "tasks")
        workdir = tmp_path / "work"
        workdir.mkdir()
        ok, _detail = compare_agents.verify(task, workdir)
        assert not ok, "sin marker.txt la verificación debe fallar"


class TestIncrementalPersistence:
    def test_write_and_load_roundtrip(self, tmp_path):
        path = tmp_path / "out.json"
        result = compare_agents.RunResult(
            task="t1",
            agent="lai",
            success=True,
            duration_s=1.5,
            input_tokens=10,
            output_tokens=2,
            files_changed=1,
            exit_code=0,
            note="",
            changed=["marker.txt"],
        )
        compare_agents.write_json_atomic(path, [result])
        loaded = compare_agents.load_existing(path)
        assert len(loaded) == 1
        assert loaded[0] == result

    def test_write_is_atomic_and_leaves_no_tmp(self, tmp_path):
        path = tmp_path / "out.json"
        compare_agents.write_json_atomic(path, [])
        assert path.exists()
        assert not path.with_suffix(".json.tmp").exists()

    def test_corrupt_json_starts_from_scratch(self, tmp_path, capsys):
        path = tmp_path / "out.json"
        path.write_text("{no es json", encoding="utf-8")
        assert compare_agents.load_existing(path) == []
        assert "no se pudo leer" in capsys.readouterr().err

    def test_missing_json_is_empty(self, tmp_path):
        assert compare_agents.load_existing(tmp_path / "nope.json") == []


class TestResume:
    def test_measured_pairs_are_skipped(self, tmp_path, monkeypatch, capsys):
        tasks_root = tmp_path / "tasks"
        make_task(tasks_root)
        json_path = tmp_path / "out.json"

        # Si el stub se ejecutara, escribiría un archivo centinela.
        sentinel = tmp_path / "ran"
        stub = make_agent_stub(tmp_path, touch=sentinel)
        monkeypatch.setattr(compare_agents, "LAI_BIN", stub)

        already = compare_agents.RunResult(
            task="t1",
            agent="lai",
            success=True,
            duration_s=1.0,
            input_tokens=1,
            output_tokens=1,
            files_changed=1,
            exit_code=0,
        )
        compare_agents.write_json_atomic(json_path, [already])

        rc = compare_agents.main(
            [
                "--tasks",
                str(tasks_root),
                "--only",
                "lai",
                "--json",
                str(json_path),
                "--out",
                str(tmp_path / "report.md"),
            ]
        )
        out = capsys.readouterr().out
        assert rc == 0
        assert "ya medido" in out
        assert not sentinel.exists(), "no debió reejecutar una corrida ya medida"
        assert json.loads(json_path.read_text(encoding="utf-8"))[0]["task"] == "t1"

    def test_force_reruns_measured_pairs(self, tmp_path, monkeypatch):
        tasks_root = tmp_path / "tasks"
        make_task(tasks_root)
        json_path = tmp_path / "out.json"

        sentinel = tmp_path / "ran"
        stub = make_agent_stub(tmp_path, touch=sentinel)
        monkeypatch.setattr(compare_agents, "LAI_BIN", stub)

        already = compare_agents.RunResult(
            task="t1",
            agent="lai",
            success=False,
            duration_s=1.0,
            input_tokens=None,
            output_tokens=None,
            files_changed=0,
            exit_code=1,
        )
        compare_agents.write_json_atomic(json_path, [already])

        rc = compare_agents.main(
            [
                "--tasks",
                str(tasks_root),
                "--only",
                "lai",
                "--json",
                str(json_path),
                "--force",
            ]
        )
        assert rc == 0
        assert sentinel.exists(), "--force debe reejecutar la corrida"
        rows = json.loads(json_path.read_text(encoding="utf-8"))
        assert len(rows) == 1
        assert rows[0]["success"] is True


class TestOpencodeUsesTheWorkdir:
    """Regresión grave (2026-12-07): `opencode` resuelve el directorio de trabajo
    desde `$PWD` del entorno, no desde `getcwd()`. El script pasaba `cwd=workdir`
    pero heredaba `PWD=/home/kubuntu/lai`, así que el agente editaba el repo REAL
    (reescribió `merge_intervals.py` dos veces durante una "comparación")."""

    def test_pwd_env_points_at_the_workdir(self, tmp_path, monkeypatch):
        task = make_task(tmp_path / "tasks")
        workdir = tmp_path / "work"
        workdir.mkdir()

        seen = tmp_path / "seen_pwd"
        stub = tmp_path / "opencode"
        # El stub debe ser Python: `bash` RECALCULA $PWD desde getcwd al
        # arrancar y enmascararía el bug (un test con bash pasaba también sin
        # el arreglo, o sea que no probaba nada).
        stub.write_text(
            f'#!{sys.executable}\n'
            "import os, sys\n"
            f"open({str(seen)!r}, 'w').write(os.environ.get('PWD', ''))\n"
            'print(\'{"input":1,"output":1}\')\n',
            encoding="utf-8",
        )
        stub.chmod(0o755)
        monkeypatch.setenv("PWD", "/home/kubuntu/lai")

        real_run = compare_agents.subprocess.run

        def run(cmd, *a, **kw):
            if cmd and cmd[0] == "opencode":
                prefix = [sys.executable, str(stub)] if sys.platform == "win32" else [str(stub)]
                cmd = [*prefix, *cmd[1:]]
            return real_run(cmd, *a, **kw)

        monkeypatch.setattr(compare_agents.subprocess, "run", run)

        compare_agents.run_opencode(task, workdir, "fake-model", 30)
        assert seen.read_text(encoding="utf-8") == str(workdir), (
            "opencode recibió un $PWD distinto del workdir y escribiría en el repo real"
        )


class TestRepoGuard:
    """Si un agente modifica el repo real durante una corrida, hay que abortar."""

    def test_aborts_when_repo_changes(self, tmp_path, monkeypatch):
        tasks_root = tmp_path / "tasks"
        make_task(tasks_root)
        stub = make_agent_stub(tmp_path)
        monkeypatch.setattr(compare_agents, "LAI_BIN", stub)

        snapshots = iter(["limpio", "MODIFICADO"])
        monkeypatch.setattr(compare_agents, "repo_snapshot", lambda: next(snapshots))

        rc = compare_agents.main(
            ["--tasks", str(tasks_root), "--only", "lai", "--json", str(tmp_path / "o.json")]
        )
        assert rc == 3, "debe abortar cuando el repo real cambia durante la corrida"

    def test_allow_repo_changes_continues(self, tmp_path, monkeypatch):
        """Trabajo concurrente del desarrollador no debe matar la corrida."""
        tasks_root = tmp_path / "tasks"
        make_task(tasks_root)
        stub = make_agent_stub(tmp_path)
        monkeypatch.setattr(compare_agents, "LAI_BIN", stub)

        snapshots = iter(["limpio", "MODIFICADO"])
        monkeypatch.setattr(compare_agents, "repo_snapshot", lambda: next(snapshots))

        rc = compare_agents.main(
            [
                "--tasks",
                str(tasks_root),
                "--only",
                "lai",
                "--json",
                str(tmp_path / "o.json"),
                "--allow-repo-changes",
            ]
        )
        assert rc == 0
