def receipt_lines(cart):
    return [f'{entry["sku"]} x{entry["qty"]}' for entry in cart.entries]
