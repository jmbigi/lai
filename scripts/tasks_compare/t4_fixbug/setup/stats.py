def mean(values):
    """Return the arithmetic mean of values."""
    if not values:
        raise ZeroDivisionError("mean of empty sequence")
    total = 0
    for value in values:
        total += value
    return total / len(values)
