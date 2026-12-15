# Unyt Payment Agreements v0.2 — consolidated template

Target: Unyt [v1.0.3](https://github.com/unytco/unyt-app/releases/tag/v1.0.3), `rave_engine` 0.16.0. This revision incorporates the supplied review and replaces the two almost identical v0.1 scripts with one `continuous_payment_stream` library template and two documentation-only agreement configurations. Per-second streams and fixed-interval subscriptions share the same accounting. No upstream changes have been made.

## Files and installation in a development checkout

- Copy `library/continuous_payment_stream/` into `unyt-app/smart_agreement_library/library/` (or your fork of the standalone library).
- Copy `sweettest/tests/lib_raves/continuous_payment_stream.rs` into the matching path under the app checkout. Add `mod continuous_payment_stream;` to the existing `sweettest/tests/lib_raves/mod.rs` (do not replace that file). The test explicitly creates agreements with real test keys, so the example files remain documentation-only.
- Use the toolchain and dependencies prescribed by the v1.0.3 checkout. Inspect the Makefile for current targets. The supplied review recommends `nix develop -c make unit-test` for unit tests. The release Makefile also provides `nix develop -c make rust-unit` for the isolated Rust unit suite and `nix develop -c make test-full-debug TEST=continuous_payment_stream_lifecycle_full_arc` to build and run the full-arc integration test. Do not run the examples on a funded network before the test passes.
- `python3 tests/test_accounting_model.py` runs the independent arithmetic model; see `VALIDATION.md` for its scope.

The code is based on the supplied consolidated review, not a new audit of all Unyt validation paths. Read the template README for fixed-term semantics, precision requirements, and authorised executor/liveness assumptions.

## Liquidity commitment facility v0.3.0

See [the facility README](library/liquidity_commitment_facility/README.md), [integration and validation](integration/README.md), and [recovery design](integration/ENGINE_RECOVERY.md). This branch adds an integration candidate, not a tested production deployment.

## Liquidity facility v0.4.0 remediation candidate

**Production blocked.** Read [the audit disposition and release gates](integration/REMEDIATION_V04.md). Earlier notes and reference-test counts are historical. New state format; do not migrate a funded agreement.
