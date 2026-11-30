"""Unit tests for Fibonacci implementation."""

import pytest
from fibonacci import fibonacci, fibonacci_sequence, fibonacci_iterative


class TestFibonacci:
    """Tests for the memoized recursive fibonacci function."""

    def test_fibonacci_base_cases(self):
        """Test base cases: fib(0) = 0, fib(1) = 1."""
        assert fibonacci(0) == 0
        assert fibonacci(1) == 1

    def test_fibonacci_small_values(self):
        """Test small Fibonacci numbers."""
        assert fibonacci(2) == 1
        assert fibonacci(3) == 2
        assert fibonacci(4) == 3
        assert fibonacci(5) == 5
        assert fibonacci(6) == 8
        assert fibonacci(7) == 13
        assert fibonacci(8) == 21
        assert fibonacci(9) == 34
        assert fibonacci(10) == 55

    def test_fibonacci_larger_values(self):
        """Test larger Fibonacci numbers."""
        assert fibonacci(15) == 610
        assert fibonacci(20) == 6765
        assert fibonacci(25) == 75025
        assert fibonacci(30) == 832040

    def test_fibonacci_negative_raises(self):
        """Test that negative input raises ValueError."""
        with pytest.raises(ValueError, match="non-negative"):
            fibonacci(-1)
        with pytest.raises(ValueError, match="non-negative"):
            fibonacci(-10)


class TestFibonacciSequence:
    """Tests for the fibonacci_sequence function."""

    def test_sequence_zero(self):
        """Test sequence of length 0."""
        assert fibonacci_sequence(0) == []

    def test_sequence_one(self):
        """Test sequence of length 1."""
        assert fibonacci_sequence(1) == [0]

    def test_sequence_five(self):
        """Test sequence of length 5."""
        assert fibonacci_sequence(5) == [0, 1, 1, 2, 3]

    def test_sequence_ten(self):
        """Test sequence of length 10."""
        assert fibonacci_sequence(10) == [0, 1, 1, 2, 3, 5, 8, 13, 21, 34]

    def test_sequence_negative_raises(self):
        """Test that negative input raises ValueError."""
        with pytest.raises(ValueError, match="non-negative"):
            fibonacci_sequence(-1)


class TestFibonacciIterative:
    """Tests for the iterative fibonacci function."""

    def test_iterative_base_cases(self):
        """Test base cases for iterative version."""
        assert fibonacci_iterative(0) == 0
        assert fibonacci_iterative(1) == 1

    def test_iterative_matches_recursive(self):
        """Test that iterative matches recursive for various values."""
        for n in range(30):
            assert fibonacci_iterative(n) == fibonacci(n), f"Mismatch at n={n}"

    def test_iterative_larger_values(self):
        """Test iterative with larger values."""
        assert fibonacci_iterative(30) == 832040
        assert fibonacci_iterative(40) == 102334155
        assert fibonacci_iterative(50) == 12586269025

    def test_iterative_negative_raises(self):
        """Test that negative input raises ValueError."""
        with pytest.raises(ValueError, match="non-negative"):
            fibonacci_iterative(-1)


class TestMemoization:
    """Tests to verify memoization is working."""

    def test_memoization_caches_results(self):
        """Test that repeated calls use cached results."""
        # Clear cache first
        fibonacci.cache_clear()

        # First call should compute
        result1 = fibonacci(20)
        assert result1 == 6765

        # Second call should use cache (we can't directly test this,
        # but we can verify the result is correct and fast)
        result2 = fibonacci(20)
        assert result2 == 6765

    def test_cache_info(self):
        """Test cache info is available."""
        fibonacci.cache_clear()
        fibonacci(10)
        fibonacci(10)
        info = fibonacci.cache_info()
        assert info.hits >= 1
        assert info.misses >= 1


if __name__ == "__main__":
    pytest.main([__file__, "-v"])