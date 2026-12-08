from .model import Order


def create_order_from_payload(payload):
    return Order(payload["sku"], payload["quantity"])
