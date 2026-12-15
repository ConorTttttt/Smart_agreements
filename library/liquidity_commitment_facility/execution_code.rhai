/// Subject: Fully funded revolving liquidity facility, base unit 0, v0.3.0.
/// Inputs: fixed terms; predecessor (GetPreviousExecution); provider and borrower
/// balance spends; borrower commands (consumed ParkedData); executor operation.
/// Summary: Reserve the entire commitment; accrue simple ACT/365 charges on
/// undrawn and drawn capacity; apply repayments fees-first; release at maturity.
/// Amounts are bounded integer hundredths of unit 0; no floating point arithmetic.
/// Deployment: require a sole authorized executor, fixed roles and input rules.

fn check(ok, message) { if !ok { throw message; } }
fn digits(s) {
    check(s.len > 0, "empty numeric string");
    for i in 0..s.len { check("0123456789".contains(s[i]), "invalid amount digit"); }
}
fn minor(s) {
    check(type_of(s) == "string", "amount must be a string");
    check(s.len <= 26, "amount string too long");
    let parts = s.split(".");
    check(parts.len <= 2, "bad decimal");
    digits(parts[0]);
    check(parts[0].len <= 7, "amount too large");
    let n = parse_int(parts[0]) * 100;
    if parts.len == 2 {
        digits(parts[1]);
        check(parts[1].len <= 18, "decimal too long");
        for i in 0..parts[1].len {
            let c = parts[1][i];
            if i == 0 { n += parse_int(c.to_string()) * 10; }
            else if i == 1 { n += parse_int(c.to_string()); }
            else { check(c == '0', "sub-cent amount unsupported"); }
        }
    }
    check(n <= 120000000, "amount too large");
    n
}
fn amount(n) {
    check(n >= 0, "negative allocation");
    let f = n % 100;
    let whole = (n / 100).to_string();
    if f == 0 { return whole; }
    if f < 10 { return whole + ".0" + f.to_string(); }
    whole + "." + f.to_string()
}
fn unitmap(n) { if n == 0 { return #{}; } #{"0": amount(n)} }
fn parked(entries, owner) {
    let total = 0;
    let sources = [];
    check(type_of(entries) == "array" && entries.len <= 32, "invalid spend batch");
    for item in entries {
        let d = item.data;
        check(d.amount.len == 1 && d.amount.contains("0"), "base unit only");
        check(type_of(item.link_hash) == "string" && d.source == item.link_hash, "spend source mismatch");
        check(get_spend_links_author(item.link_hash) == owner, "wrong spend owner");
        let n = minor(d.amount["0"]);
        check(n > 0, "zero spend");
        check(!sources.contains(d.source), "duplicate source");
        total += n;
        check(total <= 120000000, "spend exceeds bound");
        sources.push(d.source);
    }
    #{total: total, sources: sources}
}
// Compare only the agreed fields; schemas forbid additional fields.
fn same_terms(a, b) {
    a.provider == b.provider && a.borrower == b.borrower &&
    a.executor == b.executor && a.capacity_minor == b.capacity_minor &&
    a.duration_seconds == b.duration_seconds &&
    a.commitment_bps == b.commitment_bps && a.borrowing_bps == b.borrowing_bps &&
    a.start_timestamp == b.start_timestamp && a.service_period_seconds == b.service_period_seconds
}
fn bounded_int(n, lo, hi) { type_of(n) == "i64" && n >= lo && n <= hi }
fn command(entry, borrower, now, seq, op, terms) {
    check(type_of(entry.link_hash) == "string", "command link required");
    check(get_spend_links_author(entry.link_hash) == borrower, "wrong command author");
    let c = entry.data;
    check(c.operation == op && bounded_int(c.expected_seq, 0, 2147483646) && c.expected_seq == seq, "stale or invalid command");
    check(type_of(c.valid_until) == "string" && is_before(now, c.valid_until), "expired command");
    check(same_terms(c.terms, terms), "command terms mismatch");
    c
}
// Whole seconds elapsed from a fixed origin, capped at the contractual term.
// Binary search uses registered deterministic timestamp helpers; no wall clock.
fn elapsed(start, now, term) {
    check(!is_before(now, start), "execution before start");
    let low = 0;
    let high = term;
    while low < high {
        let mid = low + (high - low + 1) / 2;
        if is_before(seconds_before(now, mid.to_string()), start) { high = mid - 1; }
        else { low = mid; }
    }
    low
}

// The v1.0.3 host normalizes RFC3339 to UTC with zero, three, or six
// fraction digits. Do not use lexical timestamp ordering or floating point.
fn fraction_us(c) {
    check(c.len >= 20 && c.len <= 27 && c[c.len-1] == 'Z' &&
        c[4] == '-' && c[7] == '-' && c[10] == 'T' &&
        c[13] == ':' && c[16] == ':', "unsupported canonical timestamp");
    if c.len == 20 { return 0; }
    check(c.len >= 22 && c[19] == '.', "bad timestamp fraction");
    let n = 0;
    for i in 20..(c.len-1) {
        check("0123456789".contains(c[i]), "bad timestamp digit");
        n = n * 10 + parse_int(c[i].to_string());
    }
    for i in (c.len-21)..6 { n *= 10; }
    n
}
fn elapsed_us(start, now, term) {
    let whole = elapsed(start, now, term);
    let delta = fraction_us(now) - fraction_us(start);
    if delta < 0 { delta += 1000000; }
    if whole == term { return term * 1000000; }
    whole * 1000000 + delta
}
// Store the fractional numerator in two limbs, each safe in JSON and JS.
// Never multiply a full-year microsecond interval by the weighted rate.
fn accrue(s, rate, dt_us, den) {
    check(dt_us >= 0 && dt_us <= 31536000000000, "invalid accrual interval");
    let low = rate * (dt_us % 1000000) + s.remainder_us;
    let high = rate * (dt_us / 1000000) + s.remainder + low / 1000000;
    s.fees += high / den;
    s.remainder = high % den;
    s.remainder_us = low % 1000000;
    s
}
check(type_of(1) == "i64", "facility requires 64-bit Rhai integers");
let DEN = 315360000000; // 365*86400*10000
let terms = inputs.terms.data;
let cap = terms.capacity_minor;
let term = terms.duration_seconds;
let cr = terms.commitment_bps;
let br = terms.borrowing_bps;
check(type_of(cap) == "i64" && cap > 0 && cap <= 100000000, "invalid capacity");
check(type_of(term) == "i64" && term > 0 && term <= 31536000, "invalid duration");
check(type_of(cr) == "i64" && type_of(br) == "i64" && cr >= 0 && br >= cr && br <= 2000, "invalid rates");
check(terms.provider != terms.borrower, "distinct parties required");
check(executor_pub_key == terms.executor, "wrong executor");
let service = terms.service_period_seconds;
check(bounded_int(service, 0, term) && (service == 0 || service >= 60), "invalid servicing period");
let now = seconds_before(executed_timestamp, "0");
let start = seconds_before(terms.start_timestamp, "0");
let t = elapsed_us(start, now, term);
let maturity = term * 1000000;
let service_us = service * 1000000;
let op = inputs.operation.data;
let provider = parked(consumed_inputs.provider_spender_allocations, terms.provider);
let payment = parked(consumed_inputs.borrower_spender_allocations, terms.borrower);
let commands = consumed_inputs.borrower_withdrawer;
check(type_of(commands) == "array" && commands.len <= 1, "invalid command batch");
check(type_of(inputs.previous_execution) == "map" && inputs.previous_execution.contains("data"), "previous execution input required");
let prev = inputs.previous_execution.data;
let max_fees = (cap * br + 9999) / 10000;
let s = #{state_version: 3, agreement: ea_id, terms: terms, seq: 0, principal: 0, reserve: 0, fees: 0, fees_paid_total: 0, remainder: 0, remainder_us: 0, last_elapsed_us: 0, service_due_total: 0, service_boundary_us: 0, last_timestamp: now, status: "unfunded"};
let old_source = ();
if prev != () {
    check(type_of(prev) == "map" && prev.contains("output") && type_of(prev.id) == "string", "invalid predecessor");
    s = prev.output.carryover;
    check(type_of(s) == "map" && s.state_version == 3 && s.agreement == ea_id && same_terms(s.terms, terms), "incompatible predecessor or terms");
    old_source = prev.id;
    let lock = prev.output.locked ?? #{};
    check(lock.len <= 1 && (lock.len == 0 || lock.contains("0")), "bad prior lock");
    check(minor(lock["0"] ?? "0") == s.reserve, "prior lock mismatch");
    check(!is_before(now, s.last_timestamp), "time regression");
    check(t >= s.last_elapsed_us, "elapsed regression");
    check(s.status != "closed", "facility closed");
    check(bounded_int(s.seq, 1, 2147483646) && bounded_int(s.principal, 0, cap) &&
        bounded_int(s.reserve, 0, cap) && bounded_int(s.fees, 0, max_fees) &&
        bounded_int(s.fees_paid_total, 0, max_fees) && s.fees + s.fees_paid_total <= max_fees &&
        bounded_int(s.remainder, 0, DEN - 1) && bounded_int(s.remainder_us, 0, 999999) &&
        bounded_int(s.last_elapsed_us, 0, maturity) && bounded_int(s.service_due_total, 0, s.fees + s.fees_paid_total) &&
        bounded_int(s.service_boundary_us, 0, s.last_elapsed_us), "bad prior state");
    check((service_us == 0 && s.service_boundary_us == 0 && s.service_due_total == 0) ||
        (service_us > 0 && s.service_boundary_us % service_us == 0), "invalid servicing state");
    check(s.last_elapsed_us == elapsed_us(start, seconds_before(s.last_timestamp, "0"), term), "prior elapsed mismatch");
    if s.status == "active" { check(s.reserve + s.principal == cap && s.last_elapsed_us < maturity, "prior reserve invariant"); }
    else { check(s.status == "overdue" && s.reserve == 0 && s.last_elapsed_us == maturity && s.remainder == 0 && s.remainder_us == 0 && s.principal + s.fees > 0, "bad prior status"); }
}
let old_reserve = s.reserve;
let to_provider = 0;
let to_borrower = 0;
let draw = 0;
let fees_paid = 0;
let principal_paid = 0;
let release = 0;
let refund = 0;

if s.status == "unfunded" {
    check(op == "activate" && t < maturity, "activation required before maturity");
    check(provider.total == cap && payment.total == 0, "exact provider funding required");
    check(commands.len == 1, "borrower activation consent required");
    let cmd = command(commands[0], terms.borrower, now, 0, "activate", terms);
    check(bounded_int(cmd.amount_minor, 0, 0), "invalid activation consent");
    s.reserve = cap;
    s.status = "active";
} else {
    check(provider.total == 0, "no further provider funding");
    // Bound: cap<=1e8, rate<=2000, dt<=31536000; numerator <=6.3072e18 + DEN.
    if s.status == "active" {
        let cursor = s.last_elapsed_us;
        let rate = (cap - s.principal) * cr + s.principal * br;
        // Snapshot cumulative whole-cent fees at the latest completed fixed
        // service period. No loops over missed periods; prior principal was
        // constant throughout this interval. Payments already made count.
        if service_us > 0 {
            let boundary = (t / service_us) * service_us;
            if boundary > cursor {
                s = accrue(s, rate, boundary - cursor, DEN);
                s.service_boundary_us = boundary;
                s.service_due_total = s.fees + s.fees_paid_total;
                cursor = boundary;
            }
        }
        s = accrue(s, rate, t - cursor, DEN);
        if t == maturity {
            if s.remainder > 0 || s.remainder_us > 0 { s.fees += 1; s.remainder = 0; s.remainder_us = 0; }
            release = s.reserve;
            to_provider += release;
            s.reserve = 0;
            s.status = "overdue";
        }
    }
    if op == "draw" {
        check(s.status == "active" && t < maturity, "draw unavailable at maturity");
        check(payment.total == 0 && commands.len == 1, "one borrower draw consent required");
        check(s.fees_paid_total >= s.service_due_total, "fee servicing arrears: draw suspended");
        let cmd = command(commands[0], terms.borrower, now, s.seq, "draw", terms);
        draw = cmd.amount_minor;
        check(type_of(draw) == "i64" && draw > 0 && draw <= s.reserve, "draw exceeds available liquidity");
        s.principal += draw;
        s.reserve -= draw;
        to_borrower += draw;
    } else if op == "repay" {
        check(commands.len == 0 && payment.total > 0, "repayment requires borrower funds only");
        let due = s.fees + s.principal;
        let applied = if payment.total < due { payment.total } else { due };
        refund = payment.total - applied;
        to_borrower += refund;
        fees_paid = if applied < s.fees { applied } else { s.fees };
        principal_paid = applied - fees_paid;
        s.fees -= fees_paid;
        s.fees_paid_total += fees_paid;
        s.principal -= principal_paid;
        to_provider += fees_paid;
        if s.status == "active" { s.reserve += principal_paid; }
        else { to_provider += principal_paid; }
    } else if op == "checkpoint" {
        check(commands.len == 0 && payment.total == 0, "checkpoint cannot consume funds or requests");
        check(t > s.last_elapsed_us, "checkpoint must advance contractual time");
    } else { throw "unsupported operation"; }
}
if s.status == "overdue" && s.principal == 0 && s.fees == 0 { s.status = "closed"; }
s.last_elapsed_us = t;
s.last_timestamp = now;
check(s.seq < 2147483647, "sequence exhausted");
s.seq += 1;
if s.status == "active" { check(s.reserve + s.principal == cap, "reserve invariant"); }
else { check(s.reserve == 0, "mature facility cannot retain reserve"); }
check(s.fees + s.fees_paid_total <= max_fees && s.principal >= 0 && s.principal <= cap && s.remainder >= 0 && s.remainder < DEN && s.remainder_us >= 0 && s.remainder_us < 1000000 && s.service_due_total <= s.fees + s.fees_paid_total, "post-state bounds");
check(old_reserve + provider.total + payment.total == s.reserve + to_provider + to_borrower, "conservation failure");
let sources = provider.sources;
for source in payment.sources { check(!sources.contains(source), "duplicate spend source"); sources.push(source); }
if old_reserve > 0 { check(!sources.contains(old_source), "duplicate predecessor source"); sources.push(old_source); }
let allocations = [];
if to_provider > 0 { allocations.push(#{receiver: terms.provider, amounts: unitmap(to_provider), sources: sources}); }
if to_borrower > 0 { allocations.push(#{receiver: terms.borrower, amounts: unitmap(to_borrower), sources: sources}); }
if allocations.len == 0 && provider.total + payment.total > 0 {
    allocations.push(#{receiver: terms.provider, amounts: #{}, sources: sources});
}
let out = #{unyt_allocation: allocations, carryover: s, computed_values: #{
    status: s.status, sequence: s.seq, principal_minor: s.principal,
    available_minor: s.reserve, fees_due_minor: s.fees, fee_remainder: s.remainder, fee_remainder_us: s.remainder_us,
    service_due_total_minor: s.service_due_total,
    service_arrears_minor: if s.service_due_total > s.fees_paid_total { s.service_due_total - s.fees_paid_total } else { 0 },
    service_boundary_us: s.service_boundary_us,
    drawn_minor: draw, fees_paid_minor: fees_paid, principal_paid_minor: principal_paid,
    released_minor: release, refunded_minor: refund, fees_paid_total_minor: s.fees_paid_total, elapsed_seconds: t / 1000000, elapsed_microseconds: t,
    drawable_minor: if s.status == "active" && s.fees_paid_total >= s.service_due_total { s.reserve } else { 0 }
}};
if s.reserve > 0 { out.locked = unitmap(s.reserve); }
return #{output: out};
