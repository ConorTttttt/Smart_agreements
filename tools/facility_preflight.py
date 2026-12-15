"""Create and compare a facility rule set before funding; not an on-chain verifier."""
import argparse
import base64
from datetime import datetime, timedelta, timezone
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
EXAMPLE = ROOT / 'library/liquidity_commitment_facility/agreements/example_agreement_rules.json'
KEYS = {'provider','borrower','executor','capacity_minor','commitment_bps','borrowing_bps','start_timestamp','duration_seconds','service_period_seconds'}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def hash_shape(value, prefix):
    require(isinstance(value,str) and re.fullmatch(r'u[A-Za-z0-9_-]{52}',value), 'invalid HoloHash encoding')
    raw=base64.urlsafe_b64decode(value[1:])
    require(len(raw)==39 and raw[:3]==prefix, 'incorrect HoloHash type')
    require(raw[35:] == dht_location(raw[3:35]), 'invalid HoloHash location checksum')


def dht_location(core):
    # holo_hash 0.7.1, encode.rs: BLAKE2b-128, four-way XOR fold.
    require(len(core) == 32, 'invalid HoloHash core length')
    digest = hashlib.blake2b(core, digest_size=16).digest()
    return bytes(digest[i] ^ digest[i+4] ^ digest[i+8] ^ digest[i+12] for i in range(4))


def validate_terms(terms, *, allow_past=False, now=None):
    require(isinstance(terms,dict) and set(terms)==KEYS,'exact terms fields required')
    for field in ('provider','borrower','executor'):
        hash_shape(terms[field],b'\x84\x20\x24')
    require(terms['provider']!=terms['borrower'],'distinct provider and borrower required')
    require(terms['executor'] not in (terms['provider'], terms['borrower']), 'independent executor required')
    def bound(key,lo,hi):
        v=terms[key]
        require(type(v) is int and lo<=v<=hi, f'invalid {key}')
    bound('capacity_minor',1,100_000_000)
    bound('duration_seconds',1,31_536_000)
    bound('commitment_bps',0,2000)
    bound('borrowing_bps',terms['commitment_bps'],2000)
    bound('service_period_seconds',0,terms['duration_seconds'])
    require(terms['service_period_seconds']==0 or terms['service_period_seconds']>=60,'service period must be zero or >=60 seconds')
    t=terms['start_timestamp']
    require(isinstance(t,str) and re.fullmatch(r'\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,6})?(Z|[+-]\d{2}:\d{2})',t),'RFC3339 microsecond timestamp required')
    start = datetime.fromisoformat(t[:-1] + '+00:00' if t.endswith('Z') else t)
    maturity = start + timedelta(seconds=terms['duration_seconds'])
    if not allow_past:
        require(maturity > (now if now is not None else datetime.now(timezone.utc)), 'facility already matured')
    return terms.copy()


def build(terms, template_hash, example, *, allow_past=False, now=None):
    terms=validate_terms(terms, allow_past=allow_past, now=now)
    hash_shape(template_hash,b'\x84\x29\x24')
    out=json.loads(json.dumps(example))
    out['title']='Liquidity Commitment Facility v0.4.0'
    out['version']='0.4.0'
    out['code_template_id']=template_hash
    out['executor_rules']={'AuthorizedExecutor':terms['executor']}
    out['input_rules']=[
        {'name':'provider_spender_allocations','instruction':{'ProvidedBy':'provider_spender'}},
        {'name':'borrower_spender_allocations','instruction':{'ProvidedBy':'borrower_spender'}},
        {'name':'borrower_withdrawer','instruction':{'ProvidedBy':'borrower_withdrawer'}},
        {'name':'terms','instruction':{'Fixed':terms}},
        {'name':'previous_execution','instruction':{'Custom':'GetPreviousExecution'}},
        {'name':'operation','instruction':{'ExecutorProvided':None}},
    ]
    owners={'provider_spender':terms['provider'],'borrower_spender':terms['borrower'],'borrower_withdrawer':terms['borrower']}
    require([r['ct_role_id'] for r in out['roles']]==list(owners),'unexpected example roles')
    for role in out['roles']:
        role['qualification']={'Authorized':[owners[role['ct_role_id']]]}
    return out


def compare(expected, published):
    from facility_audit import normal_agreement, compare_fields
    compare_fields(normal_agreement(expected), normal_agreement(published),
                   allowed_extra={'id','author','published_at','fulfilled'})


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('terms',type=Path)
    parser.add_argument('template_hash',help='Independently verified on-chain CodeTemplate ActionHash')
    parser.add_argument('--published',type=Path,help='Freshly retrieved published agreement JSON object')
    parser.add_argument('--allow-past',action='store_true',help='Historical audit only; cannot be used to generate a fresh expired agreement')
    args=parser.parse_args()
    try:
        require(not args.allow_past or args.published is not None, '--allow-past requires --published')
        from facility_audit import load
        expected=build(load(args.terms),args.template_hash,load(EXAMPLE),allow_past=args.allow_past)
        if args.published:
            compare(expected,load(args.published))
            print('Agreement configuration matches; use facility_audit.py for template bytes, and independently verify chain records and unit definitions.')
        else:
            print(json.dumps(expected,indent=2))
    except (ValueError,KeyError,TypeError,OSError,OverflowError) as e:
        parser.exit(2,f'preflight rejected: {e}\n')


if __name__=='__main__': main()
