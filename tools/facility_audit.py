"""Compare trusted record exports with local v0.4.0 source. Not a chain verifier."""
import argparse
import json
from pathlib import Path
import struct
from facility_preflight import build, hash_shape, require, EXAMPLE


def unique_object(pairs):
    out = {}
    for key, value in pairs:
        require(key not in out, f'duplicate JSON key: {key}')
        out[key] = value
    return out


def load(path):
    def reject_constant(value):
        raise ValueError(f'non-JSON number: {value}')
    return json.loads(Path(path).read_text(encoding='utf-8'),
                      object_pairs_hook=unique_object, parse_constant=reject_constant)


def exact(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False)


def unit_enum(value, name):
    # Serde unit variants serialize as strings; old template files use null tags.
    return name if value == name or exact(value) == exact({name: None}) else value


def normal_agreement(value):
    require(isinstance(value, dict), 'agreement export must be an object')
    value = json.loads(exact(value))
    require('permissions' in value and isinstance(value.get('input_rules'), list), 'malformed agreement rules')
    value['permissions'] = unit_enum(value['permissions'], 'Default')
    for rule in value['input_rules']:
        require(isinstance(rule, dict) and 'instruction' in rule, 'malformed input rule')
        rule['instruction'] = unit_enum(rule['instruction'], 'ExecutorProvided')
    return value


def compare_fields(expected, actual, *, allowed_extra=frozenset()):
    require(isinstance(actual, dict), 'record export must be an object')
    unexpected = set(actual) - set(expected) - set(allowed_extra)
    require(not unexpected, f'unexpected record keys: {sorted(unexpected)}')
    for key, value in expected.items():
        require(key in actual and exact(actual[key]) == exact(value), f'record mismatch: {key}')
    if 'author' in actual:
        hash_shape(actual['author'], b'\x84\x20\x24')
    if 'id' in actual:
        hash_shape(actual['id'], b'\x84\x29\x24')
    if 'fulfilled' in actual:
        require(type(actual['fulfilled']) is bool, 'invalid fulfilled metadata')
    if 'published_at' in actual:
        require(isinstance(actual['published_at'], str), 'invalid published_at metadata')


def msgpack_string(text):
    raw = text.encode('utf-8')
    n = len(raw)
    if n <= 31:
        head = bytes([0xa0 | n])
    elif n <= 255:
        head = b'\xd9' + bytes([n])
    elif n <= 65535:
        head = b'\xda' + struct.pack('>H', n)
    else:
        head = b'\xdb' + struct.pack('>I', n)
    return list(head + raw)


def expected_template(template_id, directory):
    directory = Path(directory)
    hash_shape(template_id, b'\x84\x29\x24')
    options = load(directory / 'other_options.json')
    options['permissions'] = unit_enum(options['permissions'], 'Default')
    # Rust RaveTemplate::load reads the UTF-8 file and rmp_serde::to_vec encodes a string.
    script = (directory / 'execution_code.rhai').read_bytes().decode('utf-8')
    require('\r' not in script, 'execution_code.rhai must use LF line endings')
    return dict(id=template_id, title='liquidity_commitment_facility', version='0.4.0', execution_engine='Rhai',
                execution_code=msgpack_string(script), **options,
                **{name: load(directory / (name + '.json')) for name in
                   ('agreement_definition_input', 'runtime_input_signature', 'output_signature')})


def audit(terms, template_id, agreement_id, agreement, template, directory, *, allow_past=False, now=None):
    hash_shape(agreement_id, b'\x84\x29\x24')
    expected = normal_agreement(build(terms, template_id, load(Path(directory) / 'agreements/example_agreement_rules.json'), allow_past=allow_past, now=now))
    expected['id'] = agreement_id
    expected['fulfilled'] = False
    compare_fields(expected, normal_agreement(agreement), allowed_extra={'author','published_at'})
    require(isinstance(template, dict), 'template export must be an object')
    require('permissions' in template and 'execution_engine' in template, 'malformed template export')
    observed = dict(template)
    observed['permissions'] = unit_enum(observed['permissions'], 'Default')
    observed['execution_engine'] = unit_enum(observed['execution_engine'], 'Rhai')
    compare_fields(expected_template(template_id, directory), observed, allowed_extra={'author','published_at'})


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('terms', type=Path)
    p.add_argument('template_id')
    p.add_argument('agreement_id')
    p.add_argument('agreement_export', type=Path)
    p.add_argument('template_export', type=Path)
    p.add_argument('--allow-past', action='store_true', help='Historical audit only')
    a = p.parse_args()
    try:
        audit(load(a.terms), a.template_id, a.agreement_id, load(a.agreement_export),
              load(a.template_export), EXAMPLE.parents[1], allow_past=a.allow_past)
    except (ValueError, KeyError, TypeError, OSError, OverflowError) as e:
        p.exit(2, f'audit refused: {e}\n')
    print('Exports match local code and rules. Independently verify record authenticity, fresh state and conserved unit identity before funding.')


if __name__ == '__main__':
    main()
