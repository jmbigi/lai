from ratelimit import TokenBucket


class FakeClock:
    def __init__(self):
        self.t = 0.0

    def __call__(self):
        return self.t

    def advance(self, dt):
        self.t += dt


def test_starts_full():
    bucket = TokenBucket(5, 1, FakeClock())
    assert bucket.allow(5) is True
    assert bucket.allow(1) is False


def test_refills_over_time():
    clock = FakeClock()
    bucket = TokenBucket(5, 1, clock)
    assert bucket.allow(5) is True
    clock.advance(2)
    assert bucket.allow(2) is True
    assert bucket.allow(1) is False


def test_never_exceeds_capacity():
    clock = FakeClock()
    bucket = TokenBucket(5, 1, clock)
    assert bucket.allow(5) is True
    clock.advance(100)
    assert bucket.allow(5) is True
    assert bucket.allow(1) is False


def test_request_above_capacity_is_denied():
    bucket = TokenBucket(5, 1, FakeClock())
    assert bucket.allow(6) is False


def test_fractional_refill_accumulates():
    clock = FakeClock()
    bucket = TokenBucket(2, 0.5, clock)
    assert bucket.allow(2) is True
    clock.advance(1)
    assert bucket.allow(1) is False
    clock.advance(1)
    assert bucket.allow(1) is True


def test_no_time_no_refill():
    clock = FakeClock()
    bucket = TokenBucket(3, 10, clock)
    assert bucket.allow(3) is True
    assert bucket.allow(3) is False
