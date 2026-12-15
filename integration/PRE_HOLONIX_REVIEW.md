# Pre-Holonix engineering review — v0.3.0 validation pass
Target Unyt v1.0.3, commit 5df508cf45b305ff94bf37577b9fc22d78cdf913. The Rhai template, rules and state version are unchanged. This branch hardens off-chain deployment checks and adds independent tests; it is not a runtime certification.

## Local verification
- 33 tests passed in the local Python suite comprising the 18 existing v0.3 tests and 15 new tests. The previous 20 v0.2 tests remain in the repository, but were not rerun in this pass.
- 20,000 split-arithmetic comparisons and 16,200 accepted model transitions (200 seeded traces, 81 steps each) were checked. The combined model compares fees, remaining principal, paid fees, servicing dues, remainders and draw eligibility against an independently expressed arbitrary-precision oracle. The oracle independently checks its fund conservation and reserve invariants.
- Actual Rhai execution, WASM build, schema validation by RAVE and real ledger settlement remain untested. The new exporter test uses synthetic JSON, not genuine conductor records.

## Export audit
The former preflight's Python equality could confuse booleans, integers and floats, and Serde serializes unit variants such as ExecutorProvided and Default as strings although the example files use null-tag objects. The comparison now handles these exact representations and rejects duplicate JSON keys, non-finite numbers and type mismatches.

Use the full export auditor (both IDs must have been independently obtained from trusted chain records):
```bash
python3 tools/facility_audit.py terms.json "$CODE_TEMPLATE_ID" "$AGREEMENT_ID" published_agreement.json published_template.json
```
The checker compares both record identities, fixed rules, authorisations, template version, engine, execution bytes (MessagePack-encoded UTF-8 string), options and all schemas. It does not validate HoloHash checksums or signatures, authenticate JSON, resolve the global unit definition, or establish whether a multi-run agreement has previously executed. Independently verify records, no prior execution before initial funding, unit identity, precision and first-law conservation. A matching export is not permission to fund a live agreement.

## Confirmed integration issues
1. Rhai uses i64 by default unless the only_i32 feature is enabled. The pinned Unyt dependency declarations do not enable it; verify the complete dependency feature graph and actual WASM execution. See https://rhai.rs/book/language/numbers.html and https://rhai.rs/book/start/builds/wasm.html.
2. In dnas/alliance/zomes/coordinator/transactor/src/entries/rave/mod.rs, an empty RAVEExecuteInputs.links list means all applicable parked links, not zero. A nonempty selection filters existing links by transaction ID; it does not itself guarantee completeness or freshness. For activation, draw and repayment, inspect the exact intended transaction IDs and select the required records; re-read the agreement head after ambiguous failure. A checkpoint with an empty list can encounter outstanding commands or spends and fail. Test this explicitly. Do not automatically delete stale or extra links to force a checkpoint.
3. In dnas/alliance/zomes/integrity/transactor/src/links/parked_link/delete.rs, only the assigned executor can delete a parked link. Deletion is not demonstrated to refund value. The observed create_reclaim_balance path in entries/reclaim.rs follows Reject/negotiation history, not a proven generic parked-spend refund. Do not assume an unused, rejected or post-closure parked spend is recoverable using that path. A refund-only RAVE operation or native supported cancellation needs separately verified semantics. Until then, park funds only for the intended immediate operation, prevent submissions against expired/closed agreements, and do not deploy with real funds.
4. Prior and new native test fixtures still need actual compilation. Test both nonzero and zero rates, exact expiry, fee boundaries, multiple pending links, failed execution preserving ledger state, collection/replay and overdue repayment. Check error reasons and all ledger effects. Do not change the expected results to hide a failing implementation.

## Next validation route
If Holonix is unavailable locally, a separate opt-in GitHub Actions workflow could check out the pinned public Unyt commit plus submodules, install the upstream Nix toolchain, run integration/install.py, run cargo test, and then build/run the full-arc conductor target. The upstream workflow .github/workflows/sweettest.yaml demonstrates Nix and the build path. No workflow has been enabled or run by this pass. CI runner time, dependency downloads, storage and permissions must be considered. The immediate gate remains the actual engine run; model tests cannot substitute for it.
