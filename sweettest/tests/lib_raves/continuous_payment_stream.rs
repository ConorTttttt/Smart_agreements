//! Lifecycle, adversarial, arithmetic-boundary and overlapping-call tests for Unyt v1.0.3 (rave_engine 0.16.0).
//! Run with a real conductor in Full arc mode; no mocked clock or float amounts.
//! The fixture uses the public library loader but instantiates agreements explicitly,
//! since example_agreement_rules_*.json files are intentionally not loaded live.
use std::collections::HashMap;
use sweettest::prelude::*;

async fn create_stream(
    publisher: &UnytAgent,
    code_id: &ActionHash,
    payer: &UnytAgent,
    executor: &UnytAgent,
    beneficiary: &str,
    title: &str,
    period: i64,
    term: i64,
    rate: &str,
    index: &str,
) -> Result<ActionHash> {
    // Real keys are injected here; never instantiate the placeholder JSON.
    let input_rules = serde_json::from_value(json!([
        {"name":"payer_spender_allocations", "instruction":{"ProvidedBy":"payer_spender"}},
        {"name":"cancel", "instruction":{"ProvidedBy":"payer_sender"}},
        {"name":"unyt_index", "instruction":{"Fixed":index}},
        {"name":"beneficiary", "instruction":{"Fixed":beneficiary}},
        {"name":"rate", "instruction":{"Fixed":rate}},
        {"name":"period_seconds", "instruction":{"Fixed":period}},
        {"name":"term_periods", "instruction":{"Fixed":term}},
        {"name":"previous_execution", "instruction":{"Custom":"GetPreviousExecution"}}
    ]))?;
    let roles = serde_json::from_value(json!([
        {"ct_role_id":"payer_spender", "display_name":"Payer", "description":"Funding",
         "qualification":{"Authorized":[payer.pubkey.to_string()]}},
        {"ct_role_id":"payer_sender", "display_name":"Cancel", "description":"Payer cancellation",
         "qualification":{"Authorized":[payer.pubkey.to_string()]}}
    ]))?;
    Ok(publisher.create_smart_agreement(SmartAgreement {
        title: title.to_string(),
        version: semver::Version::new(0, 0, 0),
        code_template_id: code_id.clone(),
        input_rules,
        roles,
        executor_rules: ExecutorRules::AuthorizedExecutor(executor.pubkey.clone().into()),
        tags: vec![],
        permissions: PermissionSpace::Default,
    }).await?.expect())
}

async fn fund(payer: &UnytAgent, ea: &ActionHash, amount: &str) -> Result<ActionHashB64> {
    Ok(payer.create_parked_spend(CreateParkedSpendInput {
        ea_id: ea.clone(),
        executor: None,
        ct_role_id: Some("payer_spender".to_string()),
        amount: UnitMap::from(vec![(0, amount)]),
        spender_payload: json!({}),
        lane_definitions: vec![],
    }).await?.expect())
}

async fn park_cancel(actor: &UnytAgent, ea: &ActionHash, cancel: bool) -> Result<ActionHashB64> {
    let (hash, _) = actor.create_parked_link(CreateParkedLinkInput {
        ea_id: ea.clone(),
        executor: None,
        parked_link_type: ParkedLinkType::ParkedData((ParkedData {
            ct_role_id: "payer_sender".to_string(),
            amount: None,
            payload: json!({"cancel": cancel}),
        }, true)),
    }).await?.result;
    Ok(hash.into())
}

async fn run(executor: &UnytAgent, ea: &ActionHash, global: &ActionHash) -> Result<(RAVE, ActionHashB64)> {
    run_with_links(executor, ea, global, vec![]).await
}

async fn run_with_links(executor: &UnytAgent, ea: &ActionHash, global: &ActionHash, links: Vec<Transaction>) -> Result<(RAVE, ActionHashB64)> {
    let (rave, hash) = executor.execute_rave(RAVEExecuteInputs {
        executor_inputs: json!({}),
        ea_id: ea.clone(),
        global_definition: global.clone(),
        lane_definitions: vec![],
        strategy: GetStrategy::Local,
        links,
    }).await?.result;
    Ok((rave, hash.into()))
}

async fn assert_parked(agent: &UnytAgent, id: &ActionHashB64) -> Result<()> {
    let standing = agent.zome_calls().get_parked_link_standing(id.clone().into()).await?.result;
    assert!(matches!(standing, ParkedLinkStanding::Parked(_)), "expected live parked link {id}, got {standing:?}");
    Ok(())
}

// Capture a genuine live parked transaction for an explicit replay attempt.
async fn live_transaction(agent: &UnytAgent, id: &ActionHashB64) -> Result<Transaction> {
    match agent.zome_calls().get_parked_link_standing(id.clone().into()).await?.result {
        ParkedLinkStanding::Parked(tx) => Ok(*tx),
        other => panic!("expected live transaction {id}, got {other:?}"),
    }
}

async fn assert_unparked(agent: &UnytAgent, id: &ActionHashB64) -> Result<()> {
    let standing = agent.zome_calls().get_parked_link_standing(id.clone().into()).await?.result;
    assert!(matches!(standing, ParkedLinkStanding::Unparked), "expected unparked link {id}, got {standing:?}");
    Ok(())
}

fn assert_refused<T>(result: Result<T>, expected: &str) {
    match result {
        Ok(_) => panic!("expected refusal containing {expected}"),
        Err(e) => {
            let message = format!("{e:#?}");
            assert!(message.to_lowercase().contains(&expected.to_lowercase()),
                "expected refusal {expected}, got {message}");
        }
    }
}

// Two overlapping calls against the same conductor: exactly one must return
// success for a terminal transition or receipt. No spawned Send tasks: the
// Sweettest fixture owns Rc topology and both futures are polled by join!.
fn exactly_one_success<T>(first: Result<T>, second: Result<T>, context: &str) -> T {
    match (first, second) {
        (Ok(value), Err(error)) | (Err(error), Ok(value)) => {
            println!("RACE: {context}: one accepted, one refused: {error:#}");
            value
        }
        (Ok(_), Ok(_)) => panic!("RACE: {context}: both calls succeeded"),
        (Err(first), Err(second)) => panic!("RACE: {context}: neither call succeeded: {first:#}; {second:#}"),
    }
}

fn value(rave: &RAVE, key: &str) -> Value {
    rave.output.computed_values.as_ref().expect("computed values")[key].clone()
}

// Whole-unit assertions parse canonical decimal strings exactly,
// refusing a nonzero fractional part (no floats, including in the assertions).
fn whole(text: &str) -> i64 {
    let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
    assert!(fraction.bytes().all(|b| b == b'0'), "unexpected fractional units: {text}");
    integer.parse().expect("whole unit amount")
}
fn amount(rave: &RAVE, key: &str) -> i64 {
    whole(value(rave, key).as_str().expect("string amount"))
}
fn locked(rave: &RAVE) -> i64 {
    rave.output.locked.as_ref().and_then(|m| m.get("0"))
        .map(|z| whole(&z.to_string())).unwrap_or(0)
}
fn paid(rave: &RAVE, receiver: &str) -> i64 {
    rave.output.unyt_allocation.iter().flatten()
        .filter(|a| a.receiver.to_string() == receiver)
        .filter_map(|a| a.amounts.get("0"))
        .map(|z| whole(&z.to_string())).sum()
}

#[tokio::test(flavor = "multi_thread")]
async fn continuous_payment_stream_lifecycle_full_arc() -> Result<()> {
    let mut env = TestEnv::new().await;
    let mut credit = HashMap::new();
    credit.insert("0".to_string(), "100000".to_string());
    env.setup_test_env(3, ArcMode::Full, Some(credit), Some(vec![])).await?;
    let payer = &env.agents[0];
    let beneficiary = &env.agents[1];
    let executor = &env.agents[2];
    let beneficiary_key = beneficiary.pubkey.to_string();
    let payer_key = payer.pubkey.to_string();
    let global = env.global_definition.clone().expect("network definition");
    // A credit limit is not a positive balance. Seed actual funds using the
    // released direct commitment/accept path. Fees are disabled in this fixture.
    let seed = executor.create_commitment(CommitmentInput {
        counterparty: payer.pubkey.clone().into(),
        amount: UnitMap::from(vec![(0, "-10000")]),
        note: None,
        lane_definitions: vec![],
    }).await?.result;
    env.await_consistency().await?;
    payer.create_accept(&seed).await?;
    env.await_consistency().await?;
    payer.get_ledger().await?.expect_param(Ledger::new(vec![(0, "10000")], vec![], vec![], vec![]));
    let template = RaveTemplate::load("continuous_payment_stream")?;
    let code_id = payer.create_code_template(CodeTemplate::from(template)).await?.expect();
    env.await_consistency().await?;

    // 1. Malformed destination fails before a lock can commit. The funding
    // remains parked; this intentionally does not assert unilateral reclaim.
    let bad = create_stream(payer, &code_id, payer, executor, "not-a-public-key",
        "stream bad beneficiary", 1, 10, "1", "0").await?;
    env.await_consistency().await?;
    let bad_fund = fund(payer, &bad, "10").await?;
    env.await_consistency().await?;
    // v1.0.3's Allocation::try_from tries both receiver encodings and
    // reports this generic parse failure when neither is a valid public key.
    assert_refused(run(executor, &bad, &global).await,
        "Failed to parse output: 'receiver' must be a string or an array");
    assert_parked(payer, &bad_fund).await?;

    // 2. Valid opening with a stray wrong-amount spend in the same run.
    // Long term leaves ample time for real network calls in Full arc.
    let term = 3600;
    let ea = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "stream lifecycle", 1, term, "1", "0").await?;
    env.await_consistency().await?;
    let stray = fund(payer, &ea, "7").await?;
    let funding = fund(payer, &ea, "3600").await?;
    env.await_consistency().await?;
    println!("ADVERSARIAL: unauthorized cancellation and execution");
    assert_refused(park_cancel(beneficiary, &ea, true).await, "not authorized for role");
    let live_funding = live_transaction(payer, &funding).await?;
    // Public API test: its early filter can refuse before the integrity gate.
    assert!(run_with_links(beneficiary, &ea, &global, vec![live_funding]).await.is_err(),
        "non-executor must not open the agreement");
    env.await_consistency().await?;
    assert_parked(payer, &funding).await?;
    assert_parked(payer, &stray).await?;
    let (opened, open_hash) = run(executor, &ea, &global).await?;
    env.await_consistency().await?;
    assert_eq!(value(&opened, "status"), json!("active"));
    assert_eq!(locked(&opened), term);
    assert_eq!(paid(&opened, &payer_key), 0);
    assert_eq!(paid(&opened, &beneficiary_key), 0);
    let sources = opened.output.get_unique_sources();
    assert!(sources.contains(&funding));
    assert!(!sources.contains(&stray));
    assert_parked(payer, &stray).await?;
    assert_unparked(payer, &funding).await?;
    assert!(!beneficiary.get_incoming_raves().await?.result.iter().any(|tx| tx.id == open_hash),
        "name-only beneficiary allocation must not generate a receipt");

    // 3. At least one second elapses. Assert the exact accrual from committed
    // timestamps, not an assumed sleep duration or wall clock reading.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (claimed, claim_hash) = run(executor, &ea, &global).await?;
    env.await_consistency().await?;
    let mut elapsed = (claimed.executed_timestamp.as_micros() - opened.executed_timestamp.as_micros()) / 1_000_000;
    assert!(elapsed > 0 && elapsed < term, "test environment exceeded stream term");
    assert_eq!(value(&claimed, "paid_periods"), json!(elapsed));
    assert_eq!(paid(&claimed, &beneficiary_key), elapsed);
    assert_eq!(amount(&claimed, "paid_this_run"), elapsed);
    assert_eq!(locked(&claimed), term - elapsed);
    beneficiary.create_receipt_from_rave(&claim_hash).await?;
    env.await_consistency().await?;
    let elapsed_text = elapsed.to_string();
    beneficiary.get_ledger().await?.expect_param(Ledger::new(vec![(0, elapsed_text.as_str())], vec![], vec![], vec![]));

    println!("ADVERSARIAL: duplicate receipt");
    assert!(beneficiary.create_receipt_from_rave(&claim_hash).await.is_err(),
        "duplicate receipt must be refused");
    env.await_consistency().await?;
    beneficiary.get_ledger().await?.expect_param(Ledger::new(vec![(0, elapsed_text.as_str())], vec![], vec![], vec![]));

    // A reproducible variable-interval sequence on the same lock. Never use
    // an assumed sleep length as the entitlement; conductor timestamps are
    // the accounting inputs. Each actual receipt must match the ledger.
    println!("BOUNDARY: repeated settlements with variable intervals");
    let mut previous_hash = claim_hash.clone();
    for delay in [1u64, 3, 2] {
        tokio::time::sleep(Duration::from_secs(delay)).await;
        let (next, next_hash) = run(executor, &ea, &global).await?;
        env.await_consistency().await?;
        let cumulative = (next.executed_timestamp.as_micros() - opened.executed_timestamp.as_micros()) / 1_000_000;
        assert!(cumulative > elapsed && cumulative < term, "stream exceeded test term or failed to advance");
        assert_eq!(value(&next, "paid_periods"), json!(cumulative));
        assert_eq!(paid(&next, &beneficiary_key), cumulative - elapsed);
        assert_eq!(amount(&next, "total_paid"), cumulative);
        assert_eq!(locked(&next), term - cumulative);
        assert_eq!(next.output.get_unique_sources(), vec![previous_hash]);
        beneficiary.create_receipt_from_rave(&next_hash).await?;
        env.await_consistency().await?;
        let cumulative_text = cumulative.to_string();
        beneficiary.get_ledger().await?.expect_param(Ledger::new(vec![(0, cumulative_text.as_str())], vec![], vec![], vec![]));
        previous_hash = next_hash;
        elapsed = cumulative;
    }

    // 4. Multiple pending valid requests plus a false request must settle once.
    println!("ADVERSARIAL: multiple cancellation links and false cancellation");
    let cancel_one = park_cancel(payer, &ea, true).await?;
    let cancel_two = park_cancel(payer, &ea, true).await?;
    let cancel_false = park_cancel(payer, &ea, false).await?;
    env.await_consistency().await?;
    let (closed, close_hash) = run(executor, &ea, &global).await?;
    env.await_consistency().await?;
    let total_earned = (closed.executed_timestamp.as_micros() - opened.executed_timestamp.as_micros()) / 1_000_000;
    assert!(total_earned < term, "test environment exceeded stream term");
    assert_eq!(value(&closed, "status"), json!("cancelled"));
    assert!(closed.output.locked.is_none());
    assert_eq!(paid(&closed, &beneficiary_key), total_earned - elapsed);
    assert_eq!(paid(&closed, &payer_key), term - total_earned);
    assert_eq!(amount(&closed, "total_paid"), total_earned);
    assert_eq!(elapsed + paid(&closed, &beneficiary_key) + paid(&closed, &payer_key), term);
    assert_eq!(closed.output.get_unique_sources(), vec![previous_hash]);
    if total_earned > elapsed { beneficiary.create_receipt_from_rave(&close_hash).await?; }
    payer.create_receipt_from_rave(&close_hash).await?;
    env.await_consistency().await?;
    assert_unparked(payer, &cancel_one).await?;
    assert_unparked(payer, &cancel_two).await?;
    assert_unparked(payer, &cancel_false).await?;
    assert!(payer.create_receipt_from_rave(&close_hash).await.is_err(),
        "duplicate refund receipt must be refused");
    env.await_consistency().await?;
    let earned_text = total_earned.to_string();
    beneficiary.get_ledger().await?.expect_param(Ledger::new(vec![(0, earned_text.as_str())], vec![], vec![], vec![]));
    assert_refused(run(executor, &ea, &global).await, "Agreement is closed");
    let payer_after_stream = (10000 - 10 - 7 - total_earned).to_string();
    payer.get_ledger().await?.expect_param(Ledger::new(vec![(0, payer_after_stream.as_str())], vec![], vec![], vec![]));

    // 5. A whole-period subscription gives a deterministic no-new-period case,
    // without a flaky attempt to execute a second run within one wall-clock second.
    let subscription = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "subscription no-op", 3600, 4, "1", "0").await?;
    env.await_consistency().await?;
    println!("ADVERSARIAL: premature cancel, funding replay, additional funding");
    let premature = park_cancel(payer, &subscription, true).await?;
    let sub_funding = fund(payer, &subscription, "4").await?;
    env.await_consistency().await?;
    let replay = live_transaction(payer, &sub_funding).await?;
    let (sub_open, _) = run(executor, &subscription, &global).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&sub_open), 4);
    assert_parked(payer, &premature).await?;
    assert_unparked(payer, &sub_funding).await?;
    assert_refused(run_with_links(executor, &subscription, &global, vec![replay]).await,
        "No newly matured periods");
    // A fresh exact-total spend is not a permitted top-up either.
    let extra = fund(payer, &subscription, "4").await?;
    env.await_consistency().await?;
    let extra_tx = live_transaction(payer, &extra).await?;
    assert_refused(run_with_links(executor, &subscription, &global, vec![extra_tx]).await,
        "No newly matured periods");
    assert_parked(payer, &extra).await?;
    assert_parked(payer, &premature).await?;
    env.await_consistency().await?;
    println!("RACE: overlapping cancellation settlement calls");
    let (first, second) = tokio::join!(
        run(executor, &subscription, &global),
        run(executor, &subscription, &global),
    );
    let (sub_close, sub_hash) = exactly_one_success(first, second, "cancellation settlement");
    env.await_consistency().await?;
    assert_eq!(value(&sub_close, "status"), json!("cancelled"));
    assert_eq!(paid(&sub_close, &payer_key), 4);
    assert_eq!(paid(&sub_close, &beneficiary_key), 0);
    assert!(sub_close.output.locked.is_none());
    println!("RACE: overlapping refund receipt calls");
    let (first, second) = tokio::join!(
        payer.create_receipt_from_rave(&sub_hash),
        payer.create_receipt_from_rave(&sub_hash),
    );
    exactly_one_success(first, second, "refund receipt");
    env.await_consistency().await?;
    assert_unparked(payer, &premature).await?;
    assert_parked(payer, &extra).await?;
    assert_refused(run(executor, &subscription, &global).await, "Agreement is closed");
    let payer_after_subscription = (10000 - 10 - 7 - total_earned - 4).to_string();
    payer.get_ledger().await?.expect_param(Ledger::new(vec![(0, payer_after_subscription.as_str())], vec![], vec![], vec![]));

    // 6. Unsupported base index and excess decimal precision fail before opening.
    let wrong_unit = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "unsupported index", 1, 1, "1", "1").await?;
    env.await_consistency().await?;
    assert_refused(run(executor, &wrong_unit, &global).await, "Only base unit index 0");
    let wrong_rate = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "unsupported precision", 1, 1, "0.0000001", "0").await?;
    env.await_consistency().await?;
    assert_refused(run(executor, &wrong_rate, &global).await, "exceeds supported decimal precision");

    println!("ADVERSARIAL: duration bounds and zero rate");
    let excessive_term = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "excessive term", 315360000, 2, "1", "0").await?;
    env.await_consistency().await?;
    assert_refused(run(executor, &excessive_term, &global).await, "Term exceeds the ten-year bound");
    let zero_rate = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "zero rate", 1, 1, "0", "0").await?;
    env.await_consistency().await?;
    assert_refused(run(executor, &zero_rate, &global).await, "Rate must be positive");

    // ZFuel v0.9.1 fuel.rs defines MAXVALUE = i64::MAX, DENOMINATOR =
    // 1_000_000. These checks exercise the actual native parser and checked
    // addition, not an arbitrary smaller application-level limit.
    println!("BOUNDARY: exact ZFuel ceiling, parse range and multiplication overflow");
    const MAX_FUEL: &str = "9223372036854.775807";
    const ABOVE_MAX: &str = "9223372036854.775808";
    assert!(ZFuel::from_str(MAX_FUEL).is_ok(), "pinned ZFuel maximum changed");
    assert!(ZFuel::from_str(ABOVE_MAX).is_err(), "above-maximum amount parsed");
    let maximum = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "maximum representable rate", 1, 1, MAX_FUEL, "0").await?;
    env.await_consistency().await?;
    // Reaching the funding guard proves the amount was accepted through
    // parsing and scale_fuel. We deliberately do not fund this enormous rate.
    assert_refused(run(executor, &maximum, &global).await, "Initial exact funding deposit is required");
    let above_max = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "above maximum rate", 1, 1, ABOVE_MAX, "0").await?;
    env.await_consistency().await?;
    assert_refused(run(executor, &above_max, &global).await, "Failed to parse unit a amount");
    let overflow = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "total arithmetic overflow", 1, 2, MAX_FUEL, "0").await?;
    env.await_consistency().await?;
    assert_refused(run(executor, &overflow, &global).await, "Failed to add fuel amounts");
    payer.get_ledger().await?.expect_param(Ledger::new(vec![(0, payer_after_subscription.as_str())], vec![], vec![], vec![]));

    // Inclusive ten-year boundary: a small, fully funded one-period contract
    // is valid, with no entitlement yet. Cancel and collect its entire refund.
    println!("BOUNDARY: exactly 315360000 seconds");
    let max_duration = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "maximum duration", 315360000, 1, "1", "0").await?;
    env.await_consistency().await?;
    let long_funding = fund(payer, &max_duration, "1").await?;
    env.await_consistency().await?;
    let (long_open, _) = run(executor, &max_duration, &global).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&long_open), 1);
    assert_unparked(payer, &long_funding).await?;
    assert_refused(run(executor, &max_duration, &global).await, "No newly matured periods");
    park_cancel(payer, &max_duration, true).await?;
    env.await_consistency().await?;
    let (long_close, long_hash) = run(executor, &max_duration, &global).await?;
    env.await_consistency().await?;
    assert_eq!(value(&long_close, "status"), json!("cancelled"));
    assert_eq!(value(&long_close, "paid_periods"), json!(0));
    assert_eq!(paid(&long_close, &payer_key), 1);
    assert!(long_close.output.locked.is_none());
    payer.create_receipt_from_rave(&long_hash).await?;
    env.await_consistency().await?;
    payer.get_ledger().await?.expect_param(Ledger::new(vec![(0, payer_after_subscription.as_str())], vec![], vec![], vec![]));

    // 7. A full deposit of 1 cannot prove that 0.5 is representable. The
    // opening must refuse until two exact 0.5 spends prove the quantum.
    // Use a two-second billing interval to exercise successful recurring billing.
    let fractional = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "fractional subscription completion", 2, 2, "0.5", "0").await?;
    env.await_consistency().await?;
    let insufficient_proof = fund(payer, &fractional, "1").await?;
    env.await_consistency().await?;
    assert_refused(run(executor, &fractional, &global).await, "Precision proof requires two exact deposits");
    assert_parked(payer, &insufficient_proof).await?;
    let quantum = fund(payer, &fractional, "0.5").await?;
    let rest = fund(payer, &fractional, "0.5").await?;
    env.await_consistency().await?;
    let (fractional_open, _) = run(executor, &fractional, &global).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&fractional_open), 1);
    assert_parked(payer, &insufficient_proof).await?;
    assert_unparked(payer, &quantum).await?;
    assert_unparked(payer, &rest).await?;
    tokio::time::sleep(Duration::from_secs(5)).await;
    println!("RACE: overlapping natural completion calls");
    let (first, second) = tokio::join!(
        run(executor, &fractional, &global),
        run(executor, &fractional, &global),
    );
    let (completed, completion_hash) = exactly_one_success(first, second, "natural completion");
    env.await_consistency().await?;
    assert_eq!(value(&completed, "status"), json!("completed"));
    assert_eq!(value(&completed, "paid_periods"), json!(2));
    assert_eq!(paid(&completed, &beneficiary_key), 1);
    assert!(completed.output.locked.is_none());
    beneficiary.create_receipt_from_rave(&completion_hash).await?;
    env.await_consistency().await?;
    assert_refused(run(executor, &fractional, &global).await, "Agreement is closed");

    // 8. A fractional entitlement must actually be collected, not merely
    // two fractional periods whose final payout happens to be whole.
    let single = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "single fractional period", 1, 1, "0.125", "0").await?;
    env.await_consistency().await?;
    fund(payer, &single, "0.125").await?;
    env.await_consistency().await?;
    let (single_open, _) = run(executor, &single, &global).await?;
    env.await_consistency().await?;
    assert_eq!(value(&single_open, "status"), json!("active"));
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (single_done, single_hash) = run(executor, &single, &global).await?;
    env.await_consistency().await?;
    assert_eq!(value(&single_done, "status"), json!("completed"));
    let expected_fraction = ZFuel::from_str("0.125")?;
    let actual = ZFuel::from_str(value(&single_done, "paid_this_run").as_str().expect("string amount"))?;
    assert_eq!(actual, expected_fraction);
    assert!(single_done.output.locked.is_none());
    println!("RACE: overlapping fractional receipt calls");
    let (first, second) = tokio::join!(
        beneficiary.create_receipt_from_rave(&single_hash),
        beneficiary.create_receipt_from_rave(&single_hash),
    );
    exactly_one_success(first, second, "fractional receipt");
    env.await_consistency().await?;
    let beneficiary_final = format!("{}.125", total_earned + 1);
    beneficiary.get_ledger().await?.expect_param(Ledger::new(vec![(0, beneficiary_final.as_str())], vec![], vec![], vec![]));
    // Final payer ledger includes the original 10+7 stray amounts, the
    // additional 4 parked after subscription opening, the insufficient 1
    // precision proof, the successfully paid 1, and the fractional 0.125.
    let payer_final = format!("{}.875", 10000 - 10 - 7 - total_earned - 4 - 2 - 1);
    payer.get_ledger().await?.expect_param(Ledger::new(vec![(0, payer_final.as_str())], vec![], vec![], vec![]));

    Ok(())
}
