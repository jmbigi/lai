from .model import Order


def create_order_from_row(row):
    return Order(row["sku"], row["quantity"])
