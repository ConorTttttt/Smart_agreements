# Liquidity Commitment Facility v0.2.0 — integration candidate

A single-provider, single-borrower, fully funded revolving facility in Unyt base unit `0`. Reserved capacity is held in `locked`, not newly minted credit; `carryover` tracks principal and unpaid charges. The provider supplies existing balance, not a ParkedSpendCredit instruction. Borrower repayments also use balance spends. This does not guarantee external redemption of a Unyt unit.

## Configure

Start with `agreements/example_agreement_rules.json` (documentation-only; deliberately not auto-loaded). Replace every placeholder with the correct agent public key, and bind the fixed terms, exact singleton role qualifications and sole `AuthorizedExecutor` consistently. The parties should verify the published agreement hash and all terms before parking anything. A neutral executor is preferable: it can delay/refuse execution, so availability depends on its liveness. No arbitrary executor-provided receiver is allowed.

| Fixed term | Meaning | Example |
|---|---|---|
| provider, borrower, executor | agent public keys | replace placeholders |
| capacity_minor | hundredths of base unit 0; 1–100,000,000 | 10,000,000 |
| commitment_bps | annual unused-capacity rate | 100 |
| borrowing_bps | annual drawn-capacity rate (>= commitment; <=2000) | 600 |
| start_timestamp | RFC3339 start of availability | 2027-01-01T00:00:00Z |
| duration_seconds | 1–31,536,000 seconds (ACT/365 fixed) | 31,536,000 |

The implementation uses integer cents, assumes 64-bit Rhai integers, supports only a single base unit, maximum one year and rates up to 20%. It rejects sub-cent spends; trailing zeros are allowed. The amounts in unit maps are decimal strings; `*_minor` quantities are integer hundredths. Whole-second precision is defined relative to the fixed start; subsecond transitions share the same tick. An activation after the start accrues only from its activation tick; the expiry remains fixed, so late activation shortens the facility. No automatic renewal. Keep the base unit conserved and verify the selected global/lane definitions and precision before deployment. A nominal commitment is not a liquidity guarantee when the executor is offline.

## Roles and operations

| operation | provider_spender_allocations | borrower_spender_allocations | borrower_withdrawer |
|---|---|---|---|
| activate | exactly the full capacity | none | activation command (below) |
| draw | none | none | draw command (below) |
| repay | none | actual positive repayment | none |
| checkpoint | none | none | none |

Spends are engine-derived aggregate `{data: {amount, source}, link_hash}` inputs. The consumed command is provided by the borrower-only ParkedData role. Use `ParkedData((tag, true))` with `amount: None` and `payload: {"borrower_withdrawer": command}`. The named payload is required by `ParkedLink::get_input_for_key`; a flat command payload is incorrect. Each command contains `operation`, `expected_seq`, `amount_minor`, `valid_until` (exclusive RFC3339 execution deadline) and `terms` (an exact copy of the fixed terms). For activation use seq=0 and amount=0; for a draw use the current sequence and positive minor amount. Both operations independently check the parked link author. Spends use the authoritative `<role>_allocations` names; each source must equal its link hash. Supply only the intended parked links to the run. Unrelated/stale links are rejected, not silently consumed. The command sequence must match the predecessor. Checkpoints increment sequence, so a new draw command is needed if another execution intervenes.

The predecessor is obtained with `Custom: GetPreviousExecution`; never replace it with ExecutorProvided. Operations are executor-provided but draw/activation require consumed borrower consent. Source owners are independently checked for both spends and commands. The role qualification and engine binding checks also enforce identity and agreement/executor binding. Only one lifecycle execution may extend a predecessor. Validate these protections in the real conductor before using money.

## Economics

For interval dt in whole seconds, unused U = capacity - principal P. Exact fee numerator = `(U * commitment_bps + P * borrowing_bps) * dt + old_remainder`. Divide by `365*86400*10000`; add quotient to fees and retain remainder. Accrue before changing principal. Fees are simple, not compounded; there are no late fees. At maturity, round the final combined fractional cent up once. Maximum annual provider fee/interest is 20% of capacity, not both rates stacked on the same capital. A facility fully drawn for a year at 6% pays 6%; an unused facility at 1% pays 1%.

Repayment applies to whole accrued fee cents first, then principal. Before maturity principal repayment replenishes the reserve; afterward it goes to the provider. Any amount above accrued whole-cent fees plus principal is returned to the borrower, in the same execution. At maturity the fractional cent is rounded before applying a repayment. Do not send more than 120,000,000 minor units per execution. After terminal closure, unused parked spends must be recovered through the native reclaim path (not this agreement). At maturity a successful checkpoint or repayment releases the remaining reserve to the provider and stops all new draws and accrual. Outstanding principal and fees remain recorded in `overdue`; it is not a write-off and does not itself force repayment. `closed` is terminal and requires all obligations paid. There is no early termination in v0.2.0. No mandatory interim payment schedule, collateral, liquidation or collection mechanism. A borrower can default. No automatic clock-triggered execution: a designated executor must initiate settlement. UI or scheduler integration is separate.

## Output

`locked` = reserved undrawn amount; `unyt_allocation` = actual payouts (or a source-only allocation for a fresh hold); `carryover` = state; `computed_values` = public lifecycle summary. While active, reserve + principal = capacity; after maturity reserve = 0. The conservation check equates incoming funds plus prior reserve with outgoing allocations plus new reserve. Monetary obligations are state, not funds.

## Verification and limitations

This is an original draft informed by the public unyt-app main branch (rave_engine Cargo.toml reported 0.16.0), the current library lockbox implementation, engine registration, rules and authoring docs, not a release-certified template. For v0.2.0, source review targets Unyt tag v1.0.3, commit 5df508cf45b305ff94bf37577b9fc22d78cdf913; the app's library submodule may differ. Engine source confirms the authoritative allocation names, payload key lookup, derived previous execution, author lookup and lock single-executor requirement. The prior v0.1.0 carryover is intentionally incompatible: deploy only as a new agreement, never hot-replace or migrate a funded v0.1.0 agreement. State carries version, agreement ID, fixed terms and cumulative fees paid; strict state bounds and exact elapsed consistency are checked. The signed commands echo terms and expire. The engine binds the recorded execution time to its action timestamp and previous action; this is not independent trusted wall-clock time. The actual Rhai code has NOT been compiled or run, and the agreement has NOT been imported or exercised in a Holochain conductor. Do not deploy with real funds until integration and security testing pass. The Python reference is independent and cannot establish Rhai compatibility or ledger correctness.

From the bundle root: `python -m unittest discover -s tests -v` (see the test suite and SECURITY_REVIEW.md). Copy the template to the app checkout's smart_agreement_library/library/ directory, then run from unyt-app root `nix develop -c make unit-test`. Add a conductor lifecycle test following existing lockbox sweettests, build the required WASM and run the relevant test target. Confirm Rhai integer width on WASM, standard string and parse operations, actual ParkedData shape, ParkedSpendBalance preprocessing, empty aggregate roles, GetPreviousExecution on genesis, pure holds, source ownership, maturity settlement, and ledger reconciliation. Test competing successors, tampered predecessor, unauthorized/stale requests, wrong units, time regression/future dating, replay, empty aggregate inputs, executor unavailability, migration and maximum bounds. Confirm engine-level timestamp assurance; deterministic timestamp replay does not by itself guarantee honest wall-clock time.

The library's authoring guidance: https://github.com/unytco/smart_agreement_library/blob/main/docs/smart_agreement_rules.md ; engine docs: https://github.com/unytco/unyt-app/blob/main/docs/rave-engine.md .

## Future provider auction

Separate procurement template: publish desired amount, term and expected utilisation; accept funded bids with commitment and borrowing rates, eligible duration, maximum amount and verified reliability. Minimise expected fee at published utilisation (or a disclosed stress scenario) subject to funding and concentration constraints; tie-break deterministically by a committed bid ID. Only award funded capacity and instantiate separate bilateral facilities initially. Atomic award-to-funding, bid escrow and release, privacy, evidence of performance and multi-provider draw allocation need dedicated design and tests. Do not sell unfunded commitments as guaranteed liquidity.
