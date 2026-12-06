#!/bin/bash
python3 - <<'PY'
from shipping import shipping_cost as f
assert f(2) == 5.0
assert f(2, express=True) == 15.0
assert f(0) == 0.0
for bad in (-1, -0.5):
    try:
        f(bad)
    except ValueError:
        pass
    else:
        raise AssertionError(f"weight {bad} debía lanzar ValueError")
for bad in ('2', None):
    try:
        f(bad)
    except ValueError:
        pass
    else:
        raise AssertionError(f"weight {bad!r} debía lanzar ValueError")
print("ok")
PY
