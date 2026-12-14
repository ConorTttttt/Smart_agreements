/// Subject: continuous_payment_stream — prepaid time-based payment streams and fixed-interval subscriptions.
///
/// Inputs:
/// payer_spender_allocations: balance-backed opening funding; one exact total if it proves rate precision, otherwise two exact spends (rate and total minus rate). Extras stay parked.
/// cancel: array of consumed ParkedData boolean links ({ "cancel": true }); valid payer-authored links cancel after opening, malformed/unauthorised links may be redacted on a successful run.
/// unyt_index: "0" only; deploy only on a verified standard monetary base unit.
/// beneficiary: fixed AgentPubKeyB64 receiving matured payments.
/// rate: fixed positive ZFuel string paid per completed period.
/// period_seconds: fixed positive integer length of one period (1 = per-second stream; >1 = fixed-interval subscription).
/// term_periods: fixed positive integer count of periods; period_seconds * term_periods <= 315,360,000 (10 years).
/// previous_execution: engine-derived predecessor (Custom GetPreviousExecution); null on opening run.
///
/// Summary:
/// Starts at the opening RAVE's executed_timestamp, validates the beneficiary key upfront via a name-only allocation,
/// and locks the exact prepaid funding (rate * term_periods) only after its precision has been proven by the parked amounts. Subsequent runs settle whole matured periods using exact
/// repeated-doubling ZFuel arithmetic and binary search over seconds_before/is_before, rejecting no-op executions.
/// A valid cancellation settles earned whole periods to the beneficiary and refunds unearned escrow to the payer,
/// omitting `locked` on terminal runs. Requires AuthorizedExecutor.

fn equal_fuel(a, b) {
    is_greater_than_eq(a, b) && is_greater_than_eq(b, a)
}

fn positive_fuel(a) {
    is_greater_than_eq(a, "0") && !is_greater_than_eq("0", a)
}

// Check an unsigned plain decimal and return the number of significant
// fractional digits (trailing zeroes are not significant). No floats.
// ZFuel 0.9.1 supports at most six decimal places.
fn decimal_places(text) {
    if type_of(text) != "string" || text.len() == 0 || text.len() > 32 {
        throw "Rate or amount must be a bounded plain decimal string";
    }
    let dot = false;
    let whole = 0;
    let fraction = 0;
    let significant = 0;
    for ch in text {
        if ch == '.' && !dot {
            dot = true;
        } else if ch >= '0' && ch <= '9' {
            if dot {
                fraction += 1;
                if ch != '0' {
                    significant = fraction;
                }
            } else {
                whole += 1;
            }
        } else {
            throw "Rate or amount must be an unsigned plain decimal";
        }
    }
    if whole == 0 || (dot && fraction == 0) || fraction > 6 {
        throw "Rate or amount exceeds supported decimal precision or syntax";
    }
    significant
}

// Exact multiplication by a nonnegative bounded integer using only ZFuel addition.
fn scale_fuel(rate, count) {
    let n = count;
    let result = "0";
    let chunk = rate;
    while n > 0 {
        if n % 2 == 1 {
            result = add_fuel(result, chunk);
        }
        n = n / 2;
        if n > 0 {
            chunk = add_fuel(chunk, chunk);
        }
    }
    result
}

// Largest k <= cap such that start_at + k * period <= now.
fn matured_periods(start_at, now, period, cap) {
    let low = 0;
    let high = cap;
    while low < high {
        let mid = low + (high - low + 1) / 2;
        let candidate = seconds_before(now, (mid * period).to_string());
        if is_before(candidate, start_at) {
            high = mid - 1;
        } else {
            low = mid;
        }
    }
    low
}

fn make_allocation(receiver, index, amount, source) {
    let amounts = #{};
    if positive_fuel(amount) {
        amounts[index] = amount;
    }
    #{
        "receiver": receiver,
        "amounts": amounts,
        "sources": [source]
    }
}

let index = inputs.unyt_index.data;
let beneficiary = inputs.beneficiary.data;
// Index 0 is the standard Unyt base monetary unit. Non-standard
// economies must verify their base-unit definition before deploying.
if index != "0" {
    throw "Only base unit index 0 is supported";
}
let rate_places = decimal_places(inputs.rate.data);
let rate = add_fuel(inputs.rate.data, "0");
let period = inputs.period_seconds.data;
let term = inputs.term_periods.data;

// Bound the product before multiplication (ten 365-day years maximum).
if type_of(period) != type_of(1) || type_of(term) != type_of(1) {
    throw "Period and term must be integers";
}
if period < 1 || period > 315360000 || term < 1 {
    throw "Invalid period or term";
}
if term > 315360000 / period {
    throw "Term exceeds the ten-year bound";
}
if !positive_fuel(rate) {
    throw "Rate must be positive";
}

let total = scale_fuel(rate, term);
let prior = inputs.previous_execution.data;
let deposits = consumed_inputs.payer_spender_allocations ?? [];
let cancels = consumed_inputs.cancel ?? [];

let rejected_links = [];
let redacted_links = [];

let payer = "";
let start_at = executed_timestamp;
let last_at = executed_timestamp;
let paid_periods = 0;
let available = total;
let source = "";
let opening_sources = [];
let cancel_now = false;
let is_opening = type_of(prior) == "()";

if is_opening {
    // Leave any premature cancel links parked intact until after opening.
    for entry in cancels {
        rejected_links.push(#{
            "hash": entry.link_hash,
            "reason": "Open the agreement before applying cancellation"
        });
    }

    // The total may hide precision: 0.001 * 1000 == 1. An accepted
    // parked spend of 1 does not prove a 0.001 receipt is representable.
    // If the total has fewer significant fractional digits than the rate,
    // require separate validated spends of rate and total-rate instead.
    // Each deposit's amount is validated by the DNA against its unit.
    let split = decimal_places(total) < rate_places;
    let rest = sub_fuel(total, rate);
    let rate_found = false;
    let rest_found = false;
    for entry in deposits {
        let deposit = entry.data;
        if type_of(deposit) != "map" || type_of(deposit.amount) != "map" {
            rejected_links.push(#{ "hash": entry.link_hash, "reason": "Invalid funding payload" });
            continue;
        }
        if deposit.amount.len() != 1 || !(index in deposit.amount) {
            rejected_links.push(#{ "hash": entry.link_hash, "reason": "Funding must contain only the configured unit" });
            continue;
        }
        let amount = deposit.amount[index];
        let use_rate = split && !rate_found && equal_fuel(amount, rate);
        let use_rest = split && !use_rate && !rest_found && equal_fuel(amount, rest);
        let use_total = !split && opening_sources.len() == 0 && equal_fuel(amount, total);
        if !(use_rate || use_rest || use_total) {
            rejected_links.push(#{ "hash": entry.link_hash, "reason": "Deposit is not a required exact funding amount" });
            continue;
        }
        let candidate_payer = get_spend_links_author(deposit.source);
        if candidate_payer == beneficiary || (payer != "" && candidate_payer != payer) {
            rejected_links.push(#{ "hash": entry.link_hash, "reason": "Funding must be from the same payer, distinct from beneficiary" });
            continue;
        }
        payer = candidate_payer;
        opening_sources.push(deposit.source);
        if use_rate { rate_found = true; }
        if use_rest { rest_found = true; }
    }
    if split && !(rate_found && rest_found) {
        throw "Precision proof requires two exact deposits: rate and total minus rate";
    }
    if !split && opening_sources.len() != 1 {
        throw "Initial exact funding deposit is required";
    }
} else {
    if type_of(prior) != "map" {
        throw "Invalid predecessor";
    }
    let state = prior.output.carryover;
    if type_of(state) != "map" || state.status != "active" {
        throw "Agreement is closed or its predecessor is invalid";
    }
    if state.unyt_index != index || state.beneficiary != beneficiary ||
       !equal_fuel(state.rate, rate) || state.period_seconds != period ||
       state.term_periods != term {
        throw "Immutable terms changed";
    }
    payer = state.payer;
    start_at = state.start_at;
    last_at = state.last_at;
    paid_periods = state.paid_periods;
    if type_of(paid_periods) != type_of(1) || paid_periods < 0 || paid_periods >= term {
        throw "Invalid prior paid period count";
    }
    if is_before(executed_timestamp, last_at) || is_before(last_at, start_at) {
        throw "Nonmonotonic execution time";
    }
    let old_lock = prior.output.locked;
    if type_of(old_lock) != "map" || old_lock.len() != 1 || !(index in old_lock) {
        throw "Invalid previous lock";
    }
    available = old_lock[index];
    if !equal_fuel(available, scale_fuel(rate, term - paid_periods)) {
        throw "Prior lock does not match unpaid periods";
    }
    source = prior.id;
    if type_of(source) != "string" {
        throw "Missing predecessor source; migration unsupported";
    }

    // Never consume or redact stray post-opening deposits; leave them parked for executor-assisted release.
    for entry in deposits {
        rejected_links.push(#{
            "hash": entry.link_hash,
            "reason": "Additional deposits are not supported; leave unconsumed"
        });
    }

    // Valid payer-authored { "cancel": true } links are consumed; junk/unauthorised
    // cancel links are redacted on successful economic runs only.
    for entry in cancels {
        if type_of(entry.data) != "bool" || entry.data != true {
            redacted_links.push(#{
                "hash": entry.link_hash,
                "reason": "Invalid cancellation request; expected true"
            });
            continue;
        }
        if get_spend_links_author(entry.link_hash) != payer {
            redacted_links.push(#{
                "hash": entry.link_hash,
                "reason": "Only the funding payer may cancel"
            });
            continue;
        }
        cancel_now = true;
    }
}

let earned = 0;
if !is_opening {
    earned = matured_periods(start_at, executed_timestamp, period, term);
}
if earned < paid_periods {
    throw "Entitlement cannot decrease";
}

let due = scale_fuel(rate, earned - paid_periods);
if !is_opening && !cancel_now && !positive_fuel(due) {
    throw "No newly matured periods to settle and no cancellation request";
}
if !is_greater_than_eq(available, due) {
    throw "Insufficient escrow";
}

let remainder = sub_fuel(available, due);
let refund = "0";
let status = "active";
if earned == term {
    status = "completed";
} else if cancel_now {
    status = "cancelled";
    refund = remainder;
    remainder = "0";
}

let allocations = [];
if is_opening {
    // Name-only allocations (empty amounts) register the conserved funding source
    // AND force AgentPubKey validation on both payer and beneficiary before locking
    // funds, without generating deposit notifications or collectable receipts.
    for funding_source in opening_sources {
        allocations.push(make_allocation(payer, index, "0", funding_source));
        allocations.push(make_allocation(beneficiary, index, "0", funding_source));
    }
} else {
    if positive_fuel(due) {
        allocations.push(make_allocation(beneficiary, index, due, source));
    }
    if positive_fuel(refund) {
        allocations.push(make_allocation(payer, index, refund, source));
    }
}

let output = #{
    "unyt_allocation": allocations,
    "carryover": #{
        "status": status,
        "payer": payer,
        "beneficiary": beneficiary,
        "unyt_index": index,
        "rate": rate,
        "period_seconds": period,
        "term_periods": term,
        "start_at": start_at,
        "last_at": executed_timestamp,
        "paid_periods": earned
    },
    "computed_values": #{
        "status": status,
        "payer": payer,
        "beneficiary": beneficiary,
        "unyt_index": index,
        "start_at": start_at,
        "settled_at": executed_timestamp,
        "period_seconds": period,
        "term_periods": term,
        "paid_periods": earned,
        "paid_this_run": due,
        "total_paid": scale_fuel(rate, earned),
        "refunded_this_run": refund,
        "remaining_locked": remainder,
        "total_funded": total
    }
};

// Omit `locked` on terminal runs (matching lockbox) rather than emitting `{}`.
if positive_fuel(remainder) {
    let locked_out = #{};
    locked_out[index] = remainder;
    output.locked = locked_out;
}

let result = #{ "output": output };
if rejected_links.len() > 0 {
    result.rejected_links = rejected_links;
}
if redacted_links.len() > 0 {
    result.redacted_links = redacted_links;
}
return result;

