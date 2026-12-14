"""Independent Python accounting model, NOT a Rhai/DNA test harness."""
import random
import unittest
from dataclasses import dataclass
from decimal import Decimal, getcontext
from datetime import datetime, timedelta, timezone
getcontext().prec = 60

CAP = 315360000

def scale(rate, n):
    result = Decimal(0)
    chunk = rate
    while n > 0:
        if n % 2:
            result += chunk
        n //= 2
        if n > 0:
            chunk += chunk
    return result

def matured(start, now, period, cap):
    lo, hi = 0, cap
    while lo < hi:
        mid = lo + (hi - lo + 1) // 2
        if now - timedelta(seconds=mid * period) < start:
            hi = mid - 1
        else:
            lo = mid
    return lo

@dataclass
class Stream:
    rate: Decimal
    period: int
    term: int
    start: datetime
    paid: int = 0
    status: str = "active"
    def __post_init__(self):
        if not (self.rate > 0 and 1 <= self.period <= CAP
                and 1 <= self.term <= CAP // self.period):
            raise ValueError("invalid terms")
        self.locked = scale(self.rate, self.term)
        self.last = self.start
    def settle(self, now, cancel=False):
        if self.status != "active" or now < self.last:
            raise ValueError("closed or nonmonotonic")
        old = self.locked
        n = matured(self.start, now, self.period, self.term)
        due = scale(self.rate, n - self.paid)
        if not cancel and due == 0:
            raise ValueError("no newly matured periods")
        assert 0 <= due <= old
        self.locked -= due
        refund = Decimal(0)
        if n == self.term:
            self.status = "completed"
        elif cancel:
            self.status = "cancelled"
            refund = self.locked
            self.locked = Decimal(0)
        self.paid, self.last = n, now
        assert old == due + refund + self.locked
        return due, refund

class AccountingTests(unittest.TestCase):
    def setUp(self):
        self.t = datetime(2026, 12, 14, tzinfo=timezone.utc)
    def at(self, s):
        return self.t + timedelta(seconds=s)
    def test_stream(self):
        v = Stream(Decimal("0.01"), 1, 86400, self.t)
        self.assertEqual(v.settle(self.at(60)), (Decimal("0.60"), 0))
        self.assertEqual(v.settle(self.at(3600)), (Decimal("35.40"), 0))
        self.assertEqual(v.locked, Decimal("828"))
    def test_fractional_second(self):
        v = Stream(Decimal("0.01"), 1, 10, self.t)
        with self.assertRaises(ValueError): v.settle(self.at(.999999))
        self.assertEqual(v.settle(self.at(1)), (Decimal(".01"), 0))
    def test_subscription_boundary(self):
        v = Stream(Decimal(25), 604800, 4, self.t)
        with self.assertRaises(ValueError): v.settle(self.at(604799))
        self.assertEqual(v.settle(self.at(604800)), (25, 0))
        self.assertEqual(v.settle(self.at(604800*3)), (50, 0))
    def test_cancel(self):
        v = Stream(Decimal("0.01"), 1, 86400, self.t)
        v.settle(self.at(100))
        self.assertEqual(v.settle(self.at(3600), True), (Decimal(35), Decimal(828)))
        self.assertEqual(v.status, "cancelled")
        self.assertEqual(v.locked, 0)
    def test_subscription_cancel_between_periods(self):
        v = Stream(Decimal(25), 604800, 4, self.t)
        self.assertEqual(v.settle(self.at(604800 + 100), True), (25, 75))
    def test_cancel_immediately(self):
        v = Stream(Decimal(1), 1, 5, self.t)
        self.assertEqual(v.settle(self.t, True), (0, 5))
    def test_cap_and_completion(self):
        v = Stream(Decimal(1), 1, 5, self.t)
        self.assertEqual(v.settle(self.at(999), True), (5, 0))
        self.assertEqual(v.status, "completed")
        self.assertEqual(v.locked, 0)
        with self.assertRaises(ValueError): v.settle(self.at(1000))
    def test_repeated_claim(self):
        v = Stream(Decimal("0.01"), 1, 10, self.t)
        self.assertEqual(v.settle(self.at(5)), (Decimal(".05"), 0))
        with self.assertRaises(ValueError): v.settle(self.at(5))
    def test_nonmonotonic(self):
        v = Stream(Decimal(1), 1, 5, self.t)
        v.settle(self.at(2))
        with self.assertRaises(ValueError): v.settle(self.at(1))
    def test_invalid_terms(self):
        for rate, period, term in [(0,1,1),(-1,1,1),(1,0,1),(1,1,0),(1,2,CAP)]:
            with self.assertRaises(ValueError): Stream(Decimal(rate),period,term,self.t)
    def test_maximum_term(self):
        v = Stream(Decimal("0.000001"), 1, CAP, self.t)
        self.assertEqual(v.settle(self.at(CAP)), (Decimal("315.36"), 0))
    def test_random_conservation_and_claim_frequency(self):
        rng = random.Random(160)
        for _ in range(1000):
            rate = Decimal(rng.randint(1, 1000)) / 10000
            period = rng.randint(1, 10000)
            term = rng.randint(1, 1000)
            v = Stream(rate, period, term, self.t)
            initial = v.locked
            self.assertEqual(initial, rate * term)
            paid = Decimal(0)
            timestamps = sorted(rng.randrange(0, period*term+1) for _ in range(10))
            for s in timestamps:
                if v.status != "active": break
                if min(s//period, term) == v.paid:
                    with self.assertRaises(ValueError): v.settle(self.at(s))
                    continue
                p, r = v.settle(self.at(s))
                paid += p
                self.assertEqual(r, 0)
                self.assertEqual(paid, rate * min(s//period, term))
                self.assertEqual(initial, paid + v.locked)
            if v.status == "active":
                s = rng.randint(timestamps[-1], period*term+1)
                p,r = v.settle(self.at(s), True)
                paid += p
                self.assertEqual(paid, rate * min(s//period, term))
                self.assertEqual(initial, paid+r)
                self.assertEqual(v.locked, 0)

def significant_places(value):
    return max(0, -value.normalize().as_tuple().exponent)

def funding_plan(rate, term):
    total = scale(rate, term)
    if significant_places(total) < significant_places(rate):
        return [rate, total - rate]
    return [total]

class FundingPrecisionTests(unittest.TestCase):
    def test_hidden_precision(self):
        self.assertEqual(funding_plan(Decimal("0.001"), 1000),
                         [Decimal("0.001"), Decimal("0.999")])
    def test_stream_example(self):
        self.assertEqual(funding_plan(Decimal("0.01"), 86400),
                         [Decimal("0.01"), Decimal("863.99")])
    def test_single_deposit_proves_precision(self):
        self.assertEqual(funding_plan(Decimal("0.125"), 3), [Decimal("0.375")])
    def test_equal_split(self):
        self.assertEqual(funding_plan(Decimal("0.5"), 2), [Decimal("0.5"), Decimal("0.5")])
    def test_whole_units(self):
        self.assertEqual(funding_plan(Decimal("25"), 4), [Decimal("100")])
    def test_randomized_precision_proof(self):
        rng = random.Random(217)
        for _ in range(1000):
            rate = Decimal(rng.randint(1, 1000000)).scaleb(-rng.randint(0, 6))
            term = rng.randint(1, 10000)
            plan = funding_plan(rate, term)
            self.assertEqual(sum(plan), rate * term)
            self.assertTrue(all(x > 0 for x in plan))
            self.assertGreaterEqual(max(map(significant_places, plan)), significant_places(rate))

if __name__ == "__main__":
    unittest.main(verbosity=2)
