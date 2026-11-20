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
mod time;
pub use materials::{Materials, Meter};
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
}

/// The code of a refusal the player can act on (`None`: a data error).
pub fn refusal_code(e: &ResearchError) -> Option<&'static str> {
    let ResearchError::Invalid(message) = e else {
        return None;
    };
    use refusal::*;
    Some(match message.as_str() {
        RESEARCHER_LIMIT => "researcher_limit",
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
                && (1..=5000).contains(&self.maximum_operations),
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
    pub bench: u32,
    pub specimens: Vec<SpecimenId>,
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
    record: NotebookRecord,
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
        require(
            !draft.method.trim().is_empty()
                && draft.method.len() <= 1024
                && draft.purpose.len() <= 4096,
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
            },
        );
        self.queue.push(id);
        Ok(id)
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
        let b = &l.benches[&draft.bench];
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
    /// for the same bench.
    pub fn start_ready<A: WorkAccount>(&mut self, account: &mut A) -> Result<()> {
        let mut seen = BTreeSet::new();
        for id in self.queue.clone() {
            let draft = self.jobs[&id].draft.clone();
            let reason = if seen.insert((draft.laboratory, draft.bench)) {
                self.blocking(&draft)
            } else {
                Some(WaitReason::Bench)
            };
            if reason.is_some() {
                self.job_mut(id)?.waiting = reason;
                continue;
            }
            // The protocol on the specimens as they are now (D4). A procedure
            // that cannot be carried out waits; it never rolls back the day.
            let Ok((plan, timing, need)) = self.plan(&draft) else {
                self.job_mut(id)?.waiting = Some(WaitReason::Conditions);
                continue;
            };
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
                self.job_mut(id)?.waiting = Some(WaitReason::Funds);
                continue;
            };
            let key = (draft.laboratory, draft.bench);
            let l = self.laboratory_mut(draft.laboratory)?;
            l.store = materials::subtract(&l.store, &drawn);
            let b = l
                .benches
                .get_mut(&draft.bench)
                .ok_or_else(|| error("bench"))?;
            let mut on_bench: BTreeSet<_> = b.specimens.iter().copied().collect();
            on_bench.extend(draft.specimens.iter().copied());
            b.specimens = on_bench.into_iter().collect();
            b.running = Some(id);
            for s in &draft.specimens {
                self.specimens
                    .get_mut(s)
                    .ok_or_else(|| error("specimen"))?
                    .bench = Some(key);
            }
            let day = self.day;
            let expected = day
                .checked_add(timing.days())
                .ok_or_else(|| error("work end day"))?;
            let j = self.job_mut(id)?;
            j.status = JobStatus::Running;
            j.waiting = None;
            j.started_day = Some(day);
            j.expected_day = Some(expected);
            j.timing = Some(timing);
            j.plan = Some(plan);
            j.reserved.record(&need)?;
            j.paid_silver = paid;
            self.queue.retain(|&x| x != id);
        }
        Ok(())
    }
    /// What `draft` would take if it started now (nothing changes).
    pub fn estimate(&self, draft: &JobDraft) -> Result<Estimate> {
        self.check_draft(draft)?;
        let (_, timing, need) = self.plan(draft)?;
        let store = &self.laboratories[&draft.laboratory].store;
        let after_pending_work = draft.specimens.iter().any(|s| {
            self.specimen_view(*s).is_some_and(|v| v.in_use)
                || self
                    .queue
                    .iter()
                    .any(|q| self.jobs[q].draft.specimens.contains(s))
        });
        Ok(Estimate {
            days: timing.days(),
            timing,
            purchase: materials::subtract(&need, store),
            after_pending_work,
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
                if done < plan.ends.len() && j.elapsed_seconds <= plan.starts[done] {
                    // The next operation has not begun: stop now.
                    return self.settle(id, done, JobStatus::Cancelled);
                }
                let stop = plan.ends.get(done).copied().unwrap_or(total);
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
        let mut artifacts = Vec::new();
        let returned = if prefix == draft.operations.len() {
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
                for op in &draft.operations[..prefix] {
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
        for (s, (from, record)) in draft.specimens.iter().zip(artifacts) {
            if prefix > 0 {
                let steps = record.steps[from..]
                    .iter()
                    .map(|step| NotebookStep {
                        operation: PlayerOperation::from(&step.operation),
                        report: step.result.player_view(),
                    })
                    .collect();
                let note = NotebookRecord::from_player_steps(
                    RecordMetadata {
                        // Assigned when published into the notebook.
                        id: RecordId(0),
                        date: GameDateTime {
                            day: started,
                            second_of_day: 0,
                        },
                        purpose: draft.purpose.clone(),
                        method: draft.method.clone(),
                        // TODO(RT1c): the specimen's display name.
                        aliquot: format!("specimen-{s}"),
                        conditions: BTreeMap::new(),
                        notes: String::new(),
                    },
                    steps,
                )?;
                self.outbox.push(Outgoing {
                    job: id,
                    specimen: *s,
                    started_day: started,
                    completed_day: day,
                    cancelled: status == JobStatus::Cancelled,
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
        l.benches
            .get_mut(&draft.bench)
            .ok_or_else(|| error("bench"))?
            .running = None;
        let j = self.job_mut(id)?;
        j.status = status;
        j.completed_day = Some(day);
        j.completed_operations = prefix;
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
        for o in std::mem::take(&mut self.outbox) {
            next = next.checked_add(1).ok_or_else(|| error("record ID"))?;
            let id = RecordId(next);
            let mut record = o.record;
            record.metadata.id = id;
            notebook.insert_record(record)?;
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
    fn plan(&self, draft: &JobDraft) -> Result<(Plan, TimeBreakdown, Materials)> {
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
            for op in &draft.operations {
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
        drop(runs);
        Ok((
            Plan {
                starts: schedule.starts,
                ends: schedule.ends,
                planned: finals.into_iter().map(|(s, _, _, r)| (s, r)).collect(),
            },
            schedule.timing,
            need,
        ))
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
                    && o.specimen > 0
                    && o.specimen < self.next_specimen
                    && o.started_day > 0
                    && o.started_day <= o.completed_day
                    && o.completed_day <= self.day
                    && o.record.metadata.id == RecordId(0)
                    && o.record.metadata.date.day == o.started_day,
                "research outbox",
            )?;
        }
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
        require(
            id == j.id
                && self
                    .laboratories
                    .get(&d.laboratory)
                    .is_some_and(|l| l.benches.contains_key(&d.bench))
                && !d.specimens.is_empty()
                && d.specimens.len() <= self.config.instruments_per_bench as usize
                && unique.len() == d.specimens.len()
                && !d.operations.is_empty()
                && d.operations.len() <= self.config.maximum_operations
                && !d.method.trim().is_empty()
                && d.method.len() <= 1024
                && d.purpose.len() <= 4096
                && j.queued_day > 0
                && j.queued_day <= self.day
                && j.elapsed_seconds.is_finite()
                && j.elapsed_seconds >= 0.0
                && j.completed_operations <= d.operations.len()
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
                let n = d.operations.len();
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
                        && (j.status == JobStatus::Cancelled
                            || j.completed_operations == d.operations.len()),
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
            let (plan, timing, need) = self.plan(&j.draft)?;
            require(
                Some(&plan) == j.plan.as_ref()
                    && Some(&timing) == j.timing.as_ref()
                    && &need == j.reserved.totals(),
                "running job differs from its fixed inputs",
            )?;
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
