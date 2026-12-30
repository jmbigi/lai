"""Tests de las guardas deterministas T5 Focus (mpl-26466, sk-25232, sk-13439).

Regla 15: estos tests pueden fallar. Cubren `is_valid_candidate` y los tres
detectores de `swebench/agentless_repair.py` anadidos en T6 (2026-12-28) y
endurecidos el 2026-12-29:

- mpl-26466: `xy.copy()` sobre una tupla/lista (la correccion es desempaquetar).
- sk-25232: `fill_value` hardcodeado a `np.nan`/`0` en `_initial_imputation`.
- sk-13439: `self._len` basura en vez de `__len__` de Pipeline.

El endurecimiento de sk-25232 tolera espacios (`fill_value=np.nan`) y deja de
rechazar decimales no nulos como `0.5` (el substring `"fill_value = 0"` era
prefijo de `0.5`). La corrida registrada `t5-focus-n29-v2` (6/29, 0
regresiones) midio las guardas originales; estos tests validan el codigo
actual y su regresion.
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPT = HERE.parent / "swebench" / "agentless_repair.py"

# `agentless_repair` hace `import locate_hint` plano (corre dentro de la imagen
# SWE-bench); dejar ese modulo importable primero, igual que en
# test_agentless_repair_parse.py.
_locate_spec = importlib.util.spec_from_file_location(
    "locate_hint", HERE.parent / "swebench" / "locate_hint.py"
)
_locate = importlib.util.module_from_spec(_locate_spec)
sys.modules["locate_hint"] = _locate
_locate_spec.loader.exec_module(_locate)

spec = importlib.util.spec_from_file_location("agentless_repair", SCRIPT)
module = importlib.util.module_from_spec(spec)
assert spec.loader is not None
sys.modules["agentless_repair"] = module
spec.loader.exec_module(module)


# --- mpl-26466: xy.copy() -------------------------------------------------


def test_xy_copy_call_is_rejected():
    code = "def f(xy):\n    return xy.copy()\n"
    assert module._t5_has_xy_copy(code) is True
    assert module.is_valid_candidate(code) is False


def test_xy_unpack_fix_is_accepted():
    code = "def f(ref_coord):\n    x, y = ref_coord\n    return x + y\n"
    assert module._t5_has_xy_copy(code) is False
    assert module.is_valid_candidate(code) is True


def test_copy_on_other_variable_is_accepted():
    code = "def f(values):\n    return values.copy()\n"
    assert module._t5_has_xy_copy(code) is False
    assert module.is_valid_candidate(code) is True


# --- sk-25232: fill_value hardcodeado -------------------------------------


def test_hardcoded_nan_fill_is_rejected():
    code = (
        "def _initial_imputation(self, X):\n"
        "    fill_value = np.nan\n"
        "    return X, fill_value\n"
    )
    assert module._t5_has_hardcoded_fill_value(code) is True
    assert module.is_valid_candidate(code) is False


def test_hardcoded_zero_fill_is_rejected():
    code = (
        "def _initial_imputation(self, X):\n"
        "    fill_value = 0\n"
        "    return X, fill_value\n"
    )
    assert module._t5_has_hardcoded_fill_value(code) is True
    assert module.is_valid_candidate(code) is False


def test_hardcoded_fill_without_spaces_is_detected():
    # Antes del endurecimiento: `fill_value=np.nan` no coincidia con el
    # substring exacto y se aceptaba (falso negativo).
    code = (
        "def _initial_imputation(self, X):\n"
        "    fill_value=np.nan\n"
        "    return X, fill_value\n"
    )
    assert module._t5_has_hardcoded_fill_value(code) is True
    assert module.is_valid_candidate(code) is False


def test_nonzero_decimal_fill_is_not_zero_default():
    # `fill_value = 0.5` es un valor no nulo legitimo; el substring
    # `"fill_value = 0"` lo rechazaba por prefijo (falso positivo).
    code = (
        "def _initial_imputation(self, X):\n"
        "    fill_value = 0.5\n"
        "    return X, fill_value\n"
    )
    assert module._t5_has_hardcoded_fill_value(code) is False
    assert module.is_valid_candidate(code) is True


def test_zero_float_fill_is_still_hardcoded_zero():
    code = (
        "def _initial_imputation(self, X):\n"
        "    fill_value = 0.0\n"
        "    return X, fill_value\n"
    )
    assert module._t5_has_hardcoded_fill_value(code) is True
    assert module.is_valid_candidate(code) is False


def test_fill_value_parameter_passthrough_is_accepted():
    code = (
        "def _initial_imputation(self, X, fill_value):\n"
        "    self.fill_value = fill_value\n"
        "    return X\n"
    )
    assert module._t5_has_hardcoded_fill_value(code) is False
    assert module.is_valid_candidate(code) is True


# --- sk-13439: self._len vs __len__ ---------------------------------------


def test_self_len_junk_is_rejected():
    code = (
        "class Pipeline:\n"
        "    def __init__(self):\n"
        "        self._len = 0\n"
    )
    assert module._t5_has_self_len(code) is True
    assert module.is_valid_candidate(code) is False


def test_real_dunder_len_is_accepted():
    code = (
        "class Pipeline:\n"
        "    def __len__(self):\n"
        "        return len(self.steps)\n"
    )
    assert module._t5_has_self_len(code) is False
    assert module.is_valid_candidate(code) is True


# --- is_valid_candidate: sintaxis y combinado ----------------------------


def test_syntax_error_is_rejected_even_without_defect():
    assert module.is_valid_candidate("def broken(:\n") is False


def test_clean_code_is_valid():
    assert module.is_valid_candidate("x = 1\n") is True


def test_combined_bad_candidate_is_rejected():
    code = (
        "def _initial_imputation(self, X):\n"
        "    xy = X\n"
        "    fill_value = np.nan\n"
        "    xy.copy()\n"
        "    return fill_value\n"
        "\n"
        "class Pipeline:\n"
        "    def __init__(self):\n"
        "        self._len = 0\n"
    )
    assert module.valid_python(code)[0] is True
    assert module.is_valid_candidate(code) is False


def test_combined_correct_fixes_are_accepted():
    code = (
        "def _initial_imputation(self, X, fill_value):\n"
        "    x, y = self.ref_coord\n"
        "    self.fill_value = fill_value\n"
        "    return X\n"
        "\n"
        "class Pipeline:\n"
        "    def __len__(self):\n"
        "        return len(self.steps)\n"
    )
    assert module.valid_python(code)[0] is True
    assert module.is_valid_candidate(code) is True


# --- correct_candidate: reparacion correctiva determinista (T6) --------------


def test_correct_xy_copy_to_tuple():
    code = "def f(xy):\n    return xy.copy()\n"
    fixed = module.correct_candidate(code)
    assert fixed is not None
    assert "xy.copy()" not in fixed
    assert "tuple(xy)" in fixed
    assert module.is_valid_candidate(fixed) is True


def test_correct_hardcoded_nan_uses_self_fill_value():
    code = (
        "class Imp:\n"
        "    def _initial_imputation(self, X):\n"
        "        fill_value = np.nan\n"
        "        return X, fill_value\n"
    )
    fixed = module.correct_candidate(code)
    assert fixed is not None
    assert "fill_value = self.fill_value" in fixed
    assert module._t5_has_hardcoded_fill_value(fixed) is False
    assert module.is_valid_candidate(fixed) is True


def test_correct_hardcoded_zero_without_spaces():
    code = (
        "class Imp:\n"
        "    def _initial_imputation(self, X):\n"
        "        fill_value=0\n"
        "        return X, fill_value\n"
    )
    fixed = module.correct_candidate(code)
    assert fixed is not None
    assert "self.fill_value" in fixed
    assert module._t5_has_hardcoded_fill_value(fixed) is False
    assert module.is_valid_candidate(fixed) is True


def test_correct_junk_self_len_adds_dunder_len():
    code = (
        "class Pipeline:\n"
        "    def __init__(self):\n"
        "        self._len = 0\n"
        "\n"
        "    def transform(self):\n"
        "        return self._len\n"
    )
    fixed = module.correct_candidate(code)
    assert fixed is not None
    assert "self._len" not in fixed
    assert "def __len__(self):" in fixed
    assert "len(self.steps)" in fixed
    assert module.is_valid_candidate(fixed) is True


def test_correct_returns_none_for_clean_code():
    assert module.correct_candidate("x = 1\n") is None


def test_correct_returns_none_for_syntax_error():
    assert module.correct_candidate("def broken(:\n") is None


def test_correct_combined_defects():
    code = (
        "def _initial_imputation(self, X):\n"
        "    xy = X\n"
        "    fill_value = np.nan\n"
        "    return xy.copy(), fill_value\n"
        "\n"
        "class Pipeline:\n"
        "    def __init__(self):\n"
        "        self._len = 0\n"
    )
    fixed = module.correct_candidate(code)
    assert fixed is not None
    assert module.is_valid_candidate(fixed) is True
    assert "self._len" not in fixed
    assert "def __len__(self):" in fixed
