#!/bin/bash
python3 - <<'PY'
from parse_duration import parse_duration as f
assert f('1h30m') == 5400
assert f('90s') == 90
assert f('') == 0
assert f('2h') == 7200
for bad in ('bad', '10x', 'h'):
    try:
        f(bad)
    except ValueError:
        pass
    else:
        raise AssertionError(f"{bad!r} debía lanzar ValueError, devolvió {f(bad)!r}")
print("ok")
PY
