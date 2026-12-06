#!/bin/bash
python3 - <<'PY'
from merge_intervals import merge_intervals as f
assert f([[1,3],[2,6],[8,10],[15,18]]) == [[1,6],[8,10],[15,18]], f([[1,3],[2,6],[8,10],[15,18]])
assert f([]) == []
assert f([[1,4],[0,4]]) == [[0,4]]
assert f([[1,10],[2,3]]) == [[1,10]]
print("ok")
PY
