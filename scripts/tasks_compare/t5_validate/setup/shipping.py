def shipping_cost(weight_kg, express=False):
    cost = weight_kg * 2.5
    if express:
        cost += 10
    return cost
