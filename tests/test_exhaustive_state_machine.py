"""Bounded reachability check of a ledger/state abstraction, not a proof of Rhai.

All actions in the declared finite alphabet are explored through depth five.
Rejected operations return no successor. Fees use real v0.3 split arithmetic,
checked independently against an unbounded cumulative numerator.
"""
from dataclasses import dataclass, replace
from collections import Counter
import unittest
from test_v03_precision_servicing import split, FULL, DEN, US, YEAR

TERM = YEAR * US
TIMES = (0, TERM//4, TERM//2, 3*TERM//4, TERM, TERM+US)

@dataclass(frozen=True)
class State:
    phase: str = 'unfunded'
    t: int = 0
    seq: int = 0
    p: int = 0
    reserve: int = 0
    fees: int = 0
    paid: int = 0
    hi: int = 0
    lo: int = 0
    due: int = 0
    gross_num: int = 0  # independent exact numerator, before maturity rounding

@dataclass(frozen=True)
class Action:
    op: str
    t: int
    n: int = 0
    consent: str = 'valid'  # abstract genuine, stale, expired, or wrong author


def transition(s, a, cap, cr, br, period):
    if s.phase == 'closed' or a.t < s.t:
        return None
    t = min(a.t, TERM)
    incoming = provider = borrower = 0
    if s.phase == 'unfunded':
        if a.op != 'activate' or a.n != cap or a.consent != 'valid' or t == TERM:
            return None
        incoming = cap
        x = replace(s, phase='active', reserve=cap)
    else:
        if a.op == 'activate':
            return None
        x = s
        if x.phase == 'active':
            rate = cap*cr + x.p*(br-cr)
            cursor = x.t
            def charge(x, dt):
                q,h,l = split(rate,dt,x.hi,x.lo)
                return replace(x,fees=x.fees+q,hi=h,lo=l,
                               gross_num=x.gross_num+rate*dt)
            boundary = t//period*period if period else 0
            if boundary > cursor:
                x = charge(x,boundary-cursor)
                x = replace(x,due=x.fees+x.paid)
                assert x.due == x.gross_num//FULL
                cursor = boundary
            x = charge(x,t-cursor)
            if t == TERM:
                provider = x.reserve
                x = replace(x,phase='overdue',reserve=0,
                            fees=x.fees+int(bool(x.hi or x.lo)),hi=0,lo=0)
        if a.op == 'draw':
            if x.phase != 'active' or a.consent != 'valid' or x.paid < x.due or not 0 < a.n <= x.reserve:
                return None
            borrower = a.n
            x = replace(x,p=x.p+a.n,reserve=x.reserve-a.n)
        elif a.op == 'repay':
            if a.n <= 0:
                return None
            incoming = a.n
            fee = min(a.n,x.fees)
            principal = min(a.n-fee,x.p)
            borrower = a.n-fee-principal
            provider += fee + (principal if x.phase == 'overdue' else 0)
            x = replace(x,p=x.p-principal,fees=x.fees-fee,paid=x.paid+fee,
                        reserve=x.reserve+(principal if x.phase == 'active' else 0))
        elif a.op == 'checkpoint':
            if a.n or t <= min(s.t,TERM):
                return None
        else:
            return None
    if x.phase == 'overdue' and x.p+x.fees == 0:
        x = replace(x,phase='closed')
    x = replace(x,t=a.t,seq=s.seq+1)
    # Safety properties on every accepted edge, including overpayment and maturity.
    assert s.reserve+incoming == x.reserve+provider+borrower
    assert min(provider,borrower,x.reserve,x.p,x.fees,x.paid) >= 0
    assert x.p <= cap and x.reserve <= cap
    assert x.paid >= s.paid and x.due >= s.due and x.due <= x.paid+x.fees
    assert x.paid+x.fees <= (cap*br+9999)//10000
    assert 0 <= x.hi < DEN and 0 <= x.lo < US
    assert x.seq == s.seq+1 and x.t >= s.t
    if x.phase == 'active':
        assert x.reserve+x.p == cap and x.t < TERM
        assert (x.paid+x.fees)*FULL+x.hi*US+x.lo == x.gross_num
    else:
        assert x.reserve == x.hi == x.lo == 0 and x.t >= TERM
        assert x.paid+x.fees == (x.gross_num+FULL-1)//FULL
    if x.phase == 'closed':
        assert x.p == x.fees == 0
    if a.op == 'draw':
        assert a.consent == 'valid' and a.t < TERM and borrower == a.n
    return x


def explore(cap,cr,br,period,depth=5):
    actions = [Action('checkpoint',t,n) for t in TIMES for n in (0,1)]
    actions += [Action(op,t,n) for t in TIMES for op in ('activate','draw','repay')
                for n in range(cap+(cap*br+9999)//10000+2)]
    actions += [Action(op,t,n,c) for t in TIMES for op,n in [('activate',cap),('draw',1)]
                for c in ('stale','expired','wrong-author')]
    seen = {State()}
    layer = seen.copy()
    counts = Counter()
    for _ in range(depth):
        nxt = set()
        for s in layer:
            for a in actions:
                x = transition(s,a,cap,cr,br,period)
                if x is None:
                    counts['rejected'] += 1
                else:
                    counts['accepted'] += 1
                    counts['phase:'+x.phase] += 1
                    if x not in seen:
                        nxt.add(x)
        seen.update(nxt)
        layer = nxt
    counts['states'] = len(seen)
    return counts


class ExhaustiveStateMachine(unittest.TestCase):
    def test_bounded_reachability(self):
        total=Counter()
        for cap,cr,br,period in [(1,0,0,0),(3,100,600,0),
                                 (6,1000,2000,TERM//2),(10,2000,2000,TERM//4)]:
            total.update(explore(cap,cr,br,period))
        self.assertGreater(total['phase:overdue'],0)
        self.assertGreater(total['phase:closed'],0)
        print('finite reachability:',dict(sorted(total.items())))

    def test_bad_consent_and_terminal_closure(self):
        s=transition(State(),Action('activate',0,10),10,0,0,0)
        for c in ('stale','expired','wrong-author'):
            self.assertIsNone(transition(s,Action('draw',0,1,c),10,0,0,0))
        closed=transition(s,Action('checkpoint',TERM),10,0,0,0)
        self.assertEqual(closed.phase,'closed')
        for op in ('activate','draw','repay','checkpoint'):
            self.assertIsNone(transition(closed,Action(op,TERM+US,1),10,0,0,0))

    def test_overdue_no_new_accrual(self):
        s=transition(State(),Action('activate',0,10),10,2000,2000,0)
        s=transition(s,Action('draw',0,10),10,2000,2000,0)
        s=transition(s,Action('checkpoint',TERM),10,2000,2000,0)
        self.assertEqual((s.phase,s.fees),('overdue',2))
        x=transition(s,Action('repay',TERM+US,1),10,2000,2000,0)
        self.assertEqual((x.p,x.fees,x.gross_num),(10,1,s.gross_num))
        self.assertIsNone(transition(x,Action('checkpoint',TERM+2*US),10,2000,2000,0))
