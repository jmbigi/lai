def shipping_cost(weight_kg, express=False):
    """Calculate shipping cost based on weight and express option.
    
    Args:
        weight_kg: Weight in kilograms (must be non-negative number)
        express: Whether to use express shipping (adds $10)
    
    Returns:
        Shipping cost in dollars
        
    Raises:
        ValueError: If weight_kg is negative or not a number
    """
    # Validate weight_kg is a number
    if not isinstance(weight_kg, (int, float)):
        raise ValueError(f"weight_kg must be a number, got {type(weight_kg).__name__}")
    
    # Validate weight_kg is not negative
    if weight_kg < 0:
        raise ValueError("weight_kg must be non-negative")
    
    cost = weight_kg * 2.5
    if express:
        cost += 10
    return cost
