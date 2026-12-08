from calc.ops import apply_discount
from calc.service import final_price


def test_apply_discount_accepts_percent():
    assert abs(apply_discount(200, 25) - 150.0) < 1e-9
    assert abs(apply_discount(50, 10) - 45.0) < 1e-9


def test_final_price():
    assert abs(final_price([100, 200]) - 270.0) < 1e-9
