import unittest
import random
from fractions import Fraction
from reference_model import Facility, YEAR, DEN

class FacilityTests(unittest.TestCase):
    def test_unused(self):
        f=Facility(); self.assertEqual(f.step(YEAR),(10_000_000,0)); self.assertEqual(f.fees,100_000)
        f.step(YEAR,'repay',100_000); self.assertEqual(f.status,'closed')
    def test_full_draw(self):
        f=Facility(); f.step(0,'draw',f.cap); f.step(YEAR); self.assertEqual(f.fees,600_000)
    def test_partial(self):
        f=Facility(); f.step(0,'draw',4_000_000); f.step(YEAR); self.assertEqual(f.fees,300_000)
    def test_revolve(self):
        f=Facility(); f.step(0,'draw',4_000_000); f.step(0,'repay',2_000_000); self.assertEqual(f.reserve,8_000_000); f.step(0,'draw',8_000_000); self.assertEqual(f.principal,f.cap)
    def test_fee_priority(self):
        f=Facility(); f.step(0,'draw',4_000_000); f.step(YEAR//2); self.assertEqual(f.fees,150_000); f.step(YEAR//2,'repay',1_150_000); self.assertEqual((f.principal,f.reserve,f.fees),(3_000_000,7_000_000,0))
    def test_maturity_and_late_payment(self):
        f=Facility(); f.step(0,'draw',4_000_000); self.assertEqual(f.step(YEAR),(6_000_000,0)); self.assertEqual(f.status,'overdue'); f.step(YEAR+86400,'repay',4_300_000); self.assertEqual(f.status,'closed')
    def test_reject_overdraw(self):
        f=Facility(); self.assertRaises(AssertionError,f.step,0,'draw',f.cap+1); self.assertEqual(f.reserve,f.cap)
    def test_reject_overpayment(self):
        f=Facility(); self.assertRaises(AssertionError,f.step,0,'repay',1); self.assertEqual(f.reserve,f.cap)
    def test_reject_maturity_draw(self):
        f=Facility(); self.assertRaises(AssertionError,f.step,YEAR,'draw',1); self.assertEqual(f.status,'active')
    def test_checkpoint_frequency(self):
        a=Facility(); b=Facility(); a.step(0,'draw',1234567); b.step(0,'draw',1234567)
        for t in range(1,YEAR,123456): a.step(t)
        a.step(YEAR); b.step(YEAR); self.assertEqual(a.fees,b.fees)
    def test_rounding_and_max(self):
        f=Facility(cap=1,reserve=1,term=1); f.step(1); self.assertEqual(f.fees,1)
        f=Facility(cap=100_000_000,reserve=100_000_000,cr=2000,br=2000); f.step(YEAR); self.assertEqual(f.fees,20_000_000)
    def test_randomised_conservation_and_exact_accrual(self):
        rng=random.Random(27)
        for _ in range(100):
            f=Facility(); due=Fraction(0); last=0
            for t in sorted(rng.randrange(YEAR) for _ in range(40)):
                due+=Fraction(((f.cap-f.principal)*f.cr+f.principal*f.br)*(t-last),DEN)
                f.step(t); self.assertEqual(Fraction(f.fees)+Fraction(f.remainder,DEN),due)
                if f.reserve and rng.randrange(2): f.step(t,'draw',rng.randint(1,f.reserve))
                elif f.principal:
                    pay=rng.randint(1,f.principal+f.fees); f.step(t,'repay',pay); due-=min(pay,int(due))
                last=t
            due+=Fraction(((f.cap-f.principal)*f.cr+f.principal*f.br)*(YEAR-last),DEN)
            f.step(YEAR); self.assertEqual(f.fees,-(-due.numerator//due.denominator))

if __name__=='__main__': unittest.main()
