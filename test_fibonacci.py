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

    def test_fibonacci_large_values(self):
        """Test large Fibonacci numbers."""
        assert fibonacci(20) == 6765
        assert fibonacci(30) == 832040
        assert fibonacci(40) == 102334155
        assert fibonacci(50) == 12586269025
        assert fibonacci(60) == 1548008755920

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