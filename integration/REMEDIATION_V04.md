# Liquidity Commitment Facility v0.4.0: remediation candidate

**Release decision: BLOCKED. No real funds.** This is a source-level response to the v0.3.0 Gemini audit. New agreements only: state_version 4 adds consent_seq and deliberately refuses older state. Do not hot-replace a funded agreement. The underlying unsecured credit economics, fee formula, maturity ceiling, source accounting and monetary bounds are unchanged.

Pinned Unyt application: 5df508cf45b305ff94bf37577b9fc22d78cdf913 (v1.0.3). Pinned smart_agreement_library gitlink: b1b5b60cf1f917b8871d283f1832897b77ef3e47. No upstream files or engine code changed. Native Rhai, WASM and conductor tests have not been compiled or executed. Previous Python statistics are historical model evidence, not evidence of v0.4 execution.

## Finding disposition

| ID | Source-level disposition |
|---|---|
| C-1 | Replaced both map property length accesses with len(); guarded map types and optional lock keys. Added regression for a map containing a deceptive len key. |
| C-2 | Retained allocation assembly. Pinned integrity create.rs Rules 6/7 (235–310, 690–752, 835–865) allow immediate predecessor ID and count prior lock automatically. RAVEOutput get_unique_sources/get_receivers (90–120) deduplicate shared sources and omit name-only allocations from deposit recipients. Source semantics are supported; conductor conservation, notification and receipt tests remain mandatory. |
| C-3 | Rejected links for irrelevant roles are left parked, not consumed or deleted. Output is independent of rejected links; native test checks filtered replay equality, and conductor fixture exercises pending draw and stale command. Multiple commands for activation/draw or oversize selected batches still require explicit selection. |
| C-4 | Full serialized RAVEOutput validation, checked_at for subsecond positive cases, role parser regression, true full refund. Pinned upstream tests/mod.rs (185–230) uses the same typed action construction; no speculative constructor rewrite. Native compile still unverified. |
| H-1 | Require distinct executor key in Rhai and tooling. Separate consent_seq from seq: only activation/draw/repay advance consent generation; checkpoint leaves it unchanged. The executor can still censor, fail or fork. Independence of identity is not proof of independence of control. Engine recovery remains a release blocker. |
| H-2 | Retained unsecured contract semantics. No late accrual, no collateral, no enforced collection. Once fully drawn, arrears suspension is not credit protection. Credit underwriting and legal enforceability are prerequisites for any future deployment; stronger product economics need a separate specification and audit. |
| H-3 | Pinned validator supports const, additionalProperties, uniqueItems and nested union type arrays. It rejects tuple items in generic schema validation, while AgreementDefInput::get_expected_roles specifically expects tuple items and const descriptors. Keep role descriptor and test the actual role parser. Serialized RAVEOutput includes null credit_limit/locked; updated full output schema to allow those, require cent-exact representations and forbid non-null credit_limit. Actual validator and ZFuel serialization must run. |
| H-4 | Unknown export fields refused except exact upstream metadata allowlists; compare title/version/options/rules/code. HoloHash 0.7.1 uses BLAKE2b-128 of 32-byte core folded by XOR into 4 location bytes, not BLAKE2b-256 as audit proposes. Reject expired facility and party-as-executor by default; explicit historical audit option. This is export matching, NOT chain authentication. |
| H-5 | Verified upstream smart-agreement validator checks declared roles and input rules generally, not these exact facility rules. Mandatory authenticated verification of real template and agreement record before any parking remains required; preflight exports alone cannot enforce it. |
| M-1 | Document pay-at/after-boundary. Audit example 30-day 1% on 100,000 units already floors to 8219 cents before boundary, so its exact example is incorrect. A valid counterexample is cap 100.00, 100 bps unused, 36.5-day period: 0.09 accrued immediately before boundary, 0.10 paid, 0.01 refunded, 0.10 due at boundary. Native regression prepared. No implicit tolerance or fee-credit bucket introduced. |
| M-2 | Strict map field sets, type and presence checks for terms, selected spend data, commands, prior lock and carryover. Invalid structures fail closed. |
| M-3 | Extended conductor fixture to use fractional draw/repayment, pending draw across checkpoint, stale command at maturity repayment. Five-second activation clock cushion. Still zero-rate fixture and time-sensitive; more conductor cases required. |
| M-4 | Exact library pin and clean checkout required, conflicting module declaration refused, path checks, per-file atomic replacement plus best-effort in-process rollback. Not crash-atomic across multiple files; use exclusive disposable checkout. Dry run available. |
| M-5 | True maximum refund test added; all old Python model tests retained as historical abstractions. Native i128 differential property suite remains outstanding. |
| L-1 | LF pinned for source files, CRLF refused, RFC3339 trailing Z normalized for older Python. |
| L-2 | Short consent deadlines recommended; no early termination; maturity rounds up fractional fee once as agreed. |
| L-3 | Actual runtime/wall-clock/fee/unit/reclaim compatibility still requires native and conductor runs. |

## Pinned upstream evidence

* https://github.com/unytco/unyt-app/blob/5df508cf45b305ff94bf37577b9fc22d78cdf913/dnas/alliance/zomes/integrity/transactor/src/entries/rave/create.rs#L235-L310
* https://github.com/unytco/unyt-app/blob/5df508cf45b305ff94bf37577b9fc22d78cdf913/crates/rave_engine/src/types/entries/rave/rave_output.rs#L90-L120
* https://github.com/unytco/unyt-app/blob/5df508cf45b305ff94bf37577b9fc22d78cdf913/dnas/alliance/zomes/coordinator/transactor/src/entries/rave/mod.rs#L159-L250
* https://github.com/unytco/unyt-app/blob/5df508cf45b305ff94bf37577b9fc22d78cdf913/crates/rave_engine/src/rhai_engine/tests/mod.rs#L185-L230
* https://github.com/unytco/unyt-app/blob/5df508cf45b305ff94bf37577b9fc22d78cdf913/crates/rave_engine/src/json_schema_validator/mod.rs
* https://github.com/unytco/unyt-app/blob/5df508cf45b305ff94bf37577b9fc22d78cdf913/crates/rave_engine/src/types/entries/code_template.rs#L119-L137
* https://github.com/holochain/holochain/blob/holochain-0.7.1/crates/holo_hash/src/encode.rs
* https://rhai.rs/book/language/object-maps.html

## Operation selection and replay contract

Activate: select exact provider funding and one current activation consent. Draw: select one current draw consent, with expected_seq equal to predecessor computed_values.consent_sequence (not sequence). Repay: select 1–32 valid borrower spends within total bound. Checkpoint: no used links. All unrelated roles are rejected by the script, not counted in money totals, and remain parked. Do not redact payment links. Coordinator recollects used links; integrity replays and requires empty verdict lists and exact output equality. This is a source-level contract, not a tested result.

Empty RAVEExecuteInputs.links means collect all. Nonempty means select by ID. Coordinator enforces 256 consumed-link cap before script; do not rely on script filtering to overcome that cap. For an overloaded checkpoint, use an explicit nonempty selection of an unrelated link for rejection, then verify coordinator leaves it parked; if no eligible links exist default empty collection works. For activation/draw use explicit selection, never auto-choose a competing command. Reclaim/cleanup remains an operator/native-ledger responsibility. No proof of scheduler liveness.

## Release gates

1. In a fresh exact checkout with matching library submodule, run the install preflight and then install. Use Python >=3.9.
2. Compile and execute all native tests (full schema validation, map lengths, exact reasons, filtered replay equality, sequence/servicing, refund, max batch and arithmetic); inspect actual Rust features and compile WASM. Add actual engine i128 differential test.
3. Run full-arc conductor test and add additional full-arc coverage for nonzero rates, servicing and overdue checkpoint/late repayment, exact receiver notification behaviour, reclaim, explicit selection, stale/competing requests, wrong executor/roles, authoritative predecessor, replay/forks, timestamp bounds, network fees, conserved unit identity and migration.
4. Verify actual authenticated agreement/template exports with version 0.4.0 and exact template title convention liquidity_commitment_facility. Confirm export shapes and actual code bytes. Audit tools cannot prove record authenticity, deployed state, unit precision, or key custody.
5. Establish recovery/succession, creditor enforcement and neutral executor operations before funding. No production approval based on source review or reference tests.

Commands:
```sh
python3 -m unittest discover -s tests -v
python3 integration/install.py /path/to/unyt-app --check
python3 integration/install.py /path/to/unyt-app
# Inside Holonix, in the app root:
cargo test --locked -p rave_engine liquidity_commitment_facility -- --nocapture
make test-full-debug TEST=liquidity_commitment_facility_lifecycle_full_arc
```
