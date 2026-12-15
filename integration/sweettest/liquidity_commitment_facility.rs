//! Full-arc conductor regression: real balance spends, consumed commands,
//! locked reserve, deposits and maturity. Targets v1.0.3; not yet executed.
use sweettest::prelude::*;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

fn clock_us() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros().try_into().unwrap()
}

async fn run(executor:&UnytAgent,ea:&ActionHash,inputs:Value)->Result<(RAVE,ActionHashB64)> {
    let (r,h)=executor.execute_rave(RAVEExecuteInputs{
        executor_inputs:inputs,ea_id:ea.clone(),links:vec![],
        global_definition:definition_in_force(executor).await?,
        lane_definitions:vec![],strategy:GetStrategy::Network
    }).await?.expect();
    Ok((r,h.into()))
}
fn locked(r:&RAVE)->String {
    r.output.locked.as_ref().and_then(|m|m.get("0")).map(|v|v.to_string()).unwrap_or_else(||"0".into())
}
fn state(r:&RAVE)->&Value {r.output.carryover.as_ref().expect("carryover")}
fn paid(r:&RAVE,receiver:&UnytAgent)->String {
    let key=receiver.pubkey.to_string();
    // At most one monetary allocation per receiver in this template.
    r.output.unyt_allocation.as_ref().into_iter().flatten()
        .find(|a|a.receiver.to_string()==key)
        .and_then(|a|a.amounts.get("0")).map(|v|v.to_string()).unwrap_or_else(||"0".into())
}
async fn park(who:&UnytAgent,executor:&UnytAgent,ea:&ActionHash,role:&str,amount:&str)->Result<()> {
    who.create_parked_spend(CreateParkedSpendInput{
        ea_id:ea.clone(),executor:Some(executor.pubkey.clone()),ct_role_id:Some(role.into()),
        amount:UnitMap::from(vec![(0,amount)]),spender_payload:json!({}),lane_definitions:vec![]
    }).await?.expect();
    Ok(())
}
async fn command(who:&UnytAgent,executor:&UnytAgent,ea:&ActionHash,terms:&Value,op:&str,seq:i64,n:i64,deadline:&str)->Result<()> {
    who.create_parked_link(CreateParkedLinkInput{
        ea_id:ea.clone(),executor:Some(executor.pubkey.clone()),
        parked_link_type:ParkedLinkType::ParkedData((ParkedData{
            ct_role_id:"borrower_withdrawer".into(),amount:None,
            payload:json!({"borrower_withdrawer":{
                "operation":op,"expected_seq":seq,"amount_minor":n,
                "valid_until":deadline,"terms":terms
            }})
        },true))
    }).await?.expect();
    Ok(())
}
async fn balance(who:&UnytAgent)->Result<String> {
    let ledger=who.get_ledger().await?.result;
    Ok(ledger.balance.get("0").map(|v|v.to_string()).unwrap_or_else(||"0".into()))
}
async fn create_facility(executor:&UnytAgent,provider:&UnytAgent,borrower:&UnytAgent,terms:&Value)->Result<ActionHash> {
    let mut ct:CodeTemplate=RaveTemplate::load("liquidity_commitment_facility")?.into();
    ct.version=semver::Version::new(0,4,0);
    let ct_id=executor.create_code_template(ct).await?.expect();
    let roles=serde_json::from_value(json!([
        {"ct_role_id":"provider_spender","display_name":"Provider","description":"Funds reserve","qualification":{"Authorized":[provider.pubkey.to_string()]}},
        {"ct_role_id":"borrower_spender","display_name":"Borrower payment","description":"Repays","qualification":{"Authorized":[borrower.pubkey.to_string()]}},
        {"ct_role_id":"borrower_withdrawer","display_name":"Borrower command","description":"Authorises draws","qualification":{"Authorized":[borrower.pubkey.to_string()]}}
    ]))?;
    let input_rules=serde_json::from_value(json!([
        {"name":"provider_spender_allocations","instruction":{"ProvidedBy":"provider_spender"}},
        {"name":"borrower_spender_allocations","instruction":{"ProvidedBy":"borrower_spender"}},
        {"name":"borrower_withdrawer","instruction":{"ProvidedBy":"borrower_withdrawer"}},
        {"name":"terms","instruction":{"Fixed":terms}},
        {"name":"previous_execution","instruction":{"Custom":"GetPreviousExecution"}},
        {"name":"operation","instruction":{"ExecutorProvided":null}}
    ]))?;
    let agreement=SmartAgreement{
        title:"Liquidity facility conductor regression".into(),version:semver::Version::new(0,4,0),
        code_template_id:ct_id,input_rules,roles,
        executor_rules:ExecutorRules::AuthorizedExecutor(executor.pubkey.clone().into()),
        tags:vec![],permissions:serde_json::from_value(json!({"Default":null}))?
    };
    Ok(executor.create_smart_agreement(agreement).await?.expect())
}

#[tokio::test(flavor="multi_thread")]
async fn liquidity_commitment_facility_lifecycle_full_arc()->Result<()> {
    let mut env=TestEnv::new().await;
    let mut credit=HashMap::new();credit.insert("0".into(),"100000".into());
    env.setup_test_env(4,ArcMode::Full,Some(credit),Some(vec![])).await?;
    let seed=&env.agents[0];let provider=&env.agents[1];let borrower=&env.agents[2];let executor=&env.agents[3];

    // The facility requires balance spends, not newly issued credit. Seed both
    // parties with collected positive funds via the upstream credit lockbox.
    let seed_ea=create_lockbox(seed).await?;
    env.await_consistency().await?;
    for (receiver,amount) in [(provider,"1000"),(borrower,"100")] {
        park(seed,seed,&seed_ea,"locker_spender",amount).await?;
        env.await_consistency().await?;
        let (_,h)=run(seed,&seed_ea,json!({"unlock":false,"payout_amount":amount,"payout_receiver":receiver.pubkey.to_string()})).await?;
        env.await_consistency().await?;
        receiver.create_receipt_from_rave(&h).await?.expect();
        env.await_consistency().await?;
    }
    assert_eq!(balance(provider).await?,"1000");
    assert_eq!(balance(borrower).await?,"100");

    // Zero rates isolate real ledger conservation from wall-clock variation.
    // Nonzero fee/time boundaries are covered by the native engine fixture.
    let start=clock_us()-5_000_000;
    let duration=180i64;
    let deadline=Timestamp::from_micros(start+duration*1_000_000).to_string();
    let terms=json!({
        "provider":provider.pubkey.to_string(),"borrower":borrower.pubkey.to_string(),
        "executor":executor.pubkey.to_string(),"capacity_minor":100000,
        "commitment_bps":0,"borrowing_bps":0,"start_timestamp":Timestamp::from_micros(start).to_string(),
        "duration_seconds":duration,"service_period_seconds":0
    });
    let ea=create_facility(executor,provider,borrower,&terms).await?;
    env.await_consistency().await?;
    park(provider,executor,&ea,"provider_spender","1000").await?;
    command(borrower,executor,&ea,&terms,"activate",0,0,&deadline).await?;
    env.await_consistency().await?;
    let (a,_)=run(executor,&ea,json!({"operation":"activate"})).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&a),"1000");assert_eq!(state(&a)["principal"],0);
    assert_eq!(balance(provider).await?,"0");

    command(borrower,executor,&ea,&terms,"draw",1,40001,&deadline).await?;
    env.await_consistency().await?;
    // Aggregate collection sees the pending draw, which a checkpoint must
    // leave parked without consuming or invalidating its consent generation.
    let (cp,_)=run(executor,&ea,json!({"operation":"checkpoint"})).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&cp),"1000");
    assert_eq!(state(&cp)["consent_seq"],1);
    let (b,h)=run(executor,&ea,json!({"operation":"draw"})).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&b),"599.99");assert_eq!(paid(&b,borrower),"400.01");
    borrower.create_receipt_from_rave(&h).await?.expect();
    env.await_consistency().await?;
    assert_eq!(balance(borrower).await?,"500.01");

    park(borrower,executor,&ea,"borrower_spender","200.01").await?;
    env.await_consistency().await?;
    let (c,_)=run(executor,&ea,json!({"operation":"repay"})).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&c),"800");assert_eq!(state(&c)["principal"],20000);
    assert_eq!(balance(borrower).await?,"300");

    command(borrower,executor,&ea,&terms,"draw",3,10000,&deadline).await?;
    env.await_consistency().await?;
    let (d,h)=run(executor,&ea,json!({"operation":"draw"})).await?;
    env.await_consistency().await?;
    assert_eq!(locked(&d),"700");assert_eq!(paid(&d,borrower),"100");
    borrower.create_receipt_from_rave(&h).await?.expect();
    env.await_consistency().await?;
    assert_eq!(balance(borrower).await?,"400");

    // A repayment crosses maturity, paying both the prior reserve and principal
    // to the provider, with an excess refund to the borrower in the same RAVE.
    // Deliberately stale consent remains parked, but cannot jam repayment.
    command(borrower,executor,&ea,&terms,"draw",1,100,&deadline).await?;
    env.await_consistency().await?;
    let remaining=(start+duration*1_000_000-clock_us()).max(0);
    tokio::time::sleep(Duration::from_micros((remaining+1_000_000) as u64)).await;
    park(borrower,executor,&ea,"borrower_spender","350").await?;
    env.await_consistency().await?;
    let (e,h)=run(executor,&ea,json!({"operation":"repay"})).await?;
    env.await_consistency().await?;
    assert_eq!(state(&e)["status"],"closed");
    assert_eq!(locked(&e),"0");assert_eq!(paid(&e,provider),"1000");assert_eq!(paid(&e,borrower),"50");
    provider.create_receipt_from_rave(&h).await?.expect();
    borrower.create_receipt_from_rave(&h).await?.expect();
    env.await_consistency().await?;
    assert_eq!(balance(provider).await?,"1000");
    assert_eq!(balance(borrower).await?,"100");
    assert!(run(executor,&ea,json!({"operation":"checkpoint"})).await.is_err());
    Ok(())
}
