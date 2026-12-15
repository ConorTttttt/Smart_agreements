# Native RAVE and conductor validation — v0.4.0 candidate

Target: Unyt v1.0.3, commit 5df508cf45b305ff94bf37577b9fc22d78cdf913.

**These Rust fixtures have been authored against the pinned source but are not yet compiled or executed. Do not use a funded production network before passing native and WASM conductor tests.**

Use a fresh checkout or back up any previous facility files. Initialise the upstream submodules before copying. From this repository's root:

```bash
python3 -m unittest discover -s tests -v
APP=/absolute/path/to/unyt-app
git -C "$APP" rev-parse HEAD
# Confirm output is 5df508cf45b305ff94bf37577b9fc22d78cdf913.
# The following installer refuses to replace conflicting files.
python3 integration/install.py "$APP"
cd "$APP"
nix develop -c cargo test -p rave_engine liquidity_commitment_facility -- --nocapture
nix develop -c make test-full-debug TEST=liquidity_commitment_facility_lifecycle_full_arc
```

Inside an already-entered Holonix shell, omit `nix develop -c`. The full-arc fixture waits until a 180-second real contractual maturity and uses zero facility rates and explicitly zero network fees. The native fixture exercises nonzero rates and injected timestamps, including fractional timestamps, arrears cure, and maturity followed by overdue settlement. The full-arc fixture uses real parked balance spends, consumed commands, actual receipts and ledger balances; it is not a replacement for a security adversarial test suite.

Python reference tests: 18 new v0.3 tests passed locally (including 20,000 seeded split-arithmetic comparisons); the prior 20 v0.2 reference tests are retained. New Python file blobs match the tested bytes. The reference tests do not run Rhai, validate zome integrity or prove host timestamp accuracy.

Outstanding acceptance gates:
- Native fixture compilation and script execution, including actual Rhai integer width.
- Real full-arc fixture: source-only initial hold/replenishment, mixed locked/parked payouts, two different recipients, receipt settlement, closed rejection.
- Separate adversarial conductor tests: wrong role/agent, replay and competing successor, parked link lifecycle and stale requests, unauthorised input substitution, actual host clock tolerance, global/lane unit identity changes, network fees, zero-arc where appropriate, and reclaim/recovery. Verify error reasons, not just that a call failed.
- Independent review of the recovery design before changing engine semantics. Do not permit migration of prior funded states.

If a test fails, capture the first compiler or runtime error and the pinned commit; do not simply relax assertions to get a green run.

## v0.4 gate

Historical Python counts above describe v0.3 reference tests, not runtime evidence. See REMEDIATION_V04.md. Use a clean pinned checkout and exact library submodule; run install.py --check before installation. No funded deployment; all new native and conductor fixtures must actually compile and run.
