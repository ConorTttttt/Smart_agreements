/// Subject: Fully funded revolving liquidity facility, base unit 0, v0.1.0.
/// Inputs: fixed terms; predecessor (GetPreviousExecution); provider and borrower
/// balance spends; borrower commands (consumed ParkedData); executor operation.
/// Summary: Reserve the entire commitment; accrue simple ACT/365 charges on
/// undrawn and drawn capacity; apply repayments fees-first; release at maturity.
/// Amounts are bounded integer hundredths of unit 0; no floating point arithmetic.
/// Deployment: require a sole authorized executor, fixed roles and input rules.

fn check(ok, message) { if !ok { throw message; } }
fn digits(s) {
    check(s.len > 0, "empty numeric string");
    for c in s { check("0123456789".contains(c), "invalid amount digit"); }
}
fn minor(s) {
    check(type_of(s) == "string", "amount must be a string");
    let parts = s.split(".");
    check(parts.len <= 2, "bad decimal");
    digits(parts[0]);
    check(parts[0].len <= 7, "amount too large");
    let n = parse_int(parts[0]) * 100;
    if parts.len == 2 {
        digits(parts[1]);
        check(parts[1].len <= 18, "decimal too long");
        let i = 0;
        for c in parts[1] {
            if i == 0 { n += parse_int(c.to_string()) * 10; }
            else if i == 1 { n += parse_int(c.to_string()); }
            else { check(c == '0', "sub-cent amount unsupported"); }
            i += 1;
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
    for item in entries {
        let d = item.data;
        check(d.amount.len == 1 && d.amount.contains("0"), "base unit only");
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
let now = executed_timestamp;
let t = elapsed(terms.start_timestamp, now, term);
let op = inputs.operation.data;
let provider = parked(consumed_inputs.provider_spender, terms.provider);
let payment = parked(consumed_inputs.borrower_spender, terms.borrower);
let commands = consumed_inputs.borrower_withdrawer;
let prev = if type_of(inputs.previous_execution) == "map" { inputs.previous_execution.data } else { () };
let s = #{seq: 0, principal: 0, reserve: 0, fees: 0, remainder: 0, last_elapsed: 0, last_timestamp: now, status: "unfunded"};
let old_source = ();
if type_of(prev) == "map" && prev.contains("output") {
    s = prev.output.carryover;
    old_source = prev.id;
    let lock = prev.output.locked ?? #{};
    check(lock.len <= 1 && (lock.len == 0 || lock.contains("0")), "bad prior lock");
    check(minor(lock["0"] ?? "0") == s.reserve, "prior lock mismatch");
    check(!is_before(now, s.last_timestamp), "time regression");
    check(t >= s.last_elapsed, "elapsed regression");
    check(s.status != "closed", "facility closed");
    check(s.principal >= 0 && s.principal <= cap && s.reserve >= 0 && s.fees >= 0 && s.remainder >= 0 && s.remainder < DEN, "bad prior state");
    if s.status == "active" { check(s.reserve + s.principal == cap, "prior reserve invariant"); }
    else { check(s.status == "overdue" && s.reserve == 0 && s.last_elapsed == term, "bad prior status"); }
}
let old_reserve = s.reserve;
let to_provider = 0;
let to_borrower = 0;
let draw = 0;
let fees_paid = 0;
let principal_paid = 0;
let release = 0;

if s.status == "unfunded" {
    check(op == "activate" && t < term, "activation required before maturity");
    check(provider.total == cap && payment.total == 0, "exact provider funding required");
    check(commands.len == 1, "borrower activation consent required");
    let cmd = commands[0].data;
    check(cmd.operation == "activate" && cmd.expected_seq == 0 && cmd.amount_minor == 0, "invalid activation consent");
    s.reserve = cap;
    s.status = "active";
} else {
    check(provider.total == 0, "no further provider funding");
    // Bound: cap<=1e8, rate<=2000, dt<=31536000; numerator <=6.3072e18 + DEN.
    if s.status == "active" {
        let dt = t - s.last_elapsed;
        let numerator = ((cap - s.principal) * cr + s.principal * br) * dt + s.remainder;
        s.fees += numerator / DEN;
        s.remainder = numerator % DEN;
        if t == term {
            if s.remainder > 0 { s.fees += 1; s.remainder = 0; }
            release = s.reserve;
            to_provider += release;
            s.reserve = 0;
            s.status = "overdue";
        }
    }
    if op == "draw" {
        check(s.status == "active" && t < term, "draw unavailable at maturity");
        check(payment.total == 0 && commands.len == 1, "one borrower draw consent required");
        let cmd = commands[0].data;
        check(cmd.operation == "draw" && cmd.expected_seq == s.seq, "stale or invalid draw consent");
        draw = cmd.amount_minor;
        check(type_of(draw) == "i64" && draw > 0 && draw <= s.reserve, "draw exceeds available liquidity");
        s.principal += draw;
        s.reserve -= draw;
        to_borrower += draw;
    } else if op == "repay" {
        check(commands.len == 0 && payment.total > 0, "repayment requires borrower funds only");
        check(payment.total <= s.fees + s.principal, "overpayment rejected");
        fees_paid = if payment.total < s.fees { payment.total } else { s.fees };
        principal_paid = payment.total - fees_paid;
        s.fees -= fees_paid;
        s.principal -= principal_paid;
        to_provider += fees_paid;
        if s.status == "active" { s.reserve += principal_paid; }
        else { to_provider += principal_paid; }
    } else if op == "checkpoint" {
        check(commands.len == 0 && payment.total == 0, "checkpoint cannot consume funds or requests");
    } else { throw "unsupported operation"; }
}
if s.status == "overdue" && s.principal == 0 && s.fees == 0 { s.status = "closed"; }
s.last_elapsed = t;
s.last_timestamp = now;
check(s.seq < 2147483647, "sequence exhausted");
s.seq += 1;
if s.status == "active" { check(s.reserve + s.principal == cap, "reserve invariant"); }
else { check(s.reserve == 0, "mature facility cannot retain reserve"); }
check(old_reserve + provider.total + payment.total == s.reserve + to_provider + to_borrower, "conservation failure");
let sources = provider.sources;
for source in payment.sources { check(!sources.contains(source), "duplicate spend source"); sources.push(source); }
if old_reserve > 0 { sources.push(old_source); }
let allocations = [];
if to_provider > 0 { allocations.push(#{receiver: terms.provider, amounts: unitmap(to_provider), sources: sources}); }
if to_borrower > 0 { allocations.push(#{receiver: terms.borrower, amounts: unitmap(to_borrower), sources: sources}); }
if allocations.len == 0 && provider.total + payment.total > 0 {
    allocations.push(#{receiver: terms.provider, amounts: #{}, sources: sources});
}
let out = #{unyt_allocation: allocations, carryover: s, computed_values: #{
    status: s.status, sequence: s.seq, principal_minor: s.principal,
    available_minor: s.reserve, fees_due_minor: s.fees, fee_remainder: s.remainder,
    drawn_minor: draw, fees_paid_minor: fees_paid, principal_paid_minor: principal_paid,
    released_minor: release, elapsed_seconds: t
}};
if s.reserve > 0 { out.locked = unitmap(s.reserve); }
return #{output: out};
