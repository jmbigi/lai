class Cart:
    def __init__(self):
        self.entries = []

    def add(self, sku, price, qty):
        self.entries.append({"sku": sku, "price": price, "qty": qty})

    def total(self):
        return sum(entry["price"] * entry["qty"] for entry in self.entries)
