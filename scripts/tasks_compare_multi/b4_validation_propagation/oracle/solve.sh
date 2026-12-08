#!/bin/bash
set -e
python3 - <<'PY'
from pathlib import Path

model = Path("orders/model.py")
model.write_text('''class Order:
    def __init__(self, sku, quantity):
        if not isinstance(quantity, int) or isinstance(quantity, bool) or quantity <= 0:
            raise ValueError("quantity must be a positive integer")
        self.sku = sku
        self.quantity = quantity
''', encoding="utf-8")
PY
