#!/bin/bash
set -e
python3 -m pytest -q tests/
python3 - <<'PY'
from shop.cart import Cart
from shop.checkout import checkout_summary
from shop.discounts import discounted_total
from shop.receipt import receipt_lines

cart = Cart()
cart.add("a", 10, 2)
cart.add("b", 5, 1)

assert not hasattr(cart, "entries"), "entries debe ser privado"
assert cart.items() == [
    {"sku": "a", "price": 10, "qty": 2},
    {"sku": "b", "price": 5, "qty": 1},
]
assert cart.items()[0] is not cart.items()[0], "items() debe devolver copias"
assert checkout_summary(cart) == {"items": 3, "total": 25}
assert receipt_lines(cart) == ["a x2", "b x1"]
assert discounted_total(cart, 10) == 22.5
print("ok")
PY
