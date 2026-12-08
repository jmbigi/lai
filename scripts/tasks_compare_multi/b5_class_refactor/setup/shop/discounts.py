def discounted_total(cart, percent):
    return cart.total() * (1 - percent / 100)
