"""Cross-check v0.3 fee model against an independent unbounded ledger oracle."""
import random
import unittest
from dataclasses import replace
from test_v03_precision_servicing import Facility, FULL, US, YEAR


class Oracle:
    def __init__(self, f):
        self.cap, self.cr, self.br, self.term, self.period = f.cap, f.cr, f.br, f.term, f.period
        self.t = f.t
        self.p = self.fees_paid = self.numerator = self.due = 0
        self.reserve = self.cap
        self.provider_out = self.borrower_out = self.borrower_in = 0
        self.mature = False

    def step(self, t, op, n):
        assert self.t <= t <= self.term
        assert not self.mature
        rate = self.cap*self.cr + self.p*(self.br-self.cr)
        b = t//self.period*self.period if self.period else 0
        if b > self.t:
            self.due = (self.numerator + rate*(b-self.t))//FULL
        self.numerator += rate*(t-self.t)
        self.t = t
        gross = self.numerator//FULL
        if t == self.term:
            gross = (self.numerator+FULL-1)//FULL
            self.provider_out += self.reserve
            self.reserve = 0
            self.mature = True
        fees = gross-self.fees_paid
        if op == 'draw':
            assert not self.mature and self.fees_paid >= self.due and 0 < n <= self.reserve
            self.reserve -= n
            self.p += n
            self.borrower_out += n
        elif op == 'repay':
            self.borrower_in += n
            fee_paid = min(fees,n)
            principal = min(n-fee_paid,self.p)
            self.fees_paid += fee_paid
            self.provider_out += fee_paid
            self.p -= principal
            if self.mature:
                self.provider_out += principal
            else:
                self.reserve += principal
            self.borrower_out += n-fee_paid-principal
        else:
            assert op == 'checkpoint'
        assert self.cap+self.borrower_in == self.reserve+self.provider_out+self.borrower_out
        if not self.mature:
            assert self.reserve+self.p == self.cap
        return gross-self.fees_paid


class CombinedLifecycle(unittest.TestCase):
    def test_randomised_combined_lifecycle(self):
        rng = random.Random(6301)
        for _ in range(200):
            cap = rng.randint(1,100_000_000)
            br = rng.randint(0,2000)
            cr = rng.randint(0,br)
            period = rng.choice([0,60*US,86400*US,30*86400*US])
            term = YEAR*US
            f = Facility(cap=cap,cr=cr,br=br,period=period,term=term,t=rng.randrange(term//10))
            oracle = Oracle(f)
            times = sorted(rng.randrange(f.t,term) for _ in range(80)) + [term]
            for t in times:
                op = rng.choice(['draw','repay','checkpoint'])
                n = rng.randint(1,max(1,cap-f.p)) if op == 'draw' else rng.randint(1,120_000_000)
                if t == term or (op == 'checkpoint' and t == f.t):
                    op = 'repay'
                if op == 'draw':
                    rate = cap*cr + oracle.p*(br-cr)
                    boundary = t//period*period if period else 0
                    due = ((oracle.numerator + rate*(boundary-oracle.t))//FULL
                           if boundary > oracle.t else oracle.due)
                    eligible = oracle.fees_paid >= due and n <= oracle.reserve
                    if eligible:
                        candidate = f.step(t,op,n)
                    else:
                        with self.assertRaises(AssertionError): f.step(t,op,n)
                        op = 'repay'
                        n = rng.randint(1,120_000_000)
                        candidate = f.step(t,op,n)
                else:
                    candidate = f.step(t,op,n)
                fees = oracle.step(t,op,n)
                f = candidate
                self.assertEqual((f.p,f.paid,f.fees,f.due),(oracle.p,oracle.fees_paid,fees,oracle.due))
                remainder = 0 if t == term else oracle.numerator % FULL
                self.assertEqual(f.hi*US+f.lo,remainder)
                self.assertLessEqual(f.fees+f.paid,(cap*br+9999)//10000)
            self.assertTrue(oracle.mature)
            self.assertEqual(oracle.reserve,0)

    def test_rejected_draw_is_atomic_in_reference_model(self):
        f = Facility()
        saved = replace(f)
        with self.assertRaises(AssertionError): f.step(f.period,'draw',1)
        self.assertEqual(f,saved)

    def test_full_draw_at_maximum_rate_and_maturity(self):
        f = Facility(cap=100_000_000,cr=2000,br=2000,period=0)
        oracle = Oracle(f)
        f = f.step(0,'draw',f.cap)
        oracle.step(0,'draw',f.cap)
        f = f.step(f.term,'repay',120_000_000)
        fees = oracle.step(f.term,'repay',120_000_000)
        self.assertEqual((f.p,f.fees,fees,oracle.provider_out,oracle.reserve),(0,0,0,120_000_000,0))
