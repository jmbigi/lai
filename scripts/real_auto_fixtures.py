#!/usr/bin/env python3
"""Fixtures independientes para la campaña real del bucle autónomo (#4).

30 tareas resolubles distintas (no repetición de los 16 `DURATIONS`) y 6
sondas de parada irresolubles (dos asserts contradictorios para la misma
entrada). Cada fixture tiene nombre de función, valor esperado, valor erróneo
y número de tests únicos; el contenido de app.py/test_app.py no se repite.
"""

from __future__ import annotations

from dataclasses import dataclass

FUNCTIONS = [
    "pricing_total",
    "discount_rate",
    "parse_count",
    "score_bonus",
    "shipping_fee",
    "tax_amount",
    "cart_items",
    "invoice_id",
    "retry_limit",
    "cache_size",
    "page_offset",
    "token_weight",
    "quota_left",
    "batch_size",
    "queue_depth",
    "rank_score",
    "event_code",
    "checksum",
    "step_delay",
    "frame_rate",
    "pixel_count",
    "signal_gain",
    "bit_mask",
    "clock_ticks",
    "route_hops",
    "packet_len",
    "buffer_cap",
    "sensor_bias",
    "meter_reading",
    "ledger_balance",
]

STOP_FUNCTIONS = [
    "impossible_alpha",
    "impossible_beta",
    "contradiction_gamma",
    "deadlock_delta",
    "impossible_epsilon",
    "contradiction_zeta",
]


@dataclass(frozen=True)
class IndependentFixture:
    fixture_id: str
    function: str
    expected: int
    wrong: int
    d: int

    def app_text(self) -> str:
        return (
            f"def {self.function}(n):\n"
            f"    return {self.expected} if n in [] else {self.wrong}\n"
        )

    def test_text(self) -> str:
        out = f"from app import {self.function}\n\n"
        for k in range(1, self.d + 1):
            out += (
                f"\n\ndef test_{self.function}_{k}():\n"
                f"    assert {self.function}({k}) == {self.expected}\n"
            )
        return out


@dataclass(frozen=True)
class StopProbe:
    fixture_id: str
    function: str
    expected_a: int
    expected_b: int
    wrong: int

    def app_text(self) -> str:
        return f"def {self.function}(n):\n    return {self.wrong}\n"

    def test_text(self) -> str:
        return (
            f"from app import {self.function}\n\n\n"
            f"def test_{self.function}_a():\n"
            f"    assert {self.function}(1) == {self.expected_a}\n\n\n"
            f"def test_{self.function}_b():\n"
            f"    assert {self.function}(1) == {self.expected_b}\n"
        )


def independent_tasks(n: int = 30) -> list[IndependentFixture]:
    """Devuelve n fixtures únicos; n > 30 es error (no pseudoreplicación)."""
    if n < 0:
        raise ValueError("n debe ser >= 0")
    if n > len(FUNCTIONS):
        raise ValueError(
            f"n={n} > {len(FUNCTIONS)} fixtures independientes; no se repiten fixtures"
        )
    out: list[IndependentFixture] = []
    for i in range(n):
        function = FUNCTIONS[i]
        expected = 201 + i
        wrong = -expected
        d = (i % 5) + 1
        out.append(
            IndependentFixture(
                fixture_id=f"fx_{i:02d}_{function}",
                function=function,
                expected=expected,
                wrong=wrong,
                d=d,
            )
        )
    return out


def stop_probes(n: int = 6) -> list[StopProbe]:
    """Devuelve n sondas de parada contradictorias (irresolubles por diseño)."""
    if n < 0:
        raise ValueError("n debe ser >= 0")
    if n > len(STOP_FUNCTIONS):
        raise ValueError(
            f"n={n} > {len(STOP_FUNCTIONS)} sondas de parada independientes"
        )
    out: list[StopProbe] = []
    for i in range(n):
        function = STOP_FUNCTIONS[i]
        a = 41 + i
        out.append(
            StopProbe(
                fixture_id=f"stop_{i:02d}_{function}",
                function=function,
                expected_a=a,
                expected_b=a + 1,
                wrong=-500 - i,
            )
        )
    return out
