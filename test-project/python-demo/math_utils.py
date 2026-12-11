"""Demo Python module with simple functions for testing lai auto"""


def add(a: int, b: int) -> int:
    """Returns the sum of two integers"""
    return a + b


def multiply(a: int, b: int) -> int:
    """Returns the product of two integers"""
    return a * b


def is_even(n: int) -> bool:
    """Checks if a number is even"""
    return n % 2 == 0


def factorial(n: int) -> int:
    """Returns the factorial of a number (iterative)"""
    if n < 0:
        raise ValueError("Factorial is not defined for negative numbers")
    result = 1
    for i in range(2, n + 1):
        result *= i
    return result


def fibonacci(n: int) -> int:
    """Returns the nth Fibonacci number (iterative)"""
    if n < 0:
        raise ValueError("Fibonacci is not defined for negative numbers")
    if n == 0:
        return 0
    a, b = 0, 1
    for _ in range(1, n):
        a, b = b, a + b
    return b
def divide(a: int, b: int) -> float:
    if b == 0:
        raise ZeroDivisionError('Cannot divide by zero')
    return a / b


def greet(name: str) -> str:
    """Returns a greeting message"""
    return f"Hello, {name}!"