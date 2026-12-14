# v0.2.2 — adversarial native integration testing

Target Unyt v1.0.3 / rave_engine 0.16.0.

## Verified baseline (v0.2.1)

The user ran the targeted native lifecycle test against commit `823e07d8e6b99855792dbeb1097ddc9637d85d5f` on 2026-12-14. Nextest run ID `9265960a-81a8-4f97-bbd5-1f5b96ae9d94`: **1 passed, 0 failed, 79 skipped**, 222.820 seconds. This is user-reported execution output, not a CI run or independent reproduction. The lifecycle covered valid opening, exact accrual, cancellation and refund, precision-sensitive funding, fractional collection, and rejection of invalid inputs. Preserve that branch as the known passing baseline.

## Changes on v0.2.2

The Rhai implementation, schemas and example configurations are unchanged. Extend the existing single full-arc fixture to avoid starting a second five-conductor network. Test the following:

- Non-payer cancellation must be refused by role validation; non-executor opening with a real parked transaction explicitly supplied must fail. Original deposits remain live, then the authorized opening succeeds.
- Duplicate beneficiary and payer refund receipts must fail, with exact ledger assertions confirming no additional credit.
- Two separate valid pending cancellation links and one false cancellation link must yield one terminal settlement. Check that valid requests are consumed, false request removed, and aggregate payouts conserved. This is a multiple-pending-link test, not a concurrent execution/fork test.
- A cancellation submitted before opening remains parked; a selected replay of the original consumed funding must not reopen or increase escrow. Additional fresh exact-total funding must remain parked, even after the valid cancellation settles. Verify payer ledger accounts for the extra parked amount.
- Excessive duration and zero rate fail at their explicit guards before attempting funding.

Some API refusal checks intentionally assert failure and independently verify balances/standing rather than assume a particular error string. These are tests of the normal coordinator API, not handcrafted invalid DHT actions.

## Observed v0.2.2 result

User-reported native test output on 2026-12-14, following installation of test changes from commit `140585fbe92bf335483a659bd8099a0da96cc3a2`. Nextest run ID `1b24391c-6e3e-4a2a-bdc7-c7e849492ca4`: **1 passed, 0 failed, 79 skipped**, 225.706 seconds. All five adversarial progress markers were printed and the lifecycle test completed successfully. No retries were configured. The log included a transient SQLite database-locked error during initialization and TLS/consistency warnings; none prevented this run from passing. This is supplied execution evidence, not an independently reproduced run or full-suite result.

## Run

Copy the updated Rust file into the pinned Unyt v1.0.3 checkout, with the existing template and module declaration installed. From the Nix shell:

```bash
cargo nextest run --package sweettest --retries 0 --no-capture -E 'test(/continuous_payment_stream_lifecycle_full_arc/)'
```

On memory-constrained hosts preserve the existing disk-backed CARGO_TARGET_DIR and TMPDIR; use one test at a time. The observed user-run result is recorded above. Independent reproduction and the remaining suite are outstanding.

## Not yet covered

Direct forged RAVE/receipt integrity validation, true concurrent executor races, arithmetic overflow at ZFuel's exact maximum, long randomized native settlement sequences, executor restart, migration, recovery of rejected deposits, and authoritative unit type verification. No production certification. Cancellation remains execution-time based and depends on one authorized executor.
