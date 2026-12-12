//! RT1b-1: the research work queue booked in the institution ledger.
use chemifacta_economy::{Economy, LedgerCategory, LedgerRegion, research::ResearchRuntime};
use chemifacta_lab::{
    Bench, ChemicalAmount, ExperimentRecord, Lab, Operation, Phase, Selection, Vessel, VesselSpec,
};
use chemifacta_research::work::{JobDraft, JobStatus, WaitReason};

/// A soda stock bottle and an empty beaker.
fn specimen(seed: u64) -> ExperimentRecord {
    let mut b = Bench::default();
    let mut soda = Vessel::empty(VesselSpec::beaker(0.002));
    soda.inventory.push(ChemicalAmount {
        formula: "Na2CO3".into(),
        phase: Phase::Solid,
        mol: 0.1,
    });
    b.vessels.insert("sodium-carbonate".into(), soda);
    b.vessels
        .insert("beaker".into(), Vessel::empty(VesselSpec::beaker(0.002)));
    Lab::new(b, seed).unwrap().record()
}

fn dose(lab: u64, bench: u32, specimens: Vec<u64>, fraction: f64) -> JobDraft {
    JobDraft {
        laboratory: lab,
        bench,
        specimens,
        samples: Vec::new(),
        sample: None,
        operations: vec![Operation::Transfer {
            from: "sodium-carbonate".into(),
            to: "beaker".into(),
            fraction,
            selection: Selection::Solid,
        }],
        purpose: String::new(),
        method: "soda dose".into(),
    }
}

fn day(r: &mut ResearchRuntime, e: &mut Economy) {
    e.advance_day(0).unwrap();
    r.advance_day(e).unwrap();
    r.validate(e.day()).unwrap();
}

fn entries(e: &Economy, category: LedgerCategory) -> Vec<(i64, String, LedgerRegion)> {
    e.player_view()
        .ledger
        .into_iter()
        .filter(|x| x.category == category)
        .map(|x| (x.amount, x.description, x.region))
        .collect()
}

#[test]
fn wages_are_booked_every_day_in_each_laboratorys_region() {
    let mut e = Economy::new(9).unwrap();
    let mut r = ResearchRuntime::new(e.day()).unwrap();
    r.work.ensure_station(2, 5).unwrap();
    let funds = e.funds();
    day(&mut r, &mut e);
    let labor = entries(&e, LedgerCategory::Labor);
    assert_eq!(
        labor,
        vec![
            (-460, "研究員の給与".to_string(), LedgerRegion::HOME),
            (-230, "研究員の給与".to_string(), LedgerRegion::region(2)),
        ]
    );
    assert_eq!(e.funds(), funds - 690);
    r.work.hire(1).unwrap();
    day(&mut r, &mut e);
    assert_eq!(entries(&e, LedgerCategory::Labor)[2].0, -690);
}

#[test]
fn unpaid_wages_leave_no_arrears_and_hold_new_work() {
    let mut e = Economy::new(9).unwrap();
    let mut r = ResearchRuntime::new(e.day()).unwrap();
    // RT2: these follow the queue; no working day, so short work waits too.
    r.work.set_same_day_seconds(0.0).unwrap();
    let a = r.work.deposit(1, specimen(1)).unwrap();
    e.expense(LedgerCategory::Construction, e.funds() - 150, "fixture")
        .unwrap();
    day(&mut r, &mut e);
    assert!(entries(&e, LedgerCategory::Labor).is_empty());
    assert_eq!(e.funds(), 150);
    assert_eq!(e.player_view().arrears_total, 0);
    let job = r.enqueue(dose(1, 1, vec![a], 0.01), &mut e).unwrap();
    assert_eq!(r.work.jobs()[&job].waiting, Some(WaitReason::Funds));
    assert_eq!(e.funds(), 150);
}

#[test]
fn hand_work_costs_its_materials_only_and_ends_today() {
    let mut e = Economy::new(9).unwrap();
    let mut r = ResearchRuntime::new(e.day()).unwrap();
    let a = r.work.deposit(1, specimen(1)).unwrap();
    e.expense(LedgerCategory::Construction, e.funds() - 150, "fixture")
        .unwrap();
    // The researchers cannot be paid, but the player's own hands can work.
    let job = r.enqueue(dose(1, 1, vec![a], 0.01), &mut e).unwrap();
    assert_eq!(r.work.jobs()[&job].status, JobStatus::Completed);
    assert_eq!(r.work.jobs()[&job].completed_day, Some(e.day()));
    assert_eq!(r.work.jobs()[&job].paid_silver, 1);
    assert_eq!(e.funds(), 149);
    assert!(entries(&e, LedgerCategory::Labor).is_empty());
    r.validate(e.day()).unwrap();
}

#[test]
fn materials_are_bought_once_per_job_with_one_rounding() {
    let mut e = Economy::new(9).unwrap();
    let mut r = ResearchRuntime::new(e.day()).unwrap();
    // RT2: these follow the queue; no working day, so short work waits too.
    r.work.set_same_day_seconds(0.0).unwrap();
    let ids: Vec<_> = (1..=7)
        .map(|n| r.work.deposit(1, specimen(n)).unwrap())
        .collect();
    let (estimate, cost) = r.estimate(&dose(1, 1, ids.clone(), 0.01), &e).unwrap();
    // 7 x 0.001 mol at 37.49 silver/mol = 0.26 silver: one line of 1 silver,
    // not 7 operations each rounded up to 1.
    assert!((estimate.purchase["reagent:Na2CO3"] - 0.007).abs() < 1e-12);
    assert_eq!(cost, 1);
    let job = r.enqueue(dose(1, 1, ids, 0.01), &mut e).unwrap();
    assert_eq!(r.work.jobs()[&job].status, JobStatus::Running);
    assert_eq!(r.work.jobs()[&job].paid_silver, 1);
    let reagents = vec![(-1, "Na2CO3".to_string(), LedgerRegion::HOME)];
    assert_eq!(entries(&e, LedgerCategory::Reagent), reagents);
    // Reloading, starting again and finishing never charge it again.
    let saved = serde_json::to_vec(&r).unwrap();
    let mut r: ResearchRuntime = serde_json::from_slice(&saved).unwrap();
    r.validate_deep(e.day()).unwrap();
    r.start_ready(&mut e).unwrap();
    day(&mut r, &mut e);
    assert_eq!(r.work.jobs()[&job].status, JobStatus::Completed);
    assert_eq!(entries(&e, LedgerCategory::Reagent), reagents);
}

#[test]
fn a_refused_command_changes_neither_the_work_nor_the_ledger() {
    let mut e = Economy::new(9).unwrap();
    let mut r = ResearchRuntime::new(e.day()).unwrap();
    let funds = e.funds();
    assert_eq!(r.expand(1, &mut e).unwrap(), 3);
    assert_eq!(e.funds(), funds - r.work.config().bench_cost);
    assert_eq!(
        entries(&e, LedgerCategory::Construction),
        vec![(-3000, "実験台の器具".to_string(), LedgerRegion::HOME)]
    );
    e.expense(LedgerCategory::Construction, e.funds() - 10, "fixture")
        .unwrap();
    let before = (r.clone(), serde_json::to_vec(&e).unwrap());
    assert!(r.expand(1, &mut e).is_err());
    assert!(r.command(&mut e, |w| w.dismiss(99)).is_err());
    assert_eq!((r, serde_json::to_vec(&e).unwrap()), before);
}

#[test]
fn an_old_save_starts_its_institute_today_without_back_pay() {
    let mut e = Economy::new(9).unwrap();
    for _ in 0..5 {
        e.advance_day(0).unwrap();
    }
    let funds = e.funds();
    let mut r = ResearchRuntime::migrate(e.day()).unwrap();
    assert_eq!(r.work.day(), 6);
    assert!(r.work.jobs().is_empty());
    let central = &r.work.laboratories()[&1];
    assert_eq!((central.benches.len(), central.researchers), (2, 2));
    assert_eq!(e.funds(), funds);
    day(&mut r, &mut e);
    assert_eq!(e.funds(), funds - 460);
}

#[test]
fn the_same_bookings_give_the_same_ledger() {
    let run = || {
        let mut e = Economy::new(4).unwrap();
        let mut r = ResearchRuntime::new(e.day()).unwrap();
        let a = r.work.deposit(1, specimen(1)).unwrap();
        let b = r.work.deposit(1, specimen(2)).unwrap();
        r.enqueue(dose(1, 1, vec![a], 0.5), &mut e).unwrap();
        r.enqueue(dose(1, 2, vec![b], 0.2), &mut e).unwrap();
        r.enqueue(dose(1, 1, vec![a], 0.5), &mut e).unwrap();
        for _ in 0..3 {
            day(&mut r, &mut e);
        }
        (
            serde_json::to_vec(&e).unwrap(),
            serde_json::to_vec(&r).unwrap(),
        )
    };
    assert_eq!(run(), run());
}
