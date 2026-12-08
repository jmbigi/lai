#!/bin/bash
set -e
python3 - <<'PY'
from pathlib import Path

utils = Path("pkg/utils.py")
utils.write_text(utils.read_text(encoding="utf-8") + '''

def normalize(s):
    return " ".join(s.lower().split())
''', encoding="utf-8")

text = Path("pkg/text.py")
text.write_text('''from . import utils


def slugify(s):
    return utils.normalize(s).replace(" ", "-")
''', encoding="utf-8")

report = Path("pkg/report.py")
report.write_text('''from .utils import normalize


def make_report(title, body):
    return f"{normalize(title)}: {normalize(body)}"
''', encoding="utf-8")
PY
