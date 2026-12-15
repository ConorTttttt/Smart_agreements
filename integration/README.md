# Native RAVE and conductor validation

Target Unyt v1.0.3, commit 5df508cf45b305ff94bf37577b9fc22d78cdf913. This is a test fixture, **not yet compiled or executed**.

1. Copy the facility directory into the app checkout's `smart_agreement_library/library/`.
2. Copy `integration/rave_engine/liquidity_commitment_facility.rs` into `crates/rave_engine/src/rhai_engine/tests/`.
3. Append `pub mod liquidity_commitment_facility;` to that directory's existing `mod.rs`.
4. Run `nix develop -c cargo test -p rave_engine liquidity_commitment_facility -- --nocapture` (use the checkout's normal toolchain and environment). Fix any compile errors before relying on results.
5. Follow the existing lockbox/parked-spend sweettests for actual multi-agent full-arc conductor tests. Include the genesis, drawn, fully repaid, overdue, and closed paths; compare payer and receiver ledgers, allocations, collected deposits and reserved funds at every step. Test a source-only activation and replenishment, mixed lock/parked funds with refunds, no remaining lock, and reclaim after closure. The native fixture mocks host records and does not exercise integrity rules or WASM.

Python reference: `python -m unittest discover -s tests -v` — 20 tests passed locally, including 100 seeded 40-step paths and active/overdue/maturity refunds. The committed Python blobs match the locally tested bytes. No Rust/Holonix toolchain was available in the review environment.

Residual time precision: accrual is measured at whole-second ticks from the fixed origin. Intra-tick draw/repay cycles are not charged for fractional ticks, so a high-frequency adversary could exploit tick quantisation. No claim of exact subsecond accounting; constrain use to a human/normal transaction cadence, or add separately audited microsecond accrual or a minimum draw dwell interval before exposing this to automated high-frequency agents. The native engine timestamp tolerance can also allow expiry execution slightly after the recorded deadline; test the action-time boundary.
