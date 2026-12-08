#!/bin/bash
set -e
python3 -m pytest -q tests/
python3 - <<'PY'
from app.routes import list_users
assert list_users() == [{"id": 1, "name": "ada"}, {"id": 2, "name": "linus"}]
source = open("tests/test_routes.py", encoding="utf-8").read()
assert "test_list_users" in source, "falta test_list_users"
print("ok")
PY
