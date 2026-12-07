from stats import mean


def test_mean_simple():
    assert mean([1, 2, 3]) == 2


def test_mean_fractional():
    assert mean([1, 2]) == 1.5


def test_mean_single():
    assert mean([5]) == 5


def test_mean_empty():
    try:
        mean([])
    except ZeroDivisionError:
        return
    raise AssertionError("mean([]) must raise ZeroDivisionError")
