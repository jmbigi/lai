#!/usr/bin/env python3
"""Tests offline de run_eval.py (no requieren Docker ni Ollama).

La clasificación de resultados y la extracción del diff son funciones puras, así
que se pueden probar sin contenedores. El *preflight* se prueba con `http_json`
y `run` mockeados.

Uso:
    python3 -m unittest swebench/test_run_eval.py -v
"""

from __future__ import annotations

import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

MODULE_PATH = Path(__file__).with_name("run_eval.py")
spec = importlib.util.spec_from_file_location("lai_swebench_run_eval", MODULE_PATH)
assert spec and spec.loader
run_eval = importlib.util.module_from_spec(spec)
spec.loader.exec_module(run_eval)

B = run_eval.DIFF_BEGIN
E = run_eval.DIFF_END


def completed(
    returncode: int = 0, stdout: str = "", stderr: str = ""
) -> subprocess.CompletedProcess:
    return subprocess.CompletedProcess(
        args=["docker"], returncode=returncode, stdout=stdout, stderr=stderr
    )


class ImageNameTests(unittest.TestCase):
    def test_prefers_dataset_image(self):
        row = {
            "instance_id": "sympy__sympy-20590",
            "image": "swebench/sweb.eval.x86_64.sympy_1776_sympy-20590:latest",
        }
        self.assertEqual(run_eval.image_name(row), row["image"])

    def test_fallback_convention(self):
        row = {"instance_id": "django__django-11099"}
        self.assertEqual(
            run_eval.image_name(row),
            "swebench/sweb.eval.x86_64.django_1776_django-11099",
        )


class SlugTests(unittest.TestCase):
    def test_slug_is_filesystem_safe(self):
        self.assertEqual(run_eval.slug("qwen3-coder-opt:latest"), "qwen3-coder-opt_latest")

    def test_slug_strips_leading_dots(self):
        self.assertEqual(run_eval.slug("../etc/passwd"), "etc_passwd")

    def test_slug_never_empty(self):
        self.assertEqual(run_eval.slug("///"), "model")


class BuildTaskTests(unittest.TestCase):
    def test_task_frames_issue_and_forbids_test_edits(self):
        task = run_eval.build_task({"problem_statement": "The parser drops quoted fields."})
        self.assertIn("/testbed", task)
        self.assertIn("The parser drops quoted fields.", task)
        self.assertIn("Do not modify test files", task)
        self.assertIn("start_line", task)

    def test_task_is_stable(self):
        inst = {"problem_statement": "x"}
        self.assertEqual(run_eval.build_task(inst), run_eval.build_task(inst))


class OllamaRootTests(unittest.TestCase):
    def test_strips_v1_suffix(self):
        self.assertEqual(
            run_eval.ollama_root("http://127.0.0.1:11434/v1"), "http://127.0.0.1:11434"
        )

    def test_keeps_custom_path(self):
        self.assertEqual(
            run_eval.ollama_root("http://localhost:8080/ollama/v1"), "http://localhost:8080/ollama"
        )

    def test_without_v1(self):
        self.assertEqual(run_eval.ollama_root("http://localhost:11434"), "http://localhost:11434")


class ContainerBaseUrlTests(unittest.TestCase):
    """La traducción depende de la plataforma y del modo de red.

    Medido el 2026-11-27 en Linux: con --network host el loopback del
    contenedor ES el del host, así que traducir a host.docker.internal rompía
    la conexión con llama.cpp.
    """

    def test_bridge_translates_loopback(self):
        self.assertEqual(
            run_eval.container_base_url("http://127.0.0.1:11434/v1", "bridge"),
            "http://host.docker.internal:11434/v1",
        )

    def test_bridge_translates_localhost_and_ipv6(self):
        for url in ("http://localhost:11434/v1", "http://[::1]:11434/v1"):
            self.assertEqual(
                run_eval.container_base_url(url, "bridge"),
                "http://host.docker.internal:11434/v1",
            )

    def test_non_loopback_is_untouched(self):
        for url in ("http://host.docker.internal:11434/v1", "http://192.168.1.50:11434/v1"):
            self.assertEqual(run_eval.container_base_url(url, "bridge"), url)

    def test_linux_host_network_keeps_loopback(self):
        if not sys.platform.startswith("linux"):
            self.skipTest("solo aplica a Linux")
        self.assertEqual(
            run_eval.container_base_url("http://127.0.0.1:8080/v1", "host"),
            "http://127.0.0.1:8080/v1",
        )

    def test_uses_host_network_only_on_linux(self):
        self.assertEqual(run_eval.uses_host_network("host"), sys.platform.startswith("linux"))
        self.assertFalse(run_eval.uses_host_network("bridge"))

    def test_warning_only_when_translating(self):
        self.assertIsNotNone(
            run_eval.container_base_url_warning("http://127.0.0.1:11434/v1", "bridge")
        )
        self.assertIsNone(
            run_eval.container_base_url_warning("http://host.docker.internal:11434/v1", "bridge")
        )
        if sys.platform.startswith("linux"):
            self.assertIsNone(
                run_eval.container_base_url_warning("http://127.0.0.1:11434/v1", "host")
            )


class BuildTaskProfileTests(unittest.TestCase):
    def _instance(self):
        return {
            "problem_statement": "Fix the thing",
            "FAIL_TO_PASS": ["tests/test_x.py::test_y"],
        }

    def test_bash_profile_does_not_ask_for_edit_tool(self):
        task = run_eval.build_task(self._instance(), "bash")
        self.assertIn("`bash` tool", task)
        self.assertIn("sed -i", task)
        self.assertNotIn("Use `edit` (exact fragment", task)

    def test_full_profile_keeps_edit_instructions(self):
        task = run_eval.build_task(self._instance(), "full")
        self.assertIn("Use `edit` (exact fragment", task)
        self.assertNotIn("sed -i", task)


class ExtractPatchTests(unittest.TestCase):
    def test_extracts_between_markers(self):
        stdout = f"noise\n{B}\ndiff --git a/x b/x\n+hello\n{E}\nmore"
        self.assertEqual(run_eval.extract_patch(stdout), "diff --git a/x b/x\n+hello")

    @unittest.skipIf(
        sys.platform == "win32",
        "harness SWE-bench Linux: el test ejecuta un script POSIX de git via "
        "'bash -lc' (lane contenedor /testbed); en Windows nativo el bash/MSYS y el "
        "cwd del repo no son compatibles (rc=1 verificado 2026-12-29). Correr en "
        "WSL2/Docker/Linux; los tests puros de run_eval sí se ejecutan en Windows.",
    )
    def test_patch_diff_includes_auto_commit_against_base(self):
        # Regresión 2026-12-24: `lai auto` hace git commit tras editar; si el
        # diff se toma contra el HEAD nuevo, el parche guardado queda vacío.
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            git = ["git", "-C", str(repo)]
            subprocess.run(git + ["init", "-q"], check=True)
            subprocess.run(git + ["config", "user.email", "test@example.com"], check=True)
            subprocess.run(git + ["config", "user.name", "Test"], check=True)
            (repo / "app.py").write_text("value = 1\n", encoding="utf-8")
            subprocess.run(git + ["add", "app.py"], check=True)
            subprocess.run(git + ["commit", "-qm", "base"], check=True)
            script = (
                "set -e; "
                + run_eval.base_commit_command()
                + "; printf '\\nvalue = 2\\n' >> app.py; "
                "git add -A; git commit -qm 'lai: auto commit'; "
                + run_eval.patch_diff_command()
            )
            env = {**os.environ, "GIT_CONFIG_NOSYSTEM": "1"}
            proc = subprocess.run(
                ["bash", "-lc", script],
                cwd=repo,
                env=env,
                capture_output=True,
                text=True,
                check=True,
            )
            self.assertIn("diff --git a/app.py b/app.py", proc.stdout)
            self.assertIn("+value = 2", proc.stdout)

    def test_missing_markers_returns_empty(self):
        self.assertEqual(run_eval.extract_patch("just output"), "")

    def test_trailing_empty_context_line_is_preserved(self):
        # Un hunk puede terminar con una línea de contexto vacía (" "). Si se
        # recorta ese espacio, git responde "corrupt patch at line N".
        patch = "diff --git a/x b/x\n@@ -1,2 +1,3 @@\n a\n+b\n "
        stdout = f"{B}\n{patch}\n{E}"
        self.assertEqual(run_eval.extract_patch(stdout), patch)

    def test_empty_patch_returns_empty(self):
        self.assertEqual(run_eval.extract_patch(f"{B}\n\n{E}"), "")

    def test_only_first_block_is_used(self):
        stdout = f"{B}\nfirst\n{E}\n{B}\nsecond\n{E}"
        self.assertEqual(run_eval.extract_patch(stdout), "first")


class StripLaiArtifactsTests(unittest.TestCase):
    def test_removes_lai_state_but_keeps_source(self):
        patch = (
            "diff --git a/.lai/sessions/x.json b/.lai/sessions/x.json\n"
            "new file mode 100644\n+state\n"
            "diff --git a/src/app.py b/src/app.py\n"
            "--- a/src/app.py\n+++ b/src/app.py\n@@ -1 +1 @@\n-old\n+new\n"
        )
        cleaned = run_eval.strip_lai_artifacts(patch)
        self.assertNotIn(".lai", cleaned)
        self.assertIn("src/app.py", cleaned)

    def test_keeps_normal_patch_unchanged(self):
        patch = "diff --git a/src/app.py b/src/app.py\n+new\n"
        self.assertEqual(run_eval.strip_lai_artifacts(patch), patch.strip())

    def test_all_artifacts_becomes_empty(self):
        patch = "diff --git a/.lai/memory.db b/.lai/memory.db\n+state\n"
        self.assertEqual(run_eval.strip_lai_artifacts(patch), "")


class ClassifyResultTests(unittest.TestCase):
    def test_timeout_wins(self):
        status, reason = run_eval.classify_result("", "TIMEOUT after 1800s", 124)
        self.assertEqual(status, "timeout")
        self.assertEqual(reason, "")

    def test_docker_run_failure_without_markers_is_infra(self):
        status, reason = run_eval.classify_result("", "docker: Error response", 125)
        self.assertEqual(status, "infra_error")
        self.assertIn("rc=125", reason)

    def test_glibc_mismatch_is_infra(self):
        stderr = (
            "/usr/local/bin/lai: /lib/x86_64-linux-gnu/libc.so.6: version `GLIBC_2.39' not found"
        )
        status, reason = run_eval.classify_result("", stderr, 127)
        self.assertEqual(status, "infra_error")
        self.assertIn("glibc", reason)

    def test_shared_library_error_is_infra(self):
        stderr = (
            "lai: error while loading shared libraries: libssl.so.3: cannot open shared object file"
        )
        status, reason = run_eval.classify_result("", stderr, 127)
        self.assertEqual(status, "infra_error")

    def test_command_not_found_is_infra(self):
        stdout = f"bash: line 1: lai: command not found\n{B}\n{E}\n"
        status, reason = run_eval.classify_result(stdout, "", 0)
        self.assertEqual(status, "infra_error")
        self.assertIn("no se pudo ejecutar", reason)

    def test_missing_markers_is_infra(self):
        status, reason = run_eval.classify_result("agent ran fine but no markers", "", 0)
        self.assertEqual(status, "infra_error")
        self.assertIn("marcadores", reason)

    def test_empty_patch_is_no_patch(self):
        status, _ = run_eval.classify_result(f"{B}\n{E}\n", "", 0)
        self.assertEqual(status, "no_patch")

    def test_nonzero_agent_rc_with_patch_is_still_patched(self):
        stdout = f"{B}\ndiff --git a/x b/x\n+x\n{E}\n{run_eval.AGENT_RC}=3\n"
        status, _ = run_eval.classify_result(stdout, "", 0)
        self.assertEqual(status, "patched")

    def test_binary_copy_failure_is_infra(self):
        status, reason = run_eval.classify_result("", "", 91)
        self.assertEqual(status, "infra_error")
        self.assertIn("copiar el binario", reason)

    def test_missing_testbed_is_infra(self):
        status, reason = run_eval.classify_result("", "", 90)
        self.assertEqual(status, "infra_error")
        self.assertIn("/testbed", reason)

    def test_rule4_rejection_is_infra_not_no_patch(self):
        stdout = (
            "Error: Regla 4: el endpoint 'http://host.docker.internal:11434/v1' "
            "no es local. lai solo usa modelos locales por defecto.\n"
            f"{B}\n{E}\n{run_eval.AGENT_RC}=0\n"
        )
        status, reason = run_eval.classify_result(stdout, "", 0)
        self.assertEqual(status, "infra_error")
        self.assertIn("Regla 4", reason)


class ReadContextTests(unittest.TestCase):
    """read_context(): nunca inventa un valor por defecto."""

    def test_reads_loaded_model_from_api_ps(self):
        with mock.patch.object(run_eval, "http_json") as fake:
            fake.return_value = {
                "models": [
                    {
                        "name": "qwen2.5-coder:7b",
                        "model": "qwen2.5-coder:7b",
                        "context_length": 32768,
                    }
                ]
            }
            self.assertEqual(
                run_eval.read_context("qwen2.5-coder:7b", "http://127.0.0.1:11434/v1"), 32768
            )

    def test_matches_model_without_tag(self):
        with mock.patch.object(run_eval, "http_json") as fake:
            fake.return_value = {"models": [{"name": "qwen2.5-coder:7b", "context_length": 16384}]}
            self.assertEqual(
                run_eval.read_context("qwen2.5-coder", "http://127.0.0.1:11434/v1"), 16384
            )

    def test_falls_back_to_api_show_num_ctx(self):
        with mock.patch.object(run_eval, "http_json") as fake:
            fake.side_effect = [{"models": []}, {"parameters": "num_ctx 8192\nstop <|im_end|>"}]
            self.assertEqual(run_eval.read_context("m", "http://127.0.0.1:11434/v1"), 8192)

    def test_returns_none_when_unknown(self):
        with mock.patch.object(run_eval, "http_json") as fake:
            fake.side_effect = [{"models": []}, {"parameters": "temperature 0"}]
            self.assertIsNone(run_eval.read_context("m", "http://127.0.0.1:11434/v1"))

    def test_returns_none_when_ollama_unreachable(self):
        with mock.patch.object(run_eval, "http_json") as fake:
            fake.return_value = None
            self.assertIsNone(run_eval.read_context("m", "http://127.0.0.1:11434/v1"))


class PreflightTests(unittest.TestCase):
    def test_ollama_root_url_is_checked(self):
        payload = {"data": [{"id": "qwen3:4b"}]}
        with mock.patch.object(run_eval, "http_json", return_value=payload) as http:
            self.assertTrue(run_eval.preflight_ollama("http://127.0.0.1:11434/v1", "qwen3:4b"))
        self.assertEqual(http.call_args_list[0].args[0], "http://127.0.0.1:11434/v1/models")

    def test_missing_model_fails(self):
        payload = {"data": [{"id": "other:latest"}]}
        with mock.patch.object(run_eval, "http_json", return_value=payload):
            self.assertFalse(run_eval.preflight_ollama("http://127.0.0.1:11434/v1", "qwen3:4b"))

    def test_unreachable_ollama_fails(self):
        with mock.patch.object(run_eval, "http_json", return_value=None):
            self.assertFalse(run_eval.preflight_ollama("http://127.0.0.1:11434/v1", "qwen3:4b"))

    def test_low_context_only_warns(self):
        models = {"data": [{"id": "m"}]}
        ps = {"models": [{"name": "m", "context_length": 4096}]}

        def fake(url, _payload=None, _timeout=5):
            return models if url.endswith("/models") else ps

        with mock.patch.object(run_eval, "http_json", side_effect=fake):
            self.assertTrue(run_eval.preflight_ollama("http://127.0.0.1:11434/v1", "m"))

    def test_preflight_reports_missing_images(self):
        with (
            mock.patch.object(run_eval, "docker_available", return_value=True),
            mock.patch.object(run_eval, "preflight_ollama", return_value=True),
            mock.patch.object(run_eval, "image_present", return_value=False),
        ):
            self.assertFalse(
                run_eval.preflight(
                    [{"instance_id": "a__b-1", "image": "img"}], "http://127.0.0.1:11434/v1", "m"
                )
            )


class PendingSelectionTests(unittest.TestCase):
    """El bucle de main() debe saltar lo ya hecho y respetar --limit."""

    def test_pending_selection_logic(self):
        instances = [{"instance_id": f"i{n}"} for n in range(5)]
        done = {"i0": {}, "i1": {}}
        limit = 2
        pending = []
        for instance in instances:
            if instance["instance_id"] in done:
                continue
            if limit and len(pending) >= limit:
                break
            pending.append(instance)
        self.assertEqual([p["instance_id"] for p in pending], ["i2", "i3"])


if __name__ == "__main__":
    unittest.main()


class TestClassifyEmptyReason(unittest.TestCase):
    """Clasificación del motivo de un parche vacío (Regla 13)."""

    def test_identical_strings(self):
        out = "✗ Error: edit: 'old_string' y 'new_string' son idénticos, así que el archivo"
        assert run_eval.classify_empty_reason(out) == "tool_repeat_identical"

    def test_already_applied(self):
        out = "✗ Error: edit: el archivo YA contiene exactamente ese texto"
        assert run_eval.classify_empty_reason(out) == "tool_already_applied"

    def test_edit_not_found(self):
        out = "✗ Error: edit: el texto no aparece en 'a.py', ni siquiera ignorando"
        assert run_eval.classify_empty_reason(out) == "tool_edit_not_found"

    def test_patch_rejected(self):
        out = "Patch did NOT apply (nothing was written)."
        assert run_eval.classify_empty_reason(out) == "tool_patch_rejected"

    def test_manifest_guard(self):
        out = "✗ Error: write_file rechazado: 'Cargo.toml' es un manifiesto del proyecto"
        assert run_eval.classify_empty_reason(out) == "tool_manifest_guard"

    def test_loop_stopped(self):
        out = "⛔ El modelo repite la misma llamada sin avanzar: se detiene el bucle."
        assert run_eval.classify_empty_reason(out) == "loop_stopped"

    def test_finished_without_edit(self):
        out = "✅ Task completed (no tool calls requested)"
        assert run_eval.classify_empty_reason(out) == "finished_without_edit"

    def test_no_tool_calls_at_all(self):
        out = "--- Iteration 1 of 30 ---\nSome prose only."
        assert run_eval.classify_empty_reason(out) == "no_tool_calls"

    def test_explored_without_edit(self):
        out = "⏳ Sin cambios tras 5 iteraciones: pidiendo al modelo que aplique el arreglo"
        assert run_eval.classify_empty_reason(out) == "explored_without_edit"

    def test_final_warning_is_explored_without_edit(self):
        out = "FINAL WARNING: 3 turn(s) left and nothing has been edited."
        assert run_eval.classify_empty_reason(out) == "explored_without_edit"

    def test_no_source_change_after_final_tests(self):
        out = "⚠ Tests failed. Consider running with --verify flag"
        assert run_eval.classify_empty_reason(out) == "no_source_change"

    def test_unclassified_is_explicit(self):
        assert run_eval.classify_empty_reason("algo raro sin marcas") == "unclassified"

    def test_priority_order_is_deterministic(self):
        # Si aparecen dos firmas, gana la primera de la lista.
        out = (
            "✗ Error: edit: 'old_string' y 'new_string' son idénticos\n"
            "✗ Error: edit: el texto no aparece en 'a.py'"
        )
        assert run_eval.classify_empty_reason(out) == "tool_repeat_identical"


def test_validate_env_item_accepts_and_rejects():
    pytest = __import__("pytest")
    run_eval = __import__("run_eval")

    assert (
        run_eval.validate_env_item("LAI_ENFORCE_READ_BEFORE_EDIT=1")
        == "LAI_ENFORCE_READ_BEFORE_EDIT=1"
    )
    with pytest.raises(ValueError):
        run_eval.validate_env_item("LAI_FLAG")
    with pytest.raises(ValueError):
        run_eval.validate_env_item("--privileged=1")


def test_summary_counts_only_this_run():
    """El resumen no debe sumar estados de corridas anteriores del mismo modelo."""
    source = (Path(__file__).resolve().parent / "run_eval.py").read_text(encoding="utf-8")
    # El bucle de conteo debe acotarse a `pending`, no a todo `meta`.
    assert 'run_ids = {inst["instance_id"] for inst in pending}' in source
    assert "for iid in run_ids:" in source


def test_edit_hint_adds_recovery_rules():
    from run_eval import build_task

    instance = {"instance_id": "x", "problem_statement": "p", "FAIL_TO_PASS": "[]"}
    base = build_task(instance, "full", False)
    hinted = build_task(instance, "full", True)
    assert "Never repeat" not in base
    assert "Never repeat" in hinted
    assert "replace_lines" in hinted


def test_extract_keywords_prefers_identifiers():
    from run_eval import extract_keywords

    kws = extract_keywords(
        "django.db.models.base.Model.save fails when pk_set and force_insert are set"
    )
    assert "pk_set" in kws
    assert "force_insert" in kws
    assert "the" not in kws


def test_extract_keywords_ignores_traceback_noise():
    from run_eval import extract_keywords

    kws = extract_keywords(
        "QuerySet.only() after select_related() crash on proxy models.\n"
        "Description\nTraceback: File \"D:\\Anaconda3\\envs\\django\\lib\\"
        "site-packages\\django\\core\\management\\__init__.py\", line 446\n"
        "self.fetch_command(subcommand).run_from_argv(self.argv)"
    )
    for noise in ("anaconda3", "site", "packages", "self", "__init__", "django"):
        assert noise not in kws
    assert "select_related" in kws
    assert "queryset" in kws
    assert "proxy" in kws


def test_extract_keywords_prioritizes_explicit_py_paths():
    from run_eval import extract_keywords

    kws = extract_keywords(
        "Crash in QuerySet.only().\n"
        "At django/db/models/sql/query.py in 745 line there is snippet:\n"
        "Traceback: D:\\Anaconda3\\envs\\django\\lib\\site-packages\\django\\db\\models\\query.py"
    )
    assert kws[0] == "django/db/models/sql/query.py"
    assert "site-packages" not in " ".join(kws)


def test_locate_hint_script_ranks_files(tmp_path):
    import subprocess
    import sys
    from pathlib import Path

    script = Path(__file__).resolve().parent / "locate_hint.py"
    repo = tmp_path / "repo"
    (repo / "pkg").mkdir(parents=True)
    (repo / "pkg" / "base.py").write_text(
        "def save(self):\n    if pk_set and not force_insert:\n        return 1\n", encoding="utf-8"
    )
    (repo / "pkg" / "other.py").write_text("def unrelated():\n    return 0\n", encoding="utf-8")
    kw = tmp_path / "kw.txt"
    kw.write_text("pk_set\nforce_insert\n", encoding="utf-8")
    out = subprocess.run(
        [sys.executable, str(script), str(repo), str(kw)],
        capture_output=True, text=True, timeout=30,
    ).stdout
    assert "LIKELY FILES" in out
    assert "pkg/base.py" in out
    assert "pkg/other.py" not in out
    assert "L2:" in out


def test_agentless_extract_json_object():
    import importlib.util
    import sys
    from pathlib import Path

    path = Path(__file__).resolve().parent / "agentless_repair.py"
    sys.path.insert(0, str(path.parent))
    spec = importlib.util.spec_from_file_location("agentless_mod", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    data = module.extract_json_object('```json\n{"start_line": 2, "end_line": 3, "new_content": "x"}\n```')
    assert data["start_line"] == 2 and data["new_content"] == "x"
    assert module.extract_json_object("sin json") is None


def test_artifact_slug_isolates_arms_and_rejects_blank():
    import pytest
    from run_eval import artifact_slug

    assert artifact_slug("lai-v10-3b-chat:latest", None) == "lai-v10-3b-chat_latest"
    assert artifact_slug("lai-v10-3b-chat:latest", "baseline_n30") == "baseline_n30"
    assert artifact_slug("lai-v10-3b-chat:latest", "intervencion_n30") == "intervencion_n30"
    with pytest.raises(ValueError):
        artifact_slug("m", "   ")


def test_no_oracle_hints_hides_fail_to_pass_names():
    from run_eval import build_task

    instance = {
        "instance_id": "x",
        "problem_statement": "Fix parsing.",
        "FAIL_TO_PASS": ["tests/test_secret.py::test_expected_value"],
    }
    exposed = build_task(instance, include_test_hint=True)
    hidden = build_task(instance, include_test_hint=False)
    assert "tests/test_secret.py::test_expected_value" in exposed
    assert "These tests currently fail" in exposed
    assert "tests/test_secret.py::test_expected_value" not in hidden
    assert "These tests currently fail" not in hidden
    assert "Fix parsing." in hidden


def test_oracle_test_command_respects_protocol_flag():
    from run_eval import oracle_test_command

    instance = {
        "instance_id": "x",
        "FAIL_TO_PASS": ["tests/test_a.py::test_one"],
    }
    assert "pytest" in oracle_test_command(instance, include_test_hint=True)
    assert oracle_test_command(instance, include_test_hint=False) is None
