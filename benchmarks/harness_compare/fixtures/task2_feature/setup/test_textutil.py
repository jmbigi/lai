from textutil import slugify, truncate


def test_slugify_basic():
    assert slugify("Hello World") == "hello-world"


def test_slugify_punctuation():
    assert slugify("Hello,   World!") == "hello-world"


def test_slugify_accents():
    assert slugify("Héllo Wörld") == "hello-world"


def test_slugify_edges():
    assert slugify("  --Hello--  ") == "hello"


def test_truncate_short():
    assert truncate("abc", 5) == "abc"
