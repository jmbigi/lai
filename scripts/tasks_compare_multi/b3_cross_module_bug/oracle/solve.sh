#!/bin/bash
set -e
python3 - <<'PY'
from pathlib import Path

ops = Path("calc/ops.py")
ops.write_text('''def apply_discount(price, percent):
    return price * (1 - percent / 100)
''', encoding="utf-8")
PY
