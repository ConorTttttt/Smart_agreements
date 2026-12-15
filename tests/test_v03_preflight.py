import base64
import copy
import sys
from pathlib import Path
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'tools'))
from facility_preflight import build, compare, validate_terms


def key(kind,seed):
    return 'u'+base64.urlsafe_b64encode(bytes([132,kind,36])+bytes([seed])*36).decode()


def terms():
    return dict(provider=key(32,1),borrower=key(32,2),executor=key(32,3),capacity_minor=10000000,
                commitment_bps=100,borrowing_bps=600,start_timestamp='2027-01-01T00:00:00Z',
                duration_seconds=31536000,service_period_seconds=2592000)


class Preflight(unittest.TestCase):
    def setUp(self):
        example={'roles':[{'ct_role_id':r} for r in ['provider_spender','borrower_spender','borrower_withdrawer']], 'tags':[], 'permissions':{'Default':None}}
        self.expected=build(terms(),key(41,4),example)
    def test_correct(self):
        compare(self.expected,dict(self.expected,id=key(41,5)))
    def test_wrong_rule(self):
        x=copy.deepcopy(self.expected); x['input_rules'][4]['instruction']={'ExecutorProvided':None}
        with self.assertRaises(ValueError): compare(self.expected,x)
    def test_wrong_executor(self):
        x=copy.deepcopy(self.expected); x['executor_rules']={'Any':None}
        with self.assertRaises(ValueError): compare(self.expected,x)
    def test_wrong_template(self):
        x=copy.deepcopy(self.expected); x['code_template_id']=key(41,6)
        with self.assertRaises(ValueError): compare(self.expected,x)
    def test_any_role(self):
        x=copy.deepcopy(self.expected); x['roles'][0]['qualification']={'Any':None}
        with self.assertRaises(ValueError): compare(self.expected,x)
    def test_bad_terms(self):
        for change in [dict(capacity_minor=True),dict(borrowing_bps=99),dict(service_period_seconds=1),dict(service_period_seconds=31536001),dict(provider=key(41,1)),dict(start_timestamp='2027-02-30T00:00:00Z')]:
            with self.subTest(change=change),self.assertRaises(ValueError): validate_terms(dict(terms(),**change))
