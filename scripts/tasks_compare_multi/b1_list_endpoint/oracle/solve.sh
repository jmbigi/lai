#!/bin/bash
set -e
python3 - <<'PY'
from pathlib import Path

routes = Path("app/routes.py")
text = routes.read_text(encoding="utf-8")
text += '''

def list_users():
    return [user.to_dict() for user in USERS]
'''
routes.write_text(text, encoding="utf-8")

tests = Path("tests/test_routes.py")
text = tests.read_text(encoding="utf-8")
text += '''

def test_list_users():
    from app.routes import list_users
    assert list_users() == [{"id": 1, "name": "ada"}, {"id": 2, "name": "linus"}]
'''
tests.write_text(text, encoding="utf-8")
PY
