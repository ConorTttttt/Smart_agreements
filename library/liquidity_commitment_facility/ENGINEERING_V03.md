# Engineering changes v0.3.0
Pinned source target: Unyt v1.0.3 (5df508cf45b305ff94bf37577b9fc22d78cdf913). Not runtime-certified.

- Microsecond accrual removes origin-tick draw/repay arbitrage. Host canonicalization is verified by upstream parsers.rs tests (UTC Z, .500, .000001); no new host function is assumed.
- Weighted rate <= 200,000,000,000. Whole-second product <= 6,307,200,000,000,000,000. Fractional product + low limb < 200,000,000,000,000,000. High intermediate remains below i64 max; persisted limbs <=315359999999 and 999999. Elapsed microseconds <=31536000000000. Each persisted integer is JS-safe.
- Service snapshots at fixed period boundaries. Fee arrears suspend new draws only, do not seize funds or create penalties. Zero disables; no grace period or acceleration. Example 30 days. At maturity all fees/principal remain due and final fraction rounds once. No new debt asset.
- Checkpoints must advance contractual time. This prevents no-op checkpoints but cannot prevent the single executor intentionally invalidating a pending request or censoring execution.
- v3 state is incompatible with v2. New agreements only.
- Single executor, actual action-time accuracy, independently enforced unit identity/conservation, collateral/recovery, and migration remain engine/configuration or separate agreement concerns. No claim of production readiness.
