//! Copy into crates/rave_engine/src/rhai_engine/tests/ and add the module
//! to tests/mod.rs. Targets Unyt v1.0.3. Native engine smoke tests, not conductor validation.
//! Host records are mocked; the actual Rhai script, engine and schema validator are used.
use super::{parked_spend, shipped_template, shipped_template_file, zome_info};
use crate::json_schema_validator::{validate_json_schema, validate_rave_inputs};
use crate::rhai_engine::{PresetVariables, RhaiEngine};
use crate::types::{LinkTypes, UnitMap};
use crate::types::entries::rave::parked_link::ParkedData;
use ::hdk::hdk::set_hdk;
use ::hdk::prelude::MockHdkT;
use hdi::prelude::*;
use serde_json::{json, Value};

const START: i64 = 1_800_000_000_000_000;
const YEAR: i64 = 31_536_000;
const TEMPLATE: &str = "liquidity_commitment_facility";

fn agent(seed: u8) -> AgentPubKey { AgentPubKey::from_raw_36(vec![seed;36]) }
fn hash(seed: u8) -> ActionHash { ActionHash::from_raw_36(vec![seed;36]) }
fn time(seconds: i64) -> Timestamp { Timestamp::from_micros(START + seconds * 1_000_000) }
fn terms() -> Value {
    json!({"provider":agent(1).to_string(),"borrower":agent(2).to_string(),
        "executor":agent(94).to_string(),"capacity_minor":10000000,
        "commitment_bps":100,"borrowing_bps":600,"duration_seconds":YEAR,
        "start_timestamp":time(0).to_string(),"service_period_seconds":0})
}
fn command_record(author: u8, seq: u32, command: &Value) -> Record {
    let tag = ParkedData {ct_role_id:"borrower_withdrawer".into(),amount:None,
        payload:json!({"borrower_withdrawer":command})};
    let index = LinkTypes::iter().position(|v|v==LinkTypes::ParkedData).unwrap() as u8;
    let action: Action = TypedAction {
        header: ActionHeader {author:agent(author),timestamp:time(0),action_seq:seq,
            prev_action:Some(hash(80))},
        data: CreateLinkData {base_address:hash(90).into(),target_address:agent(94).into(),
            zome_index:0.into(),link_type:index.into(),tag:LinkTag(rmp_serde::to_vec(&(tag,true)).unwrap())}
    }.into();
    Record::new(SignedActionHashed::new_unchecked(action,Signature([0;64])),RecordEntry::NA)
}
fn mock_records(records: Vec<Record>) {
    let mut mock=MockHdkT::new();
    mock.expect_zome_info().returning(|_|Ok(zome_info()));
    mock.expect_must_get_valid_record().returning(move |input| {
        Ok(records.iter().find(|r|r.action_address()==&input.0).expect("unexpected record fetch").clone())
    });
    mock.expect_trace().returning(|_|Ok(()));
    set_hdk(mock);
}
fn spend(owner:u8, seq:u32, amount:&str)->Record {
    parked_spend(owner,seq,hash(81),time(0),UnitMap::from(vec![(0,amount)]),
        UnitMap::new(),hash(90))
}
fn allocation(record:&Record,amount:&str)->Value {
    let source=record.action_address().to_string();
    json!({"data":{"amount":{"0":amount},"source":source},"link_hash":source})
}
fn cmd(op:&str,seq:i64,n:i64,deadline:i64)->Value {
    json!({"operation":op,"expected_seq":seq,"amount_minor":n,
        "valid_until":time(deadline).to_string(),"terms":terms()})
}
fn command_input(record:&Record,c:Value)->Value {
    json!({"data":c,"link_hash":record.action_address().to_string()})
}
fn input(op:&str,prev:Value,provider:Vec<Value>,payment:Vec<Value>,commands:Vec<Value>)->Value {
    json!({"inputs":{"terms":{"data":terms()},"previous_execution":{"data":prev},"operation":{"data":op}},
        "consumed_inputs":{"provider_spender_allocations":provider,
            "borrower_spender_allocations":payment,"borrower_withdrawer":commands}})
}
fn run(input:&Value,t:i64)->ExternResult<Value> { run_at(input,time(t)) }
fn run_at(input:&Value,at:Timestamp)->ExternResult<Value> {
    let script=shipped_template(TEMPLATE);
    let result=RhaiEngine::new().execute(input,rmp_serde::to_vec(&script).unwrap(),
        Some(PresetVariables{ea_id:hash(90),executor:agent(94),executed_timestamp:at}))?;
    Ok(serde_json::to_value(result.output).unwrap())
}
fn checked(input:&Value,t:i64)->Value {
    let signature:Value=serde_json::from_str(&shipped_template_file(TEMPLATE,"runtime_input_signature.json")).unwrap();
    validate_rave_inputs(&signature,input).expect("runtime schema");
    let out=run(input,t).expect("Rhai engine execution");
    let signature:Value=serde_json::from_str(&shipped_template_file(TEMPLATE,"output_signature.json")).unwrap();
    for key in ["computed_values","carryover"] {
        validate_json_schema(&signature["properties"][key],&out[key]).expect("output sub-schema");
    }
    out
}
fn prev(seed:u8,out:&Value)->Value {json!({"id":hash(seed).to_string(),"output":out})}

fn activate()->Value {
    let money=spend(1,1,"100000");
    let c=cmd("activate",0,0,60);
    let request=command_record(2,2,&c);
    let i=input("activate",Value::Null,vec![allocation(&money,"100000")],vec![],
        vec![command_input(&request,c)]);
    mock_records(vec![money,request]);
    let out=checked(&i,0);
    assert_eq!(out["locked"]["0"],"100000");
    assert_eq!(out["carryover"]["principal"],0);
    out
}

#[test]
fn facility_activate_draw_repay_mature_full_native_arc() {
    let a=activate();
    let c=cmd("draw",1,4_000_000,60);
    let req=command_record(2,3,&c);
    let i=input("draw",prev(30,&a),vec![],vec![],vec![command_input(&req,c)]);
    mock_records(vec![req]);
    let b=checked(&i,0);
    assert_eq!(b["locked"]["0"],"60000");
    assert_eq!(b["carryover"]["principal"],4_000_000);
    // At maturity, 3,000 fees plus 40,000 principal are due.
    // 44,000 paid: release 60,000 reserve + 43,000 to provider, refund 1,000.
    let money=spend(2,4,"44000");
    let i=input("repay",prev(31,&b),vec![],vec![allocation(&money,"44000")],vec![]);
    mock_records(vec![money]);
    let c=checked(&i,YEAR);
    assert!(c["locked"].is_null());
    assert_eq!(c["carryover"]["status"],"closed");
    assert_eq!(c["computed_values"]["refunded_minor"],100_000);
    assert_eq!(c["unyt_allocation"][0]["amounts"]["0"],"103000");
    assert_eq!(c["unyt_allocation"][1]["amounts"]["0"],"1000");
    let i=input("checkpoint",prev(32,&c),vec![],vec![],vec![]);
    assert!(run(&i,YEAR+1).is_err());
}

#[test]
fn facility_rejects_wrong_author_stale_expired_and_changed_terms() {
    let a=activate();
    for (author,seq,deadline,change) in [(3,1,60,false),(2,0,60,false),(2,1,1,false),(2,1,60,true)] {
        let mut c=cmd("draw",seq,100,deadline);
        if change {c["terms"]["borrowing_bps"]=json!(1);}
        let req=command_record(author,4,&c);
        let i=input("draw",prev(30,&a),vec![],vec![],vec![command_input(&req,c)]);
        mock_records(vec![req]);
        assert!(run(&i,1).is_err());
    }
}
#[test]
fn facility_rejects_source_mismatch_missing_predecessor_and_bad_state() {
    let money=spend(1,1,"100000");
    let c=cmd("activate",0,0,60);
    let req=command_record(2,2,&c);
    let mut bad=allocation(&money,"100000");
    bad["data"]["source"]=json!(hash(50).to_string());
    let i=input("activate",Value::Null,vec![bad],vec![],vec![command_input(&req,c)]);
    mock_records(vec![money,req]);
    assert!(run(&i,0).is_err());
    let mut a=activate();
    let mut i=input("checkpoint",prev(30,&a),vec![],vec![],vec![]);
    i["inputs"].as_object_mut().unwrap().remove("previous_execution");
    assert!(run(&i,1).is_err());
    a["carryover"]["fees_paid_total"]=json!(20_000_001);
    let i=input("checkpoint",prev(30,&a),vec![],vec![],vec![]);
    assert!(run(&i,1).is_err());
}

fn with_terms(mut i:Value, terms:&Value)->Value {
    i["inputs"]["terms"]["data"]=terms.clone();
    i
}
fn activation_for(terms:&Value, at:Timestamp)->Value {
    let money=spend(1,1,"100000");
    let mut c=cmd("activate",0,0,60);
    c["terms"]=terms.clone();
    let request=command_record(2,2,&c);
    let i=with_terms(input("activate",Value::Null,vec![allocation(&money,"100000")],
        vec![],vec![command_input(&request,c)]),terms);
    mock_records(vec![money,request]);
    run_at(&i,at).expect("activation")
}
#[test]
fn facility_subsecond_draw_repay_preserves_exact_numerator() {
    let a=activate();
    let c=cmd("draw",1,10_000_000,60);
    let req=command_record(2,3,&c);
    let i=input("draw",prev(30,&a),vec![],vec![],vec![command_input(&req,c)]);
    mock_records(vec![req]);
    let b=run_at(&i,Timestamp::from_micros(START+100)).expect("subsecond draw");
    let money=spend(2,4,"100000");
    let i=input("repay",prev(31,&b),vec![],vec![allocation(&money,"100000")],vec![]);
    mock_records(vec![money]);
    let out=run_at(&i,Timestamp::from_micros(START+900000)).expect("subsecond repayment");
    let s=&out["carryover"];
    let total=(s["fees"].as_i64().unwrap()+s["fees_paid_total"].as_i64().unwrap()) as i128 *315_360_000_000_000_000i128
        +s["remainder"].as_i64().unwrap() as i128*1_000_000+s["remainder_us"].as_i64().unwrap() as i128;
    assert_eq!(total,1_000_000_000i128*100+6_000_000_000i128*899900);
    assert_eq!(s["principal"],0);
}
#[test]
fn facility_timestamp_fraction_rollover_and_maturity() {
    let mut t=terms();
    t["start_timestamp"]=json!(Timestamp::from_micros(START+900000).to_string());
    let a=activation_for(&t,Timestamp::from_micros(START+900000));
    let i=with_terms(input("checkpoint",prev(30,&a),vec![],vec![],vec![]),&t);
    let out=run_at(&i,Timestamp::from_micros(START+1_100_000)).expect("fraction rollover");
    assert_eq!(out["computed_values"]["elapsed_microseconds"],200000);
}
#[test]
fn facility_service_arrears_suspend_and_repayment_cures() {
    let mut t=terms();
    t["service_period_seconds"]=json!(2_592_000);
    let a=activation_for(&t,time(0));
    let i=with_terms(input("checkpoint",prev(30,&a),vec![],vec![],vec![]),&t);
    let b=checked(&i,2_592_000);
    assert_eq!(b["computed_values"]["service_arrears_minor"],8219);
    assert_eq!(b["computed_values"]["drawable_minor"],0);
    let mut c=cmd("draw",2,100,YEAR);
    c["terms"]=t.clone();
    let req=command_record(2,3,&c);
    let i=with_terms(input("draw",prev(31,&b),vec![],vec![],vec![command_input(&req,c)]),&t);
    mock_records(vec![req]);
    let e=run(&i,2_592_000).expect_err("arrears must suspend draws");
    assert!(format!("{e:?}").contains("fee servicing arrears"),"{e:?}");
    let money=spend(2,4,"82.19");
    let i=with_terms(input("repay",prev(31,&b),vec![],vec![allocation(&money,"82.19")],vec![]),&t);
    mock_records(vec![money]);
    let d=checked(&i,2_592_000);
    assert_eq!(d["computed_values"]["service_arrears_minor"],0);
    assert_eq!(d["computed_values"]["drawable_minor"],10_000_000);
    let mut c=cmd("draw",3,100,YEAR);
    c["terms"]=t.clone();
    let req=command_record(2,5,&c);
    let i=with_terms(input("draw",prev(32,&d),vec![],vec![],vec![command_input(&req,c)]),&t);
    mock_records(vec![req]);
    let out=checked(&i,2_592_000);
    assert_eq!(out["carryover"]["principal"],100);
}

#[test]
fn facility_checkpoint_maturity_then_overdue_repay() {
    let a=activate();
    let c=cmd("draw",1,4_000_000,60);
    let req=command_record(2,3,&c);
    let i=input("draw",prev(30,&a),vec![],vec![],vec![command_input(&req,c)]);
    mock_records(vec![req]);
    let b=checked(&i,0);
    let i=input("checkpoint",prev(31,&b),vec![],vec![],vec![]);
    let c=checked(&i,YEAR);
    assert_eq!(c["carryover"]["status"],"overdue");
    assert_eq!(c["carryover"]["principal"],4_000_000);
    assert_eq!(c["carryover"]["fees"],300_000);
    assert_eq!(c["unyt_allocation"][0]["amounts"]["0"],"60000");
    assert!(c["locked"].is_null());
    let money=spend(2,4,"43000");
    let i=input("repay",prev(32,&c),vec![],vec![allocation(&money,"43000")],vec![]);
    mock_records(vec![money]);
    let d=checked(&i,YEAR+1);
    assert_eq!(d["carryover"]["status"],"closed");
    assert_eq!(d["unyt_allocation"][0]["amounts"]["0"],"43000");
    assert_eq!(d["carryover"]["fees_paid_total"],300_000);
}

fn refused(i:&Value,t:i64,reason:&str) {
    let e=run(i,t).expect_err("operation must be refused");
    assert!(format!("{e:?}").contains(reason),"expected {reason}, got {e:?}");
}

#[test]
fn facility_adversarial_draw_refusals_are_specific() {
    let a=activate();
    for (author,seq,deadline,n,t,reason) in [
        (3,1,60,100,1,"wrong command author"),
        (2,0,60,100,1,"stale or invalid command"),
        (2,1,1,100,1,"expired command"),
        (2,1,60,0,1,"draw exceeds available liquidity"),
        (2,1,60,10_000_001,1,"draw exceeds available liquidity"),
        (2,1,YEAR+1,100,YEAR,"draw unavailable at maturity"),
    ] {
        let c=cmd("draw",seq,n,deadline);
        let req=command_record(author,4,&c);
        let i=input("draw",prev(30,&a),vec![],vec![],vec![command_input(&req,c)]);
        mock_records(vec![req]);
        refused(&i,t,reason);
    }
}

#[test]
fn facility_adversarial_spend_inputs_are_refused() {
    let a=activate();
    let money=spend(2,4,"1");
    let entry=allocation(&money,"1");
    let mut wrong_unit=entry.clone();
    wrong_unit["data"]["amount"]=json!({"1":"1"});
    let mut fractional=entry.clone();
    fractional["data"]["amount"]=json!({"0":"0.001"});
    let mut zero=entry.clone();
    zero["data"]["amount"]=json!({"0":"0"});
    let mut negative=entry.clone();
    negative["data"]["amount"]=json!({"0":"-1"});
    let mut wrong_source=entry.clone();
    wrong_source["data"]["source"]=json!(hash(50).to_string());
    for (entries,reason) in [
        (vec![wrong_unit],"base unit only"),
        (vec![fractional],"sub-cent amount unsupported"),
        (vec![zero],"zero spend"),
        (vec![negative],"invalid amount digit"),
        (vec![wrong_source],"spend source mismatch"),
        (vec![entry.clone(),entry.clone()],"duplicate source"),
        (vec![entry.clone();33],"invalid spend batch"),
    ] {
        mock_records(vec![money.clone()]);
        let i=input("repay",prev(30,&a),vec![],entries,vec![]);
        refused(&i,1,reason);
    }
    // These deliberately altered input values exercise script checks, not
    // the integrity zome's separate authoritative link-data re-derivation.
}

#[test]
fn facility_adversarial_predecessor_corruption_is_refused() {
    let a=activate();
    for (key,value,reason) in [
        ("state_version",json!(2),"incompatible predecessor or terms"),
        ("agreement",json!(hash(40).to_string()),"incompatible predecessor or terms"),
        ("principal",json!(10_000_001),"bad prior state"),
        ("remainder_us",json!(1_000_000),"bad prior state"),
        ("service_due_total",json!(1),"bad prior state"),
        ("last_elapsed_us",json!(1),"prior elapsed mismatch"),
    ] {
        let mut corrupt=a.clone();
        corrupt["carryover"][key]=value;
        let i=input("checkpoint",prev(30,&corrupt),vec![],vec![],vec![]);
        refused(&i,1,reason);
    }
    let mut corrupt=a.clone();
    corrupt["locked"]["0"]=json!("99999");
    let i=input("checkpoint",prev(30,&corrupt),vec![],vec![],vec![]);
    refused(&i,1,"prior lock mismatch");
    let i=input("checkpoint",prev(30,&a),vec![],vec![],vec![]);
    refused(&i,0,"checkpoint must advance contractual time");
    refused(&i,-1,"execution before start");
}

#[test]
fn facility_maximum_valid_spend_batch_runs_under_default_budget() {
    let records:Vec<Record>=(1..=32).map(|n|spend(1,n,"3125")).collect();
    let funding=records.iter().map(|r|allocation(r,"3125")).collect();
    let c=cmd("activate",0,0,60);
    let req=command_record(2,40,&c);
    let i=input("activate",Value::Null,funding,vec![],vec![command_input(&req,c)]);
    let mut all=records; all.push(req);
    mock_records(all);
    let a=checked(&i,0);
    assert_eq!(a["locked"]["0"],"100000");
    assert_eq!(a["unyt_allocation"][0]["sources"].as_array().unwrap().len(),32);
}

#[test]
fn facility_maximum_contractual_fee_and_full_refund_boundary() {
    let mut t=terms();
    t["capacity_minor"]=json!(100_000_000);
    t["commitment_bps"]=json!(2000);
    t["borrowing_bps"]=json!(2000);
    let money=spend(1,1,"1000000");
    let mut c=cmd("activate",0,0,60);
    c["terms"]=t.clone();
    let req=command_record(2,2,&c);
    let i=with_terms(input("activate",Value::Null,vec![allocation(&money,"1000000")],vec![],vec![command_input(&req,c)]),&t);
    mock_records(vec![money,req]);
    let a=checked(&i,0);
    let mut c=cmd("draw",1,100_000_000,60);
    c["terms"]=t.clone();
    let req=command_record(2,3,&c);
    let i=with_terms(input("draw",prev(30,&a),vec![],vec![],vec![command_input(&req,c)]),&t);
    mock_records(vec![req]);
    let b=checked(&i,0);
    let money=spend(2,4,"1200000");
    let i=with_terms(input("repay",prev(31,&b),vec![],vec![allocation(&money,"1200000")],vec![]),&t);
    mock_records(vec![money]);
    let d=checked(&i,YEAR);
    assert_eq!(d["carryover"]["status"],"closed");
    assert_eq!(d["computed_values"]["fees_paid_total_minor"],20_000_000);
    assert_eq!(d["unyt_allocation"][0]["amounts"]["0"],"1200000");
    assert_eq!(d["computed_values"]["refunded_minor"],0);
}
