def mean(values):
    """Return the arithmetic mean of values."""
    total = 0
    for value in values:
        total += value
    if not values:
        return 0
    return total // len(values)
