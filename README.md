# Unyt Payment Agreements v0.2.1 — precision-safe opening and integration-test corrections

Target: Unyt [v1.0.3](https://github.com/unytco/unyt-app/releases/tag/v1.0.3), `rave_engine` 0.16.0. This revision hardens v0.2 and retains one `continuous_payment_stream` library template and two documentation-only agreement configurations. Per-second streams and fixed-interval subscriptions share the same accounting. No upstream changes have been made.

## Files and installation in a development checkout

- Copy `library/continuous_payment_stream/` into `unyt-app/smart_agreement_library/library/` (or your fork of the standalone library).
- Copy `sweettest/tests/lib_raves/continuous_payment_stream.rs` into the matching path under the app checkout. Add `mod continuous_payment_stream;` to the existing `sweettest/tests/lib_raves/mod.rs` (do not replace that file). The test explicitly creates agreements with real test keys, so the example files remain documentation-only.
- Use the toolchain and dependencies prescribed by the v1.0.3 checkout. Inspect the Makefile for current targets. The supplied review recommends `nix develop -c make unit-test` for unit tests. The release Makefile also provides `nix develop -c make rust-unit` for the isolated Rust unit suite and `nix develop -c make test-full-debug TEST=continuous_payment_stream_lifecycle_full_arc` to build and run the full-arc integration test. Do not run the examples on a funded network before the test passes.
- `python3 tests/test_accounting_model.py` runs the independent arithmetic model; see `VALIDATION.md` for its scope.

The code is based on the supplied consolidated review, not a new audit of all Unyt validation paths. Read the template README for fixed-term semantics, precision requirements, and authorised executor/liveness assumptions.

**v0.2.1 testing scope:** index 0 only, on a verified standard monetary base unit; a fractional rate may require two funding spends (the rate and the remainder). Read the template README before parking funds. Native compilation and conductor execution are still outstanding.

## v0.2.2 adversarial test branch

The v0.2.1 native lifecycle passed on 2026-12-14. This branch preserves the tested Rhai and configuration and expands the native test in the same fixture. The new cases are unrun; see VALIDATION.md for scope, observed baseline and remaining risks.

## v0.2.3 boundary and overlapping-call test branch

The v0.2.2 adversarial native test passed on 2026-12-14. This branch retains the exact tested template and expands the same native fixture with arithmetic range, repeated settlement, inclusive duration and overlapping-call tests. New assertions await native execution. See VALIDATION.md.
