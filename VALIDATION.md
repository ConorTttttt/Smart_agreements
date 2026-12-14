# Validation record — v0.2

## Target and source checks

Target is the published Unyt v1.0.3 release (10 December 2026), with `rave_engine` 0.16.0. The consolidated Rhai and JSON files are based on the supplied review (the pasted text's consolidated template and examples), with an explicit Boolean type guard and clearer documentation of executor-dependent release and redaction. The Rust test is newly authored here, based on the tagged release APIs and the existing lockbox integration test.

Reference source at the release tag:

- [Rhai helper registration](https://github.com/unytco/unyt-app/blob/v1.0.3/crates/rave_engine/src/rhai_engine/mod.rs): native `is_before`, `seconds_before`, exact fuel addition and link-author lookup; `ProcessedLinks` uses `hash` and `reason`.
- [Parked link payload synthesis](https://github.com/unytco/unyt-app/blob/v1.0.3/crates/rave_engine/src/types/entries/rave/parked_link/mod.rs): `payer_spender_allocations` is the role-derived trusted funding envelope.
- [Input collection](https://github.com/unytco/unyt-app/blob/v1.0.3/dnas/alliance/zomes/coordinator/transactor/src/entries/smart_agreement.rs): aggregate ProvidedBy inputs are arrays, including empty arrays; missing payload keys are skipped by the aggregate collector.
- [RAVE coordinator](https://github.com/unytco/unyt-app/blob/v1.0.3/dnas/alliance/zomes/coordinator/transactor/src/entries/rave/mod.rs): rejected links remain parked; redacted links are removed and deleted after a successful commit; only handed links can receive verdicts.
- [RAVE output](https://github.com/unytco/unyt-app/blob/v1.0.3/crates/rave_engine/src/types/entries/rave/rave_output.rs): name-only allocations still parse recipient keys and name sources, but do not generate collectible receipts.
- [Lockbox sweettest](https://github.com/unytco/unyt-app/blob/v1.0.3/sweettest/tests/lib_raves/lockbox.rs), [aggregate request sweettest](https://github.com/unytco/unyt-app/blob/v1.0.3/sweettest/tests/lib_raves/rave_aggregate_requests.rs), [library loader](https://github.com/unytco/unyt-app/blob/v1.0.3/sweettest/src/smart_agreement_library.rs), [test zome calls](https://github.com/unytco/unyt-app/blob/v1.0.3/sweettest/src/zome_call_trait.rs) and [Makefile](https://github.com/unytco/unyt-app/blob/v1.0.3/Makefile): companion test conventions and entry points.

## Executed locally

- Parsed all six JSON files successfully.
- Cross-checked both example configurations: exactly the declared roles, input rules match runtime input names, both ProvidedBy inputs are array schemas, both role qualifications match, executor is authorised.
- Original 0.13 authoring toolkit `check_template.py`: **0 errors, 2 warnings, 1 informational finding**. The warnings are about `unyt_allocation` and `computed_values` on a dynamically assembled return map (`return result`); manual inspection shows both are built unconditionally on the only successful return path. The informational finding is that the older helper list does not recognise `is_before` and `seconds_before`, both of which were verified in tagged 0.16.0 source. The checker exit status is 1 because it reports findings; this is not a clean lint run.
- `python3 tests/test_accounting_model.py`: **12 tests passed**, including 1,000 randomised schedules. Updated the independent v0.1 model to refuse no-new-period settlement, matching v0.2. This exercises arithmetic, period boundaries, cancellation, monotonicity, completion and conservation in the model only. It does not test Rhai semantics, parked-link handling, native ZFuel precision limits or the DNA.

## Added but NOT executed

`sweettest/tests/lib_raves/continuous_payment_stream.rs` is a source-aligned integration-test draft, not a compiled or passing test. It covers malformed beneficiary refusal, exact funding with stray deposit still parked, no deposit notification from name-only allocations, claims calculated from committed timestamps, beneficiary receipt collection, cancellation plus refund and receipt collection, post-close refusal, and no-op subscription refusal. It uses whole-unit amounts and exact integer assertions, without floating-point money. It creates a distinct payer, beneficiary and executor, publishes the code template through the normal API and instantiates agreements explicitly with test keys.

The current execution environment has no Rust compiler, Cargo, Nix or Holochain conductor installed. Consequently, neither the Rhai scripts nor the Rust sweettest have been compiled or executed against the real engine. The integration test may need adjustments in a real checkout, including network setup or timing assumptions. There is no security audit or deployment. No repository was modified.

## Run in a release checkout

Copy the template and test into the respective library and app directories, register the new test module in `sweettest/tests/lib_raves/mod.rs`, and run from the v1.0.3 app checkout:

```sh
nix develop -c make unit-test
nix develop -c make rust-unit
nix develop -c make test-full-debug TEST=continuous_payment_stream_lifecycle_full_arc
```

The release's `rust-unit` target separates engine/integrity tests from the other workspace tests. The full-debug target builds the app/DNA artifacts before running the selected full-arc test with logs. Check results of all three before treating this as an implementation ready for review. For publication, follow the library contribution instructions and the Unyt AI policy; disclose AI-assisted development and the actual test evidence. Do not use real funds until integration tests and an independent security review are complete.
