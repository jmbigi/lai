#!/bin/bash
python3 - <<'PY'
from rle import rle_encode as f
assert f('aaabb') == [['a',3],['b',2]]
assert f('') == []
assert f('a') == [['a',1]]
assert f('aab') == [['a',2],['b',1]]
print("ok")
PY
