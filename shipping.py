def shipping_cost(weight_kg, express=False):
    if not isinstance(weight_kg, (int, float)):
        raise ValueError("Weight must be a number (int/float)")
    if weight_kg < 0:
        raise ValueError("Weight cannot be negative")
    # Existing pricing logic here
    return original_pricing_logic(weight_kg, express)