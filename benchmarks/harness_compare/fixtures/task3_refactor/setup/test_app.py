from app import badge, greet


def test_greet():
    assert greet("Ada", "Lovelace") == "Hello Ada Lovelace!"


def test_badge():
    assert badge("Ada", "Lovelace") == "[AL]"


def test_badge_lowercase():
    assert badge("ada", "lovelace") == "[AL]"
