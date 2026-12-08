from pkg.report import make_report
from pkg.text import slugify


def test_report():
    assert make_report("Hello  World", " A B ") == "hello world: a b"


def test_slugify():
    assert slugify("Hello  World") == "hello-world"
