"""Tests deterministas del evaluador Regla 37 (sin modelos ni red)."""
from __future__ import annotations

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import regla37_eval as ev  # noqa: E402


def test_normalize_and_exact_match():
    assert ev.normalize_answer("  `Regla 38`. ") == "regla 38"
    assert ev.normalize_answer("```text\nwrite_file\n```") == "write_file"
    assert ev.exact_match("Write_File", ["write_file"])
    assert not ev.exact_match("Se usa write_file", ["write_file"])
    assert ev.semantic_match("Se usa write_file", ["write_file"])


def test_mcnemar_known_values():
    assert math.isclose(ev.exact_mcnemar_p(0, 5), 0.0625, abs_tol=1e-9)
    assert math.isclose(ev.exact_mcnemar_p(2, 8), 0.109375, abs_tol=1e-9)
    assert ev.exact_mcnemar_p(0, 0) == 1.0
    assert ev.exact_mcnemar_p(3, 3) == 1.0


def test_wilson_known_interval():
    lo, hi = ev.wilson_interval(8, 10)
    assert math.isclose(lo, 0.4902, abs_tol=0.001)
    assert math.isclose(hi, 0.9433, abs_tol=0.001)
    assert ev.wilson_interval(0, 0) == (0.0, 0.0)


def test_local_url_guard():
    assert ev.is_local_url("http://127.0.0.1:11434")
    assert ev.is_local_url("http://localhost:11434")
    assert not ev.is_local_url("https://api.openai.com/v1")
    assert not ev.is_local_url("http://127.0.0.1.evil.example")
    assert not ev.is_local_url("ftp://127.0.0.1")


def test_main_rejects_remote_url():
    rc = ev.main(["--base-url", "https://example.com", "--model", "x"])
    assert rc == 4


def test_summarize_pairs_counts_and_delta():
    def row(tid: str, strict: bool, sem: bool, cat: str = "tool_routing") -> dict:
        return {"id": tid, "category": cat, "strict_success": strict, "semantic_success": sem}

    base = [row("a", True, True), row("b", True, True), row("c", False, False), row("d", False, False)]
    cand = [row("a", True, True), row("b", False, False), row("c", True, True), row("d", True, True)]
    s = ev.summarize_pairs(base, cand)
    p = s["strict"]["paired"]
    assert p["n"] == 4
    assert p["base_successes"] == 2 and p["candidate_successes"] == 3
    assert p["discordant_candidate_only"] == 2
    assert p["discordant_base_only"] == 1
    assert math.isclose(p["delta"], 0.25)
    assert math.isclose(p["mcnemar_exact_p_two_sided"], 1.0)


def test_mde_decreases_with_n():
    m10 = ev.approximate_mde_pp(10, 0.5)["mde_conservative_pp"]
    m30 = ev.approximate_mde_pp(30, 0.5)["mde_conservative_pp"]
    assert m10 > m30 > 0


if __name__ == "__main__":
    failures = 0
    for name, fn in sorted(globals().items()):
        if name.startswith("test_") and callable(fn):
            try:
                fn()
                print(f"PASS {name}")
            except AssertionError as exc:
                failures += 1
                print(f"FAIL {name}: {exc}")
    raise SystemExit(1 if failures else 0)
