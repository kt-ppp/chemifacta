//! RES3b: an analysis of a water sample as research work: it takes a bench
//! and a researcher, uses materials, is paid for, ends with the result for
//! the water bench and a record in the notebook.
use chemifacta_core::water_analysis::{self as water, Composition, Method, Salt};
use chemifacta_research::work::{
    AnalysisPlan, Checkpoint, JobId, JobStatus, LaboratoryId, Materials, PanelWork, WorkAccount,
    WorkConfig, WorkState,
};
use chemifacta_research::{Notebook, ResearchError, saved};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, ResearchError>;

#[derive(Default)]
struct Purse {
    silver: u64,
    bought: Vec<Materials>,
}

impl WorkAccount for Purse {
    fn wages(&mut self, _: LaboratoryId, _: u32, amount: u64) -> Result<bool> {
        if amount > self.silver {
            return Ok(false);
        }
        self.silver -= amount;
        Ok(true)
    }
    fn construction(&mut self, _: LaboratoryId, _: u32, _: u64) -> Result<bool> {
        Ok(true)
    }
    fn purchase(&mut self, _: JobId, _: u32, items: &Materials) -> Result<Option<u64>> {
        let cost = items.len() as u64;
        if cost > self.silver {
            return Ok(None);
        }
        self.silver -= cost;
        self.bought.push(items.clone());
        Ok(Some(cost))
    }
}

fn work(method: Method, aliquot: f64, hidden: &str, config: &WorkConfig) -> PanelWork {
    let seconds = water::duration_seconds(method, aliquot) as f64;
    let composition = Composition {
        salts_mg_per_l: BTreeMap::from([(Salt::NaCl, 300.0)]),
        other_mg_per_l: 0.0,
    };
    let assay = water::perform(&composition, method, aliquot, 7).ok();
    let record = chemifacta_research::water::record(
        1,
        method,
        aliquot,
        seconds,
        3,
        assay.as_ref(),
        saved::work_panel_name("water", method.code()),
    )
    .unwrap();
    PanelWork {
        panel: "water".into(),
        before: String::new(),
        checkpoints: vec![Checkpoint {
            operations: 1,
            after: hidden.into(),
        }],
        action: method.code().into(),
        analysis: Some(AnalysisPlan {
            seconds,
            materials: chemifacta_research::water::materials(
                method,
                aliquot,
                config.materials.fuel_effective_j_per_kg,
            ),
            record,
        }),
    }
}

/// These tests are about the queue: nothing is done on the spot (RT2 is
/// tested in `rt2_same_day`).
fn queued_config() -> WorkConfig {
    let mut config = WorkConfig::bundled().unwrap();
    config.same_day_seconds = 0.0;
    config
}

fn state() -> (WorkState, Purse) {
    let config = queued_config();
    let s = WorkState::new(1, config).unwrap();
    (
        s,
        Purse {
            silver: 100_000,
            bought: Vec::new(),
        },
    )
}

#[test]
fn an_analysis_runs_through_the_queue_and_ends_with_a_result_and_a_record() {
    let (mut s, mut purse) = state();
    let w = work(Method::Chloride, 20.0, "{\"readings\":1}", s.config());
    let job = s.enqueue_analysis(1, w, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    assert_eq!(s.jobs()[&job].status, JobStatus::Running);
    // It bought the materials of the method: silver nitrate only.
    assert!(purse.bought[0].contains_key("reagent:AgNO3"));
    assert_eq!(purse.bought[0].len(), 1);
    // The result does not exist before the work is done.
    assert!(s.analysis_results().is_empty());
    s.advance_day(2, &mut purse).unwrap();
    s.validate().unwrap();
    assert_eq!(s.jobs()[&job].status, JobStatus::Completed);
    let [r] = s.analysis_results() else {
        panic!("one result")
    };
    assert_eq!(r.job, job);
    assert_eq!(r.result.as_deref(), Some("{\"readings\":1}"));
    // The record reaches the notebook once, with the days of the work.
    let mut notebook = Notebook::default();
    let ids = s.publish(&mut notebook).unwrap();
    assert_eq!(ids.len(), 1);
    let record = notebook.record(ids[0]).unwrap();
    assert_eq!(record.metadata.date.day, 1);
    assert!(record.steps[0].report.measurements.len() <= 1);
    assert!(s.publish(&mut notebook).unwrap().is_empty());
    s.confirm_analysis(job).unwrap();
    assert!(s.analysis_results().is_empty());
}

#[test]
fn many_analyses_wait_for_a_bench_and_a_researcher_and_cancelling_a_waiting_one_frees_the_water() {
    let (mut s, mut purse) = state();
    let benches = s.laboratories()[&1].benches.len();
    let researchers = s.laboratories()[&1].researchers as usize;
    let running = benches.min(researchers);
    let jobs: Vec<JobId> = (0..running + 2)
        .map(|_| {
            let w = work(Method::Hardness, 30.0, "{}", s.config());
            s.enqueue_analysis(1, w, String::new()).unwrap()
        })
        .collect();
    s.start_ready(&mut purse).unwrap();
    let live = |s: &WorkState, st| jobs.iter().filter(|j| s.jobs()[j].status == st).count();
    assert_eq!(live(&s, JobStatus::Running), running);
    assert_eq!(live(&s, JobStatus::Queued), 2);
    // Cancelling a waiting job tells the bench nothing was used.
    let waiting = *jobs
        .iter()
        .find(|j| s.jobs()[j].status == JobStatus::Queued)
        .unwrap();
    s.cancel(waiting).unwrap();
    let r = s
        .analysis_results()
        .iter()
        .find(|r| r.job == waiting)
        .unwrap();
    assert!(r.cancelled && r.result.is_none());
    s.validate().unwrap();
    // The others end the next day; the last waiting one starts then.
    s.advance_day(2, &mut purse).unwrap();
    s.advance_day(3, &mut purse).unwrap();
    assert_eq!(
        live(&s, JobStatus::Queued) + live(&s, JobStatus::Running),
        0
    );
    s.validate().unwrap();
}

#[test]
fn the_cost_of_an_analysis_does_not_depend_on_the_hidden_result() {
    let config = queued_config();
    for method in water::METHODS {
        let (low, _) = method.aliquot_range_ml();
        let a = chemifacta_research::water::materials(
            method,
            low,
            config.materials.fuel_effective_j_per_kg,
        );
        let b = chemifacta_research::water::materials(
            method,
            low,
            config.materials.fuel_effective_j_per_kg,
        );
        assert_eq!(a, b);
    }
    let sulfate = chemifacta_research::water::materials(Method::Sulfate, 100.0, 2.0e7);
    assert!((sulfate["reagent:BaCl2"] - 0.006).abs() < 1e-12);
    let residue = chemifacta_research::water::materials(Method::Residue, 100.0, 2.0e7);
    assert!(residue["raw:fuel"] > 0.0 && !residue.keys().any(|k| k.starts_with("reagent:")));
}

#[test]
fn the_state_with_an_analysis_in_it_saves_and_loads_the_same() {
    let (mut s, mut purse) = state();
    let w = work(Method::Residue, 100.0, "{\"x\":2}", s.config());
    s.enqueue_analysis(1, w, String::new()).unwrap();
    s.start_ready(&mut purse).unwrap();
    s.advance_day(2, &mut purse).unwrap();
    // Notices are told once and not saved.
    let _ = s.take_notices();
    let text = serde_json::to_string(&s).unwrap();
    let back: WorkState = serde_json::from_str(&text).unwrap();
    assert_eq!(back, s);
    assert_eq!(serde_json::to_string(&back).unwrap(), text);
    back.validate_deep().unwrap();
}

#[test]
fn a_state_without_an_analysis_has_no_new_fields() {
    let (s, _) = state();
    let text = serde_json::to_string(&s).unwrap();
    assert!(!text.contains("analysis"));
}

/// RT2: a titration ends the same day; the sulfate stands overnight.
#[test]
fn a_titration_ends_today_and_a_standing_precipitate_tomorrow() {
    let mut s = WorkState::new(1, WorkConfig::bundled().unwrap()).unwrap();
    let mut purse = Purse {
        silver: 100_000,
        bought: Vec::new(),
    };
    let w = work(Method::Chloride, 20.0, "{\"readings\":1}", s.config());
    let quick = s.enqueue_analysis(1, w, String::new()).unwrap();
    s.start_ready_with(Some(quick), &mut purse).unwrap();
    let w = work(Method::Sulfate, 100.0, "{\"readings\":2}", s.config());
    let slow = s.enqueue_analysis(1, w, String::new()).unwrap();
    s.start_ready_with(Some(slow), &mut purse).unwrap();
    s.validate_deep().unwrap();
    assert_eq!(s.jobs()[&quick].status, JobStatus::Completed);
    let [r] = s.analysis_results() else {
        panic!("one result")
    };
    assert_eq!((r.job, r.completed_day), (quick, 1));
    assert_eq!(s.jobs()[&slow].status, JobStatus::Running);
    assert_eq!(s.jobs()[&slow].expected_day, Some(2));
}
