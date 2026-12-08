from shop.cart import Cart
from shop.checkout import checkout_summary
from shop.discounts import discounted_total
from shop.receipt import receipt_lines


def make_cart():
    cart = Cart()
    cart.add("a", 10, 2)
    cart.add("b", 5, 1)
    return cart


def test_total():
    assert make_cart().total() == 25


def test_summary():
    assert checkout_summary(make_cart()) == {"items": 3, "total": 25}


def test_lines():
    assert receipt_lines(make_cart()) == ["a x2", "b x1"]


def test_discount():
    assert discounted_total(make_cart(), 10) == 22.5
