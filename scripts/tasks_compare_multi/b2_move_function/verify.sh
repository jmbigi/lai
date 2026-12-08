#!/bin/bash
set -e
python3 -m pytest -q tests/
python3 - <<'PY'
import pkg.text as text
import pkg.utils as utils
from pkg.report import make_report
from pkg.text import slugify

assert "def normalize" not in open("pkg/text.py", encoding="utf-8").read()
assert utils.normalize(" A  B ") == "a b"
assert make_report("Hi", " There ") == "hi: there"
assert slugify("A  B") == "a-b"
print("ok")
PY
