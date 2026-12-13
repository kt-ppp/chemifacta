//! RT1b-1: research laboratories, benches, researchers and the work queue
//! (docs/research/RT1a.md D1-D7, docs/research/RT1b-1.md). Engine
//! independent; the host prices materials and books wages through
//! [`WorkAccount`].
//!
//! Never serialize this state into a player DTO: specimens hold replay
//! artifacts with unobserved chemistry. [`Job::player_view`],
//! [`WorkState::laboratories`] and [`WorkState::specimen_view`] are the
//! public projections; results reach the notebook only through
//! [`WorkState::publish`] after the job has physically finished.
mod materials;
mod panel;
mod time;
pub use materials::{Materials, Meter};
pub use panel::{
    AnalysisPlan, Checkpoint, Delivery, MAXIMUM_PANEL_BYTES, PANELS, PanelWork, Peer, PeerDelivery,
    checkpoints,
};
pub use time::*;

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_lab::{ExperimentRecord, Lab, Operation};
use serde::{Deserialize, Serialize};

use crate::{
    GameDateTime, Notebook, NotebookRecord, NotebookStep, PlayerOperation, RecordId,
    RecordMetadata, ResearchError, require,
};

type Result<T> = std::result::Result<T, ResearchError>;
pub type JobId = u64;
pub type LaboratoryId = u64;
pub type SpecimenId = u64;

/// Refusals the player can act on. The host turns each into a code with
/// [`refusal_code`]; the screen words it (RT1c).
pub mod refusal {
    pub const RESEARCHER_LIMIT: &str = "researcher limit";
    /// PH1c: the institute's researchers, all laboratories together, in a game
    /// with phase limits.
    pub const INSTITUTE_RESEARCHER_LIMIT: &str = "institute researcher limit";
    pub const RESEARCHER_WORKING: &str = "researcher is working";
    pub const BENCH_LIMIT: &str = "bench limit";
    pub const BENCH_FUNDS: &str = "insufficient funds for the bench";
    pub const BENCH_RUNNING: &str = "bench is running";
    pub const QUEUE_LIMIT: &str = "work queue limit";
    pub const QUEUE_POSITION: &str = "queue position";
    pub const NOT_WAITING: &str = "job is not waiting";
    pub const NOTHING_TO_PASS: &str = "no waiting job to pass";
    pub const ALREADY_STOPPING: &str = "job is already stopping";
    pub const SETTLED: &str = "job already settled";
    pub const SPECIMEN_LIMIT: &str = "specimen region/limit";
    pub const TRANSPORT: &str = "specimen transport";
    pub const BATCH: &str = "batch glassware capacity, duplicate or unknown specimen";
    pub const PROCEDURE: &str = "procedure length";
    pub const DESCRIPTION: &str = "work description";
    pub const PANEL_BUSY: &str = "panel has unfinished work";
    pub const SPECIMEN_BUSY: &str = "specimen is in use";
    /// RT2: work done on the spot that cannot be paid for.
    pub const MATERIAL_FUNDS: &str = "insufficient funds for the materials";
    /// RT2: work that would be done now but cannot be carried out.
    pub const CONDITIONS: &str = "procedure cannot be carried out";
}

/// The code of a refusal the player can act on (`None`: a data error).
pub fn refusal_code(e: &ResearchError) -> Option<&'static str> {
    let ResearchError::Invalid(message) = e else {
        return None;
    };
    use refusal::*;
    Some(match message.as_str() {
        RESEARCHER_LIMIT => "researcher_limit",
        INSTITUTE_RESEARCHER_LIMIT => "great_work.refusal.researcher_limit",
        RESEARCHER_WORKING => "researcher_working",
        BENCH_LIMIT => "bench_limit",
        BENCH_FUNDS => "funds",
        BENCH_RUNNING => "bench_running",
        QUEUE_LIMIT => "queue_limit",
        QUEUE_POSITION | NOT_WAITING | NOTHING_TO_PASS => "queue_order",
        ALREADY_STOPPING => "already_stopping",
        SETTLED => "job_settled",
        SPECIMEN_LIMIT => "specimen_limit",
        TRANSPORT => "transport",
        BATCH => "batch",
        PROCEDURE => "procedure",
        DESCRIPTION => "description",
        PANEL_BUSY => "panel_busy",
        SPECIMEN_BUSY => "specimen_busy",
        MATERIAL_FUNDS => "material_funds",
        CONDITIONS => "conditions",
        _ => return None,
    })
}

/// The central institute's laboratory (created with the state).
pub const CENTRAL_LABORATORY: LaboratoryId = 1;
/// The central institute stands in the founding region.
pub const CENTRAL_REGION: u32 = 1;
const DAY_SECONDS: f64 = 86_400.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkConfig {
    pub schema: u32,
    pub classification: String,
    pub source: String,
    pub central_benches: u32,
    pub central_researchers: u32,
    pub station_benches: u32,
    pub station_researchers: u32,
    /// Silver per researcher and day.
    pub daily_wage: u64,
    pub wage_source: String,
    /// Silver for the apparatus of one more bench.
    pub bench_cost: u64,
    pub bench_cost_source: String,
    /// Sets of glassware per bench: the most specimens one job can treat.
    pub instruments_per_bench: u32,
    pub maximum_benches: u32,
    pub maximum_researchers: u32,
    pub maximum_laboratories: usize,
    pub maximum_specimens: usize,
    /// Waiting and running jobs.
    pub maximum_jobs: usize,
    /// Finished and cancelled jobs kept for the screen (the records stay in
    /// the notebook).
    pub maximum_history: usize,
    pub maximum_operations: usize,
    /// RT2: work whose whole time fits in the laboratory's working day (and
    /// needs no pilot start-up) is done on the spot; longer work goes through
    /// the queue. 0: everything goes through the queue. A save from before
    /// RT2 has no field and takes the default.
    #[serde(
        default = "laboratory_day_seconds",
        skip_serializing_if = "is_laboratory_day"
    )]
    pub same_day_seconds: f64,
    pub materials: MaterialConfig,
    pub time: TimeConfig,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialConfig {
    /// Heat delivered to the bench per kg of fuel bought (J/kg).
    pub fuel_effective_j_per_kg: f64,
    pub fuel_source: String,
    /// Silver per mol of reagents the economy has no price for.
    pub reagent_prices: BTreeMap<String, f64>,
    pub reagent_price_source: String,
}

/// The laboratory's working day [暫定]: the value of the water bench (RES3b).
fn laboratory_day_seconds() -> f64 {
    chemifacta_core::water_analysis::LAB_DAY_SECONDS as f64
}

fn is_laboratory_day(seconds: &f64) -> bool {
    *seconds == laboratory_day_seconds()
}

impl WorkConfig {
    pub fn bundled() -> Result<Self> {
        let c: Self =
            toml::from_str(include_str!("../../../../data/research/work.toml")).map_err(error)?;
        c.validate()?;
        Ok(c)
    }
    pub fn validate(&self) -> Result<()> {
        require(
            self.schema == 1
                && !self.source.is_empty()
                && !self.classification.is_empty()
                && !self.wage_source.is_empty()
                && !self.bench_cost_source.is_empty()
                && !self.materials.fuel_source.is_empty()
                && !self.materials.reagent_price_source.is_empty(),
            "work configuration version/source",
        )?;
        require(
            (1..=256).contains(&self.maximum_benches)
                && (1..=1024).contains(&self.maximum_researchers)
                && (1..=self.maximum_benches).contains(&self.central_benches)
                && (1..=self.maximum_benches).contains(&self.station_benches)
                && (1..=self.maximum_researchers).contains(&self.central_researchers)
                && (1..=self.maximum_researchers).contains(&self.station_researchers)
                && (1..=1_000_000_000).contains(&self.daily_wage)
                && (1..=1_000_000_000).contains(&self.bench_cost)
                && (1..=64).contains(&self.instruments_per_bench)
                && (1..=1024).contains(&self.maximum_laboratories)
                && (1..=65_536).contains(&self.maximum_specimens)
                && (1..=10_000).contains(&self.maximum_jobs)
                && (1..=10_000).contains(&self.maximum_history)
                && (1..=5000).contains(&self.maximum_operations)
                && (0.0..=DAY_SECONDS).contains(&self.same_day_seconds),
            "work configuration bounds",
        )?;
        let m = &self.materials;
        require(
            m.fuel_effective_j_per_kg.is_finite()
                && m.fuel_effective_j_per_kg > 0.0
                && m.fuel_effective_j_per_kg <= 1e9
                && m.reagent_prices
                    .values()
                    .all(|x| x.is_finite() && *x > 0.0 && *x <= 1e12),
            "work material prices",
        )?;
        self.time.validate()
    }
}

/// Why a waiting job has not started (the screen words each code).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitReason {
    /// The bench is busy, holds other specimens beyond its glassware, or an
    /// earlier job for the same bench comes first.
    Bench,
    /// Every researcher of the laboratory is on a running job.
    Researchers,
    /// A specimen is on its way to the laboratory.
    SampleInTransit,
    /// A specimen is elsewhere (another region or bench) and must be moved.
    SampleElsewhere,
    /// Wages were not paid today or the materials cannot be paid for.
    Funds,
    /// The procedure cannot be carried out on the specimens as they are.
    Conditions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    Completed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaboratoryKind {
    Central,
    Station,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub id: u32,
    /// Specimens standing on the bench (sorted). They stay between jobs.
    pub specimens: Vec<SpecimenId>,
    pub running: Option<JobId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Laboratory {
    pub id: LaboratoryId,
    pub kind: LaboratoryKind,
    pub region: u32,
    /// The planet site of a research station (0 for the central institute).
    pub site: u64,
    pub researchers: u32,
    pub benches: BTreeMap<u32, Bench>,
    /// Today's wages were paid. Like factory labour, an unpaid day creates
    /// no arrears; the laboratory starts no new job until a paid day.
    pub wages_paid: bool,
    /// Unused materials returned by cancelled jobs, used before buying.
    pub store: Materials,
}

impl Laboratory {
    fn running(&self) -> usize {
        self.benches
            .values()
            .filter(|b| b.running.is_some())
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transit {
    to: u32,
    arrival_day: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Specimen {
    region: u32,
    bench: Option<(LaboratoryId, u32)>,
    transit: Option<Transit>,
    /// The complete replay (custody). While a job runs this stays the state
    /// at its start; it advances only when the job settles.
    artifact: ExperimentRecord,
    /// RT1b-3: the host's description of the bench the specimen came from
    /// (opaque here), to show it again on any bench.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<String>,
}

/// Where a specimen is (no chemistry).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpecimenView {
    pub id: SpecimenId,
    pub region: u32,
    pub laboratory: Option<LaboratoryId>,
    pub bench: Option<u32>,
    pub transit_to: Option<u32>,
    pub arrival_day: Option<u64>,
    /// On a bench whose job is running.
    pub in_use: bool,
}

/// The work a researcher is asked to do: the same procedure on each
/// specimen (RT1a D1). Each specimen keeps its own material and chemistry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobDraft {
    pub laboratory: LaboratoryId,
    /// 0: any free bench of the laboratory (panel work).
    pub bench: u32,
    pub specimens: Vec<SpecimenId>,
    /// Sample vessels of one specimen given the same procedure in turn (D1:
    /// 「同じ手順を行う試料の数」). The procedure is written for the first;
    /// each other gets it with the first's name replaced by its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<String>,
    /// The sample vessel a one-sample procedure is written for (its name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
    pub operations: Vec<Operation>,
    pub purpose: String,
    pub method: String,
}

/// Fixed when the job starts (D4): the schedule and each specimen's result
/// computed from its state at that moment (its custody artifact, locked on
/// the running bench until the job settles). Private until then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    starts: Vec<f64>,
    ends: Vec<f64>,
    planned: BTreeMap<SpecimenId, ExperimentRecord>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub id: JobId,
    draft: JobDraft,
    pub status: JobStatus,
    pub waiting: Option<WaitReason>,
    pub queued_day: u64,
    pub started_day: Option<u64>,
    pub expected_day: Option<u64>,
    pub completed_day: Option<u64>,
    pub timing: Option<TimeBreakdown>,
    /// Seconds of the job that have physically passed (whole days).
    pub elapsed_seconds: f64,
    /// Operations whose observations were committed when the job settled.
    pub completed_operations: usize,
    cancel_at_seconds: Option<f64>,
    plan: Option<Plan>,
    /// Materials set aside at the start (bought, or drawn from the store).
    reserved: Meter,
    /// Silver paid for this job's materials at its start.
    pub paid_silver: u64,
    /// The unused part of the reservation returned to the store.
    returned: Materials,
    /// Notebook records of the job (after publication).
    pub records: Vec<RecordId>,
    /// RT1b-2: work through a tool panel (no specimen of the work state).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    panel: Option<PanelWork>,
    /// FIX5: the bench a transfer's lot goes to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    peer: Option<Peer>,
    /// The notebook event reserved when the job started: its records are
    /// ordered there, so a prediction written after the start is never
    /// earlier than the observation (RT1a 4.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_event: Option<u64>,
    /// The events of its other records, reserved right after `start_event`
    /// (a job writes one record per specimen, or per experiment of panel
    /// work: a pilot of several run days writes one per day; each record
    /// has an event of its own).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_events: Vec<u64>,
}

impl Job {
    /// The event of the job's `index`-th record (`None`: none reserved).
    fn record_event(&self, index: usize) -> Option<u64> {
        if index == 0 {
            self.start_event
        } else {
            self.more_events.get(index - 1).copied()
        }
    }
    /// How many records the job writes at most: one per specimen, or one
    /// per experiment of its panel work.
    fn record_slots(&self) -> Result<usize> {
        match &self.panel {
            Some(work) => Ok(panel_groups(&work.steps()?).max(1)),
            None => Ok(self.draft.specimens.len().max(1)),
        }
    }
}

/// The records panel work writes: one per experiment (consecutive steps of
/// the same experiment record), as `settle_panel` groups them.
fn panel_groups(steps: &[panel::NewStep]) -> usize {
    let mut groups = 0;
    let mut last = None;
    for s in steps {
        if last != Some(s.record) {
            groups += 1;
            last = Some(s.record);
        }
    }
    groups
}

/// One record's operations a panel job carried out, on their way to the
/// notebook.
struct Group<'a> {
    record: usize,
    list: Vec<NotebookStep>,
    ops: Vec<&'a chemifacta_lab::Operation>,
    /// What the record's name needs from the bench, in order
    /// ([`panel::step_detail`]).
    details: Vec<String>,
    /// NOTE2c: the samples the steps read.
    lineage: crate::verification::RecordLineage,
}

/// A finished job's record waiting to be written into the notebook.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outgoing {
    pub job: JobId,
    pub specimen: SpecimenId,
    pub started_day: u64,
    pub completed_day: u64,
    pub cancelled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_event: Option<u64>,
    /// The record's place among its job's records (its event: the job's
    /// `record_event(index)`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub index: usize,
    record: NotebookRecord,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// The days of a published research record (「第 %d 日 開始 → 第 %d 日 完了」).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordDates {
    pub job: JobId,
    pub specimen: SpecimenId,
    pub started_day: u64,
    pub completed_day: u64,
    pub cancelled: bool,
}

/// The host debits atomically: `false`/`None` for insufficient funds, and a
/// refusal must leave its account unchanged.
pub trait WorkAccount {
    fn wages(&mut self, laboratory: LaboratoryId, region: u32, amount: u64) -> Result<bool>;
    fn construction(&mut self, laboratory: LaboratoryId, region: u32, amount: u64) -> Result<bool>;
    /// Buy `items` (material keys) for `job`, all or nothing; the silver paid.
    fn purchase(&mut self, job: JobId, region: u32, items: &Materials) -> Result<Option<u64>>;
}

/// What a draft would take if it started now (no state is changed).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Estimate {
    pub timing: TimeBreakdown,
    pub days: u64,
    /// Materials to buy (after the laboratory's store).
    pub purchase: Materials,
    /// Computed from the specimens as they are now, while an earlier job
    /// still uses one of them: the actual start may differ.
    pub after_pending_work: bool,
    /// RT2: the specimens can be taken up now (with `days` 0, the work is
    /// done on the spot).
    pub at_hand: bool,
    /// Drying, evaporating, bath heating or filtering is left out: the
    /// time and the fuel are at least these (RT1c 追加).
    pub minimum: bool,
}

/// Something to tell the player after a command or a day (not saved).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum WorkNotice {
    Finished {
        job: JobId,
        laboratory: LaboratoryId,
        bench: u32,
        cancelled: bool,
    },
    NoFunds {
        job: JobId,
    },
}

/// What `plan` fixes for a job.
#[derive(Clone)]
struct Planned {
    plan: Plan,
    timing: TimeBreakdown,
    need: Materials,
    known: TimeBreakdown,
    known_need: Materials,
    minimum: bool,
}

/// UI3 (docs/design/ui3-background-compute.md): an exact-input memo of the
/// bench work's `plan`, a pure function of the procedure, the
/// configuration and the specimens' custody records. The procedure and the
/// configuration are keyed as JSON (serde_json writes each f64's exact
/// value and the sign of a zero); a custody record only grows (steps are
/// appended when work settles, a deposit makes a new specimen), so a record
/// equal to the kept one is that record. A hit returns the bits a
/// recomputation would. Shared by threads behind a mutex.
struct PlanMemo {
    procedure: String,
    config: String,
}

struct PlanEntry {
    procedure: String,
    config: String,
    artifacts: Vec<ExperimentRecord>,
    planned: Planned,
}

static PLANS: std::sync::Mutex<std::collections::VecDeque<PlanEntry>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
/// Records can be large (a day's standing keeps its warnings): few entries.
const PLAN_ENTRIES: usize = 2;

impl PlanMemo {
    fn key(work: &WorkState, draft: &JobDraft) -> Option<Self> {
        Some(Self {
            procedure: serde_json::to_string(&(
                &draft.specimens,
                &draft.samples,
                &draft.operations,
            ))
            .ok()?,
            config: serde_json::to_string(&work.config).ok()?,
        })
    }
    fn artifacts<'a>(work: &'a WorkState, draft: &JobDraft) -> Option<Vec<&'a ExperimentRecord>> {
        draft
            .specimens
            .iter()
            .map(|s| work.specimens.get(s).map(|x| &x.artifact))
            .collect()
    }
    fn hit(&self, work: &WorkState, draft: &JobDraft) -> Option<Planned> {
        let artifacts = Self::artifacts(work, draft)?;
        let entries = PLANS.lock().ok()?;
        entries
            .iter()
            .find(|e| {
                e.procedure == self.procedure
                    && e.config == self.config
                    && e.artifacts.len() == artifacts.len()
                    && e.artifacts.iter().zip(&artifacts).all(|(a, b)| a == *b)
            })
            .map(|e| e.planned.clone())
    }
    fn store(self, work: &WorkState, draft: &JobDraft, planned: &Planned) {
        let Some(artifacts) = Self::artifacts(work, draft) else {
            return;
        };
        if let Ok(mut entries) = PLANS.lock() {
            entries.push_front(PlanEntry {
                procedure: self.procedure,
                config: self.config,
                artifacts: artifacts.into_iter().cloned().collect(),
                planned: planned.clone(),
            });
            entries.truncate(PLAN_ENTRIES);
        }
    }
}

/// RES3b: the end of an analysis job, for the water bench to take in: its
/// readings when it was done (`result`), nothing when it stopped before it
/// began (the water was never used). Kept until `confirm_analysis`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisResult {
    pub job: JobId,
    pub completed_day: u64,
    pub cancelled: bool,
    pub result: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkState {
    schema: u32,
    day: u64,
    next_job: u64,
    next_laboratory: u64,
    next_specimen: u64,
    config: WorkConfig,
    laboratories: BTreeMap<LaboratoryId, Laboratory>,
    specimens: BTreeMap<SpecimenId, Specimen>,
    jobs: BTreeMap<JobId, Job>,
    /// Waiting jobs in priority order (FIFO, the player may reorder).
    queue: Vec<JobId>,
    outbox: Vec<Outgoing>,
    published: BTreeMap<RecordId, RecordDates>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deliveries: Vec<Delivery>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    analysis_results: Vec<AnalysisResult>,
    #[serde(skip)]
    notices: Vec<WorkNotice>,
}

impl WorkState {
    /// A new institute on `day` (economy day, from 1) with the central
    /// laboratory's initial benches and researchers.
    pub fn new(day: u64, config: WorkConfig) -> Result<Self> {
        config.validate()?;
        require(day > 0, "work day")?;
        let mut s = Self {
            schema: 1,
            day,
            next_job: 1,
            next_laboratory: CENTRAL_LABORATORY,
            next_specimen: 1,
            config,
            laboratories: BTreeMap::new(),
            specimens: BTreeMap::new(),
            jobs: BTreeMap::new(),
            queue: Vec::new(),
            outbox: Vec::new(),
            published: BTreeMap::new(),
            deliveries: Vec::new(),
            analysis_results: Vec::new(),
            notices: Vec::new(),
        };
        s.add_laboratory(LaboratoryKind::Central, CENTRAL_REGION, 0)?;
        Ok(s)
    }
    pub fn day(&self) -> u64 {
        self.day
    }
    pub fn config(&self) -> &WorkConfig {
        &self.config
    }
    pub fn laboratories(&self) -> &BTreeMap<LaboratoryId, Laboratory> {
        &self.laboratories
    }
    pub fn jobs(&self) -> &BTreeMap<JobId, Job> {
        &self.jobs
    }
    pub fn queue(&self) -> &[JobId] {
        &self.queue
    }
    pub fn outbox(&self) -> &[Outgoing] {
        &self.outbox
    }
    pub fn published(&self) -> &BTreeMap<RecordId, RecordDates> {
        &self.published
    }
    pub fn deliveries(&self) -> &[Delivery] {
        &self.deliveries
    }
    /// RES3b: analyses that have ended, not yet taken in by the water bench.
    pub fn analysis_results(&self) -> &[AnalysisResult] {
        &self.analysis_results
    }
    /// The water bench has taken in the end of analysis job `job`.
    pub fn confirm_analysis(&mut self, job: JobId) -> Result<()> {
        let at = self
            .analysis_results
            .iter()
            .position(|r| r.job == job)
            .ok_or_else(|| ResearchError::Missing("analysis result".into()))?;
        self.analysis_results.remove(at);
        Ok(())
    }
    /// Queue an analysis of a water sample (RES3b): research work that takes
    /// any free bench and a researcher of `laboratory`, like panel work, but
    /// that does not keep the panel waiting (many analyses can be waiting).
    pub fn enqueue_analysis(
        &mut self,
        laboratory: LaboratoryId,
        work: PanelWork,
        purpose: String,
    ) -> Result<JobId> {
        require(work.analysis.is_some(), "analysis work")?;
        self.enqueue_panel_work(laboratory, work, None, purpose)
    }
    /// Notices since the last call (display only, not saved).
    pub fn take_notices(&mut self) -> Vec<WorkNotice> {
        std::mem::take(&mut self.notices)
    }
    pub fn specimen_view(&self, id: SpecimenId) -> Option<SpecimenView> {
        let s = self.specimens.get(&id)?;
        Some(SpecimenView {
            id,
            region: s.region,
            laboratory: s.bench.map(|b| b.0),
            bench: s.bench.map(|b| b.1),
            transit_to: s.transit.as_ref().map(|t| t.to),
            arrival_day: s.transit.as_ref().map(|t| t.arrival_day),
            in_use: s
                .bench
                .is_some_and(|(l, b)| self.laboratories[&l].benches[&b].running.is_some()),
        })
    }
    pub fn specimen_views(&self) -> Vec<SpecimenView> {
        self.specimens
            .keys()
            .filter_map(|&id| self.specimen_view(id))
            .collect()
    }
    /// The host's description of the specimen's bench (see `Specimen`).
    pub fn specimen_host(&self, id: SpecimenId) -> Option<&str> {
        self.specimens.get(&id).and_then(|s| s.host.as_deref())
    }
    /// Backend only (custody artifact with hidden chemistry).
    pub fn specimen_record(&self, id: SpecimenId) -> Option<&ExperimentRecord> {
        self.specimens.get(&id).map(|s| &s.artifact)
    }
    /// The laboratory of a research station, created on first sight with the
    /// station's initial benches and researchers. Idempotent.
    pub fn ensure_station(&mut self, region: u32, site: u64) -> Result<LaboratoryId> {
        if let Some(l) = self
            .laboratories
            .values()
            .find(|l| l.kind == LaboratoryKind::Station && l.region == region && l.site == site)
        {
            return Ok(l.id);
        }
        self.add_laboratory(LaboratoryKind::Station, region, site)
    }
    fn add_laboratory(&mut self, kind: LaboratoryKind, region: u32, site: u64) -> Result<u64> {
        require(
            region > 0 && self.laboratories.len() < self.config.maximum_laboratories,
            "laboratory region/limit",
        )?;
        require(
            (kind == LaboratoryKind::Central) == self.laboratories.is_empty(),
            "one central laboratory, created first",
        )?;
        let id = self.next_laboratory;
        let next = id.checked_add(1).ok_or_else(|| error("laboratory ID"))?;
        let (benches, researchers) = match kind {
            LaboratoryKind::Central => {
                (self.config.central_benches, self.config.central_researchers)
            }
            LaboratoryKind::Station => {
                (self.config.station_benches, self.config.station_researchers)
            }
        };
        self.laboratories.insert(
            id,
            Laboratory {
                id,
                kind,
                region,
                site,
                researchers,
                benches: (1..=benches).map(|n| (n, empty_bench(n))).collect(),
                wages_paid: true,
                store: Materials::new(),
            },
        );
        self.next_laboratory = next;
        Ok(id)
    }
    fn laboratory_mut(&mut self, id: LaboratoryId) -> Result<&mut Laboratory> {
        self.laboratories
            .get_mut(&id)
            .ok_or_else(|| ResearchError::Missing("laboratory".into()))
    }
    /// One more researcher; the wage is paid from the next day boundary.
    pub fn hire(&mut self, lab: LaboratoryId) -> Result<()> {
        let maximum = self.config.maximum_researchers;
        let l = self.laboratory_mut(lab)?;
        require(l.researchers < maximum, refusal::RESEARCHER_LIMIT)?;
        l.researchers += 1;
        Ok(())
    }
    /// Researchers of every laboratory together.
    pub fn institute_researchers(&self) -> u32 {
        self.laboratories.values().map(|l| l.researchers).sum()
    }
    /// PH1c: `hire` while the institute employs fewer than `limit` people
    /// altogether. Station researchers count; a new station is never refused.
    pub fn hire_within(&mut self, lab: LaboratoryId, limit: u32) -> Result<()> {
        require(
            self.institute_researchers() < limit,
            refusal::INSTITUTE_RESEARCHER_LIMIT,
        )?;
        self.hire(lab)
    }
    /// One researcher fewer; a researcher on a running job stays.
    pub fn dismiss(&mut self, lab: LaboratoryId) -> Result<()> {
        let l = self.laboratory_mut(lab)?;
        require(
            l.researchers as usize > l.running(),
            refusal::RESEARCHER_WORKING,
        )?;
        l.researchers -= 1;
        Ok(())
    }
    /// One more bench, paying for its apparatus.
    pub fn expand<A: WorkAccount>(&mut self, lab: LaboratoryId, account: &mut A) -> Result<u32> {
        let (maximum, cost) = (self.config.maximum_benches, self.config.bench_cost);
        let l = self.laboratory_mut(lab)?;
        require(l.benches.len() < maximum as usize, refusal::BENCH_LIMIT)?;
        let id = l.benches.keys().next_back().copied().unwrap_or(0) + 1;
        let region = l.region;
        require(
            account.construction(lab, region, cost)?,
            refusal::BENCH_FUNDS,
        )?;
        self.laboratory_mut(lab)?
            .benches
            .insert(id, empty_bench(id));
        Ok(id)
    }
    /// Take custody of a specimen (its complete replay) stored in `region`.
    /// The caller moves, never copies, the material.
    pub fn deposit(&mut self, region: u32, artifact: ExperimentRecord) -> Result<SpecimenId> {
        self.deposit_hosted(region, artifact, None)
    }
    /// `deposit` with the host's description of the bench (see `Specimen`).
    pub fn deposit_hosted(
        &mut self,
        region: u32,
        artifact: ExperimentRecord,
        host: Option<String>,
    ) -> Result<SpecimenId> {
        require(
            host.as_ref().is_none_or(|h| h.len() <= 1 << 20),
            "specimen host description",
        )?;
        require(
            region > 0 && self.specimens.len() < self.config.maximum_specimens,
            refusal::SPECIMEN_LIMIT,
        )?;
        Lab::replay(&artifact).map_err(error)?;
        let id = self.next_specimen;
        self.next_specimen = id.checked_add(1).ok_or_else(|| error("specimen ID"))?;
        self.specimens.insert(
            id,
            Specimen {
                region,
                bench: None,
                transit: None,
                artifact,
                host,
            },
        );
        Ok(id)
    }
    /// Send a stored specimen to region `to`; it is there on `arrival_day`.
    pub fn transport(&mut self, id: SpecimenId, to: u32, arrival_day: u64) -> Result<()> {
        let day = self.day;
        let s = self
            .specimens
            .get_mut(&id)
            .ok_or_else(|| ResearchError::Missing("specimen".into()))?;
        require(
            s.bench.is_none()
                && s.transit.is_none()
                && to > 0
                && to != s.region
                && arrival_day > day,
            refusal::TRANSPORT,
        )?;
        s.transit = Some(Transit { to, arrival_day });
        Ok(())
    }
    /// Hand a specimen back out of custody (to the bench screen's session, to
    /// deliver an order). It must not be travelling, on a running bench or
    /// wanted by an unfinished job.
    pub fn withdraw(&mut self, id: SpecimenId) -> Result<ExperimentRecord> {
        let s = self
            .specimens
            .get(&id)
            .ok_or_else(|| ResearchError::Missing("specimen".into()))?;
        let busy = s.transit.is_some()
            || self.specimen_view(id).is_some_and(|v| v.in_use)
            || self.jobs.values().any(|j| {
                matches!(j.status, JobStatus::Queued | JobStatus::Running)
                    && j.draft.specimens.contains(&id)
            });
        require(!busy, refusal::SPECIMEN_BUSY)?;
        if let Some((l, b)) = s.bench
            && let Some(bench) = self
                .laboratories
                .get_mut(&l)
                .and_then(|l| l.benches.get_mut(&b))
        {
            bench.specimens.retain(|&x| x != id);
        }
        let s = self
            .specimens
            .remove(&id)
            .ok_or_else(|| ResearchError::Missing("specimen".into()))?;
        Ok(s.artifact)
    }
    /// Put the bench's specimens back into the laboratory's storage.
    pub fn clear_bench(&mut self, lab: LaboratoryId, bench: u32) -> Result<()> {
        let b = self
            .laboratory_mut(lab)?
            .benches
            .get_mut(&bench)
            .ok_or_else(|| ResearchError::Missing("bench".into()))?;
        require(b.running.is_none(), refusal::BENCH_RUNNING)?;
        for id in std::mem::take(&mut b.specimens) {
            self.specimens
                .get_mut(&id)
                .ok_or_else(|| error("missing specimen"))?
                .bench = None;
        }
        Ok(())
    }
    fn check_draft(&self, draft: &JobDraft) -> Result<()> {
        require(
            draft.operations.iter().all(|op| {
                !matches!(
                    PlayerOperation::from(op),
                    PlayerOperation::ModelConfiguration
                )
            }),
            "backend configuration is not a research procedure",
        )?;
        require(
            !serde_json::to_string(&draft.operations)
                .map_err(error)?
                .contains("__delivered__"),
            "delivered material is not available",
        )?;
        let l = self
            .laboratories
            .get(&draft.laboratory)
            .ok_or_else(|| ResearchError::Missing("laboratory".into()))?;
        require(l.benches.contains_key(&draft.bench), "missing bench")?;
        let names: BTreeSet<_> = draft.samples.iter().collect();
        require(
            draft.samples.is_empty()
                || (draft.specimens.len() == 1
                    && names.len() == draft.samples.len()
                    && draft.samples.len() <= self.config.instruments_per_bench as usize
                                        && draft
                        .samples
                        .iter()
                        .all(|s| !s.is_empty() && s.len() <= 64 && s != "__delivered__")
                    // These act on the whole bench: once per sample would
                    // run the bench's clock and heaters again for each.
                    && !draft.operations.iter().any(|op| {
                        matches!(
                            op,
                            Operation::Advance { .. }
                                | Operation::EvaporateFor { .. }
                                | Operation::SetHeater { .. }
                        )
                    })),
            refusal::BATCH,
        )?;
        let unique: BTreeSet<_> = draft.specimens.iter().copied().collect();
        require(
            !draft.specimens.is_empty()
                && draft.specimens.len() <= self.config.instruments_per_bench as usize
                && unique.len() == draft.specimens.len()
                && unique.iter().all(|s| self.specimens.contains_key(s)),
            refusal::BATCH,
        )?;
        require(
            !draft.operations.is_empty()
                && draft.operations.len() <= self.config.maximum_operations,
            refusal::PROCEDURE,
        )?;
        // An empty method: the work's stored name (WORK_BENCH_NAME).
        require(
            draft.method.len() <= 1024
                && draft.purpose.len() <= 4096
                && draft
                    .sample
                    .as_ref()
                    .is_none_or(|s| !s.is_empty() && s.len() <= 64),
            refusal::DESCRIPTION,
        )
    }
    /// Queue a job (not yet started: the host calls `start_ready` in the same
    /// transaction, so a free bench starts it the same day).
    pub fn enqueue(&mut self, draft: JobDraft) -> Result<JobId> {
        self.check_draft(&draft)?;
        let live = self
            .jobs
            .values()
            .filter(|j| matches!(j.status, JobStatus::Queued | JobStatus::Running))
            .count();
        require(live < self.config.maximum_jobs, refusal::QUEUE_LIMIT)?;
        let id = self.next_job;
        self.next_job = id.checked_add(1).ok_or_else(|| error("job ID"))?;
        self.jobs.insert(
            id,
            Job {
                id,
                draft,
                status: JobStatus::Queued,
                waiting: None,
                queued_day: self.day,
                started_day: None,
                expected_day: None,
                completed_day: None,
                timing: None,
                elapsed_seconds: 0.0,
                completed_operations: 0,
                cancel_at_seconds: None,
                plan: None,
                reserved: Meter::default(),
                paid_silver: 0,
                returned: Materials::new(),
                records: Vec::new(),
                panel: None,
                peer: None,
                start_event: None,
                more_events: Vec::new(),
            },
        );
        self.queue.push(id);
        Ok(id)
    }
    /// Queue work done through a tool panel (computed at the request; see
    /// `panel`). It takes any free bench of the laboratory.
    pub fn enqueue_panel(
        &mut self,
        laboratory: LaboratoryId,
        work: PanelWork,
        purpose: String,
    ) -> Result<JobId> {
        self.enqueue_panel_work(laboratory, work, None, purpose)
    }
    /// FIX5: queue carrying a lot from the panel of `work` to the bench of
    /// `peer`. Both panels wait for it.
    pub fn enqueue_transfer(
        &mut self,
        laboratory: LaboratoryId,
        work: PanelWork,
        peer: Peer,
        purpose: String,
    ) -> Result<JobId> {
        self.enqueue_panel_work(laboratory, work, Some(peer), purpose)
    }
    fn enqueue_panel_work(
        &mut self,
        laboratory: LaboratoryId,
        work: PanelWork,
        peer: Option<Peer>,
        purpose: String,
    ) -> Result<JobId> {
        require(
            self.laboratories.contains_key(&laboratory),
            "missing laboratory",
        )?;
        require(
            !work.action.is_empty() && purpose.len() <= 4096,
            refusal::DESCRIPTION,
        )?;
        let method = crate::saved::work_panel_name(&work.panel, &work.action);
        require(
            work.analysis.is_some() || self.panel_pending(&work.panel).is_none(),
            refusal::PANEL_BUSY,
        )?;
        panel::check_transfer(&work.panel, &work.steps()?, peer.as_ref())?;
        if let Some(peer) = &peer {
            require(
                self.panel_pending(&peer.panel).is_none(),
                refusal::PANEL_BUSY,
            )?;
        }
        let draft = JobDraft {
            laboratory,
            bench: 0,
            specimens: Vec::new(),
            samples: Vec::new(),
            sample: None,
            operations: Vec::new(),
            purpose,
            method,
        };
        let live = self
            .jobs
            .values()
            .filter(|j| matches!(j.status, JobStatus::Queued | JobStatus::Running))
            .count();
        require(live < self.config.maximum_jobs, refusal::QUEUE_LIMIT)?;
        let id = self.next_job;
        self.next_job = id.checked_add(1).ok_or_else(|| error("job ID"))?;
        self.jobs.insert(
            id,
            Job {
                id,
                draft,
                status: JobStatus::Queued,
                waiting: None,
                queued_day: self.day,
                started_day: None,
                expected_day: None,
                completed_day: None,
                timing: None,
                elapsed_seconds: 0.0,
                completed_operations: 0,
                cancel_at_seconds: None,
                plan: None,
                reserved: Meter::default(),
                paid_silver: 0,
                returned: Materials::new(),
                records: Vec::new(),
                panel: Some(work),
                peer,
                start_event: None,
                more_events: Vec::new(),
            },
        );
        self.queue.push(id);
        Ok(id)
    }
    /// The panel's unfinished job or undelivered result, if any: the panel
    /// keeps its state (and takes no other work) until it is handed back.
    pub fn panel_pending(&self, panel: &str) -> Option<JobId> {
        self.jobs
            .values()
            .find(|j| {
                matches!(j.status, JobStatus::Queued | JobStatus::Running)
                    && (j
                        .panel
                        .as_ref()
                        .is_some_and(|w| w.panel == panel && w.analysis.is_none())
                        || j.peer.as_ref().is_some_and(|p| p.panel == panel))
            })
            .map(|j| j.id)
            .or_else(|| {
                self.deliveries
                    .iter()
                    .find(|d| d.panel == panel || d.peer.as_ref().is_some_and(|p| p.panel == panel))
                    .map(|d| d.job)
            })
    }
    /// The panel's result to hand back, if one has arrived.
    pub fn delivery(&self, panel: &str) -> Option<&Delivery> {
        self.deliveries.iter().find(|d| d.panel == panel)
    }
    /// The host has put the result into the panel (whose state was `before`).
    pub fn confirm_delivery(&mut self, job: JobId) -> Result<()> {
        let at = self
            .deliveries
            .iter()
            .position(|d| d.job == job)
            .ok_or_else(|| ResearchError::Missing("delivery".into()))?;
        self.deliveries.remove(at);
        Ok(())
    }
    /// Reserve a notebook event for every started bench job that has none
    /// (call right after any command or day, before the player can write a
    /// prediction).
    pub fn bind_start_events(&mut self, mut reserve: impl FnMut() -> Result<u64>) -> Result<()> {
        for j in self.jobs.values_mut() {
            if j.started_day.is_none() {
                continue;
            }
            if j.start_event.is_none() {
                j.start_event = Some(reserve()?);
            }
            // One event per record, consecutive after the first. A job saved
            // before records had events of their own gets the missing ones
            // now (the earliest it can).
            if j.status == JobStatus::Running {
                let slots = j.record_slots()?;
                while j.more_events.len() + 1 < slots {
                    j.more_events.push(reserve()?);
                }
            }
        }
        for o in &mut self.outbox {
            if o.start_event.is_none()
                && let Some(j) = self.jobs.get(&o.job)
            {
                o.start_event = j.record_event(o.index);
            }
        }
        Ok(())
    }
    /// Move a waiting job to `position` of the queue.
    pub fn reorder(&mut self, id: JobId, position: usize) -> Result<()> {
        let old = self
            .queue
            .iter()
            .position(|&x| x == id)
            .ok_or_else(|| error(refusal::NOT_WAITING))?;
        require(position < self.queue.len(), refusal::QUEUE_POSITION)?;
        self.queue.remove(old);
        self.queue.insert(position, id);
        Ok(())
    }
    /// 「先にする」／「後にする」: swap with the nearest waiting job of the same
    /// laboratory before (earlier) or after it.
    pub fn shift(&mut self, id: JobId, earlier: bool) -> Result<()> {
        let at = self
            .queue
            .iter()
            .position(|&x| x == id)
            .ok_or_else(|| error(refusal::NOT_WAITING))?;
        let lab = self.jobs[&id].draft.laboratory;
        let same = |x: &JobId| self.jobs[x].draft.laboratory == lab;
        let other = if earlier {
            self.queue[..at].iter().rposition(same)
        } else {
            self.queue[at + 1..]
                .iter()
                .position(same)
                .map(|p| at + 1 + p)
        }
        .ok_or_else(|| error(refusal::NOTHING_TO_PASS))?;
        self.queue.swap(at, other);
        Ok(())
    }
    /// Why this queued job cannot start now (bench, specimens, people, pay).
    fn blocking(&self, draft: &JobDraft) -> Option<WaitReason> {
        let key = (draft.laboratory, draft.bench);
        let l = &self.laboratories[&draft.laboratory];
        let Some(b) = l.benches.get(&draft.bench) else {
            return Some(WaitReason::Bench);
        };
        if b.running.is_some() {
            return Some(WaitReason::Bench);
        }
        for id in &draft.specimens {
            let Some(s) = self.specimens.get(id) else {
                return Some(WaitReason::SampleElsewhere);
            };
            match (&s.transit, s.bench) {
                (Some(t), _) if t.to == l.region => return Some(WaitReason::SampleInTransit),
                (Some(_), _) => return Some(WaitReason::SampleElsewhere),
                (None, Some(at)) if at == key => {}
                (None, Some(_)) => return Some(WaitReason::SampleElsewhere),
                (None, None) if s.region != l.region => return Some(WaitReason::SampleElsewhere),
                (None, None) => {}
            }
        }
        let occupied: BTreeSet<_> = b.specimens.iter().chain(&draft.specimens).collect();
        if occupied.len() > self.config.instruments_per_bench as usize {
            return Some(WaitReason::Bench);
        }
        if l.running() >= l.researchers as usize {
            return Some(WaitReason::Researchers);
        }
        if !l.wages_paid {
            return Some(WaitReason::Funds);
        }
        None
    }
    /// Start every waiting job that can start, in queue order. Each bench
    /// takes its jobs in FIFO order: a later job never passes an earlier one
    /// for the same bench. RT2: a job that fits in the working day is done at
    /// once.
    pub fn start_ready<A: WorkAccount>(&mut self, account: &mut A) -> Result<()> {
        self.start_ready_with(None, account)
    }
    /// `start_ready` in the command that queued `new`. RT2: if `new` fits in
    /// the working day it is done on the spot, needing no free bench,
    /// researcher or wages, only its specimens; a new job that could be done
    /// now but cannot be carried out or paid for is refused instead of left
    /// waiting.
    pub fn start_ready_with<A: WorkAccount>(
        &mut self,
        new: Option<JobId>,
        account: &mut A,
    ) -> Result<()> {
        let mut seen = BTreeSet::new();
        // Specimens of earlier jobs still waiting.
        let mut held = BTreeSet::new();
        for id in self.queue.clone() {
            let mut draft = self.jobs[&id].draft.clone();
            let panel = self.jobs[&id].panel.clone();
            if panel.is_some() {
                // Any free bench no earlier job is waiting for.
                let l = &self.laboratories[&draft.laboratory];
                draft.bench = l
                    .benches
                    .values()
                    .find(|b| b.running.is_none() && !seen.contains(&(l.id, b.id)))
                    .map_or(0, |b| b.id);
            }
            let mut queued_bench = false;
            let reason = if panel.is_some() {
                let l = &self.laboratories[&draft.laboratory];
                if draft.bench == 0 {
                    Some(WaitReason::Bench)
                } else if l.running() >= l.researchers as usize {
                    Some(WaitReason::Researchers)
                } else if !l.wages_paid {
                    Some(WaitReason::Funds)
                } else {
                    None
                }
            } else if seen.insert((draft.laboratory, draft.bench)) {
                queued_bench = true;
                self.blocking(&draft)
            } else {
                Some(WaitReason::Bench)
            };
            let at_hand = new == Some(id)
                && self.config.same_day_seconds > 0.0
                && (panel.is_some() || self.at_hand(&draft, &held));
            if reason.is_some() && !at_hand {
                held.extend(draft.specimens.iter().copied());
                self.wait(id, reason)?;
                continue;
            }
            // The protocol on the specimens as they are now (D4). A procedure
            // that cannot be carried out waits; it never rolls back the day.
            let planned = self.plan(&draft, panel.as_ref());
            let Ok(Planned {
                plan, timing, need, ..
            }) = planned
            else {
                require(!at_hand, refusal::CONDITIONS)?;
                held.extend(draft.specimens.iter().copied());
                self.wait(id, Some(WaitReason::Conditions))?;
                continue;
            };
            let same_day = self.same_day(&timing);
            if reason.is_some() && !same_day {
                held.extend(draft.specimens.iter().copied());
                self.wait(id, reason)?;
                continue;
            }
            let l = &self.laboratories[&draft.laboratory];
            let drawn: Materials = need
                .iter()
                .filter_map(|(k, &v)| {
                    let have = l.store.get(k).copied().unwrap_or(0.0);
                    (have > 0.0).then(|| (k.clone(), have.min(v)))
                })
                .collect();
            let purchase = materials::subtract(&need, &drawn);
            let paid = if purchase.is_empty() {
                Some(0)
            } else {
                account.purchase(id, l.region, &purchase)?
            };
            let Some(paid) = paid else {
                require(!(at_hand && same_day), refusal::MATERIAL_FUNDS)?;
                held.extend(draft.specimens.iter().copied());
                self.wait(id, Some(WaitReason::Funds))?;
                continue;
            };
            // Work done on the spot may find every bench busy: its specimens
            // then stay where they are and no bench is taken.
            if draft.bench == 0 {
                draft.bench = self.laboratories[&draft.laboratory]
                    .benches
                    .keys()
                    .next()
                    .copied()
                    .ok_or_else(|| error("bench"))?;
            }
            let key = (draft.laboratory, draft.bench);
            let l = self.laboratory_mut(draft.laboratory)?;
            l.store = materials::subtract(&l.store, &drawn);
            let b = l
                .benches
                .get_mut(&draft.bench)
                .ok_or_else(|| error("bench"))?;
            if b.running.is_none() {
                let mut on_bench: BTreeSet<_> = b.specimens.iter().copied().collect();
                on_bench.extend(draft.specimens.iter().copied());
                b.specimens = on_bench.into_iter().collect();
                if !same_day {
                    b.running = Some(id);
                }
                for s in &draft.specimens {
                    self.specimens
                        .get_mut(s)
                        .ok_or_else(|| error("specimen"))?
                        .bench = Some(key);
                }
            }
            let day = self.day;
            let expected = day
                .checked_add(if same_day { 0 } else { timing.days() })
                .ok_or_else(|| error("work end day"))?;
            let total = timing.total_seconds();
            let operations = plan.ends.len();
            self.queue.retain(|&x| x != id);
            let j = self.job_mut(id)?;
            j.draft.bench = draft.bench;
            j.status = JobStatus::Running;
            j.waiting = None;
            j.started_day = Some(day);
            j.expected_day = Some(expected);
            j.timing = Some(timing);
            j.plan = Some(plan);
            j.reserved.record(&need)?;
            j.paid_silver = paid;
            if same_day {
                j.elapsed_seconds = total;
                // Done today: the bench is free for the next job.
                if queued_bench {
                    seen.remove(&key);
                }
                self.settle(id, operations, JobStatus::Completed)?;
                // Work the player was waiting for is announced.
                if new != Some(id) {
                    self.notices.push(WorkNotice::Finished {
                        job: id,
                        laboratory: draft.laboratory,
                        bench: draft.bench,
                        cancelled: false,
                    });
                }
            }
        }
        Ok(())
    }
    /// RT2: done on the spot (the whole time fits in the working day and no
    /// pilot has to reach its steady state).
    fn same_day(&self, timing: &TimeBreakdown) -> bool {
        self.config.same_day_seconds > 0.0
            && timing.startup_seconds == 0.0
            && timing.total_seconds() <= self.config.same_day_seconds
    }
    /// RT2: the bench draft's specimens can be taken up now: here, not
    /// travelling, in no running job or earlier waiting one, and (on a free
    /// bench) within its glassware.
    fn at_hand(&self, draft: &JobDraft, held: &BTreeSet<SpecimenId>) -> bool {
        let l = &self.laboratories[&draft.laboratory];
        let Some(b) = l.benches.get(&draft.bench) else {
            return false;
        };
        let here = draft.specimens.iter().all(|id| {
            !held.contains(id)
                && self.specimens.get(id).is_some_and(|s| {
                    s.transit.is_none()
                        && match s.bench {
                            Some(at) => at == (draft.laboratory, draft.bench),
                            None => s.region == l.region,
                        }
                })
                && !self
                    .jobs
                    .values()
                    .any(|j| j.status == JobStatus::Running && j.draft.specimens.contains(id))
        });
        let occupied: BTreeSet<_> = b.specimens.iter().chain(&draft.specimens).collect();
        here && (b.running.is_some()
            || occupied.len() <= self.config.instruments_per_bench as usize)
    }
    /// Change the working day; 0 puts every request in the queue (the tests
    /// of the waiting screens use this).
    pub fn set_same_day_seconds(&mut self, seconds: f64) -> Result<()> {
        let mut config = self.config.clone();
        config.same_day_seconds = seconds;
        config.validate()?;
        self.config = config;
        Ok(())
    }

    /// RT2: a save from before it may hold running work that is now done on
    /// the spot: it ends today. Returns how many jobs ended.
    pub fn finish_same_day(&mut self) -> Result<usize> {
        let ready: Vec<_> = self
            .jobs
            .values()
            .filter(|j| {
                j.status == JobStatus::Running
                    && j.cancel_at_seconds.is_none()
                    && j.timing.as_ref().is_some_and(|t| self.same_day(t))
            })
            .map(|j| j.id)
            .collect();
        for &id in &ready {
            let day = self.day;
            let j = self.job_mut(id)?;
            let operations = j.plan.as_ref().ok_or_else(|| error("plan"))?.ends.len();
            j.elapsed_seconds = j.timing.as_ref().map_or(0.0, TimeBreakdown::total_seconds);
            j.expected_day = Some(day);
            let (laboratory, bench) = (j.draft.laboratory, j.draft.bench);
            self.settle(id, operations, JobStatus::Completed)?;
            self.notices.push(WorkNotice::Finished {
                job: id,
                laboratory,
                bench,
                cancelled: false,
            });
        }
        Ok(ready.len())
    }
    fn wait(&mut self, id: JobId, reason: Option<WaitReason>) -> Result<()> {
        let j = self.job_mut(id)?;
        let newly_short = reason == Some(WaitReason::Funds) && j.waiting != reason;
        j.waiting = reason;
        if newly_short {
            self.notices.push(WorkNotice::NoFunds { job: id });
        }
        Ok(())
    }
    /// What `draft` would take if it started now (nothing changes). Only what
    /// the player knows enters: drying, evaporating, bath heating and
    /// filtering, which depend on the specimen's true water and liquid, are
    /// left out and `minimum` is set (RT1c 追加).
    pub fn estimate(&self, draft: &JobDraft) -> Result<Estimate> {
        self.check_draft(draft)?;
        self.estimate_planned(draft, None)
    }
    /// The estimate of panel work before it is requested.
    pub fn estimate_panel(&self, laboratory: LaboratoryId, work: &PanelWork) -> Result<Estimate> {
        require(
            self.laboratories.contains_key(&laboratory),
            "missing laboratory",
        )?;
        let draft = JobDraft {
            laboratory,
            bench: 0,
            specimens: Vec::new(),
            samples: Vec::new(),
            sample: None,
            operations: Vec::new(),
            purpose: String::new(),
            method: "estimate".into(),
        };
        self.estimate_planned(&draft, Some(work))
    }
    fn estimate_planned(&self, draft: &JobDraft, panel: Option<&PanelWork>) -> Result<Estimate> {
        let planned = self.plan(draft, panel)?;
        let store = &self.laboratories[&draft.laboratory].store;
        let after_pending_work = draft.specimens.iter().any(|s| {
            self.specimen_view(*s).is_some_and(|v| v.in_use)
                || self
                    .queue
                    .iter()
                    .any(|q| self.jobs[q].draft.specimens.contains(s))
        });
        // Panel work has no specimens here; it waits for no one.
        let at_hand = panel.is_some() || {
            let held = self
                .queue
                .iter()
                .flat_map(|q| self.jobs[q].draft.specimens.iter().copied())
                .collect();
            self.at_hand(draft, &held)
        };
        Ok(Estimate {
            at_hand,
            // RT2: 0 when it would be done on the spot.
            days: if at_hand && self.same_day(&planned.known) {
                0
            } else {
                planned.known.days()
            },
            timing: planned.known,
            purchase: materials::subtract(&planned.known_need, store),
            after_pending_work,
            minimum: planned.minimum,
        })
    }
    /// The day boundary, after the host's factories, freight and environment
    /// (AGENTS.md 5.3: every laboratory, whichever region is on screen):
    /// specimens arrive; running jobs advance a day and settle, writing their
    /// records to the outbox; wages are paid; free benches start their next
    /// jobs.
    pub fn advance_day<A: WorkAccount>(&mut self, day: u64, account: &mut A) -> Result<()> {
        require(
            self.day.checked_add(1) == Some(day),
            "nonconsecutive research day",
        )?;
        self.day = day;
        for s in self.specimens.values_mut() {
            if let Some(t) = &s.transit
                && t.arrival_day <= day
            {
                s.region = t.to;
                s.transit = None;
            }
        }
        let running: Vec<_> = self
            .jobs
            .values()
            .filter(|j| j.status == JobStatus::Running)
            .map(|j| j.id)
            .collect();
        for id in running {
            let j = self.job_mut(id)?;
            let total = j.timing.as_ref().map_or(0.0, TimeBreakdown::total_seconds);
            let stop = j.cancel_at_seconds.unwrap_or(total);
            j.elapsed_seconds = (j.elapsed_seconds + DAY_SECONDS).min(stop);
            if j.elapsed_seconds >= stop {
                let cancelled = j.cancel_at_seconds.is_some();
                let ends = &j.plan.as_ref().ok_or_else(|| error("plan"))?.ends;
                let prefix = ends.iter().filter(|&&e| e <= stop).count();
                let status = if cancelled {
                    JobStatus::Cancelled
                } else {
                    JobStatus::Completed
                };
                self.settle(id, prefix, status)?;
                if let Some(j) = self.jobs.get(&id) {
                    self.notices.push(WorkNotice::Finished {
                        job: id,
                        laboratory: j.draft.laboratory,
                        bench: j.draft.bench,
                        cancelled,
                    });
                }
            }
        }
        let wage = self.config.daily_wage;
        for l in self.laboratories.values_mut() {
            let amount = u64::from(l.researchers)
                .checked_mul(wage)
                .ok_or_else(|| error("wage overflow"))?;
            l.wages_paid = amount == 0 || account.wages(l.id, l.region, amount)?;
        }
        self.start_ready(account)
    }
    /// Cancel a job (D7). Waiting: nothing was bought or taken. Running: the
    /// job stops at the next operation boundary (an operation in progress is
    /// finished, never rolled back); observations up to there are recorded,
    /// used materials are not returned and the unused reservation goes back
    /// to the laboratory's store.
    pub fn cancel(&mut self, id: JobId) -> Result<()> {
        let j = self
            .jobs
            .get(&id)
            .ok_or_else(|| ResearchError::Missing("job".into()))?;
        match j.status {
            JobStatus::Queued => {
                self.queue.retain(|&x| x != id);
                let day = self.day;
                // RES3b: the water bench is told the water was never used.
                if j.panel.as_ref().is_some_and(|w| w.analysis.is_some()) {
                    self.analysis_results.push(AnalysisResult {
                        job: id,
                        completed_day: day,
                        cancelled: true,
                        result: None,
                    });
                }
                let j = self.job_mut(id)?;
                j.status = JobStatus::Cancelled;
                j.completed_day = Some(day);
                j.waiting = None;
                self.prune_history();
                Ok(())
            }
            JobStatus::Running => {
                require(j.cancel_at_seconds.is_none(), refusal::ALREADY_STOPPING)?;
                let plan = j.plan.as_ref().ok_or_else(|| error("plan"))?;
                let total = j
                    .timing
                    .as_ref()
                    .ok_or_else(|| error("timing"))?
                    .total_seconds();
                let done = plan
                    .ends
                    .iter()
                    .filter(|&&e| e <= j.elapsed_seconds)
                    .count();
                // Where the work may stop: after any operation, or for panel
                // work only where the panel has a state (its checkpoints).
                let boundaries: Vec<usize> = match &j.panel {
                    None => (0..=plan.ends.len()).collect(),
                    Some(w) => std::iter::once(0)
                        .chain(w.checkpoints.iter().map(|c| c.operations))
                        .collect(),
                };
                if done < plan.ends.len()
                    && boundaries.contains(&done)
                    && j.elapsed_seconds <= plan.starts[done]
                {
                    // The next segment has not begun: stop now.
                    return self.settle(id, done, JobStatus::Cancelled);
                }
                let stop = boundaries
                    .iter()
                    .find(|&&b| b > done)
                    .and_then(|&b| plan.ends.get(b - 1))
                    .copied()
                    .unwrap_or(total);
                let started = j.started_day.ok_or_else(|| error("start day"))?;
                let j = self.job_mut(id)?;
                j.cancel_at_seconds = Some(stop);
                j.expected_day = Some(
                    started
                        .checked_add(days_for(stop))
                        .ok_or_else(|| error("work end day"))?,
                );
                Ok(())
            }
            JobStatus::Completed | JobStatus::Cancelled => Err(error(refusal::SETTLED)),
        }
    }
    /// Commit the first `prefix` operations of a running job: the specimens'
    /// new states, the records (to the outbox), the materials used (from the
    /// reservation; the rest to the store) and a free bench.
    fn settle(&mut self, id: JobId, prefix: usize, status: JobStatus) -> Result<()> {
        let j = &self.jobs[&id];
        let draft = j.draft.clone();
        let started = j.started_day.ok_or_else(|| error("start day"))?;
        let mut plan = j.plan.clone().ok_or_else(|| error("plan"))?;
        let reserved = j.reserved.totals().clone();
        if let Some(work) = j.panel.clone() {
            return self.settle_panel(id, &work, prefix, status, &reserved);
        }
        let operations = expanded(&draft)?;
        let mut artifacts = Vec::new();
        let returned = if prefix == operations.len() {
            // As planned at the start: every reserved material was used.
            for s in &draft.specimens {
                let from = self.specimens[s].artifact.steps.len();
                let record = plan.planned.remove(s).ok_or_else(|| error("plan"))?;
                artifacts.push((from, record));
            }
            Materials::new()
        } else {
            // Stopped early: the specimens as the first `prefix` operations
            // leave them (the same replay, so the same readings).
            let mut states = Vec::new();
            for s in &draft.specimens {
                let origin = &self.specimens[s].artifact;
                let mut lab = Lab::replay(origin).map_err(error)?;
                let mut stages = Vec::with_capacity(prefix);
                for op in &operations[..prefix] {
                    lab.execute(op.clone()).map_err(error)?;
                    stages.push(lab.state().clone());
                }
                artifacts.push((origin.steps.len(), lab.record()));
                states.push(stages);
            }
            let runs: Vec<_> = draft
                .specimens
                .iter()
                .zip(&artifacts)
                .zip(&states)
                .map(|((s, (from, record)), stages)| materials::Run {
                    before: &self.specimens[s].artifact.final_state,
                    stages,
                    steps: &record.steps[*from..],
                })
                .collect();
            let consumed = materials::usage(&runs, &self.config.materials)?;
            materials::subtract(&reserved, &consumed)
        };
        let day = self.day;
        let events: Vec<_> = (0..draft.specimens.len())
            .map(|i| self.jobs[&id].record_event(i))
            .collect();
        for (index, (s, (from, record))) in draft.specimens.iter().zip(artifacts).enumerate() {
            if prefix > 0 {
                let history = crate::record::player_steps(&record.steps);
                let lineage = crate::verification::record_lineage(record.seed, &history, from)?;
                let steps = history[from..].to_vec();
                let mut note = NotebookRecord::from_player_steps(
                    RecordMetadata {
                        // Assigned when published into the notebook.
                        id: RecordId(0),
                        date: GameDateTime {
                            day: started,
                            second_of_day: 0,
                        },
                        purpose: draft.purpose.clone(),
                        method: if draft.method.trim().is_empty() {
                            crate::saved::work_bench_name(
                                *s,
                                draft.samples.len().max(1),
                                draft.operations.len(),
                            )
                        } else {
                            draft.method.clone()
                        },
                        // Stored original 「試料 {specimen}」 (saved_text.gd).
                        aliquot: format!("{}{s}", crate::saved::WORK_SPECIMEN),
                        conditions: BTreeMap::new(),
                        notes: String::new(),
                    },
                    steps,
                )?;
                note.lineage = Some(lineage);
                self.outbox.push(Outgoing {
                    job: id,
                    specimen: *s,
                    started_day: started,
                    completed_day: day,
                    cancelled: status == JobStatus::Cancelled,
                    start_event: events[index],
                    index,
                    record: note,
                });
            }
            self.specimens
                .get_mut(s)
                .ok_or_else(|| error("specimen"))?
                .artifact = record;
        }
        let l = self.laboratory_mut(draft.laboratory)?;
        materials::add_into(&mut l.store, &returned);
        let b = l
            .benches
            .get_mut(&draft.bench)
            .ok_or_else(|| error("bench"))?;
        // RT2: work done on the spot holds no bench.
        if b.running == Some(id) {
            b.running = None;
        }
        let j = self.job_mut(id)?;
        j.status = status;
        j.completed_day = Some(day);
        j.completed_operations = prefix;
        j.returned = returned;
        j.plan = None;
        self.prune_history();
        Ok(())
    }
    /// Settle panel work: the state the panel reached (its checkpoint) waits
    /// to be handed back; unused materials go to the store.
    fn settle_panel(
        &mut self,
        id: JobId,
        work: &PanelWork,
        prefix: usize,
        status: JobStatus,
        reserved: &Materials,
    ) -> Result<()> {
        if let Some(analysis) = &work.analysis {
            return self.settle_analysis(id, work, analysis, prefix, status, reserved);
        }
        let steps = work.steps()?;
        let (consumed, _, _) = panel::usage(&steps, prefix, &self.config)?;
        let returned = materials::subtract(reserved, &consumed);
        let day = self.day;
        let job = &self.jobs[&id];
        let lab = job.draft.laboratory;
        let bench = job.draft.bench;
        let method = job.draft.method.clone();
        let peer_panel = job.peer.as_ref().map(|p| p.panel.clone());
        let started = job.started_day.ok_or_else(|| error("start day"))?;
        let (first_event, more_events) = (job.start_event, job.more_events.clone());
        // RT1b-3: the observations reach the notebook on the day, like the
        // bench's (one record per experiment the action carried out); the
        // panel's own 「ノートに記録」 adds its study's notes.
        let mut groups: Vec<Group<'_>> = Vec::new();
        for s in &steps[..prefix.min(steps.len())] {
            let mut operation = PlayerOperation::from(&s.step.operation);
            // FIX6: a transfer records the bench it left and the one it reached.
            if let PlayerOperation::HandOverLot {
                source,
                destination,
                ..
            } = &mut operation
            {
                *source = Some(work.panel.clone());
                destination.clone_from(&peer_panel);
            }
            let step = NotebookStep {
                operation,
                report: s.step.result.player_view(),
            };
            // ELEC2c, ORG1d-2: a salt cell record names the anode it ran
            // with, a dyeing record its cloth, mordant and dyestuff.
            let detail = panel::step_detail(&s.step.operation, &s.before, &s.after, &s.step.result);
            match groups.last_mut() {
                Some(group) if group.record == s.record => {
                    if let Some(sample) = &s.sample {
                        group.lineage.steps.insert(group.list.len(), sample.clone());
                    }
                    group.list.push(step);
                    group.ops.push(&s.step.operation);
                    group.details.extend(detail);
                }
                _ => {
                    let mut lineage = crate::verification::RecordLineage::default();
                    if let Some(sample) = &s.sample {
                        lineage.steps.insert(0, sample.clone());
                    }
                    groups.push(Group {
                        record: s.record,
                        list: vec![step],
                        ops: vec![&s.step.operation],
                        details: detail.into_iter().collect(),
                        lineage,
                    })
                }
            }
        }
        for (
            index,
            Group {
                list,
                ops,
                details,
                lineage,
                ..
            },
        ) in groups.into_iter().enumerate()
        {
            // MET1c: a metallurgy record names its run (「るつぼ炉（…）」).
            let method =
                panel::record_method(&work.panel, &ops, &details).unwrap_or_else(|| method.clone());
            let mut note = NotebookRecord::from_player_steps(
                RecordMetadata {
                    id: RecordId(0),
                    date: GameDateTime {
                        day: started,
                        second_of_day: 0,
                    },
                    purpose: String::new(),
                    method: method.clone(),
                    aliquot: method.clone(),
                    conditions: BTreeMap::new(),
                    notes: String::new(),
                },
                list,
            )?;
            note.lineage = Some(lineage);
            self.outbox.push(Outgoing {
                job: id,
                specimen: 0,
                started_day: started,
                completed_day: day,
                cancelled: status == JobStatus::Cancelled,
                start_event: if index == 0 {
                    first_event
                } else {
                    more_events.get(index - 1).copied()
                },
                index,
                record: note,
            });
        }
        let peer = self.jobs[&id].peer.as_ref().map(|p| PeerDelivery {
            panel: p.panel.clone(),
            before: p.before.clone(),
            after: work.reached(prefix).map(|_| p.after.clone()),
        });
        self.deliveries.push(Delivery {
            peer,
            job: id,
            panel: work.panel.clone(),
            before: work.before.clone(),
            after: work.reached(prefix).map(|c| c.after.clone()),
            completed_day: day,
            cancelled: status == JobStatus::Cancelled,
        });
        let l = self.laboratory_mut(lab)?;
        materials::add_into(&mut l.store, &returned);
        if let Some(b) = l.benches.get_mut(&bench)
            && b.running == Some(id)
        {
            b.running = None;
        }
        let j = self.job_mut(id)?;
        j.status = status;
        j.completed_day = Some(day);
        j.completed_operations = work.reached(prefix).map_or(0, |c| c.operations);
        j.returned = returned;
        j.plan = None;
        self.prune_history();
        Ok(())
    }
    /// RES3b: the end of an analysis job. Done (`prefix` 1): everything it
    /// reserved is used, the record goes to the outbox and the readings to
    /// the water bench. Stopped before it began: the reservation goes back
    /// to the store and the bench is told nothing was used.
    fn settle_analysis(
        &mut self,
        id: JobId,
        work: &PanelWork,
        analysis: &AnalysisPlan,
        prefix: usize,
        status: JobStatus,
        reserved: &Materials,
    ) -> Result<()> {
        let done = prefix >= 1;
        let returned = if done {
            Materials::new()
        } else {
            reserved.clone()
        };
        let day = self.day;
        let job = &self.jobs[&id];
        let lab = job.draft.laboratory;
        let bench = job.draft.bench;
        let started = job.started_day.ok_or_else(|| error("start day"))?;
        if done {
            let mut record = analysis.record.clone();
            record.metadata.id = RecordId(0);
            record.metadata.date = GameDateTime {
                day: started,
                second_of_day: 0,
            };
            self.outbox.push(Outgoing {
                job: id,
                specimen: 0,
                started_day: started,
                completed_day: day,
                cancelled: status == JobStatus::Cancelled,
                start_event: job.start_event,
                index: 0,
                record,
            });
        }
        self.analysis_results.push(AnalysisResult {
            job: id,
            completed_day: day,
            cancelled: status == JobStatus::Cancelled,
            result: done
                .then(|| work.reached(prefix).map(|c| c.after.clone()))
                .flatten(),
        });
        let l = self.laboratory_mut(lab)?;
        materials::add_into(&mut l.store, &returned);
        if let Some(b) = l.benches.get_mut(&bench)
            && b.running == Some(id)
        {
            b.running = None;
        }
        let j = self.job_mut(id)?;
        j.status = status;
        j.completed_day = Some(day);
        j.completed_operations = usize::from(done);
        j.returned = returned;
        j.plan = None;
        self.prune_history();
        Ok(())
    }
    /// Keep the newest `maximum_history` settled jobs.
    fn prune_history(&mut self) {
        let settled: Vec<_> = self
            .jobs
            .values()
            .filter(|j| matches!(j.status, JobStatus::Completed | JobStatus::Cancelled))
            .map(|j| j.id)
            .collect();
        let excess = settled.len().saturating_sub(self.config.maximum_history);
        for id in &settled[..excess] {
            self.jobs.remove(id);
        }
    }
    /// Write the finished jobs' records into the player's notebook, once.
    /// The caller commits the notebook and this state together.
    pub fn publish(&mut self, notebook: &mut Notebook) -> Result<Vec<RecordId>> {
        let mut next = notebook
            .records()
            .map(|r| r.metadata.id.0)
            .max()
            .unwrap_or(0);
        let mut ids = Vec::new();
        // Events given to the records of each job in this publication.
        let mut taken: BTreeSet<(JobId, u64)> = BTreeSet::new();
        for o in std::mem::take(&mut self.outbox) {
            next = next.checked_add(1).ok_or_else(|| error("record ID"))?;
            let id = RecordId(next);
            let mut record = o.record;
            record.metadata.id = id;
            match o.start_event {
                // A save from before records had events of their own holds
                // several records of one job at its one event: the later
                // ones take new events (the day no longer stops there).
                Some(event) if !taken.insert((o.job, event)) => notebook.insert_record(record)?,
                Some(event) => notebook.insert_record_at(record, event)?,
                None => notebook.insert_record(record)?,
            }
            self.published.insert(
                id,
                RecordDates {
                    job: o.job,
                    specimen: o.specimen,
                    started_day: o.started_day,
                    completed_day: o.completed_day,
                    cancelled: o.cancelled,
                },
            );
            if let Some(j) = self.jobs.get_mut(&o.job) {
                j.records.push(id);
            }
            ids.push(id);
        }
        Ok(ids)
    }
    fn job_mut(&mut self, id: JobId) -> Result<&mut Job> {
        self.jobs
            .get_mut(&id)
            .ok_or_else(|| ResearchError::Missing("job".into()))
    }
    /// Execute the procedure on each specimen (isolated replays; nothing is
    /// committed) and derive the schedule and the cumulative materials.
    /// Measurement noise is each specimen's own seeded series and history,
    /// so neither the queue order nor another laboratory changes a result.
    fn plan(&self, draft: &JobDraft, panel: Option<&PanelWork>) -> Result<Planned> {
        if let Some(work) = panel
            && let Some(analysis) = &work.analysis
        {
            work.validate()?;
            let part = time::OperationTime {
                physical_seconds: analysis.seconds,
                handling_seconds: 0.0,
                analysis_seconds: 0.0,
                hidden_seconds: 0.0,
                pilot_residence_seconds: None,
                sources: vec![TimeSource {
                    classification: time::PROVISIONAL.into(),
                    source: "RES3b: the time of a water analysis (evaporating, boiling, standing, the titration), docs/process/RES3.md".into(),
                }],
            };
            let schedule = time::schedule(&[vec![part]], &self.config.time)?;
            return Ok(Planned {
                plan: Plan {
                    starts: schedule.starts,
                    ends: schedule.ends,
                    planned: BTreeMap::new(),
                },
                timing: schedule.timing,
                need: analysis.materials.clone(),
                known: schedule.known,
                known_need: analysis.materials.clone(),
                minimum: false,
            });
        }
        if let Some(work) = panel {
            let steps = work.steps()?;
            let (parts, (need, known_need, hidden_heat)) = panel::plan_steps(&steps, &self.config)?;
            let schedule = time::schedule(&[parts], &self.config.time)?;
            return Ok(Planned {
                plan: Plan {
                    starts: schedule.starts,
                    ends: schedule.ends,
                    planned: BTreeMap::new(),
                },
                timing: schedule.timing,
                need,
                known: schedule.known,
                known_need,
                minimum: schedule.hidden || hidden_heat,
            });
        }
        // UI3: the same bench work on the same specimens planned before
        // (the estimate while drafting, a start prepared off the main
        // thread) is not carried out again.
        let memo = PlanMemo::key(self, draft);
        if let Some(planned) = memo.as_ref().and_then(|key| key.hit(self, draft)) {
            return Ok(planned);
        }
        let planned = self.plan_bench(draft)?;
        if let Some(key) = memo {
            key.store(self, draft, &planned);
        }
        Ok(planned)
    }
    /// `plan` of bench work, carried out.
    fn plan_bench(&self, draft: &JobDraft) -> Result<Planned> {
        let operations = expanded(draft)?;
        let block = draft.operations.len();
        let lanes = draft.samples.len().max(1);
        let mut per_specimen = Vec::new();
        let mut finals = Vec::new();
        for s in &draft.specimens {
            let origin = &self
                .specimens
                .get(s)
                .ok_or_else(|| ResearchError::Missing("specimen".into()))?
                .artifact;
            let mut lab = Lab::replay(origin).map_err(error)?;
            let mut parts = Vec::new();
            let mut stages = Vec::new();
            for op in &operations {
                let before = lab.state().clone();
                let result = lab.execute(op.clone()).map_err(error)?;
                parts.push(operation_time(
                    op,
                    &before,
                    lab.manifest(),
                    &result,
                    &self.config.time,
                )?);
                stages.push(lab.state().clone());
            }
            if lanes > 1 {
                // Sample vessels side by side on one bench: the standing and
                // heating of the same step overlap (counted once, with the
                // first sample), the handling of each sample does not. The
                // samples are worked in turn, so stop points stay in order.
                for k in 0..block {
                    let physical = (0..lanes)
                        .map(|i| parts[i * block + k].physical_seconds)
                        .fold(0.0_f64, f64::max);
                    let hidden = (0..lanes)
                        .map(|i| parts[i * block + k].hidden_seconds)
                        .fold(0.0_f64, f64::max);
                    for i in 0..lanes {
                        let p = &mut parts[i * block + k];
                        p.physical_seconds = if i == 0 { physical } else { 0.0 };
                        p.hidden_seconds = if i == 0 { hidden } else { 0.0 };
                    }
                }
            }
            per_specimen.push(parts);
            finals.push((*s, origin, stages, lab.record()));
        }
        let schedule = time::schedule(&per_specimen, &self.config.time)?;
        let runs: Vec<_> = finals
            .iter()
            .map(|(_, origin, stages, record)| materials::Run {
                before: &origin.final_state,
                stages,
                steps: &record.steps[origin.steps.len()..],
            })
            .collect();
        let need = materials::usage(&runs, &self.config.materials)?;
        let (known_need, hidden_heat) = materials::known_usage(&runs, &self.config.materials)?;
        drop(runs);
        Ok(Planned {
            plan: Plan {
                starts: schedule.starts,
                ends: schedule.ends,
                planned: finals.into_iter().map(|(s, _, _, r)| (s, r)).collect(),
            },
            timing: schedule.timing,
            need,
            known: schedule.known,
            known_need,
            minimum: schedule.hidden || hidden_heat,
        })
    }
    /// Structural checks (cheap; every command and the host's validation).
    pub fn validate(&self) -> Result<()> {
        self.config.validate()?;
        require(
            self.schema == 1
                && self.day > 0
                && self.laboratories.len() <= self.config.maximum_laboratories
                && self.specimens.len() <= self.config.maximum_specimens
                && self.outbox.len() <= 1 << 20
                && self.published.len() <= 1 << 24,
            "research state schema/limits",
        )?;
        require(
            self.next_job > self.jobs.keys().next_back().copied().unwrap_or(0)
                && self.next_laboratory
                    > self.laboratories.keys().next_back().copied().unwrap_or(0)
                && self.next_specimen > self.specimens.keys().next_back().copied().unwrap_or(0),
            "research next ID",
        )?;
        let central: Vec<_> = self
            .laboratories
            .values()
            .filter(|l| l.kind == LaboratoryKind::Central)
            .collect();
        require(
            central.len() == 1
                && central[0].id == CENTRAL_LABORATORY
                && central[0].region == CENTRAL_REGION
                && central[0].site == 0,
            "central laboratory",
        )?;
        let mut sites = BTreeSet::new();
        for (&id, l) in &self.laboratories {
            require(
                id == l.id
                    && l.region > 0
                    && (l.kind == LaboratoryKind::Central || sites.insert((l.region, l.site)))
                    && !l.benches.is_empty()
                    && l.benches.len() <= self.config.maximum_benches as usize
                    && l.researchers <= self.config.maximum_researchers
                    && l.running() <= l.researchers as usize,
                "laboratory state",
            )?;
            materials::valid_materials(&l.store)?;
            for (&n, b) in &l.benches {
                require(
                    n == b.id
                        && n > 0
                        && b.specimens.len() <= self.config.instruments_per_bench as usize
                        && b.specimens.windows(2).all(|w| w[0] < w[1]),
                    "bench state",
                )?;
                for s in &b.specimens {
                    require(
                        self.specimens.get(s).is_some_and(|s| {
                            s.bench == Some((id, n)) && s.region == l.region && s.transit.is_none()
                        }),
                        "bench custody",
                    )?;
                }
                if let Some(job) = b.running {
                    require(
                        self.jobs.get(&job).is_some_and(|j| {
                            j.status == JobStatus::Running
                                && j.draft.laboratory == id
                                && j.draft.bench == n
                                && j.draft.specimens.iter().all(|s| b.specimens.contains(s))
                        }),
                        "running bench",
                    )?;
                }
            }
        }
        for (&id, s) in &self.specimens {
            require(id > 0 && s.region > 0, "specimen")?;
            if let Some((l, b)) = s.bench {
                require(
                    self.laboratories
                        .get(&l)
                        .and_then(|l| l.benches.get(&b))
                        .is_some_and(|b| b.specimens.contains(&id)),
                    "specimen custody",
                )?;
            }
            if let Some(t) = &s.transit {
                require(
                    s.bench.is_none() && t.to > 0 && t.to != s.region && t.arrival_day > self.day,
                    "specimen transit",
                )?;
            }
        }
        let queued: BTreeSet<_> = self.queue.iter().copied().collect();
        require(queued.len() == self.queue.len(), "duplicate queue entry")?;
        let mut live = 0;
        let mut settled = 0;
        for (&id, j) in &self.jobs {
            self.validate_job(id, j, queued.contains(&id))?;
            if matches!(j.status, JobStatus::Queued | JobStatus::Running) {
                live += 1;
            } else {
                settled += 1;
            }
        }
        require(
            live <= self.config.maximum_jobs && settled <= self.config.maximum_history,
            "work job limits",
        )?;
        for o in &self.outbox {
            o.record.validate()?;
            require(
                o.job > 0
                    && o.job < self.next_job
                    && o.specimen < self.next_specimen
                    && o.started_day > 0
                    && o.started_day <= o.completed_day
                    && o.completed_day <= self.day
                    && o.record.metadata.id == RecordId(0)
                    && o.record.metadata.date.day == o.started_day,
                "research outbox",
            )?;
        }
        let held: Vec<_> = self
            .deliveries
            .iter()
            .flat_map(|d| std::iter::once(&d.panel).chain(d.peer.iter().map(|p| &p.panel)))
            .collect();
        let panels: BTreeSet<_> = held.iter().collect();
        require(
            panels.len() == held.len()
                && self.deliveries.iter().all(|d| {
                    PANELS.contains(&d.panel.as_str())
                        && d.job < self.next_job
                        && d.completed_day <= self.day
                        && d.before.len() <= MAXIMUM_PANEL_BYTES
                        && d.after
                            .as_ref()
                            .is_none_or(|a| a.len() <= MAXIMUM_PANEL_BYTES)
                        && d.peer.as_ref().is_none_or(|p| {
                            PANELS.contains(&p.panel.as_str())
                                && p.before.len() <= MAXIMUM_PANEL_BYTES
                                && p.after.is_some() == d.after.is_some()
                                && p.after
                                    .as_ref()
                                    .is_none_or(|a| a.len() <= MAXIMUM_PANEL_BYTES)
                        })
                }),
            "panel deliveries",
        )?;
        require(
            self.analysis_results.len() <= self.config.maximum_specimens
                && self.analysis_results.iter().all(|r| {
                    r.job < self.next_job
                        && r.completed_day <= self.day
                        && r.result.as_ref().is_none_or(|x| x.len() <= 4096)
                }),
            "analysis results",
        )?;
        for (id, d) in &self.published {
            require(
                id.0 > 0
                    && d.job < self.next_job
                    && d.started_day > 0
                    && d.started_day <= d.completed_day
                    && d.completed_day <= self.day,
                "published research record",
            )?;
        }
        Ok(())
    }
    fn validate_job(&self, id: JobId, j: &Job, queued: bool) -> Result<()> {
        let d = &j.draft;
        let unique: BTreeSet<_> = d.specimens.iter().copied().collect();
        // Operations the job carries out (with its sample vessels, or the
        // panel work's whole count).
        let n = match &j.panel {
            Some(w) => {
                w.validate()?;
                require(
                    d.specimens.is_empty() && d.samples.is_empty() && d.operations.is_empty(),
                    "panel job draft",
                )?;
                w.checkpoints.last().map_or(0, |c| c.operations)
            }
            None => {
                let names: BTreeSet<_> = d.samples.iter().collect();
                require(
                    !d.specimens.is_empty()
                        && d.specimens.len() <= self.config.instruments_per_bench as usize
                        && unique.len() == d.specimens.len()
                        && !d.operations.is_empty()
                        && (d.samples.is_empty()
                            || (d.specimens.len() == 1
                                && names.len() == d.samples.len()
                                && d.samples.len() <= self.config.instruments_per_bench as usize)),
                    "job batch",
                )?;
                d.operations.len() * d.samples.len().max(1)
            }
        };
        let bench_ok = self.laboratories.get(&d.laboratory).is_some_and(|l| {
            l.benches.contains_key(&d.bench)
                || (j.panel.is_some() && d.bench == 0 && j.started_day.is_none())
        });
        require(
            id == j.id
                && bench_ok
                && n <= self.config.maximum_operations * self.config.instruments_per_bench as usize
                && d.method.len() <= 1024
                && d.purpose.len() <= 4096
                && j.queued_day > 0
                && j.queued_day <= self.day
                && j.elapsed_seconds.is_finite()
                && j.elapsed_seconds >= 0.0
                && j.completed_operations <= n
                && j.records.iter().all(|r| self.published.contains_key(r))
                && queued == (j.status == JobStatus::Queued),
            "job state",
        )?;
        j.reserved.validate()?;
        materials::valid_materials(&j.returned)?;
        let fresh = j.started_day.is_none()
            && j.expected_day.is_none()
            && j.timing.is_none()
            && j.plan.is_none()
            && j.elapsed_seconds == 0.0
            && j.completed_operations == 0
            && j.cancel_at_seconds.is_none()
            && j.reserved.totals().is_empty()
            && j.paid_silver == 0
            && j.returned.is_empty()
            && j.records.is_empty();
        match j.status {
            JobStatus::Queued => require(fresh && j.completed_day.is_none(), "queued job"),
            JobStatus::Cancelled if j.started_day.is_none() => require(
                fresh
                    && j.waiting.is_none()
                    && j.completed_day
                        .is_some_and(|c| c >= j.queued_day && c <= self.day),
                "job cancelled before it started",
            ),
            JobStatus::Running => {
                let start = j.started_day.ok_or_else(|| error("start day"))?;
                let timing = j.timing.as_ref().ok_or_else(|| error("timing"))?;
                timing.validate()?;
                let plan = j.plan.as_ref().ok_or_else(|| error("plan"))?;
                let total = timing.total_seconds();
                let stop = j.cancel_at_seconds.unwrap_or(total);
                require(
                    start >= j.queued_day
                        && start <= self.day
                        && j.completed_day.is_none()
                        && j.waiting.is_none()
                        && j.completed_operations == 0
                        && j.returned.is_empty()
                        && j.records.is_empty()
                        && plan.ends.len() == n
                        && plan.starts.len() == n
                        && plan
                            .starts
                            .iter()
                            .zip(&plan.ends)
                            .all(|(s, e)| s.is_finite() && *s >= 0.0 && s <= e)
                        && plan.ends.windows(2).all(|w| w[0] <= w[1])
                        && plan.ends[n - 1] <= total
                        && stop.is_finite()
                        && stop > 0.0
                        && stop <= total
                        && (j.cancel_at_seconds.is_none()
                            || stop == total
                            || plan.ends.contains(&stop))
                        // A day passes 86 400 s; settled jobs leave the list.
                        && j.elapsed_seconds == DAY_SECONDS * (self.day - start) as f64
                        && j.elapsed_seconds < stop
                        && j.expected_day == start.checked_add(days_for(stop))
                        && self.laboratories[&d.laboratory].benches[&d.bench].running
                            == Some(id)
                        && plan.planned.len() == d.specimens.len()
                        && d.specimens.iter().all(|s| {
                            let (Some(p), Some(o)) =
                                (plan.planned.get(s), self.specimens.get(s))
                            else {
                                return false;
                            };
                            let o = &o.artifact;
                            p.seed == o.seed
                                && p.initial == o.initial
                                && p.steps.len() == o.steps.len() + n
                                && p.steps[..o.steps.len()] == o.steps[..]
                        }),
                    "running job",
                )
            }
            JobStatus::Completed | JobStatus::Cancelled => {
                let start = j.started_day.ok_or_else(|| error("start day"))?;
                j.timing
                    .as_ref()
                    .ok_or_else(|| error("timing"))?
                    .validate()?;
                require(
                    j.plan.is_none()
                        && j.waiting.is_none()
                        && j.expected_day.is_some()
                        && j.completed_day.is_some_and(|c| c >= start && c <= self.day)
                        && (j.status == JobStatus::Cancelled || j.completed_operations == n),
                    "settled job",
                )
            }
        }
    }
    /// Structural checks and every specimen's replay, and each running job's
    /// schedule and reservation recomputed from its fixed inputs (load).
    pub fn validate_deep(&self) -> Result<()> {
        self.validate()?;
        for s in self.specimens.values() {
            Lab::replay(&s.artifact).map_err(error)?;
        }
        for j in self
            .jobs
            .values()
            .filter(|j| j.status == JobStatus::Running)
        {
            let planned = self.plan(&j.draft, j.panel.as_ref())?;
            require(
                Some(&planned.plan) == j.plan.as_ref()
                    && Some(&planned.timing) == j.timing.as_ref()
                    && &planned.need == j.reserved.totals(),
                "running job differs from its fixed inputs",
            )?;
        }
        // FIX5: what a waiting transfer will hand to its peer, as at enqueue.
        for j in self
            .jobs
            .values()
            .filter(|j| !matches!(j.status, JobStatus::Completed | JobStatus::Cancelled))
        {
            if let Some(work) = &j.panel {
                panel::check_transfer(&work.panel, &work.steps()?, j.peer.as_ref())?;
            }
        }
        for d in &self.deliveries {
            if let Some(after) = &d.after {
                panel::new_steps(&d.before, after)?;
            }
            if let Some(PeerDelivery {
                before,
                after: Some(after),
                ..
            }) = &d.peer
            {
                panel::new_steps(before, after)?;
            }
        }
        Ok(())
    }
}

fn empty_bench(id: u32) -> Bench {
    Bench {
        id,
        specimens: Vec::new(),
        running: None,
    }
}

pub(crate) fn error(e: impl std::fmt::Display) -> ResearchError {
    ResearchError::Invalid(e.to_string())
}

/// The operations a bench job carries out, in order: the procedure, or with
/// sample vessels the procedure for each in turn (the first sample's name
/// replaced by the next one's wherever it names a vessel).
fn expanded(draft: &JobDraft) -> Result<Vec<Operation>> {
    let Some(first) = draft.samples.first() else {
        return Ok(draft.operations.clone());
    };
    let pattern = serde_json::to_string(first).map_err(error)?;
    let mut out = Vec::with_capacity(draft.operations.len() * draft.samples.len());
    for sample in &draft.samples {
        let name = serde_json::to_string(sample).map_err(error)?;
        for op in &draft.operations {
            let text = serde_json::to_string(op).map_err(error)?;
            out.push(serde_json::from_str(&text.replace(&pattern, &name)).map_err(error)?);
        }
    }
    Ok(out)
}

/// Public projection: no procedure, specimen chemistry, seeds or future
/// readings. The screen supplies all wording (RT1c).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct JobView {
    pub id: JobId,
    pub laboratory: LaboratoryId,
    pub bench: u32,
    pub specimens: Vec<SpecimenId>,
    pub purpose: String,
    pub method: String,
    pub operation_count: usize,
    pub status: JobStatus,
    pub waiting: Option<WaitReason>,
    pub queued_day: u64,
    pub started_day: Option<u64>,
    pub expected_day: Option<u64>,
    pub completed_day: Option<u64>,
    pub timing: Option<TimeBreakdown>,
    pub completed_operations: usize,
    pub cancel_requested: bool,
    pub paid_silver: u64,
    pub records: Vec<RecordId>,
    /// The tool panel of panel work.
    pub panel: Option<String>,
    pub sample_count: usize,
    /// What the screen names the work from (keys and numbers only).
    pub name: JobName,
}

/// The parts of a work's name (rt1c-screens.md 追加 2); the screen words it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum JobName {
    Bench {
        specimen: SpecimenId,
        /// The first sample vessel's name, if the procedure names one.
        sample: Option<String>,
        samples: usize,
        operations: usize,
    },
    Panel {
        panel: String,
        action: String,
    },
}

impl Job {
    pub fn player_view(&self) -> JobView {
        JobView {
            id: self.id,
            laboratory: self.draft.laboratory,
            bench: self.draft.bench,
            specimens: self.draft.specimens.clone(),
            purpose: self.draft.purpose.clone(),
            method: self.draft.method.clone(),
            operation_count: self.draft.operations.len(),
            status: self.status,
            waiting: self.waiting,
            queued_day: self.queued_day,
            started_day: self.started_day,
            expected_day: self.expected_day,
            completed_day: self.completed_day,
            timing: self.timing.clone(),
            completed_operations: self.completed_operations,
            cancel_requested: self.cancel_at_seconds.is_some() && self.status == JobStatus::Running,
            paid_silver: self.paid_silver,
            records: self.records.clone(),
            panel: self.panel.as_ref().map(|w| w.panel.clone()),
            sample_count: self.draft.samples.len().max(1) * self.draft.specimens.len().max(1),
            name: match &self.panel {
                Some(w) => JobName::Panel {
                    panel: w.panel.clone(),
                    action: w.action.clone(),
                },
                None => JobName::Bench {
                    specimen: self.draft.specimens.first().copied().unwrap_or(0),
                    sample: self
                        .draft
                        .samples
                        .first()
                        .or(self.draft.sample.as_ref())
                        .cloned(),
                    samples: self.draft.samples.len().max(1),
                    operations: self.draft.operations.len(),
                },
            },
        }
    }
    /// The materials set aside at the start (backend accounting).
    pub fn reserved(&self) -> &Materials {
        self.reserved.totals()
    }
    /// The unused reservation returned to the laboratory's store.
    pub fn returned(&self) -> &Materials {
        &self.returned
    }
}
