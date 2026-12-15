"""Independent economic reference, NOT a Rhai or conductor test."""
from dataclasses import dataclass
from fractions import Fraction

YEAR = 365 * 86400
DEN = YEAR * 10000

@dataclass
class Facility:
    cap: int = 10_000_000
    cr: int = 100
    br: int = 600
    term: int = YEAR
    reserve: int = 10_000_000
    principal: int = 0
    fees: int = 0
    remainder: int = 0
    elapsed: int = 0
    status: str = 'active'
    paid_provider: int = 0
    fees_paid_total: int = 0
    last_actual: int = 0
    last_refund: int = 0

    def step(self, t, op='checkpoint', n=0):
        import copy
        x = copy.copy(self)
        assert x.status != 'closed' and t >= x.last_actual
        x.last_actual = t
        t = min(t, x.term)
        x.last_refund = 0
        old = x.reserve
        payout = 0
        draw = 0
        if x.status == 'active':
            q = ((x.cap-x.principal)*x.cr + x.principal*x.br)*(t-x.elapsed) + x.remainder
            f, x.remainder = divmod(q, DEN)
            x.fees += f
            if t == x.term:
                x.fees += bool(x.remainder)
                x.remainder = 0
                payout += x.reserve
                x.reserve = 0
                x.status = 'overdue'
        if op == 'draw':
            assert x.status == 'active' and 0 < n <= x.reserve
            x.reserve -= n
            x.principal += n
            draw = n
        elif op == 'repay':
            assert 0 < n <= 120_000_000
            applied = min(n, x.fees+x.principal)
            x.last_refund = n-applied
            draw = x.last_refund
            f = min(x.fees, applied)
            x.fees -= f
            x.fees_paid_total += f
            p = applied-f
            x.principal -= p
            payout += f
            if x.status == 'active': x.reserve += p
            else: payout += p
        else: assert op == 'checkpoint' and n == 0
        if x.status == 'overdue' and not (x.principal or x.fees): x.status = 'closed'
        x.elapsed = t
        assert old+(n if op=='repay' else 0) == x.reserve+payout+draw
        assert x.reserve+x.principal == x.cap if x.status == 'active' else x.reserve == 0
        assert x.fees + x.fees_paid_total <= (x.cap*x.br+9999)//10000
        x.paid_provider += payout
        self.__dict__.update(x.__dict__)
        return payout, draw
