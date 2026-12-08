#!/bin/bash
set -e
python3 -m pytest -q tests/
python3 - <<'PY'
from calc.ops import apply_discount
from calc.service import final_price

assert abs(apply_discount(100, 10) - 90.0) < 1e-9
assert abs(final_price([100, 200]) - 270.0) < 1e-9
assert abs(final_price([]) - 0.0) < 1e-9
print("ok")
PY
