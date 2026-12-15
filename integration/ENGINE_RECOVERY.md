# Engine-level recovery and operational security (design, not implemented)

Unyt v1.0.3 binds a RAVE's predecessor, execution time, consumed parked links and locks to the authorised executor. The facility must not bypass those rules. A second executor, altered agreement hash, or fresh carryover does not prove entitlement to the old reserve.

## 1. Operational safeguards that work with today's engine
- Choose a reliable, independently agreed executor; monitor its health and preserve its secure conductor/key recovery process. Never run concurrent copies of the same source-chain identity.
- Queue and retry idempotently by agreement ID, prior action/sequence, operation and input link IDs. Re-read the committed head before retrying; after an ambiguous timeout, check for the exact committed action and receipts before sending again.
- Prioritise valid borrower draw requests over optional checkpoints. Display pending, committed and collected separately. Reject stale or expired commands and use only the intended links on retries.
- Schedule maturity and servicing checkpoints in an external process. They do not happen automatically. Track physical reserve, current drawable balance, fee servicing arrears and remaining term. Alert on a missed execution deadline; never silently substitute a different executor.
- Ensure the base unit is conserved and the unit definition is unchanged. Verify actual published CodeTemplate and agreement records before funding, not merely JSON passed to an interface.

## 2. Safe recovery / executor succession RFC
The following requires upstream consensus/integrity support, not merely a new Rhai script.
- An engine-validated recovery transition would need to identify the original agreement and exact final accepted RAVE head; bind locked balance, carryover, consumed input set and unit definition; authorize the successor under a precommitted recovery policy (for example mutual party consent, or a carefully governed independent quorum).
- Establish a unique authoritative successor and prevent the former executor from extending the old head after recovery. A grace period alone cannot provide that property on a partitioned network. Do not implement a transfer unless non-forking and old-lock invalidation are enforced by validation.
- Recovery must atomically preserve funds and debt state, preserve receipt rights, and reject replay, competing transitions, a substituted unit, backward time, duplicated parked sources and unapproved economic changes. Recovery does not itself repay debt.
- A timeout-only unilateral provider reclaim is unsafe during a live loan and must not be added without an engine-enforced finality/revocation mechanism. An executor key backup addresses hardware loss, not malicious refusal.

Acceptance: multi-agent partition/rejoin, old executor offline/online, competing recovery, partial payout and missing receipt, active draw and overdue states, repeated recovery, failed transition rollback, no net issuance or loss of locked funds. Until then this facility is not an unconditional liquidity guarantee.

## 3. Time and credit risk
Microseconds are exact for the recorded timestamp; they do not establish trusted real time. An independent time-evidence/consensus design needs bounded skew, validation of evidence freshness and a fail-closed policy for ambiguity. Validate existing action-time bounds and clock skew in WASM; do not use executor-provided timestamps.

Fee servicing suspends new draws but does not secure outstanding debt. A collateralised or guaranteed facility requires separately validated escrow ownership, lien priority, independent valuation if multi-asset, liquidation/recovery and atomic settlement. A same-unit fully collateralised facility can defeat the borrower's liquidity objective. Do not pretend that carrying a number called collateral creates an enforceable lien. No collateral, write-off, late penalty or acceleration is added to v0.3.
