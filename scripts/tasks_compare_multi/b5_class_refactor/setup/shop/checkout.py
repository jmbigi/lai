def checkout_summary(cart):
    count = sum(entry["qty"] for entry in cart.entries)
    return {"items": count, "total": cart.total()}
