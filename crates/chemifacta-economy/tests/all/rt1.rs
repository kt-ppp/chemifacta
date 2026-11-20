use chemifacta_economy::{
    Economy, LedgerCategory,
    research::{ResearchRuntime, UsageMeter},
};
use chemifacta_lab::{
    Bench, ChemicalAmount, ExperimentRecord, Lab, Operation, Phase, Selection, Vessel, VesselSpec,
};
use chemifacta_research::work::{JobDraft, JobStatus, WaitReason};
use std::collections::BTreeMap;

fn specimen(seed: u64) -> ExperimentRecord {
    let mut b = Bench::default();
    let mut water = Vessel::empty(VesselSpec::beaker(1.0));
    water.inventory.push(ChemicalAmount {
        formula: "H2O".into(),
        phase: Phase::Liquid,
        mol: 10.0,
    });
    b.vessels.insert("water".into(), water);
    b.vessels
        .insert("sample".into(), Vessel::empty(VesselSpec::beaker(1.0)));
    Lab::new(b, seed).unwrap().record()
}
fn protocol(lab: u64, bench: u32, samples: Vec<u64>) -> JobDraft {
    JobDraft {
        laboratory: lab,
        bench,
        specimens: samples,
        operations: vec![
            Operation::Transfer {
                from: "water".into(),
                to: "sample".into(),
                fraction: 0.1,
                selection: Selection::Liquid,
            },
            Operation::Advance { seconds: 1.0 },
        ],
        purpose: "comparison".into(),
        method: "transfer".into(),
        pilot_residence_seconds: None,
    }
}
fn day(r: &mut ResearchRuntime, e: &mut Economy) {
    e.advance_day(0).unwrap();
    r.advance_day(e).unwrap();
}
fn setup() -> (ResearchRuntime, Economy) {
    (
        ResearchRuntime::new(1, 9).unwrap(),
        Economy::new(9).unwrap(),
    )
}

#[test]
fn batch_seven_custody_and_day_boundary_publication() {
    let (mut r, mut e) = setup();
    for id in 1..=7 {
        r.work.deposit(id, 1, specimen(id)).unwrap();
    }
    let id = r
        .enqueue(protocol(1, 1, (1..=7).collect()), &mut e)
        .unwrap();
    assert_eq!(r.work.jobs()[&id].status, JobStatus::Running);
    assert_eq!(r.work.notebook().records().count(), 0);
    // Physical custody is frozen, and public DTO contains no future report.
    assert_eq!(
        r.work.specimen_record(1).unwrap().final_state.vessels["sample"]
            .inventory
            .len(),
        0
    );
    let dto = serde_json::to_string(&r.work.jobs()[&id].player_view()).unwrap();
    for hidden in [
        "inventory",
        "seed",
        "operations",
        "measurements",
        "artifact",
    ] {
        assert!(!dto.contains(hidden));
    }
    let t = r.work.jobs()[&id].timing.as_ref().unwrap();
    assert_eq!(t.physical_seconds, 1.0); // simultaneous 7 x Advance is counted once
    assert_eq!(
        t.handling_seconds,
        7.0 * 2.0 * r.work.config().time.handling_seconds
    );
    day(&mut r, &mut e);
    assert_eq!(r.work.jobs()[&id].status, JobStatus::Completed);
    assert_eq!(r.work.notebook().records().count(), 7);
    let elements = chemifacta_core::element::ElementTable::builtin().unwrap();
    for sample in 1..=7 {
        let record = r.work.specimen_record(sample).unwrap();
        let equivalent = |v: &Vessel| {
            v.inventory
                .iter()
                .map(|n| {
                    let f =
                        chemifacta_core::formula::Formula::parse(&n.formula, &elements).unwrap();
                    n.mol * f64::from(*f.composition().get("H").unwrap_or(&0)) / 2.0
                })
                .sum::<f64>()
        };
        assert!((equivalent(&record.final_state.vessels["water"]) - 9.0).abs() < 1e-10);
        assert!((equivalent(&record.final_state.vessels["sample"]) - 1.0).abs() < 1e-10);
        let before = Lab::replay(&specimen(sample)).unwrap().totals().unwrap();
        let after = Lab::replay(record).unwrap().totals().unwrap();
        for (element, mol) in before.elements_mol {
            assert!((after.elements_mol[&element] - mol).abs() < 1e-12);
        }
    }
    assert!(r.work.laboratories()[&1].benches[&1].running.is_none());
    assert_eq!(r.work.laboratories()[&1].benches[&1].specimens.len(), 7);
    r.validate(e.day()).unwrap();
}

#[test]
fn deterministic_active_save_restore_and_exactly_once_charges() {
    let (mut a, mut ea) = setup();
    a.work.deposit(1, 1, specimen(8)).unwrap();
    let mut draft = protocol(1, 1, vec![1]);
    draft
        .operations
        .push(Operation::Advance { seconds: 86400.0 });
    let id = a.enqueue(draft, &mut ea).unwrap();
    let saved = a.save_json().unwrap();
    let mut b = ResearchRuntime::load_json(&saved, ea.day()).unwrap();
    let mut eb = ea.clone();
    let charged = ea
        .player_view()
        .ledger
        .iter()
        .filter(|x| x.category == LedgerCategory::Reagent)
        .count();
    a.start_ready(&mut ea).unwrap();
    b.start_ready(&mut eb).unwrap();
    assert_eq!(
        ea.player_view()
            .ledger
            .iter()
            .filter(|x| x.category == LedgerCategory::Reagent)
            .count(),
        charged
    );
    day(&mut a, &mut ea);
    day(&mut b, &mut eb);
    assert_eq!(a.work.jobs()[&id].status, JobStatus::Running);
    let saved = a.save_json().unwrap();
    a = ResearchRuntime::load_json(&saved, ea.day()).unwrap();
    day(&mut a, &mut ea);
    day(&mut b, &mut eb);
    assert_eq!(a.work.jobs()[&id].status, JobStatus::Completed);
    assert_eq!(a, b);
    assert_eq!(
        serde_json::to_vec(&ea).unwrap(),
        serde_json::to_vec(&eb).unwrap()
    );
}

#[test]
fn queue_reorder_sample_wait_and_staffing() {
    let (mut r, mut e) = setup();
    // Missing samples can be queued, but FIFO prevents a follower overtaking.
    let first = r.enqueue(protocol(1, 1, vec![1]), &mut e).unwrap();
    assert_eq!(r.work.jobs()[&first].waiting, Some(WaitReason::Sample));
    r.work.deposit(2, 1, specimen(2)).unwrap();
    let second = r.enqueue(protocol(1, 1, vec![2]), &mut e).unwrap();
    assert_eq!(r.work.jobs()[&second].waiting, Some(WaitReason::Bench));
    r.work.reorder(second, 0).unwrap();
    r.start_ready(&mut e).unwrap();
    assert_eq!(r.work.jobs()[&second].status, JobStatus::Running);
    r.work.dismiss(1).unwrap();
    assert!(r.work.dismiss(1).is_err());
    r.work.hire(1).unwrap();
    let funds = e.funds();
    assert_eq!(r.expand(1, &mut e).unwrap(), 3);
    assert_eq!(e.funds(), funds - r.work.config().bench_cost);
    day(&mut r, &mut e);
    r.work.clear_bench(1, 1).unwrap();
    r.work.cancel(first).unwrap();
    assert_eq!(r.work.jobs()[&first].status, JobStatus::Cancelled);
}

#[test]
fn running_cancel_keeps_only_committed_material_and_observations() {
    let (mut r, mut e) = setup();
    r.work.deposit(1, 1, specimen(1)).unwrap();
    let mut d = protocol(1, 1, vec![1]);
    d.operations.push(Operation::Advance { seconds: 86400.0 });
    d.operations.push(Operation::Mix {
        vessel: "sample".into(),
    });
    let id = r.enqueue(d, &mut e).unwrap();
    day(&mut r, &mut e);
    let funds = e.funds();
    let before = r.work.specimen_record(1).unwrap().clone();
    r.work.cancel(id).unwrap();
    assert_eq!(e.funds(), funds);
    assert_eq!(r.work.specimen_record(1).unwrap(), &before);
    assert_eq!(r.work.jobs()[&id].status, JobStatus::Running);
    assert!(r.work.jobs()[&id].player_view().cancel_requested);
    let saved = r.save_json().unwrap();
    r = ResearchRuntime::load_json(&saved, e.day()).unwrap();
    day(&mut r, &mut e);
    assert_eq!(r.work.jobs()[&id].status, JobStatus::Cancelled);
    let note = r.work.notebook().records().next().unwrap();
    assert_eq!(note.steps.len(), 3); // finish current Advance, never the next Mix
    assert!(r.work.cancel(id).is_err());
    r.validate(e.day()).unwrap();
}

#[test]
fn insufficient_funds_do_not_start_and_unpaid_physics_continues() {
    let (mut r, mut e) = setup();
    r.work.deposit(1, 1, specimen(1)).unwrap();
    let mut d = protocol(1, 1, vec![1]);
    d.operations.push(Operation::Advance { seconds: 86400.0 });
    let id = r.enqueue(d, &mut e).unwrap();
    e.expense(LedgerCategory::Construction, e.funds(), "fixture equipment")
        .unwrap();
    day(&mut r, &mut e);
    assert!(!r.work.laboratories()[&1].wages_paid);
    let queued = r.enqueue(protocol(1, 2, vec![2]), &mut e).unwrap();
    assert_eq!(r.work.jobs()[&queued].waiting, Some(WaitReason::Funds));
    day(&mut r, &mut e);
    assert_eq!(r.work.jobs()[&id].status, JobStatus::Completed);
    assert_eq!(e.funds(), 0); // no arrears, double debit or frozen running task
}

#[test]
fn remote_laboratory_runs_without_display_and_transport_is_real_wait() {
    let (mut r, mut e) = setup();
    let station = r.work.add_laboratory(2, 12, false).unwrap();
    r.work.deposit(1, 1, specimen(1)).unwrap();
    r.work.transport(1, 2, 2).unwrap();
    let id = r.enqueue(protocol(station, 1, vec![1]), &mut e).unwrap();
    assert_eq!(r.work.jobs()[&id].waiting, Some(WaitReason::Sample));
    day(&mut r, &mut e);
    assert_eq!(r.work.jobs()[&id].started_day, Some(2));
    day(&mut r, &mut e);
    assert_eq!(r.work.jobs()[&id].completed_day, Some(3));
    let migrated = ResearchRuntime::migrate(e.day(), 5).unwrap();
    assert_eq!(migrated.work.day(), 3);
    assert!(migrated.work.jobs().is_empty());
    assert_eq!(migrated.work.laboratories()[&1].researchers, 2);
    assert_eq!(migrated.work.laboratories()[&1].benches.len(), 2);
}

#[test]
fn cumulative_usage_delta_and_malformed_archive_rejected() {
    let m = UsageMeter::default();
    let u = BTreeMap::from([("reagent:HCl".into(), 0.02)]);
    assert_eq!(m.difference(&u).unwrap(), u);
    let already: UsageMeter = serde_json::from_value(serde_json::json!({"totals":u})).unwrap();
    assert!(already.difference(&u).unwrap().is_empty());
    let changed = BTreeMap::from([("reagent:HCl".into(), 0.03)]);
    assert!((already.difference(&changed).unwrap()["reagent:HCl"] - 0.01).abs() < 1e-12);
    assert!(already.difference(&BTreeMap::new()).is_err());
    let (mut r, mut e) = setup();
    r.work.deposit(1, 1, specimen(1)).unwrap();
    r.enqueue(protocol(1, 1, vec![1]), &mut e).unwrap();
    let mut v: serde_json::Value = serde_json::from_slice(&r.save_json().unwrap()).unwrap();
    v["work"]["jobs"]["1"]["expected_day"] = 999.into();
    assert!(ResearchRuntime::load_json(&serde_json::to_vec(&v).unwrap(), 1).is_err());
}

#[test]
fn invalid_conditions_do_not_stall_other_laboratories_or_consume_stocks() {
    let (mut r, mut e) = setup();
    r.work.deposit(1, 1, specimen(1)).unwrap();
    r.work.deposit(2, 1, specimen(2)).unwrap();
    let mut invalid = protocol(1, 1, vec![1]);
    invalid.operations[0] = Operation::Evaporate {
        vessel: "absent".into(),
        water_kg: 1.0,
    };
    let funds = e.funds();
    let before = r.work.specimen_record(1).unwrap().clone();
    let blocked = r.enqueue(invalid, &mut e).unwrap();
    assert_eq!(
        r.work.jobs()[&blocked].waiting,
        Some(WaitReason::Conditions)
    );
    assert_eq!(e.funds(), funds);
    assert_eq!(r.work.specimen_record(1).unwrap(), &before);
    let running = r.enqueue(protocol(1, 2, vec![2]), &mut e).unwrap();
    day(&mut r, &mut e);
    assert_eq!(r.work.jobs()[&running].status, JobStatus::Completed);
    assert_eq!(r.work.jobs()[&blocked].status, JobStatus::Queued);
}

#[test]
fn returning_stock_does_not_erase_earlier_reagent_use() {
    let (mut r, mut e) = setup();
    r.work.deposit(1, 1, specimen(1)).unwrap();
    let mut d = protocol(1, 1, vec![1]);
    d.operations.insert(
        1,
        Operation::Transfer {
            from: "sample".into(),
            to: "water".into(),
            fraction: 1.0,
            selection: Selection::Liquid,
        },
    );
    let id = r.enqueue(d, &mut e).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&r.save_json().unwrap()).unwrap();
    let mol = saved["meters"][id.to_string()]["totals"]["reagent:H2O"]
        .as_f64()
        .unwrap();
    assert!((mol - 1.0).abs() < 1e-10);
}
