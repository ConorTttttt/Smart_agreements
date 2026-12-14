//! Integration-test draft for Unyt v1.0.3 (rave_engine 0.16.0).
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
) -> Result<ActionHash> {
    // Real keys are injected here; never instantiate the placeholder JSON.
    let input_rules = serde_json::from_value(json!([
        {"name":"payer_spender_allocations", "instruction":{"ProvidedBy":"payer_spender"}},
        {"name":"cancel", "instruction":{"ProvidedBy":"payer_sender"}},
        {"name":"unyt_index", "instruction":{"Fixed":"0"}},
        {"name":"beneficiary", "instruction":{"Fixed":beneficiary}},
        {"name":"rate", "instruction":{"Fixed":"1"}},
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

async fn request_cancel(payer: &UnytAgent, ea: &ActionHash) -> Result<()> {
    payer.create_parked_link(CreateParkedLinkInput {
        ea_id: ea.clone(),
        executor: None,
        parked_link_type: ParkedLinkType::ParkedData((ParkedData {
            ct_role_id: "payer_sender".to_string(),
            amount: None,
            payload: json!({"cancel": true}),
        }, true)),
    }).await?;
    Ok(())
}

async fn run(executor: &UnytAgent, ea: &ActionHash, global: &ActionHash) -> Result<(RAVE, ActionHashB64)> {
    let (rave, hash) = executor.execute_rave(RAVEExecuteInputs {
        executor_inputs: json!({}),
        ea_id: ea.clone(),
        global_definition: global.clone(),
        lane_definitions: vec![],
        strategy: GetStrategy::Local,
        links: vec![],
    }).await?.result;
    Ok((rave, hash.into()))
}

fn value(rave: &RAVE, key: &str) -> Value {
    rave.output.computed_values.as_ref().expect("computed values")[key].clone()
}

// All test payments use whole units. Parse their canonical decimal string exactly,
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
    env.setup_test_env(3, ArcMode::Full, Some(credit), None).await?;
    let payer = &env.agents[0];
    let beneficiary = &env.agents[1];
    let executor = &env.agents[2];
    let beneficiary_key = beneficiary.pubkey.to_string();
    let payer_key = payer.pubkey.to_string();
    let global = env.global_definition.clone().expect("network definition");
    let template = RaveTemplate::load("continuous_payment_stream")?;
    let code_id = payer.create_code_template(CodeTemplate::from(template)).await?.expect();
    env.await_consistency().await?;

    // 1. Malformed destination fails before a lock can commit. The funding
    // remains parked; this intentionally does not assert unilateral reclaim.
    let bad = create_stream(payer, &code_id, payer, executor, "not-a-public-key",
        "stream bad beneficiary", 1, 10).await?;
    env.await_consistency().await?;
    let bad_fund = fund(payer, &bad, "10").await?;
    env.await_consistency().await?;
    assert!(run(executor, &bad, &global).await.is_err(), "bad beneficiary must fail");
    assert!(payer.get_parked_spend().await?.result.iter().any(|tx| tx.id == bad_fund),
        "failed opening must not consume the deposit");

    // 2. Valid opening with a stray wrong-amount spend in the same run.
    // Long term leaves ample time for real network calls in Full arc.
    let term = 3600;
    let ea = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "stream lifecycle", 1, term).await?;
    env.await_consistency().await?;
    let stray = fund(payer, &ea, "7").await?;
    let funding = fund(payer, &ea, "3600").await?;
    env.await_consistency().await?;
    let (opened, open_hash) = run(executor, &ea, &global).await?;
    env.await_consistency().await?;
    assert_eq!(value(&opened, "status"), json!("active"));
    assert_eq!(locked(&opened), term);
    assert_eq!(paid(&opened, &payer_key), 0);
    assert_eq!(paid(&opened, &beneficiary_key), 0);
    let sources = opened.output.get_unique_sources();
    assert!(sources.contains(&funding));
    assert!(!sources.contains(&stray));
    assert!(payer.get_parked_spend().await?.result.iter().any(|tx| tx.id == stray));
    assert!(!beneficiary.get_incoming_raves().await?.result.iter().any(|tx| tx.id == open_hash),
        "name-only beneficiary allocation must not generate a receipt");

    // 3. At least one second elapses. Assert the exact accrual from committed
    // timestamps, not an assumed sleep duration or wall clock reading.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (claimed, claim_hash) = run(executor, &ea, &global).await?;
    env.await_consistency().await?;
    let elapsed = (claimed.executed_timestamp.as_micros() - opened.executed_timestamp.as_micros()) / 1_000_000;
    assert!(elapsed > 0 && elapsed < term, "test environment exceeded stream term");
    assert_eq!(value(&claimed, "paid_periods"), json!(elapsed));
    assert_eq!(paid(&claimed, &beneficiary_key), elapsed);
    assert_eq!(amount(&claimed, "paid_this_run"), elapsed);
    assert_eq!(locked(&claimed), term - elapsed);
    beneficiary.create_receipt_from_rave(&claim_hash).await?;
    env.await_consistency().await?;
    let elapsed_text = elapsed.to_string();
    beneficiary.get_ledger().await?.expect_param(Ledger::new(vec![(0, elapsed_text.as_str())], vec![], vec![], vec![]));

    // 4. Mid-term cancellation settles the earned delta and refunds the rest.
    request_cancel(payer, &ea).await?;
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
    assert_eq!(paid(&claimed, &beneficiary_key) + paid(&closed, &beneficiary_key) + paid(&closed, &payer_key), term);
    if total_earned > elapsed { beneficiary.create_receipt_from_rave(&close_hash).await?; }
    payer.create_receipt_from_rave(&close_hash).await?;
    env.await_consistency().await?;
    let earned_text = total_earned.to_string();
    beneficiary.get_ledger().await?.expect_param(Ledger::new(vec![(0, earned_text.as_str())], vec![], vec![], vec![]));
    assert!(run(executor, &ea, &global).await.is_err(), "closed stream must reject a second settlement");

    // 5. A whole-period subscription gives a deterministic no-new-period case,
    // without a flaky attempt to execute a second run within one wall-clock second.
    let subscription = create_stream(payer, &code_id, payer, executor, &beneficiary_key,
        "subscription no-op", 3600, 4).await?;
    env.await_consistency().await?;
    fund(payer, &subscription, "4").await?;
    env.await_consistency().await?;
    let (sub_open, _) = run(executor, &subscription, &global).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&sub_open), 4);
    assert!(run(executor, &subscription, &global).await.is_err(), "no newly matured period must fail");
    request_cancel(payer, &subscription).await?;
    env.await_consistency().await?;
    let (sub_close, sub_hash) = run(executor, &subscription, &global).await?;
    env.await_consistency().await?;
    assert_eq!(value(&sub_close, "status"), json!("cancelled"));
    assert_eq!(paid(&sub_close, &payer_key), 4);
    assert_eq!(paid(&sub_close, &beneficiary_key), 0);
    assert!(sub_close.output.locked.is_none());
    payer.create_receipt_from_rave(&sub_hash).await?;
    env.await_consistency().await?;
    Ok(())
}
