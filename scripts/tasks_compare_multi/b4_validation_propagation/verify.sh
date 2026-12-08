#!/bin/bash
set -e
python3 -m pytest -q tests/
python3 - <<'PY'
from orders.api import create_order_from_payload
from orders.model import Order
from orders.service import create_order_from_row

try:
    Order("a", 0)
except ValueError:
    pass
else:
    raise AssertionError("Order(0) debe fallar")

for fn, arg in (
    (create_order_from_row, {"sku": "a", "quantity": 0}),
    (create_order_from_payload, {"sku": "a", "quantity": -2}),
):
    try:
        fn(arg)
    except ValueError:
        continue
    raise AssertionError(f"{fn.__name__} no propaga ValueError")
print("ok")
PY
