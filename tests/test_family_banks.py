"""Tests de bancos de familias (disjunción y tamaño; Reglas 15 y 18)."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "scripts"))

from agentic_family_bank import CANARY, CANARY2, CANARY3, CANARY4, CANARY5, FLYWHEEL


def test_banks_are_disjoint_and_nonempty():
    banks = {
        "FLYWHEEL": FLYWHEEL, "L1": CANARY, "L2": CANARY2,
        "guard": CANARY3, "L3": CANARY4, "guard_b": CANARY5,
    }
    for name, bank in banks.items():
        assert bank, name
    names = list(banks)
    for index, name in enumerate(names):
        for other in names[index + 1:]:
            left = {item[0] for item in banks[name]}
            right = {item[0] for item in banks[other]}
            assert not (left & right), (name, other, left & right)


def test_l3_and_guard_b_have_16_families():
    assert len(CANARY4) == 16
    assert len(CANARY5) == 16
