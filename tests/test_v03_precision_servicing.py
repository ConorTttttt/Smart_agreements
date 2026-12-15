"""Independent v0.3 arithmetic and fee-servicing oracle; not a Rhai runtime test."""
import random
import unittest
from datetime import datetime, timedelta
from dataclasses import dataclass, replace

US = 1_000_000
YEAR = 31_536_000
DEN = YEAR * 10_000
FULL = DEN * US
MAX_I64 = (1 << 63) - 1


def elapsed_us(start, now, term):
    delta = datetime.fromisoformat(now) - datetime.fromisoformat(start)
    assert delta >= timedelta(0)
    return min(term * US, (delta.days * 86400 + delta.seconds) * US + delta.microseconds)


def split(rate, dt, high_rem, low_rem):
    assert 0 <= rate <= 200_000_000_000 and 0 <= dt <= YEAR * US
    low = rate * (dt % US) + low_rem
    high = rate * (dt // US) + high_rem + low // US
    assert 0 <= low <= MAX_I64 and 0 <= high <= MAX_I64
    return high // DEN, high % DEN, low % US


@dataclass(frozen=True)
class Facility:
    cap: int = 10_000_000
    cr: int = 100
    br: int = 600
    period: int = 30 * 86400 * US
    term: int = YEAR * US
    t: int = 0
    p: int = 0
    fees: int = 0
    paid: int = 0
    hi: int = 0
    lo: int = 0
    boundary: int = 0
    due: int = 0

    def step(self, t, op='checkpoint', n=0):
        assert self.t <= t <= self.term
        x = self
        rate = (x.cap-x.p)*x.cr+x.p*x.br
        def accrue(x, to):
            q,h,l = split(rate,to-x.t,x.hi,x.lo)
            return replace(x,t=to,fees=x.fees+q,hi=h,lo=l)
        if x.period:
            b=t//x.period*x.period
            if b>x.t:
                x=accrue(x,b)
                x=replace(x,boundary=b,due=x.fees+x.paid)
        x=accrue(x,t)
        if t==x.term and (x.hi or x.lo):
            x=replace(x,fees=x.fees+1,hi=0,lo=0)
        if op=='draw':
            assert t<x.term and x.paid>=x.due and 0<n<=x.cap-x.p
            x=replace(x,p=x.p+n)
        elif op=='repay':
            assert n>0
            f=min(n,x.fees)
            x=replace(x,fees=x.fees-f,paid=x.paid+f,p=x.p-min(n-f,x.p))
        else:
            assert op=='checkpoint' and t>self.t
        assert x.due<=x.fees+x.paid<=(x.cap*x.br+9999)//10000
        return x


class Precision(unittest.TestCase):
    def test_canonical_offsets_and_fraction_rollover(self):
        self.assertEqual(elapsed_us('2027-01-01T00:00:00.900000Z','2027-01-01T01:00:01.100000+01:00',1),200000)
        self.assertEqual(elapsed_us('2027-01-01T00:00:00Z','2027-01-01T00:00:00.000001Z',1),1)
        self.assertEqual(elapsed_us('2027-01-01T00:00:00Z','2027-01-01T00:00:01.000001Z',1),US)
    def test_max_bound(self):
        self.assertEqual(split(200_000_000_000,YEAR*US,DEN-1,US-1),(20_000_000,DEN-1,US-1))
    def test_split_matches_big_integer_oracle(self):
        rng=random.Random(404)
        for _ in range(20000):
            rate=rng.randrange(200_000_000_001); dt=rng.randrange(YEAR*US+1)
            h=rng.randrange(DEN); l=rng.randrange(US)
            q,rem=divmod(rate*dt+h*US+l,FULL)
            self.assertEqual(split(rate,dt,h,l),(q,rem//US,rem%US))
    def test_subsecond_cycle_is_charged(self):
        f=Facility(period=0).step(100,'draw',10_000_000).step(900000,'repay',10_000_000)
        actual=(f.fees+f.paid)*FULL+f.hi*US+f.lo
        self.assertEqual(actual,10_000_000*100*100+10_000_000*600*899900)
    def test_partition_independence(self):
        f=Facility(period=0); g=f.step(YEAR*US)
        for t in [1,US-1,US+1,123456789,YEAR*US]: f=f.step(t)
        self.assertEqual((f.fees,f.hi,f.lo),(g.fees,g.hi,g.lo))


class Servicing(unittest.TestCase):
    def test_arrears_suspend_and_repayment_cures(self):
        f=Facility(); t=f.period
        with self.assertRaises(AssertionError): f.step(t,'draw',1)
        f=f.step(t); self.assertGreater(f.due,0)
        f=f.step(t,'repay',f.due-1)
        with self.assertRaises(AssertionError): f.step(t,'draw',1)
        f=f.step(t,'repay',1).step(t,'draw',1); self.assertEqual(f.p,1)
    def test_many_missed_periods_same_as_checkpoints(self):
        f=Facility(); t=5*f.period+123456
        a=f.step(t); b=f
        for k in range(1,6): b=b.step(k*f.period)
        b=b.step(t); self.assertEqual(a,b)
    def test_prepayment_counts_toward_due(self):
        f=Facility(); t=f.period
        f=f.step(t-1); f=f.step(t-1,'repay',f.fees)
        f=f.step(t); self.assertLessEqual(f.due-f.paid,1)
    def test_disabled_servicing(self):
        f=Facility(period=0).step(30*86400*US,'draw',1)
        self.assertEqual(f.due,0); self.assertGreater(f.fees,0)
    def test_late_activation_no_retroactive_charges(self):
        f=Facility(t=40*86400*US); f=f.step(60*86400*US)
        self.assertEqual(f.due,10_000_000*100*20//(365*10000))
    def test_noop_checkpoint_refused(self):
        with self.assertRaises(AssertionError): Facility().step(0)
    def test_maturity_rounds_once(self):
        f=Facility(cap=1,term=1,period=0).step(1)
        self.assertEqual((f.fees,f.hi,f.lo),(1,0,0))


if __name__ == '__main__': unittest.main()
