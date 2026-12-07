class InvalidWeightError(ValueError):
    """Raised when weight is not a valid number."""

    def __init__(self):
        super().__init__("Weight must be a number (int/float)")


class NegativeWeightError(ValueError):
    """Raised when weight is negative."""

    def __init__(self):
        super().__init__("Weight cannot be negative")


def original_pricing_logic(weight_kg, express=False):
    base = weight_kg * 2.5
    return base * 3 if express else base


def shipping_cost(weight_kg, express=False):
    if not isinstance(weight_kg, (int, float)):
        raise InvalidWeightError()
    if weight_kg < 0:
        raise NegativeWeightError()
    return original_pricing_logic(weight_kg, express)
