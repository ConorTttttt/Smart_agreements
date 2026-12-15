# Facility transition contract and bounded verification

Target: v0.3.0 unchanged. This is a mathematical specification and a finite Python model, not a proof of implementation equivalence or of network consensus.

## State and operations

C = capacity; P = unpaid principal; R = locked reserve; F = unpaid whole minor-unit fees; A = cumulative fees paid; Q = exact fractional numerator; D = cumulative whole fees due at latest servicing boundary; T = maturity; t = recorded execution time.

Phases: unfunded -> active -> overdue -> closed (active may become closed at maturity in the same transition). No other phase transition allowed. No automatic action at time boundaries: a committed execution advances state.

| Operation | Guard | Effect |
| --- | --- | --- |
| activate | unfunded, exact funding C, before T, authenticated current consent | R=C; no retroactive accrual |
| draw(n) | active, before T, 0<n<=R, A>=D, authenticated unexpired sequence-bound consent | P+=n; R-=n; pay borrower n |
| repay(n) | active or overdue, positive authenticated balance spend | pay min(n,F) fees; apply remaining to principal; refund excess; principal replenishes active reserve or pays provider after maturity |
| checkpoint | active, advances capped time, no fresh funds/commands | accrue; if at T release reserve, stop accrual, close only if P=F=0 |
| any after closure | false | reject |

All accepted nonactivation operations first accrue using opening principal. At maturity the combined fractional fee is rounded up once, reserve released, and no further accrual. A rejected operation produces no successor; actual atomicity is an engine responsibility. The sequence advances on accepted operations. Stale or unauthorised consent is abstracted as invalid, not cryptographically verified in the model.

## Safety invariants

1. Local conservation: R_old + funding + payment = R_new + provider payout + borrower payout. By induction, cumulative conservation holds from zero opening reserve, assuming every committed transition consumes its predecessor and inputs once.
2. Active backing: R+P=C, 0<=P,R<=C. After maturity R=0; closure additionally requires P=F=0.
3. Fee identity before maturity: (A+F)*K + Q = cumulative exact weighted-rate integral; K=365*86400*10000*1000000. At maturity A+F=ceil(integral/K), Q=0.
4. Lifetime bound: A+F<=ceil(C*borrowing_bps/10000), because drawn and undrawn rates never exceed borrowing rate and the charged interval is at most one year. A cannot decrease. Q lies in [0,K).
5. Due snapshot D is nondecreasing and D<=A+F. Draw eligibility requires A>=D after accruing to the current time; repayment remains possible in arrears.
6. Time and sequence never regress; no draw at or after T; no accrual after maturity; terminal state cannot reopen.
7. On a successful repayment the applied fee, principal and refund add exactly to the incoming payment. All payouts nonnegative.

These are safety properties, not liveness: the executor may refuse to author a valid transaction, and a borrower may not repay. No guarantee that all active states reach closure.

## Finite exploration

Run: `python3 -m unittest discover -s tests -p 'test_exhaustive_state_machine.py' -v`.

The action alphabet has six time points (start, quarter, half, three-quarter, maturity and one second after maturity), amounts 0 through capacity plus maximum fee plus one, and valid/stale/expired/wrong-author consent for selected commands. Four configurations use capacities 1,3,6,10 minor units and rates up to 2000 bps, with no servicing or quarterly/half-year servicing. Breadth-first search deduplicates complete states within each configuration and explores up to five transitions. The exact numerator is tracked independently of split arithmetic. The finite abstraction includes overdue repayments but does not model arbitrary concurrency, signatures, ledger receipts, actual parked links or all real amounts/timestamps.

Observed: 6,596 configuration-specific states; 939,774 examined edges (96,502 accepted and 843,272 rejected). 3 new tests pass; 36 current v0.3 offline tests pass including the prior 33. Older v0.2 tests are retained but not rerun here. Exact tested model blob: 4f95b09804e4d5c25c654321fad351d56d2fdaf2.

## Runtime obligations

Native fixtures add five tests for named refusal reasons, malformed spend data, incompatible state, a 32-link maximum valid batch under default engine budget, and maximum capacity/rate/full repayment. They have not been compiled or executed. They deliberately inject malformed script input, and do not replace integrity validation tests. The pinned app uses Rhai 1.24.0; Rhai defaults to i64 unless only_i32 is enabled, and the reviewed workspace and rave_engine Cargo declarations do not explicitly enable only_i32. Cargo feature unification and WASM runtime remain to be confirmed. Upstream RAVE config limits operations to 100000 and host calls to 1024. These numbers do not prove the maximum batch fits; the native test must establish it.

Remaining conductor acceptance: consumed-link replay, conflicting/forked successors, source-data binding, wrong executor, unit definition continuity, receipts, cancellation/reclaim, timestamp bounds, network fees and migration. A stale-command guard in Rhai is not a replay proof on a forked source chain. No changes to engine or financial semantics are made in this branch.
