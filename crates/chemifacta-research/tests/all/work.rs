//! RT1b-1: laboratories, benches, researchers and the research work queue.
use crate::cpu_time::CpuTimer;
use chemifacta_lab::{
    Bench, Calibration, ChemicalAmount, ExperimentRecord, Heater, Instrument, InstrumentKind, Lab,
    Operation, Phase, Selection, Vessel, VesselSpec,
};
use chemifacta_research::work::{
    CENTRAL_LABORATORY, JobDraft, JobId, JobStatus, LaboratoryId, LaboratoryKind, Materials, Meter,
    TimeBreakdown, TimeSource, WaitReason, WorkAccount, WorkConfig, WorkState,
};
use chemifacta_research::{Notebook, ResearchError};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, ResearchError>;

/// A plain purse: 10 silver per mol or kg, rounded up per line.
#[derive(Clone, Debug, PartialEq)]
struct Purse {
    silver: u64,
    wages: Vec<(LaboratoryId, u32, u64)>,
    bought: Vec<(JobId, Materials, u64)>,
}

impl Purse {
    fn new(silver: u64) -> Self {
        Self {
            silver,
            wages: Vec::new(),
            bought: Vec::new(),
        }
    }
}

impl WorkAccount for Purse {
    fn wages(&mut self, lab: LaboratoryId, region: u32, amount: u64) -> Result<bool> {
        if amount > self.silver {
            return Ok(false);
        }
        self.silver -= amount;
        self.wages.push((lab, region, amount));
        Ok(true)
    }
    fn construction(&mut self, _lab: LaboratoryId, _region: u32, amount: u64) -> Result<bool> {
        if amount > self.silver {
            return Ok(false);
        }
        self.silver -= amount;
        Ok(true)
    }
    fn purchase(&mut self, job: JobId, _region: u32, items: &Materials) -> Result<Option<u64>> {
        let cost: u64 = items.values().map(|q| (q * 10.0).ceil() as u64).sum();
        if cost > self.silver {
            return Ok(None);
        }
        self.silver -= cost;
        self.bought.push((job, items.clone(), cost));
        Ok(Some(cost))
    }
}

fn instrument(kind: InstrumentKind) -> Instrument {
    Instrument {
        kind,
        resolution: 1e-6,
        random_half_width: 1e-6,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.3,
    }
}

/// A bench with a water stock bottle, a salt-water sample and a balance.
fn specimen(seed: u64) -> ExperimentRecord {
    let mut b = Bench::default();
    let mut water = Vessel::empty(VesselSpec::beaker(0.002));
    water.inventory.push(ChemicalAmount {
        formula: "H2O".into(),
        phase: Phase::Liquid,
        mol: 50.0,
    });
    b.vessels.insert("water".into(), water);
    let mut sample = Vessel::empty(VesselSpec::beaker(0.002));
    sample.inventory.push(ChemicalAmount {
        formula: "H2O".into(),
        phase: Phase::Liquid,
        mol: 5.0,
    });
    for ion in ["Na+", "Cl-"] {
        sample.inventory.push(ChemicalAmount {
            formula: ion.into(),
            phase: Phase::Aqueous,
            mol: 0.01,
        });
    }
    b.vessels.insert("sample".into(), sample);
    b.vessels
        .insert("beaker".into(), Vessel::empty(VesselSpec::beaker(0.002)));
    b.instruments
        .insert("balance".into(), instrument(InstrumentKind::Balance));
    b.heaters.insert(
        "heater".into(),
        Heater {
            maximum_power_w: 1000.0,
            vessel: None,
            power_w: 0.0,
            evaporation_fraction: 0.0,
        },
    );
    Lab::new(b, seed).unwrap().record()
}

fn transfer(fraction: f64) -> Operation {
    Operation::Transfer {
        from: "water".into(),
        to: "beaker".into(),
        fraction,
        selection: Selection::Liquid,
    }
}

fn weigh() -> Operation {
    Operation::Measure {
        vessel: "beaker".into(),
        instrument: "balance".into(),
        tare_kg: 0.0,
    }
}

fn draft(lab: LaboratoryId, bench: u32, specimens: Vec<u64>, ops: Vec<Operation>) -> JobDraft {
    JobDraft {
        laboratory: lab,
        bench,
        specimens,
        samples: Vec::new(),
        sample: None,
        operations: ops,
        purpose: "comparison".into(),
        method: "dilution".into(),
    }
}

/// These tests are about the queue: nothing is done on the spot (RT2 is
/// tested in `rt2_same_day`).
fn queued_config() -> WorkConfig {
    let mut config = WorkConfig::bundled().unwrap();
    config.same_day_seconds = 0.0;
    config
}

fn state() -> WorkState {
    WorkState::new(1, queued_config()).unwrap()
}

/// A 1 W burner: heat-limited steps last days without stepping the lab
/// clock through them (cheap multi-day jobs for these tests).
fn slow() -> WorkState {
    let mut config = queued_config();
    config.time.effective_power_w = 1.0;
    WorkState::new(1, config).unwrap()
}

/// Evaporate `kg` of the water poured into the beaker (about 2.4 MJ/kg).
fn boil(kg: f64) -> Operation {
    Operation::Evaporate {
        vessel: "beaker".into(),
        water_kg: kg,
    }
}

fn run_out(s: &mut WorkState, purse: &mut Purse, job: JobId) {
    for _ in 0..10 {
        if s.jobs()[&job].status != JobStatus::Running {
            return;
        }
        day(s, purse);
    }
    panic!("job {job} still running");
}

fn enqueue(s: &mut WorkState, purse: &mut Purse, d: JobDraft) -> JobId {
    let id = s.enqueue(d).unwrap();
    s.start_ready(purse).unwrap();
    s.validate().unwrap();
    id
}

fn day(s: &mut WorkState, purse: &mut Purse) {
    let next = s.day() + 1;
    s.advance_day(next, purse).unwrap();
    s.validate().unwrap();
}

fn hydrogen(record: &ExperimentRecord) -> f64 {
    Lab::replay(record).unwrap().totals().unwrap().elements_mol["H"]
}

#[test]
fn initial_capacity_and_station_laboratories() {
    let mut s = state();
    let central = &s.laboratories()[&CENTRAL_LABORATORY];
    assert_eq!(central.kind, LaboratoryKind::Central);
    assert_eq!((central.benches.len(), central.researchers), (2, 2));
    assert_eq!(central.region, 1);
    let station = s.ensure_station(2, 7).unwrap();
    assert_eq!(s.ensure_station(2, 7).unwrap(), station);
    let l = &s.laboratories()[&station];
    assert_eq!(
        (l.kind, l.benches.len(), l.researchers),
        (LaboratoryKind::Station, 1, 1)
    );
    // A second station in the same region is its own laboratory.
    assert_ne!(s.ensure_station(2, 8).unwrap(), station);
    s.validate_deep().unwrap();
}

#[test]
fn batch_overlaps_physical_time_and_scales_handling_with_specimens() {
    let mut s = state();
    let mut purse = Purse::new(1_000_000);
    let ops = vec![
        transfer(0.01),
        Operation::Advance { seconds: 3600.0 },
        weigh(),
    ];
    let ids: Vec<_> = (1..=7)
        .map(|n| s.deposit(1, specimen(n)).unwrap())
        .collect();
    let batch = enqueue(&mut s, &mut purse, draft(1, 1, ids.clone(), ops.clone()));
    let single_specimen = s.deposit(1, specimen(99)).unwrap();
    let single = enqueue(&mut s, &mut purse, draft(1, 2, vec![single_specimen], ops));
    let c = s.config().time.clone();
    let t = s.jobs()[&batch].timing.clone().unwrap();
    // The hour of standing is shared by the seven beakers on one bench.
    assert_eq!(t.physical_seconds, 3600.0);
    assert_eq!(t.prepare_seconds, c.prepare_seconds);
    assert_eq!(t.cleanup_seconds, c.cleanup_seconds);
    assert_eq!(t.handling_seconds, 7.0 * 2.0 * c.handling_seconds);
    assert_eq!(t.analysis_seconds, 7.0 * c.reading_seconds);
    let one = s.jobs()[&single].timing.clone().unwrap();
    assert_eq!(one.physical_seconds, 3600.0);
    assert_eq!(one.handling_seconds, 2.0 * c.handling_seconds);
    assert!(
        t.provenance
            .iter()
            .any(|p| p.classification == "existing_model")
    );
    assert!(
        t.provenance
            .iter()
            .any(|p| p.classification == "provisional")
    );
    assert_eq!(s.jobs()[&batch].expected_day, Some(2));
    // All seven at the bench, one researcher each job, both benches busy.
    assert_eq!(s.laboratories()[&1].benches[&1].specimens, ids);
    day(&mut s, &mut purse);
    assert_eq!(s.jobs()[&batch].status, JobStatus::Completed);
    assert_eq!(s.outbox().len(), 8);
    // The specimens stay on the bench between jobs.
    assert_eq!(s.laboratories()[&1].benches[&1].specimens.len(), 7);
}

#[test]
fn results_are_fixed_at_the_start_and_published_once_at_completion() {
    let mut s = slow();
    let mut purse = Purse::new(1_000_000);
    let id_s = s.deposit(1, specimen(5)).unwrap();
    let before = s.specimen_record(id_s).unwrap().clone();
    let job = enqueue(
        &mut s,
        &mut purse,
        draft(1, 1, vec![id_s], vec![transfer(0.1), boil(0.05), weigh()]),
    );
    let j = &s.jobs()[&job];
    assert_eq!(
        (j.status, j.started_day, j.expected_day),
        (JobStatus::Running, Some(1), Some(3))
    );
    // Nothing of the future is visible: custody, outbox and view unchanged.
    assert_eq!(s.specimen_record(id_s).unwrap(), &before);
    assert!(s.outbox().is_empty());
    let view = serde_json::to_string(&j.player_view()).unwrap();
    for hidden in ["inventory", "seed", "Measure", "artifact", "H2O"] {
        assert!(!view.contains(hidden), "{hidden}");
    }
    day(&mut s, &mut purse);
    assert_eq!(s.jobs()[&job].status, JobStatus::Running);
    assert_eq!(s.jobs()[&job].elapsed_seconds, 86_400.0);
    assert!(s.outbox().is_empty());
    assert_eq!(s.specimen_record(id_s).unwrap(), &before);
    day(&mut s, &mut purse);
    let j = &s.jobs()[&job];
    assert_eq!((j.status, j.completed_day), (JobStatus::Completed, Some(3)));
    assert_eq!(j.completed_operations, 3);
    assert_eq!(s.outbox().len(), 1);
    let after = s.specimen_record(id_s).unwrap().clone();
    assert_eq!(after.steps.len(), before.steps.len() + 3);
    // Element totals of the whole bench (stock, sample, beaker) conserved.
    assert!((hydrogen(&after) - hydrogen(&before)).abs() < 1e-9);
    let mut notebook = Notebook::default();
    let mut earlier = Lab::replay(&specimen(1)).unwrap();
    earlier.execute(weigh()).unwrap();
    notebook
        .insert_record(
            chemifacta_research::NotebookRecord::from_lab(
                &earlier.record(),
                chemifacta_research::RecordMetadata {
                    id: chemifacta_research::RecordId(4),
                    date: chemifacta_research::GameDateTime {
                        day: 1,
                        second_of_day: 0,
                    },
                    purpose: String::new(),
                    method: "earlier".into(),
                    aliquot: "a".into(),
                    conditions: BTreeMap::new(),
                    notes: String::new(),
                },
            )
            .unwrap(),
        )
        .unwrap();
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(ids, vec![chemifacta_research::RecordId(5)]);
    let record = notebook.record(ids[0]).unwrap();
    assert_eq!(record.steps.len(), 3);
    assert_eq!(record.metadata.date.day, 1);
    // NOTE2c: the lineage is worked from the specimen's whole history.
    let whole = chemifacta_research::NotebookRecord::from_lab(&after, record.metadata.clone())
        .unwrap()
        .steps;
    let lineage =
        chemifacta_research::verification::record_lineage(after.seed, &whole, before.steps.len())
            .unwrap();
    assert_eq!(record.lineage.as_ref(), Some(&lineage));
    assert_lineage(&notebook, ids[0]);
    assert_eq!(s.jobs()[&job].records, ids);
    let dates = &s.published()[&ids[0]];
    assert_eq!(
        (dates.started_day, dates.completed_day, dates.cancelled),
        (1, 3, false)
    );
    // Exactly once.
    assert!(s.publish(&mut notebook).unwrap().is_empty());
    assert_eq!(notebook.records().count(), 2);
    s.validate_deep().unwrap();
}

#[test]
fn same_bookings_and_days_give_the_same_world_through_save_and_reload() {
    let run = |reload: bool, unrelated: bool| {
        let mut s = slow();
        let mut purse = Purse::new(1_000_000);
        let station = s.ensure_station(2, 3).unwrap();
        let a = s.deposit(1, specimen(11)).unwrap();
        let b = s.deposit(1, specimen(12)).unwrap();
        let ops = vec![transfer(0.1), weigh(), boil(0.05), weigh()];
        enqueue(&mut s, &mut purse, draft(1, 1, vec![a, b], ops.clone()));
        if unrelated {
            // Another laboratory's work never changes these results.
            let c = s.deposit(2, specimen(13)).unwrap();
            enqueue(&mut s, &mut purse, draft(station, 1, vec![c], ops.clone()));
        }
        day(&mut s, &mut purse);
        if reload {
            let bytes = serde_json::to_vec(&s).unwrap();
            s = serde_json::from_slice(&bytes).unwrap();
            s.validate_deep().unwrap();
        }
        day(&mut s, &mut purse);
        day(&mut s, &mut purse);
        let mut notebook = Notebook::default();
        s.publish(&mut notebook).unwrap();
        let mine: Vec<_> = notebook
            .records()
            .filter(|r| r.metadata.aliquot != "試料 3")
            .map(|r| serde_json::to_string(&r.steps).unwrap())
            .collect();
        (
            mine,
            serde_json::to_string(s.specimen_record(a).unwrap()).unwrap(),
            if unrelated {
                None
            } else {
                Some(serde_json::to_vec(&s).unwrap())
            },
        )
    };
    let plain = run(false, false);
    assert_eq!(plain.0.len(), 2);
    assert_eq!(plain, run(true, false));
    let busy = run(false, true);
    assert_eq!((&plain.0, &plain.1), (&busy.0, &busy.1));
}

#[test]
fn queue_fifo_reorder_and_every_wait_reason() {
    let mut s = slow();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(1)).unwrap();
    let b = s.deposit(1, specimen(2)).unwrap();
    let long = vec![transfer(0.1), boil(0.08)];
    // About 2.3 days with the 1 W burner: results on day 4.
    let first = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], long.clone()));
    // Same bench: waits behind the running job, FIFO.
    let second = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], vec![weigh()]));
    let third = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], vec![weigh()]));
    assert_eq!(s.jobs()[&second].waiting, Some(WaitReason::Bench));
    assert_eq!(s.jobs()[&third].waiting, Some(WaitReason::Bench));
    assert_eq!(s.queue(), &[second, third]);
    s.shift(third, true).unwrap();
    assert_eq!(s.queue(), &[third, second]);
    s.reorder(third, 1).unwrap();
    assert_eq!(s.queue(), &[second, third]);
    assert!(s.shift(second, true).is_err());
    // A specimen on a running bench is elsewhere for another bench.
    let contested = enqueue(&mut s, &mut purse, draft(1, 2, vec![a], vec![weigh()]));
    assert_eq!(
        s.jobs()[&contested].waiting,
        Some(WaitReason::SampleElsewhere)
    );
    s.cancel(contested).unwrap();
    // Every researcher busy.
    let other = enqueue(&mut s, &mut purse, draft(1, 2, vec![b], long.clone()));
    assert_eq!(s.jobs()[&other].status, JobStatus::Running);
    let station = s.ensure_station(1, 9).unwrap();
    s.dismiss(station).unwrap();
    let c = s.deposit(1, specimen(3)).unwrap();
    let unstaffed = enqueue(
        &mut s,
        &mut purse,
        draft(station, 1, vec![c], vec![weigh()]),
    );
    assert_eq!(s.jobs()[&unstaffed].waiting, Some(WaitReason::Researchers));
    assert!(s.dismiss(1).is_err()); // both central researchers are working
    s.hire(station).unwrap();
    s.start_ready(&mut purse).unwrap();
    assert_eq!(s.jobs()[&unstaffed].status, JobStatus::Running);
    // In transit to the laboratory, and in another region.
    let remote = s.ensure_station(2, 1).unwrap();
    let d = s.deposit(1, specimen(4)).unwrap();
    s.transport(d, 2, 3).unwrap();
    let e = s.deposit(3, specimen(5)).unwrap();
    let travelling = enqueue(&mut s, &mut purse, draft(remote, 1, vec![d], vec![weigh()]));
    assert_eq!(
        s.jobs()[&travelling].waiting,
        Some(WaitReason::SampleInTransit)
    );
    let away = enqueue(&mut s, &mut purse, draft(remote, 1, vec![e], vec![weigh()]));
    assert_eq!(s.jobs()[&away].waiting, Some(WaitReason::Bench)); // FIFO first
    s.reorder(away, 0).unwrap();
    s.start_ready(&mut purse).unwrap();
    assert_eq!(s.jobs()[&away].waiting, Some(WaitReason::SampleElsewhere));
    s.cancel(away).unwrap();
    // A procedure the specimen cannot undergo waits with its reason and
    // never blocks another bench or the day.
    let f = s.deposit(1, specimen(6)).unwrap();
    let g = s.deposit(1, specimen(7)).unwrap();
    s.expand(1, &mut purse).unwrap();
    s.hire(1).unwrap();
    let invalid = enqueue(
        &mut s,
        &mut purse,
        draft(
            1,
            3,
            vec![f],
            vec![Operation::Evaporate {
                vessel: "absent".into(),
                water_kg: 1.0,
            }],
        ),
    );
    assert_eq!(s.jobs()[&invalid].waiting, Some(WaitReason::Conditions));
    s.cancel(invalid).unwrap();
    let fine = enqueue(&mut s, &mut purse, draft(1, 3, vec![g], vec![weigh()]));
    assert_eq!(s.jobs()[&fine].status, JobStatus::Running);
    day(&mut s, &mut purse);
    day(&mut s, &mut purse);
    // The specimen arrived on day 3 and its job started that day.
    assert_eq!(s.jobs()[&travelling].started_day, Some(3));
    day(&mut s, &mut purse);
    // After the long job, the same bench takes its queue in order.
    assert_eq!(s.jobs()[&first].status, JobStatus::Completed);
    assert_eq!(s.jobs()[&second].status, JobStatus::Running);
    assert_eq!(s.jobs()[&third].waiting, Some(WaitReason::Bench));
    s.validate_deep().unwrap();
}

#[test]
fn cancelling_a_waiting_job_costs_nothing() {
    let mut s = slow();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(1)).unwrap();
    enqueue(
        &mut s,
        &mut purse,
        draft(1, 1, vec![a], vec![transfer(0.1), boil(0.05)]),
    );
    let waiting = enqueue(
        &mut s,
        &mut purse,
        draft(1, 1, vec![a], vec![transfer(0.5)]),
    );
    let bought = purse.bought.len();
    s.cancel(waiting).unwrap();
    let j = &s.jobs()[&waiting];
    assert_eq!(
        (j.status, j.started_day, j.paid_silver),
        (JobStatus::Cancelled, None, 0)
    );
    assert_eq!(purse.bought.len(), bought);
    assert!(s.cancel(waiting).is_err());
    s.validate_deep().unwrap();
}

#[test]
fn cancelling_a_running_job_keeps_the_prefix_and_returns_unused_materials() {
    let mut s = slow();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(21)).unwrap();
    let before = s.specimen_record(a).unwrap().clone();
    let ops = vec![transfer(0.1), boil(0.08), transfer(0.1), weigh()];
    // Cancelled on its start day: nothing has begun, everything returns.
    let now = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], ops.clone()));
    let reserved = s.jobs()[&now].reserved().clone();
    assert!(reserved["reagent:H2O"] > 9.0); // 5 mol + 4.5 mol of water
    let paid = purse.silver;
    s.cancel(now).unwrap();
    let j = &s.jobs()[&now];
    assert_eq!(
        (j.status, j.completed_operations),
        (JobStatus::Cancelled, 0)
    );
    assert_eq!(j.returned(), &reserved);
    assert_eq!(s.specimen_record(a).unwrap(), &before);
    assert!(s.outbox().is_empty());
    assert_eq!(s.laboratories()[&1].store, reserved);
    assert_eq!(purse.silver, paid); // used materials are never refunded in silver
    // The store pays for the next job first: nothing is bought again.
    let bought = purse.bought.len();
    let job = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], ops.clone()));
    assert_eq!(purse.bought.len(), bought);
    assert!(s.laboratories()[&1].store.is_empty());
    // Cancelled during the long evaporation: it finishes, the next transfer
    // and the weighing never happen (and the cleanup is not waited for).
    let full = s.jobs()[&job].expected_day.unwrap();
    day(&mut s, &mut purse);
    s.cancel(job).unwrap();
    assert!(s.cancel(job).is_err());
    let j = &s.jobs()[&job];
    assert_eq!(j.status, JobStatus::Running);
    assert!(j.player_view().cancel_requested);
    assert!(j.expected_day.unwrap() <= full);
    let saved = serde_json::to_vec(&s).unwrap();
    s = serde_json::from_slice(&saved).unwrap();
    s.validate_deep().unwrap();
    run_out(&mut s, &mut purse, job);
    let j = &s.jobs()[&job];
    assert_eq!(
        (j.status, j.completed_operations),
        (JobStatus::Cancelled, 2)
    );
    let unused = j.returned()["reagent:H2O"];
    assert!((unused - 4.5).abs() < 1e-9, "{unused}");
    assert_eq!(s.outbox().len(), 1);
    assert!(s.outbox()[0].cancelled);
    let after = s.specimen_record(a).unwrap();
    assert_eq!(after.steps.len(), before.steps.len() + 2);
    // Water moved, none created or lost.
    assert!((hydrogen(after) - hydrogen(&before)).abs() < 1e-9);
    s.validate_deep().unwrap();
}

#[test]
fn without_funds_no_new_job_starts_and_running_physics_continues() {
    let mut s = slow();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(1)).unwrap();
    let b = s.deposit(1, specimen(2)).unwrap();
    let running = enqueue(
        &mut s,
        &mut purse,
        draft(1, 1, vec![a], vec![transfer(0.1), boil(0.05)]),
    );
    purse.silver = 150; // less than the day's 2 x 100 wages
    day(&mut s, &mut purse);
    assert!(!s.laboratories()[&1].wages_paid);
    assert!(purse.wages.is_empty());
    assert_eq!(purse.silver, 150); // no partial pay, no arrears
    let blocked = enqueue(&mut s, &mut purse, draft(1, 2, vec![b], vec![weigh()]));
    assert_eq!(s.jobs()[&blocked].waiting, Some(WaitReason::Funds));
    day(&mut s, &mut purse);
    assert_eq!(s.jobs()[&running].status, JobStatus::Completed);
    // Paid again: work resumes; materials it cannot afford keep it waiting.
    purse.silver = 1_000;
    day(&mut s, &mut purse);
    assert!(s.laboratories()[&1].wages_paid);
    assert_eq!(s.jobs()[&blocked].status, JobStatus::Running);
    let costly = s.deposit(1, specimen(3)).unwrap();
    purse.silver = 0;
    let unaffordable = enqueue(
        &mut s,
        &mut purse,
        draft(1, 1, vec![a, costly], vec![transfer(0.9)]),
    );
    assert_eq!(s.jobs()[&unaffordable].waiting, Some(WaitReason::Funds));
    assert_eq!(s.specimen_view(costly).unwrap().bench, None);
    s.validate_deep().unwrap();
}

#[test]
fn a_station_out_of_view_works_and_receives_transported_specimens() {
    let mut s = state();
    let mut purse = Purse::new(1_000_000);
    let station = s.ensure_station(2, 4).unwrap();
    let a = s.deposit(1, specimen(1)).unwrap();
    s.transport(a, 2, 2).unwrap();
    assert!(s.transport(a, 3, 5).is_err()); // already on its way
    let job = enqueue(
        &mut s,
        &mut purse,
        draft(station, 1, vec![a], vec![transfer(0.1), weigh()]),
    );
    assert_eq!(s.jobs()[&job].waiting, Some(WaitReason::SampleInTransit));
    day(&mut s, &mut purse);
    assert_eq!(s.specimen_view(a).unwrap().region, 2);
    assert_eq!(s.jobs()[&job].started_day, Some(2));
    // Both laboratories are paid every day, each in its region.
    assert!(purse.wages.contains(&(station, 2, 230)));
    assert!(purse.wages.contains(&(1, 1, 460)));
    day(&mut s, &mut purse);
    assert_eq!(s.jobs()[&job].completed_day, Some(3));
    assert_eq!(s.outbox().len(), 1);
}

#[test]
fn settled_history_is_bounded_and_published_dates_remain() {
    let mut config = queued_config();
    config.maximum_history = 2;
    let mut s = WorkState::new(1, config).unwrap();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(1)).unwrap();
    let mut jobs = Vec::new();
    for _ in 0..3 {
        jobs.push(enqueue(
            &mut s,
            &mut purse,
            draft(1, 1, vec![a], vec![weigh()]),
        ));
        day(&mut s, &mut purse);
    }
    assert!(!s.jobs().contains_key(&jobs[0]));
    assert!(s.jobs().contains_key(&jobs[2]));
    let mut notebook = Notebook::default();
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(ids.len(), 3);
    assert_eq!(s.published()[&ids[0]].job, jobs[0]);
    s.validate_deep().unwrap();
}

#[test]
fn an_estimate_matches_the_start_and_changes_nothing() {
    let mut s = state();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(1)).unwrap();
    let d = draft(1, 1, vec![a], vec![transfer(0.2), weigh()]);
    let before = serde_json::to_vec(&s).unwrap();
    let estimate = s.estimate(&d).unwrap();
    assert_eq!(serde_json::to_vec(&s).unwrap(), before);
    assert!(!estimate.after_pending_work);
    let job = enqueue(&mut s, &mut purse, d.clone());
    assert_eq!(s.jobs()[&job].timing.as_ref(), Some(&estimate.timing));
    assert_eq!(s.jobs()[&job].reserved(), &estimate.purchase);
    assert!(s.estimate(&d).unwrap().after_pending_work);
}

/// UI3: the start of a request planned before (the estimate while drafting,
/// or on another thread before the request: the plan memo) is the start
/// carried out afresh, bit for bit (the saved work state), and the memo is
/// not used for another specimen's history.
#[test]
fn a_start_planned_before_is_the_start_carried_out() {
    let setup = || {
        let mut s = state();
        let a = s.deposit(1, specimen(424_242)).unwrap();
        (s, a)
    };
    let ops = vec![transfer(0.3), weigh(), transfer(0.1)];
    // Carried out: nothing planned these inputs before (a seed of its own).
    let (mut fresh, a) = setup();
    let mut purse = Purse::new(1_000_000);
    enqueue(&mut fresh, &mut purse, draft(1, 1, vec![a], ops.clone()));
    // Planned first on another thread, then requested.
    let (mut planned, b) = setup();
    let ahead = planned.clone();
    let d = draft(1, 1, vec![b], ops.clone());
    let prepared = {
        let d = d.clone();
        std::thread::spawn(move || ahead.estimate(&d).map(|e| e.timing))
            .join()
            .unwrap()
            .unwrap()
    };
    let mut purse_b = Purse::new(1_000_000);
    let job = enqueue(&mut planned, &mut purse_b, d);
    assert_eq!(planned.jobs()[&job].timing.as_ref(), Some(&prepared));
    assert_eq!(
        serde_json::to_vec(&planned).unwrap(),
        serde_json::to_vec(&fresh).unwrap()
    );
    // A specimen whose history grew is planned on its new history, not from
    // the memo's entry of its old one.
    let (mut other, c) = setup();
    let mut purse_c = Purse::new(1_000_000);
    let first = enqueue(&mut other, &mut purse_c, draft(1, 1, vec![c], ops.clone()));
    run_out(&mut other, &mut purse_c, first);
    let grown = other.specimen_record(c).unwrap().steps.len();
    let again = enqueue(&mut other, &mut purse_c, draft(1, 1, vec![c], ops.clone()));
    run_out(&mut other, &mut purse_c, again);
    assert_eq!(
        other.specimen_record(c).unwrap().steps.len(),
        grown + ops.len()
    );
}

#[test]
fn draft_limits_and_backend_operations_are_refused() {
    let mut s = state();
    let a = s.deposit(1, specimen(1)).unwrap();
    for bad in [
        draft(1, 1, vec![], vec![weigh()]),
        draft(1, 1, vec![a, a], vec![weigh()]),
        draft(1, 1, vec![99], vec![weigh()]),
        draft(1, 9, vec![a], vec![weigh()]),
        draft(7, 1, vec![a], vec![weigh()]),
        draft(1, 1, vec![a], vec![]),
        draft(1, 1, (1..=8).collect(), vec![weigh()]),
        draft(
            1,
            1,
            vec![a],
            vec![Operation::Transfer {
                from: "__delivered__".into(),
                to: "beaker".into(),
                fraction: 1.0,
                selection: Selection::Liquid,
            }],
        ),
    ] {
        assert!(s.enqueue(bad).is_err());
    }
    let mut long = draft(1, 1, vec![a], vec![weigh()]);
    long.method = "x".repeat(1025);
    assert!(s.enqueue(long).is_err());
    assert!(s.jobs().is_empty());
}

#[test]
fn damaged_saves_are_refused() {
    let mut s = slow();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(1)).unwrap();
    let b = s.deposit(1, specimen(2)).unwrap();
    enqueue(
        &mut s,
        &mut purse,
        draft(1, 1, vec![a], vec![transfer(0.1), boil(0.08)]),
    );
    enqueue(&mut s, &mut purse, draft(1, 1, vec![b], vec![weigh()]));
    day(&mut s, &mut purse);
    let good: serde_json::Value = serde_json::to_value(&s).unwrap();
    let load = |v: &serde_json::Value| -> bool {
        serde_json::from_value::<WorkState>(v.clone()).is_ok_and(|s| s.validate_deep().is_ok())
    };
    assert!(load(&good));
    let damage: [fn(&mut serde_json::Value); 9] = [
        |v| v["jobs"]["1"]["expected_day"] = 9.into(),
        |v| v["jobs"]["1"]["elapsed_seconds"] = 0.0.into(),
        |v| v["jobs"]["1"]["plan"]["ends"][1] = 1.0.into(),
        |v| v["jobs"]["1"]["reserved"]["totals"]["reagent:H2O"] = 0.001.into(),
        |v| v["queue"] = serde_json::json!([2, 2]),
        |v| v["laboratories"]["1"]["benches"]["1"]["specimens"] = serde_json::json!([]),
        |v| v["specimens"]["1"]["region"] = 5.into(),
        |v| v["day"] = 0.into(),
        |v| v["laboratories"]["1"]["kind"] = "station".into(),
    ];
    for (n, f) in damage.iter().enumerate() {
        let mut v = good.clone();
        f(&mut v);
        assert!(!load(&v), "damage {n} accepted");
    }
    let mut unknown = good.clone();
    unknown["extra"] = 1.into();
    assert!(!load(&unknown));
}

#[test]
fn whole_days_from_the_start_with_one_day_minimum() {
    let timing = |seconds: f64| TimeBreakdown {
        prepare_seconds: seconds,
        startup_seconds: 0.0,
        physical_seconds: 0.0,
        handling_seconds: 0.0,
        analysis_seconds: 0.0,
        cleanup_seconds: 0.0,
        provenance: vec![TimeSource {
            classification: "provisional".into(),
            source: "test".into(),
        }],
    };
    assert_eq!(timing(1.0).days(), 1);
    assert_eq!(timing(86_400.0).days(), 1);
    assert_eq!(timing(86_401.0).days(), 2);
    assert!(timing(0.0).validate().is_err());
    assert!(timing(f64::NAN).validate().is_err());
    assert!(timing(-1.0).validate().is_err());
    assert!(timing(31_536_001.0).validate().is_err());
}

#[test]
fn a_cumulative_counter_is_charged_by_its_increase_only() {
    let mut m = Meter::default();
    let first = BTreeMap::from([("reagent:HCl".to_string(), 0.02)]);
    assert_eq!(m.difference(&first).unwrap(), first);
    m.record(&first).unwrap();
    assert!(m.difference(&first).unwrap().is_empty());
    let more = BTreeMap::from([("reagent:HCl".to_string(), 0.03)]);
    assert!((m.difference(&more).unwrap()["reagent:HCl"] - 0.01).abs() < 1e-12);
    assert!(m.difference(&Materials::new()).is_err());
    let less = BTreeMap::from([("reagent:HCl".to_string(), 0.01)]);
    assert!(m.difference(&less).is_err());
}

#[test]
fn heat_and_filtration_set_the_duration_of_untimed_operations() {
    let s = state();
    let c = s.config().time.clone();
    let mut s = s;
    let a = s.deposit(1, specimen(3)).unwrap();
    let ops = vec![transfer(0.1), boil(0.05)];
    // The same operations on the bench model: the delivered heat.
    let mut lab = Lab::replay(&specimen(3)).unwrap();
    lab.execute(ops[0].clone()).unwrap();
    let heat = lab
        .execute(ops[1].clone())
        .unwrap()
        .heat
        .external_evaporation_j;
    assert!(heat > 1e5);
    // The estimate leaves the heat-limited time out ("at least")...
    let estimate = s.estimate(&draft(1, 1, vec![a], ops.clone())).unwrap();
    assert!(estimate.minimum);
    assert_eq!(estimate.timing.physical_seconds, 0.0);
    assert!(!estimate.purchase.contains_key("raw:fuel"));
    // ...the job started on the specimen counts it.
    let mut purse = Purse::new(1_000_000);
    let job = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], ops));
    let t = s.jobs()[&job].timing.clone().unwrap();
    assert!((t.physical_seconds - heat / c.effective_power_w).abs() < 1e-6);
    assert!(t.provenance.iter().any(|p| p.classification == "estimate"));
    assert!(s.jobs()[&job].reserved()["raw:fuel"] > 0.0);
    // Filtering the 0.1 L sample through paper: liquid mass / rate + setup.
    let mut b = Bench::default();
    let mut sample = Vessel::empty(VesselSpec::beaker(0.002));
    sample.inventory.push(ChemicalAmount {
        formula: "H2O".into(),
        phase: Phase::Liquid,
        mol: 0.1 / 0.018015,
    });
    b.vessels.insert("sample".into(), sample);
    b.vessels
        .insert("filtrate".into(), Vessel::empty(VesselSpec::beaker(0.002)));
    let mut paper = VesselSpec::beaker(0.0001);
    paper.kind = chemifacta_lab::VesselKind::FilterPaper;
    paper.material = chemifacta_lab::Material::Paper;
    paper.tare_kg = 0.001;
    paper.heat_capacity_j_per_k = 1.0;
    b.vessels.insert("paper".into(), Vessel::empty(paper));
    let f = s.deposit(1, Lab::new(b, 1).unwrap().record()).unwrap();
    let filter = Operation::Filter {
        from: "sample".into(),
        filtrate: "filtrate".into(),
        paper: "paper".into(),
    };
    let estimate = s
        .estimate(&draft(1, 2, vec![f], vec![filter.clone()]))
        .unwrap();
    assert!(estimate.minimum);
    assert_eq!(estimate.timing.physical_seconds, 0.0);
    let job = enqueue(&mut s, &mut purse, draft(1, 2, vec![f], vec![filter]));
    let t = s.jobs()[&job].timing.clone().unwrap();
    assert!((t.physical_seconds - 0.1 / c.filter_kg_per_second).abs() < 1e-6);
    assert_eq!(
        t.handling_seconds,
        c.handling_seconds + c.filter_setup_seconds
    );
}

#[test]
fn clearing_a_bench_returns_its_specimens_to_storage() {
    let mut s = state();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(1)).unwrap();
    let job = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], vec![weigh()]));
    assert!(s.clear_bench(1, 1).is_err()); // running
    assert!(s.transport(a, 2, 5).is_err()); // on a bench
    let other = enqueue(&mut s, &mut purse, draft(1, 2, vec![a], vec![weigh()]));
    assert_eq!(s.jobs()[&other].waiting, Some(WaitReason::SampleElsewhere));
    day(&mut s, &mut purse);
    assert_eq!(s.jobs()[&job].status, JobStatus::Completed);
    assert_eq!(s.specimen_view(a).unwrap().bench, Some(1));
    s.clear_bench(1, 1).unwrap();
    assert_eq!(s.specimen_view(a).unwrap().bench, None);
    s.start_ready(&mut purse).unwrap();
    assert_eq!(s.jobs()[&other].status, JobStatus::Running);
    assert_eq!(s.specimen_view(a).unwrap().bench, Some(2));
    s.validate_deep().unwrap();
}

/// Two sample vessels with the same salt water.
fn two_samples(seed: u64) -> ExperimentRecord {
    let mut record = specimen(seed);
    let mut b = record.initial.clone();
    for name in ["unknown-a", "unknown-b"] {
        b.vessels.insert(name.into(), b.vessels["sample"].clone());
    }
    record = Lab::new(b, seed).unwrap().record();
    record
}

#[test]
fn the_same_procedure_on_sample_vessels_shares_the_bench_time() {
    let mut s = slow();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, two_samples(4)).unwrap();
    let block = vec![
        Operation::Mix {
            vessel: "unknown-a".into(),
        },
        Operation::Evaporate {
            vessel: "unknown-a".into(),
            water_kg: 0.03,
        },
        Operation::Measure {
            vessel: "unknown-a".into(),
            instrument: "balance".into(),
            tare_kg: 0.0,
        },
    ];
    let mut d = draft(1, 1, vec![a], block.clone());
    d.samples = vec!["unknown-a".into(), "unknown-b".into()];
    // No method of its own: the record is named by the stored original.
    d.method = String::new();
    let mut one = draft(1, 1, vec![a], block.clone());
    one.samples = vec!["unknown-a".into()];
    let single = s.estimate(&one).unwrap();
    let job = enqueue(&mut s, &mut purse, d.clone());
    let t = s.jobs()[&job].timing.clone().unwrap();
    let c = s.config().time.clone();
    // Each sample is handled; the evaporation of the two overlaps.
    assert_eq!(t.handling_seconds, 2.0 * 3.0 * c.handling_seconds);
    assert_eq!(t.analysis_seconds, 2.0 * c.reading_seconds);
    assert!(t.physical_seconds > 0.0);
    assert_eq!(single.timing.handling_seconds, 3.0 * c.handling_seconds);
    run_out(&mut s, &mut purse, job);
    let record = s.specimen_record(a).unwrap();
    // Both samples went through the procedure, in turn.
    let evaporated: Vec<_> = record
        .steps
        .iter()
        .filter_map(|st| match &st.operation {
            Operation::Evaporate { vessel, .. } => Some(vessel.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(evaporated, vec!["unknown-a", "unknown-b"]);
    assert_eq!(s.jobs()[&job].completed_operations, 6);
    assert_eq!(
        serde_json::to_value(s.jobs()[&job].player_view().name).unwrap(),
        serde_json::json!({"kind": "bench", "specimen": a, "sample": "unknown-a",
            "samples": 2, "operations": 3})
    );
    let mut notebook = Notebook::default();
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(
        notebook.record(ids[0]).unwrap().metadata.method,
        format!("試料 {a} ほか 1 試料の実験（3 操作）")
    );
    s.validate_deep().unwrap();
    // A step on the whole bench cannot be repeated per sample.
    d.operations.push(Operation::Advance { seconds: 60.0 });
    assert!(s.enqueue(d).is_err());
}

/// A panel's export: its experiment record under a key, as the panels save.
fn panel_export(record: &ExperimentRecord) -> String {
    serde_json::json!({"serial": 3, "experiment": record, "pilots": []}).to_string()
}

#[test]
fn panel_work_is_hidden_until_it_has_physically_finished() {
    let mut s = slow();
    let mut purse = Purse::new(1_000_000);
    let mut lab = Lab::replay(&specimen(6)).unwrap();
    lab.execute(transfer(0.1)).unwrap();
    let before = panel_export(&lab.record());
    lab.execute(boil(0.05)).unwrap();
    let middle = panel_export(&lab.record());
    lab.execute(weigh()).unwrap();
    let after = panel_export(&lab.record());
    let work = chemifacta_research::work::PanelWork {
        panel: "recovery".into(),
        before: before.clone(),
        checkpoints: vec![
            chemifacta_research::work::Checkpoint {
                operations: 1,
                after: middle.clone(),
            },
            chemifacta_research::work::Checkpoint {
                operations: 2,
                after: after.clone(),
            },
        ],
        action: "distill".into(),
        analysis: None,
    };
    let estimate = s.estimate_panel(1, &work).unwrap();
    assert!(estimate.minimum); // the evaporation's time is not known before
    let job = s.enqueue_panel(1, work.clone(), String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    s.validate().unwrap();
    assert_eq!(s.jobs()[&job].status, JobStatus::Running);
    assert_eq!(s.jobs()[&job].player_view().bench, 1);
    assert_eq!(s.panel_pending("recovery"), Some(job));
    // One unfinished panel job at a time.
    assert!(s.enqueue_panel(1, work.clone(), String::new()).is_err());
    let t = s.jobs()[&job].timing.clone().unwrap();
    assert!(t.physical_seconds > 86_400.0);
    assert!(s.delivery("recovery").is_none());
    let saved = serde_json::to_vec(&s).unwrap();
    let mut s: WorkState = serde_json::from_slice(&saved).unwrap();
    s.validate_deep().unwrap();
    run_out(&mut s, &mut purse, job);
    let delivery = s.delivery("recovery").unwrap().clone();
    assert_eq!(delivery.after.as_deref(), Some(after.as_str()));
    assert_eq!(delivery.before, before);
    assert!(!delivery.cancelled);
    s.validate_deep().unwrap();
    // The observations reach the notebook by themselves, named by keys.
    assert_eq!(s.outbox().len(), 1);
    let mut notebook = Notebook::default();
    let ids = s.publish(&mut notebook).unwrap();
    let record = notebook.record(ids[0]).unwrap();
    assert_eq!(record.metadata.method, "recovery：distill");
    assert_eq!(record.steps.len(), 2);
    assert_eq!(
        serde_json::to_value(s.jobs()[&job].player_view().name).unwrap(),
        serde_json::json!({"kind": "panel", "panel": "recovery", "action": "distill"})
    );
    s.confirm_delivery(job).unwrap();
    assert!(s.panel_pending("recovery").is_none());
    // Cancelled before it begins: nothing to hand back, materials stored.
    let next = s.enqueue_panel(1, work, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    s.cancel(next).unwrap();
    let delivery = s.delivery("recovery").unwrap().clone();
    assert!(delivery.after.is_none() && delivery.cancelled);
    assert!(s.laboratories()[&1].store.contains_key("raw:fuel"));
    s.validate_deep().unwrap();
}

/// Panel work whose experiments write several records (a pilot of several
/// run days: one record per day) and the record events of the notebook.
fn several_day_pilot(days: usize) -> (chemifacta_research::work::PanelWork, usize) {
    let runs: Vec<ExperimentRecord> = (0..days)
        .map(|d| {
            let mut lab = Lab::replay(&specimen(40 + d as u64)).unwrap();
            lab.execute(weigh()).unwrap();
            lab.record()
        })
        .collect();
    let export = |n: usize| {
        serde_json::json!({"serial": 3, "experiment": null, "pilots": runs[..n]}).to_string()
    };
    let operations = |n: usize| runs[..n].iter().map(|r| r.steps.len()).sum::<usize>();
    let work = chemifacta_research::work::PanelWork {
        panel: "recovery".into(),
        before: export(0),
        checkpoints: (1..=days)
            .map(|n| chemifacta_research::work::Checkpoint {
                operations: operations(n),
                after: export(n),
            })
            .collect(),
        action: "pilot".into(),
        analysis: None,
    };
    (work, operations(days))
}

fn record_events(notebook: &Notebook) -> BTreeMap<u64, u64> {
    let value = serde_json::to_value(notebook).unwrap();
    value["records"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(id, r)| (id.parse().unwrap(), r["event"].as_u64().unwrap()))
        .collect()
}

/// RT1 (found with UI3): panel work that writes several records (a pilot of
/// 2 or 3 run days writes one record per day) reserves one notebook event
/// per record at its start, in order. The day it finishes does not stop:
/// each record is published once at its own event, before what was written
/// after the start; saving and reloading in the middle changes nothing.
#[test]
fn a_pilot_of_several_days_writes_one_record_per_day_at_its_own_event() {
    for days in [2usize, 3] {
        let (work, _) = several_day_pilot(days);
        let mut s = state();
        let mut purse = Purse::new(1_000_000);
        let job = s.enqueue_panel(1, work, String::new()).unwrap();
        s.start_ready(&mut purse).unwrap();
        let mut notebook = Notebook::default();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        let j = &s.jobs()[&job];
        let events: Vec<u64> = std::iter::once(j.start_event.unwrap())
            .chain(j.more_events.iter().copied())
            .collect();
        assert_eq!(
            events,
            (0..days as u64).map(|i| events[0] + i).collect::<Vec<_>>(),
            "one event per day, consecutive"
        );
        // Binding again reserves nothing more.
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        assert_eq!(s.jobs()[&job].more_events.len(), days - 1);
        // A record written meanwhile comes after all of them.
        let mut lab = Lab::replay(&specimen(2)).unwrap();
        lab.execute(weigh()).unwrap();
        let meta = chemifacta_research::RecordMetadata {
            id: chemifacta_research::RecordId(1),
            date: chemifacta_research::GameDateTime {
                day: 1,
                second_of_day: 0,
            },
            purpose: String::new(),
            method: "meanwhile".into(),
            aliquot: "a".into(),
            conditions: BTreeMap::new(),
            notes: String::new(),
        };
        notebook
            .insert_record(
                chemifacta_research::NotebookRecord::from_lab(&lab.record(), meta).unwrap(),
            )
            .unwrap();
        // Saved and reloaded in the middle.
        let saved = serde_json::to_vec(&s).unwrap();
        let mut s: WorkState = serde_json::from_slice(&saved).unwrap();
        s.validate_deep().unwrap();
        assert_eq!(serde_json::to_vec(&s).unwrap(), saved);
        run_out(&mut s, &mut purse, job);
        assert_eq!(s.outbox().len(), days, "one record per day");
        let ids = s.publish(&mut notebook).unwrap();
        notebook.validate().unwrap();
        assert_eq!(ids.len(), days);
        assert!(
            s.publish(&mut notebook).unwrap().is_empty(),
            "published once"
        );
        let at = record_events(&notebook);
        assert_eq!(
            ids.iter().map(|id| at[&id.0]).collect::<Vec<_>>(),
            events,
            "each record at its own event, in order"
        );
        assert!(
            events.iter().all(|e| *e < at[&1]),
            "before what was written after the start"
        );
        assert_eq!(s.jobs()[&job].records.len(), days);
    }
}

/// A save made with the earlier rule: the running job holds one event, and
/// a finished job's records wait for the same event (the day stopped
/// there). The running job gets its other events at the next binding; the
/// waiting records are published, the later ones at new events.
#[test]
fn a_save_from_one_event_per_job_carries_on() {
    let (work, _) = several_day_pilot(2);
    let old_rule = |s: &WorkState| {
        let mut value = serde_json::to_value(s).unwrap();
        for job in value["jobs"].as_object_mut().unwrap().values_mut() {
            job.as_object_mut().unwrap().remove("more_events");
        }
        let first = value["outbox"][0]["start_event"].clone();
        for o in value["outbox"].as_array_mut().unwrap() {
            o.as_object_mut().unwrap().remove("index");
            o["start_event"] = first.clone();
        }
        serde_json::from_value::<WorkState>(value).unwrap()
    };
    // Running.
    let mut s = state();
    let mut purse = Purse::new(1_000_000);
    let job = s.enqueue_panel(1, work.clone(), String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    let mut notebook = Notebook::default();
    notebook.reserve_event().unwrap();
    let mut old = old_rule(&s);
    let mut value = serde_json::to_value(&old).unwrap();
    value["jobs"][job.to_string()]["start_event"] = serde_json::json!(0);
    old = serde_json::from_value(value).unwrap();
    old.bind_start_events(|| notebook.reserve_event()).unwrap();
    assert_eq!(old.jobs()[&job].more_events, vec![1]);
    run_out(&mut old, &mut purse, job);
    assert_eq!(old.publish(&mut notebook).unwrap().len(), 2);
    notebook.validate().unwrap();
    // Finished, its records waiting at one event.
    let mut s = state();
    let mut purse = Purse::new(1_000_000);
    let job = s.enqueue_panel(1, work, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    let mut notebook = Notebook::default();
    s.bind_start_events(|| notebook.reserve_event()).unwrap();
    run_out(&mut s, &mut purse, job);
    let mut stuck = old_rule(&s);
    assert_eq!(stuck.outbox().len(), 2);
    let ids = stuck.publish(&mut notebook).unwrap();
    assert_eq!(ids.len(), 2);
    notebook.validate().unwrap();
    let at = record_events(&notebook);
    assert_ne!(at[&ids[0].0], at[&ids[1].0]);
}

#[test]
fn records_are_ordered_at_the_start_and_notices_are_given_once() {
    let mut s = state();
    let mut purse = Purse::new(1_000_000);
    let a = s.deposit(1, specimen(1)).unwrap();
    let job = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], vec![weigh()]));
    let mut notebook = Notebook::default();
    s.bind_start_events(|| notebook.reserve_event()).unwrap();
    let event = s.jobs()[&job].start_event.unwrap();
    // A record written meanwhile comes after the job's start.
    let mut lab = Lab::replay(&specimen(2)).unwrap();
    lab.execute(weigh()).unwrap();
    let meta = chemifacta_research::RecordMetadata {
        id: chemifacta_research::RecordId(1),
        date: chemifacta_research::GameDateTime {
            day: 1,
            second_of_day: 0,
        },
        purpose: String::new(),
        method: "meanwhile".into(),
        aliquot: "a".into(),
        conditions: BTreeMap::new(),
        notes: String::new(),
    };
    let meanwhile =
        chemifacta_research::NotebookRecord::from_lab(&lab.record(), meta.clone()).unwrap();
    notebook.insert_record(meanwhile.clone()).unwrap();
    // The reserved event cannot be taken twice.
    let mut twice = meanwhile.clone();
    twice.metadata.id = chemifacta_research::RecordId(9);
    assert!(notebook.insert_record_at(twice, event + 1).is_err());
    assert!(s.take_notices().is_empty());
    day(&mut s, &mut purse);
    let notices = s.take_notices();
    assert_eq!(notices.len(), 1);
    assert!(s.take_notices().is_empty());
    s.publish(&mut notebook).unwrap();
    notebook.validate().unwrap();
    assert_eq!(notebook.records().count(), 2);
    // A job that cannot be paid for tells it once, not every day.
    purse.silver = 0;
    let b = s.deposit(1, specimen(3)).unwrap();
    enqueue(
        &mut s,
        &mut purse,
        draft(1, 2, vec![b], vec![transfer(0.5)]),
    );
    assert_eq!(s.take_notices().len(), 1);
    day(&mut s, &mut purse);
    assert!(s.take_notices().is_empty());
}

/// RT1b-2 decision 11: the cost of starting, reloading and finishing work
/// with long standing steps (run in release: `cargo test --release -p
/// chemifacta-research --test all work::measure -- --ignored --nocapture`).
#[test]
#[ignore]
fn measure_long_standing_work() {
    for days in [1usize, 3] {
        let mut s = state();
        let mut purse = Purse::new(1_000_000);
        let a = s.deposit(1, specimen(1)).unwrap();
        let ops = [
            vec![transfer(0.1)],
            vec![Operation::Advance { seconds: 86_400.0 }; days],
        ]
        .concat();
        let started = CpuTimer::start();
        let job = enqueue(&mut s, &mut purse, draft(1, 1, vec![a], ops));
        let start = started.elapsed();
        let started = CpuTimer::start();
        s.validate_deep().unwrap();
        let reload = started.elapsed();
        let started = CpuTimer::start();
        run_out(&mut s, &mut purse, job);
        let finish = started.elapsed();
        println!(
            "MEASURE standing {days} day(s): start {:.3} s, reload check {:.3} s, finish {:.3} s",
            start.as_secs_f64(),
            reload.as_secs_f64(),
            finish.as_secs_f64()
        );
        // UI3: the start prepared off the main thread (the plan memo), then
        // the request made on the main thread.
        let mut prepared_state = state();
        let mut purse = Purse::new(1_000_000);
        let b = prepared_state.deposit(1, specimen(2)).unwrap();
        let ops = [
            vec![transfer(0.1)],
            vec![Operation::Advance { seconds: 86_400.0 }; days],
        ]
        .concat();
        let d = draft(1, 1, vec![b], ops);
        let (ahead, prepared_draft) = (prepared_state.clone(), d.clone());
        // The CPU time is the preparing thread's, so it is measured there.
        let prepared = std::thread::spawn(move || {
            let started = CpuTimer::start();
            ahead.estimate(&prepared_draft).map(|_| started.elapsed())
        })
        .join()
        .unwrap()
        .unwrap();
        let started = CpuTimer::start();
        enqueue(&mut prepared_state, &mut purse, d);
        let request = started.elapsed();
        println!(
            "MEASURE UI3 standing {days} day(s): prepared off the main thread {:.3} s, then the request on the main thread {:.3} s",
            prepared.as_secs_f64(),
            request.as_secs_f64()
        );
    }
}

/// MET1c: metallurgy panel work (crucible furnace in charcoal; the iron
/// assay) is timed from its own operations, costs its reagents and writes a
/// record whose method names the run (「るつぼ炉（…）」「重量分析（鉄）」).
#[test]
fn metallurgy_panel_work_names_its_record_by_the_run() {
    use chemifacta_lab::metallurgy::{
        self as met, FurnaceAtmosphere, FurnaceHeating, FurnaceSettings,
    };
    let export = |record: &ExperimentRecord| {
        serde_json::json!({"serial": 1, "experiment": record}).to_string()
    };
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut lab = met::metallurgy_panel_lab(1).unwrap();
    let before = export(&lab.record());
    for op in [
        Operation::SampleLot {
            from: met::ORE.into(),
            to: "met-sample-1".into(),
            mass_kg: 0.002,
        },
        Operation::SampleLot {
            from: met::CHARCOAL.into(),
            to: "met-pack-2".into(),
            mass_kg: 0.01,
        },
        Operation::FireCrucible {
            charge: "met-sample-1".into(),
            pack: Some("met-pack-2".into()),
            product: "met-product-3".into(),
            pack_residue: Some("met-residue-3".into()),
            settings: FurnaceSettings {
                heating: FurnaceHeating::Temperature { kelvin: 1273.15 },
                atmosphere: FurnaceAtmosphere::Charcoal,
                hold_s: 3600.0,
            },
            flux: None,
        },
        Operation::WeighLot {
            lot: "met-product-3".into(),
            instrument: met::BALANCE.into(),
        },
    ] {
        lab.execute(op).unwrap();
    }
    let fired = export(&lab.record());
    let work = chemifacta_research::work::PanelWork {
        panel: "metallurgy".into(),
        before: before.clone(),
        checkpoints: chemifacta_research::work::checkpoints(&before, vec![fired.clone()]).unwrap(),
        action: "fire_crucible".into(),
        analysis: None,
    };
    let estimate = s.estimate_panel(1, &work).unwrap();
    // Heat-up, hold and cooling are set by the player: nothing hidden.
    assert!(!estimate.minimum);
    assert!(estimate.timing.physical_seconds >= 1800.0 + 3600.0 + 1800.0);
    let job = s.enqueue_panel(1, work, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    run_out(&mut s, &mut purse, job);
    assert_eq!(
        s.delivery("metallurgy").unwrap().after.as_deref(),
        Some(fired.as_str())
    );
    let mut notebook = Notebook::default();
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(
        notebook.record(ids[0]).unwrap().metadata.method,
        "るつぼ炉（1000 ℃、charcoal、60 分）"
    );
    s.confirm_delivery(job).unwrap();
    // The assay: the acid and ammonia are bought for the work.
    let mut lab = Lab::replay(&lab.record()).unwrap();
    let before = export(&lab.record());
    lab.execute(Operation::SampleLot {
        from: met::ORE.into(),
        to: "met-sample-9".into(),
        mass_kg: 0.0005,
    })
    .unwrap();
    // As the panel does it: wet filtrations, both papers washed (the residue's
    // washings into the filtrate), the iron fraction from the weighings.
    let wet = |from: &str, filtrate: &str, paper: &str| Operation::FilterWet {
        from: from.into(),
        filtrate: filtrate.into(),
        paper: paper.into(),
        retained_liquid_fraction: 0.05,
    };
    let wash = |paper: &str, waste: &str| Operation::WashCrystals {
        paper: paper.into(),
        wash: met::WASH_WATER.into(),
        waste: waste.into(),
        wash_water_kg: 0.02,
        displacement_fraction: 0.98,
    };
    let weighed = lab.record().steps.last().unwrap().result.measurements[0].value;
    let mut steps = met::assay_steps(1e-5, 6e-6);
    if let Operation::DigestInAcid { sample, .. } = &mut steps[0] {
        *sample = "met-sample-9".into();
    }
    steps[1] = wet(met::BEAKER, met::FILTRATE, met::RESIDUE_PAPER);
    steps.insert(2, wash(met::RESIDUE_PAPER, met::FILTRATE));
    steps[4] = wet(met::FILTRATE, met::WASTE, met::PRECIPITATE_PAPER);
    steps.insert(5, wash(met::PRECIPITATE_PAPER, met::WASTE));
    for op in steps {
        lab.execute(op).unwrap();
    }
    let residue = lab.record().steps.last().unwrap().result.measurements[0].value;
    lab.execute(Operation::CalculateIronFraction {
        balance: met::BALANCE.into(),
        residue_kg: residue,
        sample_kg: weighed,
    })
    .unwrap();
    let assayed = export(&lab.record());
    let work = chemifacta_research::work::PanelWork {
        panel: "metallurgy".into(),
        before: before.clone(),
        checkpoints: chemifacta_research::work::checkpoints(&before, vec![assayed]).unwrap(),
        action: "iron_assay".into(),
        analysis: None,
    };
    let job = s.enqueue_panel(1, work, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    assert!(purse.bought.iter().any(|(j, m, _)| *j == job
        && m.contains_key("reagent:HCl")
        && m.contains_key("reagent:NH3")));
    run_out(&mut s, &mut purse, job);
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(
        notebook.record(ids[0]).unwrap().metadata.method,
        "重量分析（鉄）"
    );
    s.validate_deep().unwrap();
}

/// CER1c: ceramics panel work on its two benches (glass and lime in one
/// export) writes one record per bench, each named by its run
/// (「ガラスの溶融（…）」「石灰の焼成（…）」), with the operations and what was
/// seen; curing days are research time.
#[test]
fn ceramics_panel_work_names_its_records_by_the_run() {
    use chemifacta_core::glass::model::MeltSettings;
    use chemifacta_core::lime::{
        calcine::{CalcineSettings, Ventilation},
        mortar::{Curing, Shape},
    };
    use chemifacta_lab::{glass, lime};
    let export = |g: &ExperimentRecord, l: &ExperimentRecord| {
        serde_json::json!({"serial": 2, "glass": g, "lime": l}).to_string()
    };
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut g = glass::glass_lab(1).unwrap();
    let mut l = lime::lime_lab(2).unwrap();
    let before = export(&g.record(), &l.record());
    for (from, kg) in [
        (glass::SAND, 0.077),
        (glass::SODA_ASH, 0.0222),
        (glass::LIMESTONE, 0.0244),
    ] {
        g.execute(Operation::AddToBatch {
            from: from.into(),
            batch: "cer-batch-1".into(),
            mass_kg: kg,
        })
        .unwrap();
    }
    for op in [
        Operation::MeltBatch {
            batch: "cer-batch-1".into(),
            melt: "cer-melt-4".into(),
            settings: MeltSettings {
                temperature_k: 1723.15,
                hold_s: 3600.0,
            },
        },
        Operation::ObserveGlass {
            lot: "cer-melt-4".into(),
        },
    ] {
        g.execute(op).unwrap();
    }
    for op in [
        Operation::SampleLot {
            from: lime::LIMESTONE.into(),
            to: "lime-charge-1".into(),
            mass_kg: 0.05,
        },
        Operation::CalcineLot {
            charge: "lime-charge-1".into(),
            product: "lime-burnt-2".into(),
            settings: CalcineSettings {
                temperature_k: 1273.15,
                hold_s: 7200.0,
                ventilation: Ventilation::Covered,
            },
        },
    ] {
        l.execute(op).unwrap();
    }
    let done = export(&g.record(), &l.record());
    let work = chemifacta_research::work::PanelWork {
        panel: "ceramics".into(),
        before: before.clone(),
        checkpoints: chemifacta_research::work::checkpoints(&before, vec![done.clone()]).unwrap(),
        action: "melt".into(),
        analysis: None,
    };
    let estimate = s.estimate_panel(1, &work).unwrap();
    assert!(!estimate.minimum);
    // The melt (heat-up and hold) and the burn (heat-up, hold, cooling) lie
    // in the same work.
    assert!(estimate.timing.physical_seconds >= 1800.0 + 3600.0 + 1800.0 + 7200.0 + 1800.0);
    let job = s.enqueue_panel(1, work, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    run_out(&mut s, &mut purse, job);
    assert_eq!(
        s.delivery("ceramics").unwrap().after.as_deref(),
        Some(done.as_str())
    );
    let mut notebook = Notebook::default();
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(ids.len(), 2);
    let glass_record = notebook.record(ids[0]).unwrap();
    assert_eq!(
        glass_record.metadata.method,
        "ガラスの溶融（1450 ℃、60 分）"
    );
    let text = serde_json::to_string(&glass_record.steps).unwrap();
    assert!(
        text.contains("MeltBatch") && text.contains("\"Glass\""),
        "{text}"
    );
    assert!(!text.contains("ModelConfiguration") && !text.contains("Quartz"));
    assert_eq!(
        notebook.record(ids[1]).unwrap().metadata.method,
        "石灰の焼成（1000 ℃、120 分、covered）"
    );
    s.confirm_delivery(job).unwrap();
    // Briquettes cured in the room for 7 days: a week of research time.
    let before = export(&g.record(), &l.record());
    for (from, kg) in [
        (lime::HYDRATE, 0.06),
        (lime::SAND, 0.2),
        (lime::WATER, 0.06),
    ] {
        l.execute(Operation::AddToMortar {
            from: from.into(),
            mortar: "lime-mortar-3".into(),
            mass_kg: kg,
        })
        .unwrap();
    }
    for op in [
        Operation::MouldSpecimens {
            mortar: "lime-mortar-3".into(),
            shape: Shape::Briquette,
            count: 2,
            demould_s: 86_400.0,
            prefix: "lime-specimen-6".into(),
        },
        Operation::CureSpecimens {
            specimens: vec!["lime-specimen-6-1".into(), "lime-specimen-6-2".into()],
            curing: Curing::room().unwrap(),
            days: 7.0,
        },
    ] {
        l.execute(op).unwrap();
    }
    let cured = export(&g.record(), &l.record());
    let work = chemifacta_research::work::PanelWork {
        panel: "ceramics".into(),
        before: before.clone(),
        checkpoints: chemifacta_research::work::checkpoints(&before, vec![cured]).unwrap(),
        action: "cure".into(),
        analysis: None,
    };
    let estimate = s.estimate_panel(1, &work).unwrap();
    assert!(estimate.timing.physical_seconds >= 7.0 * 86_400.0);
    assert!(estimate.timing.days() >= 8);
    let job = s.enqueue_panel(1, work, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    run_out(&mut s, &mut purse, job);
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(
        notebook.record(ids[0]).unwrap().metadata.method,
        "モルタルの成形（briquette、2 本）"
    );
    s.validate_deep().unwrap();
}

/// CER1c-2: the testing machine's reading is a measurement, so a strength
/// predicted before the work validates the claim (「検証済み」): NBS T308's
/// 15:85 briquettes at 7 days, the first broken as the baseline, the second
/// (another record and method, after the prediction) as the validation.
#[test]
fn a_predicted_strength_reading_validates_the_claim() {
    use chemifacta_core::lime::mortar::{Curing, Shape};
    use chemifacta_lab::lime;
    use chemifacta_research::{
        ClaimId, DatumRef, Evidence, EvidenceId, EvidenceRef, EvidenceRole, ExpectedOutcome,
        KnowledgeStage, PlayerOperation, Prediction, PredictionId, Quantity, QuantityUnit, Stance,
    };
    let export = |l: &ExperimentRecord| serde_json::json!({"serial": 1, "lime": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = lime::lime_lab(3).unwrap();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "ceramics".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        for _ in 0..25 {
            if s.jobs()[&job].status != JobStatus::Running {
                break;
            }
            day(s, purse);
        }
        assert_eq!(s.jobs()[&job].status, JobStatus::Completed);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let test = |k: u32| Operation::TestStrength {
        specimen: format!("lime-specimen-4-{k}"),
        mode: chemifacta_core::lime::strength::StrengthMode::Tension,
    };
    let mut ops: Vec<Operation> = [
        (lime::HYDRATE, 0.03),
        (lime::SAND, 0.17),
        (lime::WATER, 0.03),
    ]
    .into_iter()
    .map(|(from, kg)| Operation::AddToMortar {
        from: from.into(),
        mortar: "lime-mortar-1".into(),
        mass_kg: kg,
    })
    .collect();
    ops.push(Operation::MouldSpecimens {
        mortar: "lime-mortar-1".into(),
        shape: Shape::Briquette,
        count: 2,
        demould_s: 86_400.0,
        prefix: "lime-specimen-4".into(),
    });
    ops.push(Operation::CureSpecimens {
        specimens: vec!["lime-specimen-4-1".into(), "lime-specimen-4-2".into()],
        curing: Curing::room().unwrap(),
        days: 7.0,
    });
    ops.push(test(1));
    let first = work(&mut s, &mut notebook, &mut purse, &mut l, ops, "mould");
    let step_of = |notebook: &Notebook, id| {
        notebook
            .record(id)
            .unwrap()
            .steps
            .iter()
            .position(|st| matches!(st.operation, PlayerOperation::TestStrength { .. }))
            .unwrap()
    };
    let claim = ClaimId(1);
    notebook
        .add_claim_under(
            claim,
            "lime 15:85".into(),
            chemifacta_research::RuleVersion::V1,
        )
        .unwrap();
    notebook
        .set_hypothesis(claim, Some("air lime gains strength in a week".into()))
        .unwrap();
    let source = |record, step| EvidenceRef {
        record,
        step,
        datum: DatumRef::Measurement(0),
    };
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(1),
                source: source(first, step_of(&notebook, first)),
                stance: Stance::Supports,
                rationale: "強度の試験".into(),
                role: EvidenceRole::Observation,
            },
        )
        .unwrap();
    // Predicted before the second test: 0.21 MPa within 0.03 MPa.
    notebook
        .register_prediction(
            claim,
            Prediction {
                id: PredictionId(1),
                statement: "予測する強さ 0.21 MPa".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: 0.21e6,
                    unit: QuantityUnit::Pascal,
                    standard_uncertainty: 0.0,
                    maximum_error: 0.03e6,
                }),
            },
        )
        .unwrap();
    let second = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![test(2)],
        "test",
    );
    assert_eq!(
        notebook.record(second).unwrap().metadata.method,
        "強度の試験（tension）"
    );
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(2),
                source: source(second, step_of(&notebook, second)),
                stance: Stance::Supports,
                rationale: "強度の試験".into(),
                role: EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            },
        )
        .unwrap();
    let assessed = notebook.assess_claim(claim).unwrap();
    let validation = assessed
        .explanations
        .iter()
        .find(|e| e.evidence == EvidenceId(2))
        .unwrap();
    assert!(validation.limitations.is_empty(), "{validation:?}");
    assert_eq!(assessed.stage, KnowledgeStage::Verified);
    s.validate_deep().unwrap();
}

/// ACID2c: the acids and fertilizer panel (`fertilizer`) names its records by
/// their runs (`塩化水素の発生（…）`, `塩酸の吸収`, `過リン酸石灰の混合`,
/// `熟成（…）`, `硫安の晶析`, `リンの重量分析（…）`, `酸の滴定`), counts curing
/// days as research time, and validates a claim from a prospective P2O5
/// prediction (`予測する可給態の P₂O₅ …`).
#[test]
fn fertilizer_panel_work_names_its_records_and_validates_p2o5_prediction() {
    use chemifacta_core::fertilizer::{
        ammonium_sulfate::AmmoniumSulfateSettings,
        analysis::ExtractionMode,
        hcl::{HclAbsorptionSettings, HclGeneratorSettings},
    };
    use chemifacta_lab::fertilizer;
    use chemifacta_research::{
        ClaimId, DatumRef, Evidence, EvidenceId, EvidenceRef, EvidenceRole, ExpectedOutcome,
        KnowledgeStage, PlayerOperation, Prediction, PredictionId, Quantity, QuantityUnit, Stance,
    };
    let export =
        |f: &ExperimentRecord| serde_json::json!({"serial": 1, "fertilizer": f}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut f = fertilizer::fertilizer_lab(7).unwrap();
    let run_panel = |s: &mut WorkState,
                     notebook: &mut Notebook,
                     purse: &mut Purse,
                     f: &mut Lab,
                     ops: Vec<Operation>,
                     action: &str| {
        let before = export(&f.record());
        for op in ops {
            f.execute(op).unwrap();
        }
        let after = export(&f.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "fertilizer".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        for _ in 0..25 {
            if s.jobs()[&job].status != JobStatus::Running {
                break;
            }
            day(s, purse);
        }
        assert_eq!(s.jobs()[&job].status, JobStatus::Completed);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };

    // 1. HCl generation and absorption, then acid titration.
    let gen_id = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut f,
        vec![Operation::GenerateHclGas {
            salt: fertilizer::SALT.into(),
            salt_kg: 0.120,
            acid: fertilizer::STRONG_ACID.into(),
            acid_kg: 0.130,
            residue: "fert-salt-cake-1".into(),
            off_gas: "fert-hcl-gas-2".into(),
            settings: HclGeneratorSettings {
                temperature_k: 823.15,
                hold_s: 3600.0,
            },
        }],
        "generate_hcl",
    );
    assert_eq!(
        notebook.record(gen_id).unwrap().metadata.method,
        "塩化水素の発生（550 ℃）"
    );
    let abs_id = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut f,
        vec![Operation::AbsorbHclGas {
            gas: "fert-hcl-gas-2".into(),
            absorbent: fertilizer::WATER.into(),
            absorbent_kg: 0.200,
            recovered_acid: "fert-hydrochloric-acid-3".into(),
            residual_gas: "fert-tail-gas-4".into(),
            settings: HclAbsorptionSettings {
                inlet_temperature_k: 293.15,
                cooling_conductance_w_per_k: 100.0,
                contact_ntu: 5.0,
            },
        }],
        "absorb_hcl",
    );
    assert_eq!(
        notebook.record(abs_id).unwrap().metadata.method,
        "塩酸の吸収"
    );
    let titr_id = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut f,
        vec![Operation::TitrateFertilizerAcid {
            lot: "fert-hydrochloric-acid-3".into(),
            sample_kg: 0.005,
        }],
        "titrate_acid",
    );
    assert_eq!(
        notebook.record(titr_id).unwrap().metadata.method,
        "酸の滴定"
    );

    // 2. Superphosphate mixing and 14-day curing, then gravimetric P2O5 assay.
    let mix_id = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut f,
        vec![Operation::MixSuperphosphate {
            phosphate: fertilizer::FL_PHOSPHATE_ROCK.into(),
            phosphate_kg: 0.250,
            acid: fertilizer::CHAMBER_ACID.into(),
            acid_kg: 0.250,
            product: "fert-superphosphate-5".into(),
        }],
        "mix_superphosphate",
    );
    assert_eq!(
        notebook.record(mix_id).unwrap().metadata.method,
        "過リン酸石灰の混合"
    );

    let assay = |f: &mut Lab, lot: &str, mode: ExtractionMode, idx: u32| -> Vec<Operation> {
        let ext = format!("fert-extract-{idx}");
        let ppt = format!("fert-precipitate-{idx}");
        let ign = format!("fert-ignited-{idx}");
        let mut trial = Lab::replay(&f.record()).unwrap();
        let s1 = trial
            .execute(Operation::ExtractPhosphorus {
                sample: lot.into(),
                sample_kg: 0.010,
                extract: ext.clone(),
                mode,
            })
            .unwrap();
        let sample_kg = s1.measurements[0].value;
        trial
            .execute(Operation::PrecipitatePhosphorus {
                extract: ext.clone(),
                precipitate: ppt.clone(),
                magnesia_mg_mol: 0.05,
                ammonia_nh3_mol: 0.10,
            })
            .unwrap();
        let s3 = trial
            .execute(Operation::IgnitePyrophosphate {
                precipitate: ppt.clone(),
                ignited: ign.clone(),
                temperature_k: 973.15,
            })
            .unwrap();
        let pyro_kg = s3.measurements[0].value;
        vec![
            Operation::ExtractPhosphorus {
                sample: lot.into(),
                sample_kg: 0.010,
                extract: ext,
                mode,
            },
            Operation::PrecipitatePhosphorus {
                extract: format!("fert-extract-{idx}"),
                precipitate: ppt,
                magnesia_mg_mol: 0.05,
                ammonia_nh3_mol: 0.10,
            },
            Operation::IgnitePyrophosphate {
                precipitate: format!("fert-precipitate-{idx}"),
                ignited: ign,
                temperature_k: 973.15,
            },
            Operation::CalculatePhosphorusFraction {
                pyrophosphate_kg: pyro_kg,
                sample_kg,
                as_p2o5: true,
            },
        ]
    };

    let mut cure_and_assay = vec![Operation::CureSuperphosphate {
        lot: "fert-superphosphate-5".into(),
        days: 14.0,
    }];
    let mut trial = Lab::replay(&f.record()).unwrap();
    trial.execute(cure_and_assay[0].clone()).unwrap();
    cure_and_assay.extend(assay(
        &mut trial,
        "fert-superphosphate-5",
        ExtractionMode::Citrate,
        1,
    ));
    let cure_id = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut f,
        cure_and_assay,
        "cure_superphosphate",
    );
    assert_eq!(
        notebook.record(cure_id).unwrap().metadata.method,
        "熟成（14 日）"
    );

    let step_of = |notebook: &Notebook, id| {
        notebook
            .record(id)
            .unwrap()
            .steps
            .iter()
            .position(|st| {
                matches!(
                    st.operation,
                    PlayerOperation::CalculatePhosphorusFraction { .. }
                )
            })
            .unwrap()
    };
    let claim = ClaimId(1);
    notebook
        .add_claim_under(
            claim,
            "superphosphate available P2O5".into(),
            chemifacta_research::RuleVersion::V1,
        )
        .unwrap();
    notebook
        .set_hypothesis(
            claim,
            Some("curing Florida rock superphosphate yields ~17% available P2O5".into()),
        )
        .unwrap();
    let source = |record, step| EvidenceRef {
        record,
        step,
        datum: DatumRef::Measurement(0),
    };
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(1),
                source: source(cure_id, step_of(&notebook, cure_id)),
                stance: Stance::Supports,
                rationale: "リンの重量分析".into(),
                role: EvidenceRole::Observation,
            },
        )
        .unwrap();
    notebook
        .register_prediction(
            claim,
            Prediction {
                id: PredictionId(1),
                statement: "予測する可給態の P₂O₅ 17.0 %".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: 0.17,
                    unit: QuantityUnit::Fraction,
                    standard_uncertainty: 0.0,
                    maximum_error: 0.02,
                }),
            },
        )
        .unwrap();

    let second_ops = assay(&mut f, "fert-superphosphate-5", ExtractionMode::Citrate, 2);
    let assay_id = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut f,
        second_ops,
        "extract_phosphorus",
    );
    assert_eq!(
        notebook.record(assay_id).unwrap().metadata.method,
        "リンの重量分析（citrate）"
    );
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(2),
                source: source(assay_id, step_of(&notebook, assay_id)),
                stance: Stance::Supports,
                rationale: "リンの重量分析".into(),
                role: EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            },
        )
        .unwrap();
    let assessed = notebook.assess_claim(claim).unwrap();
    assert_eq!(assessed.stage, KnowledgeStage::Verified);

    // 3. Ammonium sulfate crystallization.
    let as_id = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut f,
        vec![Operation::CrystallizeAmmoniumSulfate {
            liquor: fertilizer::AMMONIA_LIQUOR.into(),
            liquor_kg: 0.800,
            acid: fertilizer::CHAMBER_ACID.into(),
            acid_kg: 0.095,
            crystals: "fert-ammonium-sulfate-9".into(),
            mother_liquor: "fert-mother-liquor-10".into(),
            settings: AmmoniumSulfateSettings {
                evaporate_water_share: 0.90,
                crystallization_temperature_k: 293.15,
                contact_ntu: 5.0,
            },
        }],
        "crystallize_ammonium_sulfate",
    );
    assert_eq!(
        notebook.record(as_id).unwrap().metadata.method,
        "硫安の晶析"
    );
    s.validate_deep().unwrap();
}

#[test]
fn soap_panel_work_and_saponification_validation() {
    use chemifacta_core::soap::{
        analysis::Method,
        causticize::CausticizeSettings,
        kettle::{SaltSettings, SaponifySettings},
    };
    use chemifacta_lab::soap;
    use chemifacta_research::{
        ClaimId, DatumRef, Evidence, EvidenceId, EvidenceLimitation, EvidenceRef, EvidenceRole,
        ExpectedOutcome, KnowledgeStage, PlayerOperation, Prediction, PredictionId, Quantity,
        QuantityUnit, Stance,
    };
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = soap::soap_lab(11).unwrap();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "soap".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        run_out(s, purse, job);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    // Causticizing record keeps its temperature and time method.
    let caust = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![
            Operation::AddToSoapPot {
                from: soap::SODA_ASH.into(),
                pot: "soap-pot-1".into(),
                mass_kg: 0.01,
            },
            Operation::AddToSoapPot {
                from: soap::SLAKED_LIME.into(),
                pot: "soap-pot-1".into(),
                mass_kg: 0.008,
            },
            Operation::AddToSoapPot {
                from: soap::WATER.into(),
                pot: "soap-pot-1".into(),
                mass_kg: 0.1,
            },
            Operation::CausticizeLye {
                pot: "soap-pot-1".into(),
                lye: "soap-lye-1".into(),
                mud: "soap-mud-1".into(),
                settings: CausticizeSettings {
                    temperature_k: 298.15,
                    stir_s: 1800.0,
                },
            },
        ],
        "causticize",
    );
    assert_eq!(
        notebook.record(caust).unwrap().metadata.method,
        "苛性化（25 ℃、30 分）"
    );
    // Partial saponification leaves measurable acyl chains in the soap.
    let sap = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![
            Operation::AddToSoapPot {
                from: soap::TALLOW.into(),
                pot: "soap-kettle-1".into(),
                mass_kg: 0.05,
            },
            Operation::AddToSoapPot {
                from: "soap-lye-1".into(),
                pot: "soap-kettle-1".into(),
                mass_kg: 0.05,
            },
            Operation::SaponifyKettle {
                kettle: "soap-kettle-1".into(),
                settings: SaponifySettings {
                    temperature_k: 363.15,
                    hold_s: 3600.0,
                },
            },
            Operation::SaltOutSoap {
                kettle: "soap-kettle-1".into(),
                salt: soap::SALT.into(),
                salt_kg: 0.03,
                settings: SaltSettings { rest_s: 86_400.0 },
            },
            Operation::TakeOutSoap {
                kettle: "soap-kettle-1".into(),
                soap: "soap-soap-1".into(),
                spent_lye: "soap-spent-1".into(),
            },
            Operation::TitrateLot {
                lot: "soap-soap-1".into(),
                sample_kg: 0.002,
                method: Method::Saponification,
            },
        ],
        "saponify",
    );
    assert_eq!(
        notebook.record(sap).unwrap().metadata.method,
        "けん化（90 ℃、60 分）"
    );
    let sv_step_of = |notebook: &Notebook, id| {
        notebook
            .record(id)
            .unwrap()
            .steps
            .iter()
            .enumerate()
            .find_map(|(i, st)| {
                matches!(st.operation, PlayerOperation::TitrateLot { .. }).then(|| {
                    let m_idx = st
                        .report
                        .measurements
                        .iter()
                        .position(|m| m.instrument == soap::SAPONIFICATION_VALUE)
                        .unwrap();
                    (i, m_idx, st.report.measurements[m_idx].value)
                })
            })
            .unwrap()
    };
    let (sap_step, sap_m, predicted_sv) = sv_step_of(&notebook, sap);
    let claim = ClaimId(1);
    notebook
        .add_claim_under(
            claim,
            "tallow partial boil SV".into(),
            chemifacta_research::RuleVersion::V1,
        )
        .unwrap();
    notebook
        .set_hypothesis(
            claim,
            Some("partial saponification leaves measurable fat".into()),
        )
        .unwrap();
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(1),
                source: EvidenceRef {
                    record: sap,
                    step: sap_step,
                    datum: DatumRef::Measurement(sap_m),
                },
                stance: Stance::Supports,
                rationale: "けん化価の滴定".into(),
                role: EvidenceRole::Observation,
            },
        )
        .unwrap();
    notebook
        .register_prediction(
            claim,
            Prediction {
                id: PredictionId(1),
                statement: format!("予測するけん化価 {predicted_sv:.1} mg KOH/g"),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: predicted_sv,
                    unit: QuantityUnit::MilligramKohPerGram,
                    standard_uncertainty: 0.0,
                    maximum_error: 5.0,
                }),
            },
        )
        .unwrap();
    // Second independent titration on the soap sample uses a different method.
    let second = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::TitrateLot {
            lot: "soap-soap-1".into(),
            sample_kg: 0.002,
            method: Method::Saponification,
        }],
        "titrate",
    );
    assert_eq!(
        notebook.record(second).unwrap().metadata.method,
        "滴定（saponification）"
    );
    let (sec_step, sec_m, _) = sv_step_of(&notebook, second);
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(2),
                source: EvidenceRef {
                    record: second,
                    step: sec_step,
                    datum: DatumRef::Measurement(sec_m),
                },
                stance: Stance::Supports,
                rationale: "けん化価の滴定".into(),
                role: EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            },
        )
        .unwrap();
    let assessed = notebook.assess_claim(claim).unwrap();
    let validation = assessed
        .explanations
        .iter()
        .find(|e| e.evidence == EvidenceId(2))
        .unwrap();
    assert!(validation.limitations.is_empty(), "{validation:?}");
    assert_eq!(assessed.stage, KnowledgeStage::Verified);
    // An acid-value reading cannot validate a saponification-value baseline
    // even though both carry MilligramKohPerGram.
    let av = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::TitrateLot {
            lot: soap::TALLOW.into(),
            sample_kg: 0.005,
            method: Method::Acid,
        }],
        "titrate",
    );
    let av_step = notebook
        .record(av)
        .unwrap()
        .steps
        .iter()
        .enumerate()
        .find_map(|(i, st)| {
            st.report
                .measurements
                .iter()
                .position(|m| m.instrument == soap::ACID_VALUE)
                .map(|m_idx| (i, m_idx))
        })
        .unwrap();
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(3),
                source: EvidenceRef {
                    record: av,
                    step: av_step.0,
                    datum: DatumRef::Measurement(av_step.1),
                },
                stance: Stance::Supports,
                rationale: "けん化価の滴定".into(),
                role: EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            },
        )
        .unwrap();
    let assessed_mismatch = notebook.assess_claim(claim).unwrap();
    let av_lim = assessed_mismatch
        .explanations
        .iter()
        .find(|e| e.evidence == EvidenceId(3))
        .unwrap();
    assert!(
        av_lim
            .limitations
            .contains(&EvidenceLimitation::ObservableMismatch),
        "{av_lim:?}"
    );
    s.validate_deep().unwrap();
}

#[test]
fn elec_panel_work_names_its_records_and_validates_emf_prediction() {
    use chemifacta_core::electro::cell::{BatteryLoadMode, ElectrolysisDriveMode, ThermalMode};
    use chemifacta_lab::electro::{self, ElectrodeSide};
    use chemifacta_research::{
        ClaimId, DatumRef, Evidence, EvidenceId, EvidenceRef, EvidenceRole, ExpectedOutcome,
        KnowledgeStage, PlayerOperation, Prediction, PredictionId, Quantity, QuantityUnit, Stance,
    };
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = electro::panel_lab(7).unwrap();
    let run_panel = |s: &mut WorkState,
                     notebook: &mut Notebook,
                     purse: &mut Purse,
                     l: &mut Lab,
                     ops: Vec<Operation>,
                     action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "elec".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        for _ in 0..25 {
            if s.jobs()[&job].status != JobStatus::Running {
                break;
            }
            day(s, purse);
        }
        assert_eq!(s.jobs()[&job].status, JobStatus::Completed);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let d = &chemifacta_core::electro::params::params()
        .unwrap()
        .cell_defaults;
    let daniell = |id: &str| Operation::AssembleDaniellCell {
        id: id.into(),
        zinc_stock: electro::ZINC_PLATE.into(),
        zinc_kg: 0.04,
        copper_stock: electro::COPPER_PLATE.into(),
        copper_kg: 0.04,
        anolyte_stock: electro::ZNSO4_1M.into(),
        anolyte_kg: 0.2,
        catholyte_stock: electro::CUSO4_1M.into(),
        catholyte_kg: 0.2,
        area_m2: d.daniell_area_m2,
        gap_m: d.daniell_gap_m,
        diaphragm_ohm: d.daniell_diaphragm_ohm,
        thermal_mode: ThermalMode::Isothermal,
    };
    let ocv = |id: &str| Operation::MeasureOpenCircuitVoltage {
        strings: vec![vec![id.into()]],
        wiring_ohm: 0.0,
    };
    let method = |notebook: &Notebook, id| notebook.record(id).unwrap().metadata.method.clone();
    let volt_of = |notebook: &Notebook, id| {
        let record = notebook.record(id).unwrap();
        record
            .steps
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, st)| {
                matches!(
                    st.operation,
                    PlayerOperation::MeasureOpenCircuitVoltage { .. }
                )
                .then_some((i, st.report.measurements[0].value))
            })
            .unwrap()
    };

    // 1. Assemble and read the EMF with the uncalibrated voltmeter.
    let first = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![daniell("elec-daniell-1"), ocv("elec-daniell-1")],
        "measure_voltage",
    );
    assert_eq!(method(&notebook, first), "起電力の測定");
    assert!(volt_of(&notebook, first).1 > 1.15);
    // 2. Calibrating alone keeps the work's name.
    let calibrated = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::Calibrate {
            instrument: electro::VOLTMETER.into(),
            systematic_bias: 0.0,
        }],
        "calibrate",
    );
    assert_eq!(method(&notebook, calibrated), "elec：calibrate");
    // 3. A discharge, then the EMF: the baseline observation.
    let discharge = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![
            Operation::DischargeDaniellBattery {
                strings: vec![vec!["elec-daniell-1".into()]],
                wiring_ohm: 0.0,
                load_mode: BatteryLoadMode::ExternalResistor {
                    resistance_ohm: 10.0,
                },
                duration_s: 300.0,
            },
            ocv("elec-daniell-1"),
        ],
        "discharge",
    );
    assert_eq!(method(&notebook, discharge), "電池の放電");
    let claim = ClaimId(1);
    notebook
        .add_claim(claim, "Daniell cell EMF".into())
        .unwrap();
    notebook
        .set_hypothesis(claim, Some("a zinc-copper cell gives about 1.1 V".into()))
        .unwrap();
    let source = |record, step| EvidenceRef {
        record,
        step,
        datum: DatumRef::Measurement(0),
    };
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(1),
                source: source(discharge, volt_of(&notebook, discharge).0),
                stance: Stance::Supports,
                rationale: "起電力の測定".into(),
                role: EvidenceRole::Observation,
            },
        )
        .unwrap();
    notebook
        .register_prediction(
            claim,
            Prediction {
                id: PredictionId(1),
                statement: "予測する起電力 1.10 V".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: 1.10,
                    unit: QuantityUnit::Volt,
                    standard_uncertainty: 0.0,
                    maximum_error: 0.02,
                }),
            },
        )
        .unwrap();
    // 4. A new cell, calibrated EMF: the prediction is verified.
    let second = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![daniell("elec-daniell-2"), ocv("elec-daniell-2")],
        "measure_voltage",
    );
    assert!((volt_of(&notebook, second).1 - 1.10).abs() < 0.02);
    notebook
        .link_evidence(
            claim,
            Evidence {
                id: EvidenceId(2),
                source: source(second, volt_of(&notebook, second).0),
                stance: Stance::Supports,
                rationale: "起電力の測定".into(),
                role: EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            },
        )
        .unwrap();
    let assessed = notebook.assess_claim(claim).unwrap();
    let validation = assessed
        .explanations
        .iter()
        .find(|e| e.evidence == EvidenceId(2))
        .unwrap();
    assert!(validation.limitations.is_empty(), "{validation:?}");
    assert_eq!(assessed.stage, KnowledgeStage::Verified);

    // 5. Electrolysis by the battery and by the power supply, weighing and gas.
    let water = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![
            daniell("elec-daniell-3"),
            Operation::AssembleElectrolysisCell {
                id: "elec-cell-4".into(),
                anode_stock: electro::PLATINUM_STRIP.into(),
                anode_kg: 0.015,
                cathode_stock: electro::PLATINUM_STRIP.into(),
                cathode_kg: 0.015,
                bath_stock: electro::H2SO4_1M.into(),
                bath_kg: 0.2,
                area_m2: d.electrolysis_area_m2,
                gap_m: d.electrolysis_gap_m,
                stirred: false,
                thermal_mode: ThermalMode::Isothermal,
            },
            Operation::ElectrolyzeWithBattery {
                cell: "elec-cell-4".into(),
                strings: vec![vec![
                    "elec-daniell-3".into(),
                    "elec-daniell-2".into(),
                    "elec-daniell-1".into(),
                ]],
                wiring_ohm: 0.0,
                duration_s: 600.0,
                h2_collector: Some("elec-cathode_gas-5".into()),
                o2_collector: Some("elec-anode_gas-5".into()),
            },
        ],
        "electrolyze_battery",
    );
    assert_eq!(method(&notebook, water), "電気分解（battery）");
    let gas = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::MeasureElectroGasVolume {
            gas_lot: "elec-cathode_gas-5".into(),
            wet_over_water: true,
        }],
        "measure_gas",
    );
    assert_eq!(method(&notebook, gas), "気体の体積の測定");
    let supply = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::ElectrolyzeWithPowerSupply {
            cell: "elec-cell-4".into(),
            drive: ElectrolysisDriveMode::ConstantCurrent { current_a: 0.05 },
            duration_s: 300.0,
            h2_collector: Some("elec-cathode_gas-6".into()),
            o2_collector: Some("elec-anode_gas-6".into()),
        }],
        "electrolyze_supply",
    );
    assert_eq!(method(&notebook, supply), "電気分解（supply）");
    let weigh = run_panel(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::WeighElectroElectrode {
            cell: "elec-cell-4".into(),
            side: ElectrodeSide::Cathode,
        }],
        "weigh_electrodes",
    );
    assert_eq!(method(&notebook, weigh), "電極の秤量");
    s.validate_deep().unwrap();
}

#[test]
fn organic_panel_work_names_records_charges_fuel_and_verifies_stages() {
    use chemifacta_core::organic_still::{
        binary::{BinaryStillSettings, RefluxSettings, StillKind},
        tar::TarStillSettings,
    };
    use chemifacta_lab::organic;
    use chemifacta_research::{
        ClaimId, DatumRef, Evidence, EvidenceId, EvidenceLimitation, EvidenceRef, EvidenceRole,
        ExpectedOutcome, KnowledgeStage, PlayerOperation, Prediction, PredictionId, Quantity,
        QuantityUnit, Stance,
    };
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = organic::organic_lab(5).unwrap();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "organic".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        run_out(s, purse, job);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let method_of = |notebook: &Notebook, id| notebook.record(id).unwrap().metadata.method.clone();

    // A tar run: its method names the still, and the burner's heat is bought
    // as fuel.
    let bought = purse.bought.len();
    let tar = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::DistillCoalTar {
            source: organic::TAR.into(),
            charge_kg: 1.5,
            receivers: vec!["a".into(), "b".into()],
            residue: "c".into(),
            settings: TarStillSettings {
                still: StillKind::FractionatingColumn,
                cut_temperatures_k: vec![443.15, 503.15],
                pressure_pa: 101_325.0,
            },
        }],
        "organic_distill",
    );
    assert_eq!(method_of(&notebook, tar), "タールの分留（column）");
    assert!(matches!(
        notebook.record(tar).unwrap().steps[0].operation,
        PlayerOperation::DistillCoalTar { .. }
    ));
    let fuel: f64 = purse.bought[bought..]
        .iter()
        .filter_map(|(_, items, _)| items.get("raw:fuel").copied())
        .sum();
    assert!(fuel > 0.02, "{fuel}");

    let wash = |l: &mut Lab, to: &str| {
        for (from, kg) in [(organic::ETHANOL, 0.05), (organic::WATER, 0.95)] {
            l.execute(Operation::PourOrganic {
                from: from.into(),
                to: to.into(),
                mass_kg: kg,
            })
            .unwrap();
        }
    };
    // One calibration: the pot's gravity, the total reflux, the sample's
    // gravity and the stages from the two readings; `distill` also distils
    // the pot in the same work.
    let calibration = |s: &mut WorkState,
                       notebook: &mut Notebook,
                       purse: &mut Purse,
                       l: &mut Lab,
                       flask: &str,
                       distill: bool| {
        wash(l, flask);
        let sample = format!("{flask}-head");
        let mut trial = Lab::replay(&l.record()).unwrap();
        let mut readings = Vec::new();
        let measure = |lab: &mut Lab, lot: &str| {
            lab.execute(Operation::MeasureSpiritStrength { lot: lot.into() })
                .unwrap()
                .measurements
                .iter()
                .find(|m| m.instrument == organic::STRENGTH)
                .unwrap()
                .value
        };
        let reflux = Operation::SampleAtTotalReflux {
            charge: flask.into(),
            sample: sample.clone(),
            settings: RefluxSettings {
                still: StillKind::FractionatingColumn,
                sample_kg: 0.01,
                reflux_s: 1800.0,
                pressure_pa: 101_325.0,
            },
        };
        readings.push(measure(&mut trial, flask));
        trial.execute(reflux.clone()).unwrap();
        readings.push(measure(&mut trial, &sample));
        let mut ops = vec![
            Operation::MeasureSpiritStrength { lot: flask.into() },
            reflux,
            Operation::MeasureSpiritStrength { lot: sample },
            Operation::CalculateStillStages {
                pot_fraction: readings[0],
                distillate_fraction: readings[1],
            },
        ];
        if distill {
            ops.push(Operation::DistillSpirit {
                charge: flask.into(),
                receivers: vec![format!("{flask}-cut")],
                residue: format!("{flask}-rest"),
                settings: BinaryStillSettings {
                    still: StillKind::FractionatingColumn,
                    cut_temperatures_k: vec![368.15],
                    pressure_pa: 101_325.0,
                },
            });
        }
        work(s, notebook, purse, l, ops, "organic_stages")
    };
    // A calibration in the same work as a distillation is recorded under the
    // distillation's method.
    let first = calibration(&mut s, &mut notebook, &mut purse, &mut l, "f1", true);
    assert_eq!(method_of(&notebook, first), "アルコールの分留");
    let stages_of = |notebook: &Notebook, id| {
        notebook
            .record(id)
            .unwrap()
            .steps
            .iter()
            .enumerate()
            .find_map(|(i, st)| {
                st.report
                    .measurements
                    .iter()
                    .position(|m| m.instrument == organic::STAGES)
                    .map(|m| (i, m, st.report.measurements[m].value))
            })
            .unwrap()
    };
    let (step, datum, n) = stages_of(&notebook, first);
    assert!((n - 3.0).abs() < 0.5, "{n}");
    let claim = ClaimId(1);
    notebook
        .add_claim_under(
            claim,
            "column stages".into(),
            chemifacta_research::RuleVersion::V1,
        )
        .unwrap();
    notebook
        .set_hypothesis(claim, Some("the column makes about three stages".into()))
        .unwrap();
    let evidence = |id, record, step, datum, role| Evidence {
        id: EvidenceId(id),
        source: EvidenceRef {
            record,
            step,
            datum: DatumRef::Measurement(datum),
        },
        stance: Stance::Supports,
        rationale: "塔の段数の測定".into(),
        role,
    };
    notebook
        .link_evidence(
            claim,
            evidence(1, first, step, datum, EvidenceRole::Observation),
        )
        .unwrap();
    notebook
        .register_prediction(
            claim,
            Prediction {
                id: PredictionId(1),
                statement: "予測する理論段 3.0 段".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: 3.0,
                    unit: QuantityUnit::TheoreticalStages,
                    standard_uncertainty: 0.0,
                    maximum_error: 0.5,
                }),
            },
        )
        .unwrap();
    let second = calibration(&mut s, &mut notebook, &mut purse, &mut l, "f2", false);
    assert_eq!(method_of(&notebook, second), "塔の段数の測定");
    let (step, datum, _) = stages_of(&notebook, second);
    let validation = EvidenceRole::Validation {
        prediction: PredictionId(1),
        baseline: EvidenceId(1),
        control: None,
    };
    notebook
        .link_evidence(claim, evidence(2, second, step, datum, validation.clone()))
        .unwrap();
    let assessed = notebook.assess_claim(claim).unwrap();
    assert_eq!(assessed.stage, KnowledgeStage::Verified, "{assessed:?}");
    // The research rule (as on the other benches): a validation by the same
    // method as its baseline needs a control.
    let third = calibration(&mut s, &mut notebook, &mut purse, &mut l, "f3", false);
    let (step, datum, _) = stages_of(&notebook, third);
    let same = ClaimId(2);
    notebook
        .add_claim_under(
            same,
            "same method".into(),
            chemifacta_research::RuleVersion::V1,
        )
        .unwrap();
    notebook
        .set_hypothesis(same, Some("the same method again".into()))
        .unwrap();
    let (s_step, s_datum, _) = stages_of(&notebook, second);
    notebook
        .link_evidence(
            same,
            evidence(11, second, s_step, s_datum, EvidenceRole::Observation),
        )
        .unwrap();
    notebook
        .register_prediction(
            same,
            Prediction {
                id: PredictionId(1),
                statement: "予測する理論段 3.0 段".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: 3.0,
                    unit: QuantityUnit::TheoreticalStages,
                    standard_uncertainty: 0.0,
                    maximum_error: 0.5,
                }),
            },
        )
        .unwrap();
    notebook
        .link_evidence(
            same,
            evidence(
                12,
                third,
                step,
                datum,
                EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(11),
                    control: None,
                },
            ),
        )
        .unwrap();
    let blocked = notebook.assess_claim(same).unwrap();
    assert!(
        blocked.explanations.iter().any(|e| e
            .limitations
            .contains(&EvidenceLimitation::SameMethodWithoutValidControl)),
        "{blocked:?}"
    );
    // A gravity reading is not a stage measurement.
    let gravity = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::MeasureSpiritStrength { lot: "f2".into() }],
        "organic_strength",
    );
    assert_eq!(method_of(&notebook, gravity), "比重の測定");
    notebook
        .link_evidence(claim, evidence(3, gravity, 0, 0, validation))
        .unwrap();
    let lim = notebook.assess_claim(claim).unwrap();
    assert!(
        lim.explanations
            .iter()
            .find(|e| e.evidence == EvidenceId(3))
            .unwrap()
            .limitations
            .contains(&EvidenceLimitation::ObservableMismatch),
        "{lim:?}"
    );
    s.validate_deep().unwrap();
}

#[test]
fn salt_panel_work_names_records_and_verifies_the_current_efficiency() {
    use chemifacta_lab::chlor_alkali::{self, CURRENT_EFFICIENCY, GAS_CHLORINE_SHARE};
    use chemifacta_research::{
        ClaimId, DatumRef, Evidence, EvidenceId, EvidenceLimitation, EvidenceRef, EvidenceRole,
        ExpectedOutcome, KnowledgeStage, PlayerOperation, Prediction, PredictionId, Quantity,
        QuantityUnit, RecordId, Stance,
    };
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = chlor_alkali::chlor_alkali_lab(5).unwrap();
    let elements = chemifacta_core::element::ElementTable::builtin().unwrap();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "chlor-alkali".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        run_out(s, purse, job);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let method_of = |notebook: &Notebook, id| notebook.record(id).unwrap().metadata.method.clone();
    let mass = |l: &Lab, id: &str| l.state().lots[id].mass_kg(&elements).unwrap();
    // Catholyte and anolyte brines for two cells.
    let mut brines = Vec::new();
    for n in 1..=2 {
        for (name, water, salt) in [("cat", 0.55, 0.1045), ("an", 0.4, 0.2)] {
            brines.push(Operation::PrepareSaltBrine {
                solvent: chlor_alkali::WATER.into(),
                solvent_kg: water,
                salt: chlor_alkali::SALT.into(),
                salt_kg: salt,
                into: format!("{name}-{n}"),
            });
        }
    }
    let made = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        brines,
        "salt_brine",
    );
    assert_eq!(method_of(&notebook, made), "chlor-alkali：salt_brine");
    let assemble = |l: &Lab, n: u32, anode: &str, cathode: &str| Operation::AssembleDiaphragmCell {
        cell: "salt-cell".into(),
        anode: anode.into(),
        anode_kg: mass(l, anode),
        cathode: cathode.into(),
        cathode_kg: mass(l, cathode),
        catholyte: format!("cat-{n}"),
        catholyte_kg: mass(l, &format!("cat-{n}")),
        anolyte: format!("an-{n}"),
        anolyte_kg: mass(l, &format!("an-{n}")),
        box_salt: chlor_alkali::SALT.into(),
        box_salt_kg: 0.3,
    };
    let run = |n: u32| Operation::RunDiaphragmCell {
        cell: "salt-cell".into(),
        current_a: 1.5,
        duration_s: 20.0 * 3600.0,
        temperature_k: 358.15,
        anode_gas: format!("anode-gas-{n}"),
        cathode_gas: None,
    };
    let apart = |n: u32| Operation::DisassembleElectroCell {
        cell: "salt-cell".into(),
        anode_out: format!("anode-{n}"),
        cathode_out: format!("cathode-{n}"),
        anolyte_out: format!("anolyte-{n}"),
        catholyte_out: Some(format!("catholyte-{n}")),
    };
    let titrate = |n: u32| Operation::TitrateCatholyte {
        lot: format!("catholyte-{n}"),
        sample_kg: 0.010,
    };
    // The first cell: the run in one work, the titration in the next.
    let ops = vec![
        assemble(
            &l,
            1,
            chlor_alkali::CARBON_ANODE,
            chlor_alkali::IRON_CATHODE,
        ),
        run(1),
    ];
    let first_run = work(&mut s, &mut notebook, &mut purse, &mut l, ops, "salt_run");
    assert_eq!(
        method_of(&notebook, first_run),
        "食塩の電気分解（carbonの陽極）"
    );
    let first = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![apart(1), titrate(1)],
        "salt_titrate",
    );
    assert_eq!(method_of(&notebook, first), "陰極の側の液の滴定");
    assert!(matches!(
        notebook.record(first).unwrap().steps[1].operation,
        PlayerOperation::TitrateCatholyte { .. }
    ));
    let datum = |notebook: &Notebook, id: RecordId, instrument: &str| {
        notebook
            .record(id)
            .unwrap()
            .steps
            .iter()
            .enumerate()
            .find_map(|(i, st)| {
                st.report
                    .measurements
                    .iter()
                    .position(|m| m.instrument == instrument)
                    .map(|m| (i, m, st.report.measurements[m].value))
            })
            .unwrap_or_else(|| panic!("no {instrument} in {id:?}"))
    };
    let (step, at, efficiency) = datum(&notebook, first, CURRENT_EFFICIENCY);
    assert!((0.5..0.9).contains(&efficiency), "{efficiency}");
    let claim = ClaimId(1);
    notebook
        .add_claim_under(
            claim,
            "salt cell".into(),
            chemifacta_research::RuleVersion::V1,
        )
        .unwrap();
    notebook
        .set_hypothesis(claim, Some("a day at 1.5 A gives about this".into()))
        .unwrap();
    let evidence = |id, record, step, at, role| Evidence {
        id: EvidenceId(id),
        source: EvidenceRef {
            record,
            step,
            datum: DatumRef::Measurement(at),
        },
        stance: Stance::Supports,
        rationale: "陰極の側の液の滴定".into(),
        role,
    };
    notebook
        .link_evidence(
            claim,
            evidence(1, first, step, at, EvidenceRole::Observation),
        )
        .unwrap();
    notebook
        .register_prediction(
            claim,
            Prediction {
                id: PredictionId(1),
                statement: "予測する電流効率 70.0 %".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: efficiency,
                    unit: QuantityUnit::Fraction,
                    standard_uncertainty: 0.0,
                    maximum_error: 0.05,
                }),
            },
        )
        .unwrap();
    // The second cell, run and titrated in one work: another method.
    let ops = vec![
        assemble(&l, 2, "anode-1", "cathode-1"),
        run(2),
        Operation::AnalyseCellGas {
            gas_lot: "anode-gas-2".into(),
        },
        apart(2),
        titrate(2),
    ];
    let second = work(&mut s, &mut notebook, &mut purse, &mut l, ops, "salt_run");
    assert_eq!(
        method_of(&notebook, second),
        "食塩の電気分解（carbonの陽極）"
    );
    let (step, at, _) = datum(&notebook, second, CURRENT_EFFICIENCY);
    let validation = EvidenceRole::Validation {
        prediction: PredictionId(1),
        baseline: EvidenceId(1),
        control: None,
    };
    notebook
        .link_evidence(claim, evidence(2, second, step, at, validation.clone()))
        .unwrap();
    let assessed = notebook.assess_claim(claim).unwrap();
    assert_eq!(assessed.stage, KnowledgeStage::Verified, "{assessed:?}");
    // The chlorine share of the anode gas is another observable.
    let (step, at, _) = datum(&notebook, second, GAS_CHLORINE_SHARE);
    notebook
        .link_evidence(claim, evidence(3, second, step, at, validation))
        .unwrap();
    let limited = notebook.assess_claim(claim).unwrap();
    assert!(
        limited
            .explanations
            .iter()
            .find(|e| e.evidence == EvidenceId(3))
            .unwrap()
            .limitations
            .contains(&EvidenceLimitation::ObservableMismatch),
        "{limited:?}"
    );
    // The analyses and the bleaching powder name their own records.
    let gas = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::AnalyseCellGas {
            gas_lot: "anode-gas-1".into(),
        }],
        "salt_gas",
    );
    assert_eq!(method_of(&notebook, gas), "ガスの分析");
    let bleach = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::AbsorbChlorine {
            lime: chlor_alkali::SLAKED_LIME.into(),
            lime_kg: 0.05,
            gas: "anode-gas-1".into(),
            temperature_k: 308.15,
            exposure_s: 6.0 * 3600.0,
            into: "powder".into(),
            off_gas: "off-gas".into(),
        }],
        "salt_absorb",
    );
    assert_eq!(method_of(&notebook, bleach), "さらし粉づくり");
    let assay = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![Operation::AssayAvailableChlorine {
            lot: "powder".into(),
            sample_kg: 0.005,
        }],
        "salt_assay",
    );
    assert_eq!(method_of(&notebook, assay), "有効塩素の測定");
    s.validate_deep().unwrap();
}

#[test]
fn dyeing_panel_work_names_records_from_the_dyed_cloth() {
    use chemifacta_core::dyeing::{Dyestuff, Fibre, Mordant};
    use chemifacta_lab::dyeing;
    use chemifacta_research::PlayerOperation;
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = dyeing::dyeing_lab(5).unwrap();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "dyeing".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        run_out(s, purse, job);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let method_of = |notebook: &Notebook, id| notebook.record(id).unwrap().metadata.method.clone();
    let cut = |to: &str| Operation::CutCloth {
        fibre: Fibre::Wool,
        to: to.into(),
        mass_kg: 0.005,
    };
    let mordant = |cloth: &str, m: Mordant| Operation::MordantCloth {
        cloth: cloth.into(),
        mordant: m,
        mordant_owf: 0.07,
        tartar_owf: 0.06,
        spent: format!("{cloth}-mordant"),
    };
    let dye = |cloth: &str| Operation::DyeCloth {
        cloth: cloth.into(),
        dyestuff: Dyestuff::Madder,
        dye_owf: 0.7,
        lime_share: 0.0,
        low_temperature: false,
        spent: format!("{cloth}-bath"),
    };
    let wash = |cloth: &str, piece: &str| Operation::TestWashingFastness {
        cloth: cloth.into(),
        piece: piece.into(),
        piece_kg: 0.001,
    };

    // Cutting alone is named by the work.
    let cutting = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![cut("a"), cut("b"), cut("c")],
        "dyeing_cut",
    );
    assert_eq!(method_of(&notebook, cutting), "dyeing：dyeing_cut");

    // A dyeing is named by the cloth, its mordant and the dyestuff, also with
    // a test in the same work; the operations reach the notebook as done.
    let dyed = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![mordant("a", Mordant::Alum), dye("a"), wash("a", "a-wash")],
        "dyeing_dye",
    );
    assert_eq!(method_of(&notebook, dyed), "染色（wool・alum・madder）");
    let steps = &notebook.record(dyed).unwrap().steps;
    assert!(matches!(
        steps[0].operation,
        PlayerOperation::MordantCloth { .. }
    ));
    assert!(matches!(
        steps[1].operation,
        PlayerOperation::DyeCloth { .. }
    ));
    assert!(matches!(
        steps[2].operation,
        PlayerOperation::TestWashingFastness { .. }
    ));

    // Two unlike dyeings in one work are not one method.
    let unlike = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![dye("b"), mordant("c", Mordant::Iron), dye("c")],
        "dyeing_dye",
    );
    assert_eq!(method_of(&notebook, unlike), "dyeing：dyeing_dye");

    // Tests alone are named by their kinds, in the order done.
    let tests = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![
            wash("a", "a-wash-2"),
            Operation::TestRubbingFastness {
                cloth: "a".into(),
                piece: "a-rub".into(),
                piece_kg: 0.001,
            },
            wash("a", "a-wash-3"),
        ],
        "dyeing_test",
    );
    assert_eq!(
        method_of(&notebook, tests),
        "堅牢度の試験（washing・rubbing）"
    );
    s.validate_deep().unwrap();
}

/// HP1c: the high-pressure bench's work through the research queue: each
/// record names its method (a synthesis by its cylinder's pressure and bed
/// temperature) and keeps its operations for the player.
#[test]
fn high_pressure_panel_work_names_records() {
    use chemifacta_core::high_pressure::{ATM_PA, compression::Drive, purification::DryingAgent};
    use chemifacta_lab::high_pressure::{self, AIR, CAUSTIC_SODA, ELECTROLYTIC_HYDROGEN};
    use chemifacta_research::PlayerOperation;
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = high_pressure::high_pressure_lab(4).unwrap();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "high-pressure".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        run_out(s, purse, job);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let method_of = |notebook: &Notebook, id| notebook.record(id).unwrap().metadata.method.clone();
    let all = |l: &Lab, id: &str| l.state().pressure_gases[id].amounts.total();
    let burn = vec![Operation::HpBurnHydrogen {
        hydrogen: ELECTROLYTIC_HYDROGEN.into(),
        hydrogen_mol: 34.4,
        air: AIR.into(),
        air_mol: 12.0,
        cooling_temperature_k: 288.15,
        into: "burnt".into(),
        water_into: "water".into(),
    }];
    let made = work(&mut s, &mut notebook, &mut purse, &mut l, burn, "hp_burn");
    assert_eq!(method_of(&notebook, made), "high-pressure：hp_burn");
    let dry = vec![Operation::HpDryGas {
        gas: "burnt".into(),
        gas_mol: all(&l, "burnt"),
        agent: DryingAgent::CausticSoda,
        stock: CAUSTIC_SODA.into(),
        agent_kg: 0.2,
        into: "dried".into(),
        spent_into: "spent".into(),
    }];
    work(&mut s, &mut notebook, &mut purse, &mut l, dry, "hp_dry");
    let moisture = vec![Operation::HpMeasureGasWater {
        gas: "dried".into(),
        sample_m3: 0.002,
    }];
    let water = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        moisture,
        "hp_water",
    );
    assert_eq!(method_of(&notebook, water), "水分の測定");
    let hempel = vec![Operation::HpAnalyseGas {
        gas: "dried".into(),
    }];
    let analysed = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        hempel,
        "hp_analyse",
    );
    assert_eq!(method_of(&notebook, analysed), "ガスの分析");
    let compress = vec![Operation::HpCompressGas {
        gas: "dried".into(),
        gas_mol: all(&l, "dried"),
        outlet_pressure_pa: 100.0 * ATM_PA,
        stages: 5,
        cooling_temperature_k: 293.15,
        drive: Drive::Electric,
        into: "pressed".into(),
        water_into: "drain".into(),
    }];
    work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        compress,
        "hp_compress",
    );
    let tube = |n: u32, bed_k: f64| Operation::HpRunSynthesisTube {
        gas: "pressed".into(),
        catalyst: high_pressure::FUSED_CATALYST.into(),
        catalyst_kg: 0.01,
        bed_temperature_k: bed_k,
        space_velocity_per_h: 5_000.0,
        duration_s: 3600.0,
        condenser_temperature_k: 253.15,
        liquid_into: format!("liquid-{n}"),
        off_gas_into: format!("off-{n}"),
    };
    let titrate = |n: u32| Operation::HpTitrateAmmonia {
        gas: format!("off-{n}"),
        sample_m3: 0.002,
        acid_m3: 1.0e-5,
    };
    let run = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![tube(1, 723.15), titrate(1)],
        "hp_synthesis",
    );
    assert_eq!(
        method_of(&notebook, run),
        "アンモニアの合成（100 atm・450 ℃）"
    );
    let steps = &notebook.record(run).unwrap().steps;
    assert!(matches!(
        steps[0].operation,
        PlayerOperation::HpRunSynthesisTube { .. }
    ));
    assert!(matches!(
        steps[1].operation,
        PlayerOperation::HpTitrateAmmonia { .. }
    ));
    // Runs at different temperatures are not one method.
    let unlike = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![tube(2, 723.15), tube(3, 773.15)],
        "hp_synthesis",
    );
    assert_eq!(method_of(&notebook, unlike), "high-pressure：hp_synthesis");
    let alone = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![titrate(2)],
        "hp_titrate",
    );
    assert_eq!(method_of(&notebook, alone), "アンモニアの滴定");
}

/// HP1f-1.2: the coal gas bench's work through the research queue: each
/// record names its method and keeps its operations for the player.
#[test]
fn coal_gas_panel_work_names_records() {
    use chemifacta_core::high_pressure::{ATM_PA, coal_gas::Generator, compression::Drive};
    use chemifacta_lab::coal_gas::{COKE, COPPER_LIQUOR, coal_gas_lab};
    use chemifacta_lab::high_pressure::WATER;
    use chemifacta_research::PlayerOperation;
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = coal_gas_lab(4).unwrap();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "coal-gas".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        run_out(s, purse, job);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let method_of = |notebook: &Notebook, id| notebook.record(id).unwrap().metadata.method.clone();
    let all = |l: &Lab, id: &str| l.state().pressure_gases[id].amounts.total();
    let generate = vec![Operation::CoalRunGenerator {
        generator: Generator::WaterGas,
        coke: COKE.into(),
        coke_kg: 0.5,
        water: WATER.into(),
        into: "water-gas".into(),
        water_into: "gen-drain".into(),
        ash_into: "ash".into(),
    }];
    let made = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        generate,
        "coal_generate",
    );
    assert_eq!(method_of(&notebook, made), "ガスの発生（water_gas）");
    let shift = vec![Operation::CoalShiftGas {
        gas: "water-gas".into(),
        gas_mol: all(&l, "water-gas"),
        water: WATER.into(),
        steam_per_dry_gas: 3.0,
        inlet_temperature_k: 723.15,
        into: "shifted".into(),
        water_into: "shift-drain".into(),
    }];
    let shifted = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        shift,
        "coal_shift",
    );
    assert_eq!(method_of(&notebook, shifted), "CO の転化");
    let g = l.state().pressure_gases["shifted"].amounts;
    let scrub = vec![Operation::CoalScrubGas {
        gas: "shifted".into(),
        gas_mol: g.total(),
        pressure_pa: 25.0 * ATM_PA,
        water: WATER.into(),
        water_kg: 76.0 * (g.total() - g.water) * 0.018_015,
        water_temperature_k: 288.15,
        into: "washed".into(),
        water_into: "scrub-drain".into(),
    }];
    let scrubbed = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        scrub,
        "coal_scrub",
    );
    assert_eq!(method_of(&notebook, scrubbed), "水洗");
    let hempel = vec![Operation::CoalAnalyseGas {
        gas: "washed".into(),
    }];
    let analysed = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        hempel,
        "coal_analyse",
    );
    assert_eq!(method_of(&notebook, analysed), "ガスの分析");
    let compress = vec![Operation::HpCompressGas {
        gas: "washed".into(),
        gas_mol: all(&l, "washed"),
        outlet_pressure_pa: 150.0 * ATM_PA,
        stages: 3,
        cooling_temperature_k: 288.15,
        drive: Drive::Electric,
        into: "pressed".into(),
        water_into: "press-drain".into(),
    }];
    let pressed = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        compress,
        "hp_compress",
    );
    assert_eq!(method_of(&notebook, pressed), "coal-gas：hp_compress");
    let copper = vec![Operation::CoalCopperWash {
        gas: "pressed".into(),
        gas_mol: all(&l, "pressed"),
        liquor: COPPER_LIQUOR.into(),
        liquor_l: 3.5,
        temperature_k: 283.15,
        into: "coppered".into(),
        spent_into: "spent".into(),
    }];
    let washed = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        copper,
        "coal_copper",
    );
    assert_eq!(method_of(&notebook, washed), "銅の液の洗浄");
    let measure = vec![Operation::CoalMeasureCarbonMonoxide {
        gas: "coppered".into(),
        sample_m3: 1.0e-3,
    }];
    let traced = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        measure,
        "coal_trace",
    );
    assert_eq!(method_of(&notebook, traced), "微量の CO の分析");
    assert!(matches!(
        notebook.record(traced).unwrap().steps[0].operation,
        PlayerOperation::CoalMeasureCarbonMonoxide { .. }
    ));
    let regenerate = vec![Operation::CoalRegenerateLiquor {
        liquor: "spent".into(),
        temperature_k: 343.15,
        gas_into: "recovered".into(),
        liquor_into: "lean".into(),
    }];
    let regenerated = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        regenerate,
        "coal_regenerate",
    );
    assert_eq!(
        method_of(&notebook, regenerated),
        "coal-gas：coal_regenerate"
    );
    assert_lineage(&notebook, traced);
    s.validate_deep().unwrap();
}

/// HP1f-2.2: the air separation bench's and the coke-oven gas bench's work
/// through the research queue: each record names its method.
#[test]
fn air_and_coke_panel_work_names_records() {
    use chemifacta_core::high_pressure::{
        ATM_PA,
        air_separation::{Columns, Machine},
    };
    use chemifacta_lab::air_separation::air_lab;
    use chemifacta_lab::coke_oven::{COKE_OVEN_GAS, coke_oven_lab};
    use chemifacta_lab::high_pressure::WATER;
    use chemifacta_research::PlayerOperation;
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                panel: &str,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: panel.into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        run_out(s, purse, job);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let method_of = |notebook: &Notebook, id| notebook.record(id).unwrap().metadata.method.clone();
    let plant = |columns| Operation::AirRunPlant {
        machine: Machine::Linde,
        columns,
        air_mol: 100.0,
        high_pressure_pa: 80.0 * ATM_PA,
        flow_mol_s: 1.2,
        stages_first: 20,
        stages_second: 30,
        engine_fraction: 0.0,
        engine_inlet_k: 0.0,
        precool: true,
        single_boil_up: 0.0,
        nitrogen_into: "n2".into(),
        oxygen_into: "o2".into(),
        waste_into: "waste".into(),
        carbonate_into: "soda".into(),
    };
    let mut l = air_lab(4).unwrap();
    let made = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        "air-separation",
        vec![plant(Columns::Double)],
        "air_plant",
    );
    assert_eq!(method_of(&notebook, made), "空気の分離（linde・double）");
    let read = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        "air-separation",
        vec![Operation::HpAnalyseGas { gas: "o2".into() }],
        "hp_analyse",
    );
    assert_eq!(method_of(&notebook, read), "ガスの分析");
    let liquefied = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        "air-separation",
        vec![Operation::AirLiquefy {
            machine: Machine::Linde,
            air_mol: 100.0,
            high_pressure_pa: 200.0 * ATM_PA,
            flow_mol_s: 1.2,
            engine_fraction: 0.0,
            engine_inlet_k: 0.0,
            precool: true,
            liquid_into: "dewar".into(),
            gas_into: "back".into(),
            carbonate_into: "soda2".into(),
        }],
        "air_liquefy",
    );
    assert_eq!(method_of(&notebook, liquefied), "空気の液化（linde）");
    let boiled = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        "air-separation",
        vec![Operation::AirBoilOff {
            liquid: "dewar".into(),
            fraction: 0.5,
            pressure_pa: ATM_PA,
            vapour_into: "vapour".into(),
            liquid_into: "rest".into(),
        }],
        "air_boil_off",
    );
    assert_eq!(method_of(&notebook, boiled), "air-separation：air_boil_off");
    assert!(matches!(
        notebook.record(made).unwrap().steps[0].operation,
        PlayerOperation::AirRunPlant { .. }
    ));

    let mut c = coke_oven_lab(5).unwrap();
    let washed = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut c,
        "coke-oven-gas",
        vec![Operation::CokeWaterWash {
            gas: COKE_OVEN_GAS.into(),
            gas_mol: 100.0,
            pressure_pa: 25.0 * ATM_PA,
            water: WATER.into(),
            water_kg: 150.0,
            water_temperature_k: 288.15,
            into: "washed".into(),
            water_into: "drain".into(),
        }],
        "coke_water_wash",
    );
    assert_eq!(
        method_of(&notebook, washed),
        "coke-oven-gas：coke_water_wash"
    );
    assert!(matches!(
        notebook.record(washed).unwrap().steps[0].operation,
        PlayerOperation::CokeWaterWash { .. }
    ));
    s.validate_deep().unwrap();
}

/// NOTE2c: a work's record says which sample every step with a reading read.
fn assert_lineage(notebook: &Notebook, id: chemifacta_research::RecordId) {
    let record = notebook.record(id).unwrap();
    let read: Vec<usize> = record
        .steps
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let r = &s.report;
            !r.measurements.is_empty() || !r.observations.is_empty() || r.indicator.is_some()
        })
        .map(|(i, _)| i)
        .collect();
    let lineage = record.lineage.as_ref().unwrap();
    assert_eq!(lineage.steps.keys().copied().collect::<Vec<_>>(), read);
}

/// POLY1b-2: rubber bench records are named by their cure, determination or
/// trial, the nine operations reach the notebook, and unlike cures keep the
/// work's name.
#[test]
fn rubber_panel_work_names_records() {
    use chemifacta_lab::rubber::{self, ACID, LATEX, SULPHUR};
    use chemifacta_research::PlayerOperation;
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut s = WorkState::new(1, queued_config()).unwrap();
    let mut purse = Purse::new(1_000_000);
    let mut notebook = Notebook::default();
    let mut l = rubber::rubber_lab(4).unwrap();
    let work = |s: &mut WorkState,
                notebook: &mut Notebook,
                purse: &mut Purse,
                l: &mut Lab,
                ops: Vec<Operation>,
                action: &str| {
        let before = export(&l.record());
        for op in ops {
            l.execute(op).unwrap();
        }
        let after = export(&l.record());
        let job = s
            .enqueue_panel(
                1,
                chemifacta_research::work::PanelWork {
                    panel: "rubber".into(),
                    before: before.clone(),
                    checkpoints: chemifacta_research::work::checkpoints(&before, vec![after])
                        .unwrap(),
                    action: action.into(),
                    analysis: None,
                },
                String::new(),
            )
            .unwrap();
        s.start_ready(purse).unwrap();
        s.bind_start_events(|| notebook.reserve_event()).unwrap();
        run_out(s, purse, job);
        let ids = s.publish(notebook).unwrap();
        s.confirm_delivery(job).unwrap();
        ids[0]
    };
    let method_of = |notebook: &Notebook, id| notebook.record(id).unwrap().metadata.method.clone();
    let coagulate = Operation::CoagulateLatex {
        latex: LATEX.into(),
        latex_kg: 0.5,
        acid: ACID.into(),
        acid_kg: 0.0025,
        rubber_to: "raw".into(),
        serum_to: "serum".into(),
    };
    let mill = |n: u32| Operation::MillSulphur {
        rubber: "raw".into(),
        rubber_kg: 0.05,
        sulphur: SULPHUR.into(),
        sulphur_kg: 0.005,
        to: format!("mix-{n}"),
    };
    let cure = |n: u32, celsius: f64, minutes: f64| Operation::CureRubber {
        mix: format!("mix-{n}"),
        temperature_k: celsius + 273.15,
        minutes,
    };
    let assay = |n: u32| Operation::AssayCombinedSulphur {
        lot: format!("mix-{n}"),
        sample_kg: 0.001,
        extract_to: format!("extract-{n}"),
    };
    let made = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![coagulate, mill(1), mill(2), mill(3), mill(4)],
        "rubber_mill",
    );
    assert_eq!(method_of(&notebook, made), "rubber：rubber_mill");
    // The first of a cure, a determination or a trial names the record.
    let cured = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![
            cure(1, 135.0, 90.0),
            assay(1),
            Operation::StretchRubber {
                lot: "mix-1".into(),
            },
        ],
        "rubber_cure",
    );
    assert_eq!(method_of(&notebook, cured), "加硫（135 ℃・90 分）");
    let steps = &notebook.record(cured).unwrap().steps;
    assert!(matches!(
        steps[0].operation,
        PlayerOperation::CureRubber { .. }
    ));
    assert!(matches!(
        steps[1].operation,
        PlayerOperation::AssayCombinedSulphur { .. }
    ));
    assert!(matches!(
        steps[2].operation,
        PlayerOperation::StretchRubber { .. }
    ));
    let unlike = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![cure(2, 135.0, 90.0), cure(3, 140.0, 120.0)],
        "rubber_cure",
    );
    assert_eq!(method_of(&notebook, unlike), "rubber：rubber_cure");
    let determined = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![assay(2)],
        "rubber_assay",
    );
    assert_eq!(method_of(&notebook, determined), "結合硫黄の定量");
    let tried = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![
            Operation::SwellRubber {
                lot: "mix-3".into(),
            },
            Operation::WeighRubber {
                lot: "mix-3".into(),
            },
        ],
        "rubber_trial",
    );
    assert_eq!(method_of(&notebook, tried), "膨れと伸びの試験");
    // NOTE2c: the assay and the stretch read one cured piece; the other mix
    // is a sample of its own, though both come from one coagulation.
    {
        let sample =
            |id, step| notebook.record(id).unwrap().lineage.as_ref().unwrap().steps[&step].clone();
        let (piece, looked) = (sample(cured, 1), sample(cured, 2));
        assert_eq!(piece.preparations.len(), 3, "{piece:?}");
        assert!(piece.same_sample(&looked));
        // The second mix was cured in another work, the same way.
        let other = sample(determined, 0);
        assert_eq!(other.preparations.len(), 3, "{other:?}");
        assert!(piece.independent(&other) && !piece.independent(&looked));
        assert_eq!(piece.conditions, other.conditions);
    }
    // Pouring and looking keep the work's name; every operation is shown.
    let rest = work(
        &mut s,
        &mut notebook,
        &mut purse,
        &mut l,
        vec![
            Operation::PourRubber {
                from: "serum".into(),
                to: "cup".into(),
                mass_kg: 0.01,
            },
            Operation::ObserveRubber { lot: "cup".into() },
        ],
        "rubber_pour",
    );
    assert_eq!(method_of(&notebook, rest), "rubber：rubber_pour");
    for id in [made, cured, unlike, determined, tried, rest] {
        assert_lineage(&notebook, id);
        for step in &notebook.record(id).unwrap().steps {
            assert!(!matches!(
                step.operation,
                PlayerOperation::ModelConfiguration
            ));
            let back = step.operation.to_lab().unwrap();
            assert_eq!(PlayerOperation::from(&back), step.operation);
        }
    }
}

/// FIX5: a lot carried from one bench screen to another is one job both wait
/// for; what arrives is what left, and a stopped job leaves both as they were.
#[test]
fn a_lot_is_carried_to_another_bench_or_not_at_all() {
    use chemifacta_research::PlayerOperation;
    use chemifacta_research::work::{Checkpoint, PanelWork, Peer};
    let mut source = chemifacta_lab::provisions::provisions_lab(1).unwrap();
    let mut destination = chemifacta_lab::dry_plate::dry_plate_lab(1).unwrap();
    let (before, peer_before) = (
        panel_export(&source.record()),
        panel_export(&destination.record()),
    );
    let lot = source.state().lots["pv-lime"].clone();
    let mut other = lot.clone();
    other = other.split(0.5).unwrap().0;
    source
        .execute(Operation::HandOverLot {
            from: "pv-lime".into(),
        })
        .unwrap();
    assert!(!source.state().lots.contains_key("pv-lime"));
    assert_eq!(source.state().elapsed_s, 60.0);
    let mut short = destination.clone();
    destination
        .execute(Operation::ReceiveLot {
            to: "ph-m-moved-1".into(),
            lot: lot.clone(),
        })
        .unwrap();
    assert_eq!(destination.state().lots["ph-m-moved-1"], lot);
    let after = panel_export(&source.record());
    let work = PanelWork {
        panel: "provisions".into(),
        before: before.clone(),
        checkpoints: vec![Checkpoint {
            operations: 1,
            after: after.clone(),
        }],
        action: "bench_transfer".into(),
        analysis: None,
    };
    let peer = Peer {
        panel: "photo".into(),
        before: peer_before.clone(),
        after: panel_export(&destination.record()),
    };
    let mut s = state();
    let mut purse = Purse::new(1_000_000);
    // The lot cannot vanish, nor arrive as anything else.
    assert!(s.enqueue_panel(1, work.clone(), String::new()).is_err());
    short
        .execute(Operation::ReceiveLot {
            to: "ph-m-moved-1".into(),
            lot: other,
        })
        .unwrap();
    let wrong = Peer {
        after: panel_export(&short.record()),
        ..peer.clone()
    };
    assert!(
        s.enqueue_transfer(1, work.clone(), wrong, String::new())
            .is_err()
    );
    let job = s
        .enqueue_transfer(1, work.clone(), peer.clone(), String::new())
        .unwrap();
    s.start_ready(&mut purse).unwrap();
    assert_eq!(s.panel_pending("provisions"), Some(job));
    assert_eq!(s.panel_pending("photo"), Some(job));
    assert_eq!(
        s.jobs()[&job].timing.as_ref().unwrap().physical_seconds,
        60.0
    );
    let saved = serde_json::to_vec(&s).unwrap();
    // A save whose waiting transfer has lost its destination is refused.
    let mut lost: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    let held = lost["jobs"][job.to_string()].as_object_mut().unwrap();
    assert!(held.remove("peer").is_some());
    let lost: WorkState = serde_json::from_value(lost).unwrap();
    assert!(lost.validate_deep().is_err());
    let mut s: WorkState = serde_json::from_slice(&saved).unwrap();
    s.validate_deep().unwrap();
    run_out(&mut s, &mut purse, job);
    let delivery = s.delivery("provisions").unwrap().clone();
    assert_eq!(delivery.after.as_deref(), Some(after.as_str()));
    let arrived = delivery.peer.clone().unwrap();
    assert_eq!(arrived.panel, "photo");
    assert_eq!(arrived.after.as_deref(), Some(peer.after.as_str()));
    assert_eq!(s.panel_pending("photo"), Some(job));
    s.validate_deep().unwrap();
    let mut notebook = Notebook::default();
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(ids.len(), 1);
    let record = notebook.record(ids[0]).unwrap();
    assert_eq!(
        record.metadata.method,
        chemifacta_research::saved::BENCH_TRANSFER
    );
    // FIX6: the record says which bench the lot left and which it reached.
    assert_eq!(
        record.steps[0].operation,
        PlayerOperation::HandOverLot {
            from: "pv-lime".into(),
            source: Some("provisions".into()),
            destination: Some("photo".into()),
        }
    );
    // A record made before has no benches and keeps its bytes.
    let old = r#"{"HandOverLot":{"from":"pv-lime"}}"#;
    let read: PlayerOperation = serde_json::from_str(old).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), old);
    s.confirm_delivery(job).unwrap();
    assert!(s.panel_pending("photo").is_none());
    let next = s.enqueue_transfer(1, work, peer, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    s.cancel(next).unwrap();
    let delivery = s.delivery("provisions").unwrap();
    assert!(delivery.after.is_none());
    assert!(delivery.peer.as_ref().unwrap().after.is_none());
    s.validate_deep().unwrap();
}

// ----- RT2: work that fits in the working day is done on the spot -----

/// The game's configuration (an 8 h working day).
fn instant() -> WorkState {
    WorkState::new(1, WorkConfig::bundled().unwrap()).unwrap()
}

/// The command a host runs: queue, then start with the new job at hand.
fn request(s: &mut WorkState, purse: &mut Purse, d: JobDraft) -> Result<JobId> {
    let mut next = s.clone();
    let mut paid = purse.clone();
    let id = next.enqueue(d)?;
    next.start_ready_with(Some(id), &mut paid)?;
    next.validate()?;
    (*s, *purse) = (next, paid);
    Ok(id)
}

/// `seconds` of standing: the job takes them and 50 minutes around them.
fn stand(seconds: f64) -> Operation {
    Operation::Advance { seconds }
}

fn standing_specimen(s: &mut WorkState, seed: u64) -> u64 {
    s.deposit(1, specimen(seed)).unwrap()
}

#[test]
fn hand_work_is_done_on_the_spot_without_bench_researcher_or_wages() {
    let mut s = instant();
    let mut purse = Purse::new(1_000);
    let a = standing_specimen(&mut s, 1);
    // Nobody is employed: the player's own hands do it.
    s.dismiss(1).unwrap();
    s.dismiss(1).unwrap();
    let before = hydrogen(s.specimen_record(a).unwrap());
    let draft = draft(1, 1, vec![a], vec![transfer(0.1), weigh()]);
    assert_eq!(s.estimate(&draft).unwrap().days, 0);
    let job = request(&mut s, &mut purse, draft.clone()).unwrap();
    let j = &s.jobs()[&job];
    assert_eq!(j.status, JobStatus::Completed);
    assert_eq!((j.started_day, j.completed_day), (Some(1), Some(1)));
    assert_eq!(j.completed_operations, 2);
    assert!(s.queue().is_empty());
    assert_eq!(s.laboratories()[&1].benches[&1].running, None);
    assert_eq!(s.laboratories()[&1].benches[&1].specimens, vec![a]);
    // The record is there the same day, and the matter is conserved.
    assert_eq!(s.outbox().len(), 1);
    let after = s.specimen_record(a).unwrap().clone();
    assert!((hydrogen(&after) - before).abs() < 1e-9);
    // Materials are paid as before (the water poured from the stock).
    assert_eq!(purse.silver, 1_000 - s.jobs()[&job].paid_silver);
    assert!(purse.silver < 1_000);
    // Nothing is announced: the result is in front of the player.
    assert!(s.take_notices().is_empty());
    // The same state gives the same result, and it survives saving.
    let mut again = instant();
    let b = standing_specimen(&mut again, 1);
    let mut paid = Purse::new(1_000);
    again.dismiss(1).unwrap();
    again.dismiss(1).unwrap();
    assert_eq!(b, a);
    request(&mut again, &mut paid, draft).unwrap();
    assert_eq!(again, s);
    let saved = serde_json::to_vec(&s).unwrap();
    let restored: WorkState = serde_json::from_slice(&saved).unwrap();
    restored.validate_deep().unwrap();
    assert_eq!(serde_json::to_vec(&restored).unwrap(), saved);
}

#[test]
fn the_working_day_divides_what_is_done_today_from_what_waits() {
    let mut s = instant();
    let mut purse = Purse::new(1_000);
    let a = standing_specimen(&mut s, 1);
    let b = standing_specimen(&mut s, 2);
    // Preparing 30 min + standing + cleaning 20 min = 8 h exactly.
    let fits = request(
        &mut s,
        &mut purse,
        draft(1, 1, vec![a], vec![stand(25_800.0)]),
    )
    .unwrap();
    assert_eq!(s.jobs()[&fits].status, JobStatus::Completed);
    let over = request(
        &mut s,
        &mut purse,
        draft(1, 2, vec![b], vec![stand(25_801.0)]),
    )
    .unwrap();
    let j = &s.jobs()[&over];
    assert_eq!(j.status, JobStatus::Running);
    assert_eq!((j.started_day, j.expected_day), (Some(1), Some(2)));
    day(&mut s, &mut purse);
    assert_eq!(s.jobs()[&over].status, JobStatus::Completed);
}

#[test]
fn a_busy_bench_does_not_stop_hand_work_but_a_busy_specimen_does() {
    let mut s = instant();
    let mut purse = Purse::new(1_000);
    let a = standing_specimen(&mut s, 1);
    let b = standing_specimen(&mut s, 2);
    let long = request(
        &mut s,
        &mut purse,
        draft(1, 1, vec![a], vec![stand(86_400.0)]),
    )
    .unwrap();
    assert_eq!(s.jobs()[&long].status, JobStatus::Running);
    // Another specimen on the busy bench's draft: done, the bench untouched.
    let other = request(&mut s, &mut purse, draft(1, 1, vec![b], vec![weigh()])).unwrap();
    assert_eq!(s.jobs()[&other].status, JobStatus::Completed);
    assert_eq!(s.laboratories()[&1].benches[&1].running, Some(long));
    assert_eq!(s.specimen_view(b).unwrap().bench, None);
    // The specimen that is standing waits its turn, and so does a second
    // request behind it.
    let next = request(&mut s, &mut purse, draft(1, 1, vec![a], vec![weigh()])).unwrap();
    let last = request(
        &mut s,
        &mut purse,
        draft(1, 1, vec![a], vec![transfer(0.1)]),
    )
    .unwrap();
    assert_eq!(s.jobs()[&next].status, JobStatus::Queued);
    assert_eq!(s.jobs()[&last].status, JobStatus::Queued);
    assert_eq!(s.jobs()[&next].waiting, Some(WaitReason::Bench));
    s.take_notices();
    day(&mut s, &mut purse);
    assert_eq!(s.jobs()[&long].status, JobStatus::Running);
    day(&mut s, &mut purse);
    // When the bench is free both are done that day, and announced.
    for job in [long, next, last] {
        assert_eq!(s.jobs()[&job].status, JobStatus::Completed, "job {job}");
    }
    assert_eq!(s.jobs()[&next].completed_day, Some(3));
    assert_eq!(s.jobs()[&last].completed_day, Some(3));
    assert_eq!(s.take_notices().len(), 3);
}

#[test]
fn work_that_cannot_be_done_or_paid_for_now_is_refused() {
    let mut s = instant();
    let mut purse = Purse::new(0);
    let a = standing_specimen(&mut s, 1);
    let before = s.clone();
    let code = |r: Result<JobId>| chemifacta_research::work::refusal_code(&r.unwrap_err());
    // Drying off water needs fuel, and there is no money.
    let boil_off = draft(1, 1, vec![a], vec![transfer(0.1), boil(0.01)]);
    assert_eq!(
        code(request(&mut s, &mut purse, boil_off)),
        Some("material_funds")
    );
    let broken = draft(
        1,
        1,
        vec![a],
        vec![Operation::Transfer {
            from: "no such vessel".into(),
            to: "beaker".into(),
            fraction: 0.5,
            selection: Selection::Liquid,
        }],
    );
    assert_eq!(
        code(request(&mut s, &mut purse, broken)),
        Some("conditions")
    );
    assert_eq!(s, before);
}

#[test]
fn panel_work_is_delivered_on_the_spot_and_a_pilot_is_not() {
    let mut lab = Lab::replay(&specimen(3)).unwrap();
    let before = panel_export(&lab.record());
    lab.execute(weigh()).unwrap();
    let after = panel_export(&lab.record());
    let work = chemifacta_research::work::PanelWork {
        panel: "recovery".into(),
        before,
        checkpoints: vec![chemifacta_research::work::Checkpoint {
            operations: 1,
            after: after.clone(),
        }],
        action: "distill".into(),
        analysis: None,
    };
    let mut s = instant();
    let mut purse = Purse::new(1_000_000);
    let job = s.enqueue_panel(1, work, String::new()).unwrap();
    s.start_ready_with(Some(job), &mut purse).unwrap();
    s.validate_deep().unwrap();
    assert_eq!(s.jobs()[&job].status, JobStatus::Completed);
    let delivery = s.delivery("recovery").unwrap();
    assert_eq!(delivery.after.as_deref(), Some(after.as_str()));
    // A pilot reaches its steady state first: it goes through the queue,
    // however short its run.
    let pilot = chemifacta_lab::ammonia_recovery::run_pilot(
        &chemifacta_lab::ammonia_recovery::RecoveryConditions::improved(),
        100.0,
        7,
    )
    .unwrap();
    let export = |pilots: serde_json::Value| {
        serde_json::json!({"serial": 1, "experiment": null, "pilots": pilots}).to_string()
    };
    let work = chemifacta_research::work::PanelWork {
        panel: "recovery".into(),
        before: export(serde_json::json!([])),
        checkpoints: vec![chemifacta_research::work::Checkpoint {
            operations: 1,
            after: export(serde_json::json!([pilot])),
        }],
        action: "pilot".into(),
        analysis: None,
    };
    let mut s = instant();
    assert!(s.estimate_panel(1, &work).unwrap().days >= 1);
    let job = s.enqueue_panel(1, work, String::new()).unwrap();
    s.start_ready_with(Some(job), &mut purse).unwrap();
    s.validate().unwrap();
    let j = &s.jobs()[&job];
    assert_eq!(j.status, JobStatus::Running);
    assert!(j.timing.as_ref().unwrap().startup_seconds > 0.0);
}

#[test]
fn a_save_from_before_finishes_its_short_work_today() {
    // Before RT2: everything went through the queue.
    let mut old = state();
    let mut purse = Purse::new(1_000);
    let a = standing_specimen(&mut old, 1);
    let short = enqueue(&mut old, &mut purse, draft(1, 1, vec![a], vec![weigh()]));
    let b = standing_specimen(&mut old, 2);
    let long = enqueue(
        &mut old,
        &mut purse,
        draft(1, 2, vec![b], vec![stand(86_400.0)]),
    );
    let waiting = enqueue(
        &mut old,
        &mut purse,
        draft(1, 1, vec![a], vec![transfer(0.1)]),
    );
    let mut saved = serde_json::to_value(&old).unwrap();
    // An RT1 save has no working day.
    assert!(
        saved["config"]
            .as_object_mut()
            .unwrap()
            .remove("same_day_seconds")
            .is_some()
    );
    let mut loaded: WorkState = serde_json::from_value(saved).unwrap();
    loaded.validate_deep().unwrap();
    assert_eq!(loaded.finish_same_day().unwrap(), 1);
    loaded.start_ready(&mut purse).unwrap();
    loaded.validate_deep().unwrap();
    assert_eq!(loaded.jobs()[&short].status, JobStatus::Completed);
    assert_eq!(loaded.jobs()[&short].completed_day, Some(1));
    assert_eq!(loaded.jobs()[&waiting].status, JobStatus::Completed);
    assert_eq!(loaded.jobs()[&long].status, JobStatus::Running);
    // The specimen ends as it would have, only a day sooner.
    run_out(&mut old, &mut purse, short);
    day(&mut old, &mut purse);
    assert_eq!(old.specimen_record(a), loaded.specimen_record(a));
    assert_eq!(loaded.finish_same_day().unwrap(), 0);
}

/// PH1c: the institute's limit counts every laboratory; a station's own
/// researcher is counted but never refused.
#[test]
fn the_institute_limit_counts_every_laboratory() {
    let mut s = state();
    assert_eq!(s.institute_researchers(), 2);
    s.hire_within(CENTRAL_LABORATORY, 4).unwrap();
    let station = s.ensure_station(1, 7).unwrap();
    assert_eq!(s.institute_researchers(), 4);
    let refused = |e| {
        assert_eq!(
            chemifacta_research::work::refusal_code(&e),
            Some("great_work.refusal.researcher_limit")
        )
    };
    refused(s.hire_within(CENTRAL_LABORATORY, 4).unwrap_err());
    refused(s.hire_within(station, 4).unwrap_err());
    // Another station still comes with its researcher.
    s.ensure_station(2, 9).unwrap();
    assert_eq!(s.institute_researchers(), 5);
    // Room opens with a later phase, and after a dismissal.
    s.hire_within(station, 8).unwrap();
    s.dismiss(station).unwrap();
    s.dismiss(CENTRAL_LABORATORY).unwrap();
    s.dismiss(CENTRAL_LABORATORY).unwrap();
    s.hire_within(CENTRAL_LABORATORY, 4).unwrap();
    assert_eq!(s.institute_researchers(), 4);
    s.validate().unwrap();
}
