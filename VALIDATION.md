# v0.2.1 validation status

Target Unyt v1.0.3 / rave_engine 0.16.0. This patch supersedes the v0.2 validation report; the old report remains on its original branch.

## Changes
- Enforce base index 0 and unsigned, bounded plain-decimal rates (at most six decimal digits; ZFuel 0.9.1).
- Require a rate-sized spend plus total-minus-rate when the exact total hides the rate's significant precision. Only one payer may provide the two spends. Otherwise the exact total alone proves the rate is representable. This relies on DNA validation of each parked spend's amount.
- Restrict deployment to a verified standard monetary base unit. Index 0 alone does not prove monetary type in custom networks. A dynamic, authoritative unit-definition check is not implemented by this release of the script.
- Seed the payer with a positive balance in the Rust test; disable fees in that fixture; inspect live parked-link standing and verify both consumed and rejected links.
- Assert named errors; exercise unsupported index, excessive rate precision, split funding, natural completion, fractional receipt collection and payer ledger balances.

## Test status

The Python tests model arithmetic and funding-plan precision, not Rhai execution. The Rust test is source-reviewed but has not been compiled or run in a conductor. See the README for the commands. No production deployment or security audit has occurred.

## Remaining risks

Executor censorship or key loss, request-time versus processing-time cancellation, stranded rejected deposits, migration, network/unit changes, untrusted configuration, and adversarial/large-batch behavior remain to be addressed. Never use real funds until native validation and security review are complete.
