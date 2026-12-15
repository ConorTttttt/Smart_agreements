import json
from pathlib import Path
import tempfile
import unittest
from test_v03_preflight import key, terms
from facility_preflight import build, compare
from facility_audit import audit, expected_template, load, msgpack_string, normal_agreement


class ExportAudit(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.d = Path(self.tmp.name)
        (self.d / 'agreements').mkdir()
        self.example = {'roles': [{'ct_role_id': r} for r in ('provider_spender', 'borrower_spender', 'borrower_withdrawer')], 'tags': [], 'permissions': {'Default': None}}
        (self.d / 'agreements/example_agreement_rules.json').write_text(json.dumps(self.example))
        (self.d / 'other_options.json').write_text(json.dumps(dict(one_time_run=False, aggregate_execution=True, permissions={'Default': None}, tags=[])))
        (self.d / 'execution_code.rhai').write_bytes(b'return #{};\n')
        for name in ('agreement_definition_input', 'runtime_input_signature', 'output_signature'):
            (self.d / (name + '.json')).write_text('{"type":"object"}')
        self.t = terms()
        self.ct_id, self.sa_id = key(41, 4), key(41, 5)
        self.sa = normal_agreement(build(self.t, self.ct_id, self.example, allow_past=True))
        self.sa.update(id=self.sa_id, fulfilled=False)
        self.ct = expected_template(self.ct_id, self.d)

    def verify(self):
        audit(self.t, self.ct_id, self.sa_id, self.sa, self.ct, self.d, allow_past=True)

    def test_canonical_engine_export(self):
        self.verify()

    def test_old_enum_representation(self):
        self.sa['permissions'] = {'Default': None}
        self.sa['input_rules'][-1]['instruction'] = {'ExecutorProvided': None}
        self.ct['execution_engine'] = {'Rhai': None}
        self.verify()

    def test_mutated_template_code(self):
        self.ct['execution_code'][-1] ^= 1
        with self.assertRaisesRegex(ValueError, 'execution_code'): self.verify()

    def test_mutated_template_option(self):
        self.ct['aggregate_execution'] = False
        with self.assertRaisesRegex(ValueError, 'aggregate_execution'): self.verify()

    def test_bool_not_integer(self):
        self.ct['aggregate_execution'] = 1
        with self.assertRaisesRegex(ValueError, 'aggregate_execution'): self.verify()

    def test_float_not_integer(self):
        self.sa['input_rules'][3]['instruction']['Fixed']['capacity_minor'] = 10000000.0
        with self.assertRaisesRegex(ValueError, 'input_rules'): self.verify()

    def test_wrong_agreement_identity(self):
        self.sa['id'] = key(41, 7)
        with self.assertRaisesRegex(ValueError, 'id'): self.verify()

    def test_fulfilled_agreement(self):
        self.sa['fulfilled'] = True
        with self.assertRaisesRegex(ValueError, 'fulfilled'): self.verify()

    def test_duplicate_json_key(self):
        p = self.d / 'bad.json'; p.write_text('{"a":1,"a":2}')
        with self.assertRaisesRegex(ValueError, 'duplicate JSON key'): load(p)

    def test_nonfinite(self):
        p = self.d / 'bad.json'; p.write_text('{"a":NaN}')
        with self.assertRaisesRegex(ValueError, 'non-JSON number'): load(p)

    def test_msgpack_string_boundaries(self):
        for n, prefix in [(0,[0xa0]),(31,[0xbf]),(32,[0xd9,32]),(255,[0xd9,255]),(256,[0xda,1,0]),(65536,[0xdb,0,1,0,0])]:
            self.assertEqual(msgpack_string('x'*n),prefix+[120]*n)
        self.assertEqual(msgpack_string('é'),[0xa2,0xc3,0xa9])

    def test_existing_preflight_comparison(self):
        expected = build(self.t, self.ct_id, self.example, allow_past=True)
        compare(expected, self.sa)
        self.sa['input_rules'][3]['instruction']['Fixed']['capacity_minor'] = 10000000.0
        with self.assertRaises(ValueError): compare(expected, self.sa)

    def test_unexpected_export_keys(self):
        self.ct['unexpected_option']=True
        with self.assertRaisesRegex(ValueError,'unexpected record keys'): self.verify()
        del self.ct['unexpected_option']
        self.sa['unexpected_option']=True
        with self.assertRaisesRegex(ValueError,'unexpected record keys'): self.verify()

    def test_title_mismatch(self):
        self.ct['title']='not the reviewed title'
        with self.assertRaisesRegex(ValueError,'title'): self.verify()

    def test_crlf_refused(self):
        (self.d / 'execution_code.rhai').write_bytes(b'return #{};\r\n')
        with self.assertRaisesRegex(ValueError,'LF line endings'): self.verify()
