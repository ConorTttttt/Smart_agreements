import base64
import copy
from datetime import datetime, timezone
import hashlib
import sys
from pathlib import Path
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'tools'))
from facility_preflight import build, compare, validate_terms, hash_shape


def key(kind,seed):
    core = bytes([seed])*32
    digest = hashlib.blake2b(core, digest_size=16).digest()
    loc = bytes(digest[i]^digest[i+4]^digest[i+8]^digest[i+12] for i in range(4))
    return 'u'+base64.urlsafe_b64encode(bytes([132,kind,36])+core+loc).decode()


def terms():
    return dict(provider=key(32,1),borrower=key(32,2),executor=key(32,3),capacity_minor=10000000,
                commitment_bps=100,borrowing_bps=600,start_timestamp='2027-01-01T00:00:00Z',
                duration_seconds=31536000,service_period_seconds=2592000)


class Preflight(unittest.TestCase):
    def setUp(self):
        example={'roles':[{'ct_role_id':r} for r in ['provider_spender','borrower_spender','borrower_withdrawer']], 'tags':[], 'permissions':{'Default':None}}
        self.expected=build(terms(),key(41,4),example,allow_past=True)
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
            with self.subTest(change=change),self.assertRaises(ValueError): validate_terms(dict(terms(),**change),allow_past=True)

    def test_independent_executor(self):
        for party in ('provider','borrower'):
            t=terms(); t['executor']=t[party]
            with self.assertRaisesRegex(ValueError,'independent executor'): validate_terms(t,allow_past=True)

    def test_expired_live_terms_and_historical_audit(self):
        now=datetime(2028,1,1,tzinfo=timezone.utc)
        with self.assertRaisesRegex(ValueError,'matured'): validate_terms(terms(),now=now)
        self.assertEqual(validate_terms(terms(),allow_past=True),terms())

    def test_location_checksum_bit_flip(self):
        k=key(32,1)
        raw=bytearray(base64.urlsafe_b64decode(k[1:]))
        raw[3]^=1
        bad='u'+base64.urlsafe_b64encode(raw).decode()
        hash_shape(k,b'\x84\x20\x24')
        with self.assertRaisesRegex(ValueError,'checksum'): hash_shape(bad,b'\x84\x20\x24')

    def test_unexpected_agreement_key(self):
        x=dict(self.expected,unexpected_option=True)
        with self.assertRaisesRegex(ValueError,'unexpected record keys'): compare(self.expected,x)
