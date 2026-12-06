#!/usr/bin/env python3
"""Tests de las métricas Best-of-N.

Los casos usan valores calculados a mano para que un cambio en la fórmula los
rompa de forma visible (un test que no puede fallar no es un test).
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import bestof_metrics as selectors  # noqa: E402


class TestPassAtK:
    def test_all_correct_is_one(self):
        assert selectors.pass_at_k(3, 3, 1) == 1.0
        assert selectors.pass_at_k(3, 3, 3) == 1.0

    def test_none_correct_is_zero(self):
        assert selectors.pass_at_k(3, 0, 1) == 0.0

    def test_known_values(self):
        # n=3, c=1, k=2: 1 - C(2,2)/C(3,2) = 1 - 1/3 = 2/3
        assert selectors.pass_at_k(3, 1, 2) == pytest.approx(2 / 3)
        # n=3, c=1, k=1: 1 - C(2,1)/C(3,1) = 1/3
        assert selectors.pass_at_k(3, 1, 1) == pytest.approx(1 / 3)

    def test_more_samples_never_decrease(self):
        values = [selectors.pass_at_k(10, 2, k) for k in range(1, 6)]
        assert values == sorted(values)

    def test_invalid_inputs(self):
        assert selectors.pass_at_k(0, 0, 1) == 0.0
        assert selectors.pass_at_k(3, 1, 0) == 0.0


class TestPassHatK:
    def test_all_correct(self):
        assert selectors.pass_hat_k(3, 3, 2) == 1.0

    def test_not_enough_correct(self):
        assert selectors.pass_hat_k(3, 1, 2) == 0.0

    def test_known_value(self):
        # C(2,2)/C(3,2) = 1/3
        assert selectors.pass_hat_k(3, 2, 2) == pytest.approx(1 / 3)

    def test_is_not_greater_than_pass_at_k(self):
        for n, c in [(5, 2), (4, 1), (6, 3)]:
            assert selectors.pass_hat_k(n, c, 2) <= selectors.pass_at_k(n, c, 2)


class TestBestAtK:
    def test_selector_that_always_picks_correct(self):
        tasks = [
            {"candidates": [{"correct": False}, {"correct": True}], "selected": 1},
            {"candidates": [{"correct": True}, {"correct": False}], "selected": 0},
        ]
        result = selectors.best_at_k(tasks, 2)
        assert result["pass_at_k"] == 1.0
        assert result["best_at_k"] == 1.0
        assert result["selection_gap"] == 0.0

    def test_selector_that_always_picks_wrong(self):
        tasks = [
            {"candidates": [{"correct": False}, {"correct": True}], "selected": 0},
        ]
        result = selectors.best_at_k(tasks, 2)
        # El oráculo acertaría; el selector no. La brecha es 1.0.
        assert result["pass_at_k"] == 1.0
        assert result["best_at_k"] == 0.0
        assert result["selection_gap"] == 1.0

    def test_pass_hat_k_requires_all_correct(self):
        tasks = [
            {"candidates": [{"correct": True}, {"correct": True}], "selected": 0},
            {"candidates": [{"correct": True}, {"correct": False}], "selected": 0},
        ]
        result = selectors.best_at_k(tasks, 2)
        assert result["pass_hat_k"] == 0.5

    def test_out_of_range_selection_falls_back_to_first(self):
        tasks = [{"candidates": [{"correct": True}], "selected": 5}]
        result = selectors.best_at_k(tasks, 3)
        assert result["best_at_k"] == 1.0
        assert result["selected_out_of_range"] == 1

    def test_only_first_k_candidates_count(self):
        tasks = [
            {
                "candidates": [
                    {"correct": False},
                    {"correct": False},
                    {"correct": True},
                ],
                "selected": 0,
            }
        ]
        result = selectors.best_at_k(tasks, 2)
        assert result["pass_at_k"] == 0.0
        assert result["tasks"] == 1

    def test_empty_input(self):
        result = selectors.best_at_k([], 3)
        assert result["tasks"] == 0
        assert result["best_at_k"] == 0.0


class TestCli:
    def test_cli_reads_tasks_and_prints_json(self, tmp_path):
        data = {
            "tasks": [
                {"candidates": [{"correct": True}, {"correct": False}], "selected": 0},
                {"candidates": [{"correct": False}, {"correct": True}], "selected": 1},
            ]
        }
        path = tmp_path / "candidates.json"
        path.write_text(json.dumps(data), encoding="utf-8")
        out = subprocess.run(
            [sys.executable, str(HERE / "bestof_metrics.py"), "--input", str(path), "--k", "2", "--json"],
            capture_output=True,
            text=True,
            check=True,
        )
        result = json.loads(out.stdout)
        assert result["tasks"] == 2
        assert result["pass_at_k"] == 1.0
        assert result["best_at_k"] == 1.0

    def test_cli_rejects_k_zero(self, tmp_path):
        path = tmp_path / "c.json"
        path.write_text("[]", encoding="utf-8")
        out = subprocess.run(
            [sys.executable, str(HERE / "bestof_metrics.py"), "--input", str(path), "--k", "0"],
            capture_output=True,
            text=True,
        )
        assert out.returncode != 0
