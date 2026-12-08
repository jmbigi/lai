from app.routes import get_user


def test_get_user():
    assert get_user(1) == {"id": 1, "name": "ada"}
    assert get_user(99) is None
