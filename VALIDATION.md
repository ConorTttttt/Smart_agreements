# v0.2.3 — native arithmetic boundaries and overlapping calls

Target: Unyt v1.0.3, rave_engine 0.16.0, ZFuel 0.9.1.

## Known passing baseline

The user supplied native Nextest results from 2026-12-14:

- v0.2.1: code/test commit 823e07d8e6b99855792dbeb1097ddc9637d85d5f; run 9265960a-81a8-4f97-bbd5-1f5b96ae9d94, 1 passed, 0 failed, 79 skipped, 222.820 seconds.
- v0.2.2: code/test commit 140585fbe92bf335483a659bd8099a0da96cc3a2; run 1b24391c-6e3e-4a2a-bdc7-c7e849492ca4, 1 passed, 0 failed, 79 skipped, 225.706 seconds. Documented in baseline commit db308a2029fdb8f6b2625b1b841df0385e2ebf44.

These are supplied test results, not independently reproduced or full-suite passes.

## New v0.2.3 cases (pending native run)

The template, Rhai script, schemas and Python tests remain byte-identical to v0.2.2. The same five-conductor full-arc fixture retains the earlier lifecycle and adversarial assertions and adds:

1. Three additional settlements at fixed variable delays (1, 3, 2 seconds). Compute expected cumulative entitlement from committed timestamps, verify each prior-RAVE source, lock, payout and collected ledger. Reconcile cancellation against all preceding settlements.
2. Overlapping cancellation settlement calls, natural-completion calls, refund collection calls, and fractional-payment collection calls. Each pair uses tokio::join! against the same agent's coordinator API and requires exactly one success. Check final status, conservation, link standing, terminal refusal and ledger amounts. A failure of both calls also fails the test. Log the refused call's error for diagnosis.
3. Exact positive ZFuel ceiling 9223372036854.775807, one micro-unit beyond it, and multiplication of the ceiling by two. Source: https://github.com/zo-el/zfuel/blob/v0.9.1/src/fuel.rs (MAXVALUE = i64::MAX, DENOMINATOR = 1_000_000); native host checked arithmetic in Unyt v1.0.3 crates/rave_engine/src/rhai_engine/rhai_functions/parsers.rs. Assert native Rust parsing of the ceiling and above-ceiling, then actual Rhai refusal at the appropriate funding, parsing or addition guard. The ceiling is deliberately NOT funded; this does not prove a transaction of that size settles on the ledger.
4. Inclusive ten-year bound: one funded 315360000-second period of one unit, reject early payout, cancel, receive full refund, reconcile payer ledger. The v0.2.2 excessive-duration and zero-rate refusals remain.
5. Final payer ledger reconciliation includes every intentionally rejected/parked deposit and both fractional and whole-unit payments.

The overlapping-call tests do not guarantee that the conductor's internal operations overlap at a particular instruction; coordinator scheduling can serialize calls. They do not prove resistance to forged DHT actions, forks or separate malicious executors. The variable-interval test is reproducible rather than randomized. A large consumed-link batch benchmark, broader randomized native sequences, direct integrity-validation attacks, restart/migration, rejected-deposit recovery and authoritative monetary-type checks are still outstanding.

## Run

Copy the updated Rust test into the existing pinned Unyt v1.0.3 checkout. Keep the already installed template and module declaration. Reuse disk-backed TMPDIR and CARGO_TARGET_DIR on memory-constrained machines.

```bash
cargo nextest run --package sweettest --retries 0 --no-capture -E 'test(/continuous_payment_stream_lifecycle_full_arc/)'
```

This branch is source-reviewed only. No v0.2.3 compilation or native execution has been performed here. Do not use real funds on the basis of these prototype tests.
