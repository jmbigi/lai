def fibonacci(n):
    memo = {}

    def fib(n):
        if n in memo:
            return memo[n]
        if n <= 1:
            return n
        memo[n] = fib(n - 1) + fib(n - 2)
        return memo[n]

    return fib(n)


def fibonacci_sequence(n):
    return [fibonacci(i) for i in range(n + 1)]


def fibonacci_iterative(n):
    a, b = 0, 1
    result = []
    for _ in range(n + 1):
        result.append(a)
        a, b = b, a + b
    return result
