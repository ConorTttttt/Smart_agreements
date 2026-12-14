# Continuous Payment Stream / Recurring Subscription

Experimental v0.2.1 template for Unyt v1.0.3 (`rave_engine` 0.16.0). One code template supports both a per-second stream (`period_seconds = 1`) and fixed-interval prepaid subscriptions. Each agreement has one payer, one different beneficiary, one authorised executor, the standard conserved monetary base unit (index 0), and one fixed term. It is not an automatic wallet debit or an infinite renewal facility.

## Configure

Replace the placeholder keys in one of the two documentation-only files under `agreements/` with valid Holochain keys. Publish the CodeTemplate and create the corresponding SmartAgreement with its fixed rules. The payer must have the same key in both roles. The executor may be a distinct keeper. No `ExecutorProvided` monetary inputs are used. Use only a network whose index 0 has been independently verified to be a standard MonetaryUnit. The script rejects every other index. Index 0 is not an authoritative type proof in a custom economy; the engine has no convenient dynamic unit-definition lookup exposed to Rhai. Verify the unit definition before parking funds.

| Input | Source | Meaning |
|---|---|---|
| `payer_spender_allocations` | `ProvidedBy: payer_spender`, `ParkedSpendBalance` | Engine-generated array of `{amount, source}` payloads; one exact full-term spend or two exact precision-proving spends are selected on opening. |
| `cancel` | `ProvidedBy: payer_sender`, consumed `ParkedData` | Park `{"cancel": true}` to request cancellation. The link must be authored by the original payer. |
| `unyt_index` | Fixed string | Must be `0`; verify standard monetary base-unit type. |
| `beneficiary` | Fixed string | Agent public key; checked by parsing a name-only allocation at opening. |
| `rate` | Fixed positive ZFuel string | Unsigned plain decimal, at most six fractional digits. |
| `period_seconds` | Fixed positive integer | One for a per-second stream; larger for subscriptions. |
| `term_periods` | Fixed positive integer | Number of prepaid periods. Product of period and term is capped at 315,360,000 seconds. |
| `previous_execution` | Custom `GetPreviousExecution` | Executor's canonical predecessor, or null on opening. |

## Lifecycle

1. The payer parks the required balance-backed funding spends (see precision rule below), and the executor runs the agreement. The funding source is named in empty-amount allocations, validating both keys without creating collectable deposits. The start is the recorded execution timestamp, not the time the deposit was parked. Only the selected one or two deposits are consumed. Other funding links are rejected and remain parked.
2. The executor runs the agreement again when a payment is due. Each run derives the number of matured periods from the original start and the new execution timestamp. Only the difference from the last paid period count is allocated. The remainder stays in `locked`; the beneficiary collects the RAVE receipt separately. A run with no newly matured period and no valid cancellation fails rather than committing a no-op.
3. The payer may park consumed data `{"cancel": true}` using `payer_sender`. On processing it, matured amounts are allocated to the beneficiary and unearned funds returned to the original payer. If the full term has already matured, the agreement completes instead. Terminal runs omit `locked`; no subsequent run can reopen the agreement. Create a new agreement for renewal.

The example stream costs 864 units for 86,400 seconds at 0.01 per second; the subscription costs 100 units for four 604,800-second periods at 25 per period. Subscriptions bill in arrears for *completed* periods, not on calendar dates or in advance. Partial billing periods are unearned, with no proration. For metered hosting this is a time-based retainer, not proof that services were delivered.

## Funding precision rule (v0.2.1)

Let T = rate × term_periods. Ignore trailing decimal zeroes when counting significant fractional digits.

- If T has at least as many significant fractional digits as rate, park one spend of T.
- Otherwise park exactly two spends, one of rate and one of T − rate, both authored by the same payer. No single full-total spend is accepted in this case. If the two amounts are equal, they still must be separate links.

This proves rate precision through the DNA's validation of a rate-sized or equally precise parked amount, rather than trusting a user-supplied precision number. It is deliberately conservative. For the 24-hour example, park 0.01 and 863.99, not 864. For the weekly example park 100. For rate 0.125 and term 1 park 0.125. If the network has insufficient precision, the necessary spend cannot validate. A failed opening does not release already-parked spends; calculate the funding plan before parking.

## Output

`unyt_allocation` names exact sources and receivers. `locked` (active runs only) holds the balance. `carryover` keeps immutable terms, `start_at`, `last_at`, payer, paid period count and status. `computed_values` reports paid this run, cumulative paid, refunded this run, remaining locked, total funded, timestamps and status. All monetary values are exact strings; repeated doubling uses `add_fuel` and binary search uses `is_before` and `seconds_before`, with no floating-point arithmetic.

## Safety and trust boundaries

- Single `AuthorizedExecutor` is required by the DNA for `locked`. It can delay or omit settlements and cancellation, and it is needed for release of stray parked spends. Rejection preserves a parked link; it does **not** return the funds automatically or give the payer a unilateral reclaim path. Use the network's executor-authorised unpark/release flow. If funding is invalid and there is no acceptable deposit, the entire run fails without consuming it. Do not submit stray funds to a closed agreement.
- A premature cancellation is left parked and may be processed after opening. A malformed/unauthorised cancellation that reaches the script is removed by redaction only when a valid RAVE commits; an aborted no-op does not perform cleanup. Payloads missing the `cancel` key may be omitted by the input collector before Rhai sees them. Redaction is only used on data links, never monetary spends.
- Cancellation is effective at the actual accepted execution, not request submission. Recorded time is checked against the executor's action timestamp and source-chain ordering by the DNA, but it is not a universally trusted wall clock. The executor may be unavailable or censor requests. There is no guarantee of autonomous scheduled execution or zero transaction fees.
- Terms are compared against the previous run; an agreement update/migration or loss of the executor requires a separately designed recovery procedure. Do not migrate a funded stream without a tested recovery process. This template does not support new deposits, multiple payers, delegated cancellation, rate changes, top-ups, or renewal.
- This is a draft. Static checks and the Python accounting model are not a substitute for the real engine or conductor test. See the package validation report and companion sweettest before deploying any real funds.
