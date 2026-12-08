from .ops import apply_discount


def final_price(prices):
    return sum(apply_discount(price, 10) for price in prices)
