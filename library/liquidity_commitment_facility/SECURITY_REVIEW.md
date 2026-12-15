# v0.2.0 security review
Target: Unyt v1.0.3 (5df508cf45b305ff94bf37577b9fc22d78cdf913). New deployment only.

## Patched
- Critical: use authoritative provider_spender_allocations and borrower_spender_allocations names (get_input_for_key in parked_link/mod.rs). Reject source/link mismatch, wrong author, non-base unit, sub-cent or over-bound spends. Explicitly document nested ParkedData command payload.
- High: independently check borrower link author; require exact terms, sequence and exclusive expiry on both activation and draws.
- Medium: strict predecessor input, state version and agreement/terms identity, exact prior time consistency, amount and lifetime fee bounds, strict output schema. Reject migration or older state.
- Medium: fee-first repayment applies only debt due; refund surplus atomically, including at maturity. No additional debt or capital created. Fee rounding remains once at maturity.
- Medium: string-length and batch bounds, unique sources, no arbitrary recipients.
- Preserve existing economics: single provider, single borrower, no early cancellation, simple ACT/365, 20% maximum annual rate, fixed expiry, no post-maturity interest.

## Residual deployment blockers
1. Real RAVE/Rhai compile, native and WASM execution, schema validation and full conductor lifecycle have not run. The Python model is not evidence of ledger correctness. Confirm Rhai integer width, syntax and operation limits.
2. Sole authorized executor can censor/withhold or delay; neither draw nor maturity triggers automatically. A borrower-operated executor shifts risk to provider; neutral executor still has liveness risk. Do not market this as unconditional guaranteed liquidity. Recovery/failover needs engine-level support for safe lock succession. Test forks and migration; no forced executor change.
3. Unsecured credit, no mandatory interim service, no liquidation or automatic collections. Underwriting, external enforceability, collateral/guarantees are separate. Full reserve only addresses provider funding at activation. Parked funds before activation may be reclaimable according to engine policy.
4. Timestamp integrity checks bind execution time to action and author's chain, not an independent reliable clock. Expiry/timing remain subject to engine guarantees. Test future/backdated actions and the action-vs-recorded-time boundary.
5. Agreement creation must pin fixed terms, sole AuthorizedExecutor, correct ProvidedBy roles and Custom GetPreviousExecution. Verify code template hash, exact rules, unit conservation, lane/global configuration and all keys before funding; schemas alone do not enforce rule kind. Do not permit cross-version migration. Untrusted users should not fund an arbitrary agreement configuration.
6. Verify native balance-spend support and source-only holds, mixed predecessor/parked refund allocations, fee/precision effects, deposit collection/reclaim and exact reconciliation. Unyt-level fees are outside the facility economics. Test stale commands, conflicting successors and replay on real conductors.
7. No atomic auction/funding or multiple providers. Deliberately left separate.

## Engine evidence
- crates/rave_engine/src/types/entries/rave/parked_link/mod.rs: authoritative key suffix and named payload lookup.
- crates/rave_engine/src/rhai_engine/rhai_functions/dna_helper.rs: get_spend_links_author retrieves parked link creator.
- crates/rave_engine/src/types/entries/smart_agreement/custom_input.rs: derive_previous_execution emits null or {id, output}; migrated carry has no local id.
- dnas/alliance/zomes/integrity/transactor/src/entries/rave/create.rs: input binding, replay, unique source conservation, authorized executor, recorded timestamp tolerance and preceding action floor.
- crates/rave_engine/src/json_schema_validator/mod.rs: supported schema subset and unwrapping of recorded data.
