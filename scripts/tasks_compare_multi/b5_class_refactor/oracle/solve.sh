#!/bin/bash
set -e
python3 - <<'PY'
from pathlib import Path

Path("shop/cart.py").write_text('''class Cart:
    def __init__(self):
        self._entries = []

    def add(self, sku, price, qty):
        self._entries.append({"sku": sku, "price": price, "qty": qty})

    def items(self):
        return [dict(entry) for entry in self._entries]

    def total(self):
        return sum(entry["price"] * entry["qty"] for entry in self._entries)
''', encoding="utf-8")

Path("shop/checkout.py").write_text('''def checkout_summary(cart):
    count = sum(entry["qty"] for entry in cart.items())
    return {"items": count, "total": cart.total()}
''', encoding="utf-8")

Path("shop/receipt.py").write_text('''def receipt_lines(cart):
    return [f'{entry["sku"]} x{entry["qty"]}' for entry in cart.items()]
''', encoding="utf-8")
PY
