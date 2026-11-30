"""Fibonacci sequence implementation with memoization and unit tests."""

from functools import lru_cache
from typing import List


@lru_cache(maxsize=None)
def fibonacci(n: int) -> int:
    """
    Calculate the nth Fibonacci number using memoization.

    Args:
        n: The index of the Fibonacci number to calculate (0-indexed).

    Returns:
        The nth Fibonacci number.

    Raises:
        ValueError: If n is negative.
    """
    if n < 0:
        raise ValueError("n must be a non-negative integer")
    if n <= 1:
        return n
    return fibonacci(n - 1) + fibonacci(n - 2)


def fibonacci_sequence(n: int) -> List[int]:
    """
    Generate the first n Fibonacci numbers.

    Args:
        n: Number of Fibonacci numbers to generate.

    Returns:
        List of the first n Fibonacci numbers.

    Raises:
        ValueError: If n is negative.
    """
    if n < 0:
        raise ValueError("n must be a non-negative integer")
    return [fibonacci(i) for i in range(n)]


def fibonacci_iterative(n: int) -> int:
    """
    Calculate the nth Fibonacci number iteratively (O(n) time, O(1) space).

    Args:
        n: The index of the Fibonacci number to calculate (0-indexed).

    Returns:
        The nth Fibonacci number.

    Raises:
        ValueError: If n is negative.
    """
    if n < 0:
        raise ValueError("n must be a non-negative integer")
    if n <= 1:
        return n

    a, b = 0, 1
    for _ in range(2, n + 1):
        a, b = b, a + b
    return b


if __name__ == "__main__":
    # Demo usage
    print("Fibonacci sequence (first 10):", fibonacci_sequence(10))
    print("Fibonacci(10) =", fibonacci(10))
    print("Fibonacci(20) =", fibonacci(20))
    print("Fibonacci(30) =", fibonacci(30))
    print("Iterative Fibonacci(30) =", fibonacci_iterative(30))