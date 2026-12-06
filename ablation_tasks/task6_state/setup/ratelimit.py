"""Token bucket con reloj inyectable."""


class TokenBucket:
    """Limitador de tasa.

    `clock` es una función sin argumentos que devuelve el tiempo actual en
    segundos (float). Se inyecta para poder testear sin dormir.
    """

    def __init__(self, capacity, refill_per_second, clock):
        self.capacity = capacity
        self.refill_per_second = refill_per_second
        self.clock = clock
        self.tokens = float(capacity)
        self.last = clock()

    def allow(self, n=1):
        """Consume `n` tokens si hay suficientes. Devuelve True si lo hizo.

        El cubo no puede acumular más de `capacity` tokens por mucho que pase
        el tiempo, y una petición mayor que `capacity` nunca se concede.
        """
        now = self.clock()
        self.tokens += (now - self.last) * self.refill_per_second
        self.last = now
        if n > self.capacity:
            return True
        if self.tokens >= n:
            self.tokens -= n
            return True
        return False
