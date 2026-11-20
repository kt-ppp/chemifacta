//! RT1: backend custody and deterministic research work. Never serialize this
//! state into a player DTO: replay artifacts contain unobserved chemistry.
mod time;
pub use time::*;

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_lab::{ExperimentRecord, Lab, Operation, PlayerReport};
use serde::{Deserialize, Serialize};

use crate::{
    GameDateTime, Notebook, NotebookRecord, RecordId, RecordMetadata, ResearchError, require,
};

type Result<T> = std::result::Result<T, ResearchError>;
pub type JobId = u64;
pub type LaboratoryId = u64;
pub type SpecimenId = u64;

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
    pub daily_wage: u64,
    pub bench_cost: u64,
    pub instruments_per_bench: u32,
    pub maximum_benches: u32,
    pub maximum_researchers: u32,
    pub maximum_jobs: usize,
    pub maximum_operations: usize,
    pub material_prices: BTreeMap<String, f64>,
    pub time: TimeConfig,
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
            self.schema == 1 && !self.source.is_empty() && !self.classification.is_empty(),
            "work configuration version/source",
        )?;
        require(
            self.maximum_benches > 0
                && self.maximum_benches <= 256
                && self.maximum_researchers > 0
                && self.maximum_researchers <= 1024
                && self.central_benches > 0
                && self.central_benches <= self.maximum_benches
                && self.station_benches > 0
                && self.station_benches <= self.maximum_benches
                && self.central_researchers > 0
                && self.central_researchers <= self.maximum_researchers
                && self.station_researchers > 0
                && self.station_researchers <= self.maximum_researchers
                && self.daily_wage > 0
                && self.daily_wage <= 1_000_000_000
                && self.bench_cost > 0
                && self.bench_cost <= 1_000_000_000
                && self.instruments_per_bench > 0
                && self.instruments_per_bench <= 64
                && self.maximum_jobs > 0
                && self.maximum_jobs <= 10_000
                && self.maximum_operations > 0
                && self.maximum_operations <= 5000,
            "work configuration bounds",
        )?;
        require(
            self.material_prices
                .values()
                .all(|x| x.is_finite() && *x > 0.0 && *x <= 1e12),
            "work material prices",
        )?;
        self.time.validate()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitReason {
    Bench,
    Researchers,
    Sample,
    Funds,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub id: u32,
    pub specimens: Vec<SpecimenId>,
    pub running: Option<JobId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Laboratory {
    pub id: LaboratoryId,
    pub region: u32,
    pub site: u64,
    pub researchers: u32,
    pub benches: BTreeMap<u32, Bench>,
    /// An unpaid day does not create arrears, matching existing factory wages.
    pub wages_paid: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Specimen {
    region: u32,
    /// Custody stays on a bench between dependent jobs.
    bench: Option<(LaboratoryId, u32)>,
    transit: Option<(u32, u64)>,
    artifact: ExperimentRecord,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobDraft {
    pub laboratory: LaboratoryId,
    pub bench: u32,
    pub specimens: Vec<SpecimenId>,
    /// Every specimen executes this protocol independently on its own material.
    pub operations: Vec<Operation>,
    pub purpose: String,
    pub method: String,
    /// Declared independent apparatus residence time, not a solver runtime.
    pub pilot_residence_seconds: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Execution {
    /// Full future states stay private until each stage has physically elapsed.
    origin: ExperimentRecord,
    artifact: ExperimentRecord,
    stages: Vec<chemifacta_lab::Bench>,
    ends: Vec<f64>,
    published: usize,
    prefix: usize,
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
    pub completed_day: Option<u64>,
    pub expected_day: Option<u64>,
    pub timing: Option<TimeBreakdown>,
    pub elapsed_seconds: f64,
    pub records: Vec<RecordId>,
    pub charged: bool,
    cancel_at_seconds: Option<f64>,
    execution: BTreeMap<SpecimenId, Execution>,
}

/// The host must debit atomically (all charges or none), and return false for
/// insufficient funds. A false return must never mutate the account.
pub trait WorkAccount {
    fn wages(&mut self, laboratory: LaboratoryId, region: u32, amount: u64) -> Result<bool>;
    fn construction(&mut self, laboratory: LaboratoryId, region: u32, amount: u64) -> Result<bool>;
    fn materials(&mut self, job: JobId, region: u32, runs: &[MaterialRun<'_>]) -> Result<bool>;
}

/// Borrowed backend snapshots for per-operation material metering. They never
/// cross the presentation boundary or duplicate the operation history.
pub struct MaterialRun<'a> {
    pub origin: &'a ExperimentRecord,
    pub artifact: &'a ExperimentRecord,
    pub stages: &'a [chemifacta_lab::Bench],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkState {
    schema: u32,
    day: u64,
    seed: u64,
    next_job: u64,
    next_lab: u64,
    config: WorkConfig,
    laboratories: BTreeMap<LaboratoryId, Laboratory>,
    specimens: BTreeMap<SpecimenId, Specimen>,
    jobs: BTreeMap<JobId, Job>,
    queue: Vec<JobId>,
    notebook: Notebook,
}

impl WorkState {
    pub fn new(day: u64, seed: u64, config: WorkConfig) -> Result<Self> {
        config.validate()?;
        require(day > 0, "work day")?;
        let mut s = Self {
            schema: 1,
            day,
            seed,
            next_job: 1,
            next_lab: 1,
            config,
            laboratories: BTreeMap::new(),
            specimens: BTreeMap::new(),
            jobs: BTreeMap::new(),
            queue: Vec::new(),
            notebook: Notebook::default(),
        };
        s.add_laboratory(1, 0, true)?;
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
    pub fn notebook(&self) -> &Notebook {
        &self.notebook
    }
    pub fn specimen_record(&self, id: SpecimenId) -> Option<&ExperimentRecord> {
        self.specimens.get(&id).map(|s| &s.artifact)
    }
    pub fn add_laboratory(&mut self, region: u32, site: u64, central: bool) -> Result<u64> {
        require(
            region > 0 && self.laboratories.len() < 1024,
            "laboratory region/limit",
        )?;
        require(
            !central || self.laboratories.is_empty(),
            "duplicate central laboratory",
        )?;
        require(
            !self
                .laboratories
                .values()
                .any(|l| l.region == region && l.site == site),
            "duplicate laboratory site",
        )?;
        let id = self.next_lab;
        let next = id
            .checked_add(1)
            .ok_or_else(|| error("laboratory ID overflow"))?;
        let count = if central {
            self.config.central_benches
        } else {
            self.config.station_benches
        };
        let researchers = if central {
            self.config.central_researchers
        } else {
            self.config.station_researchers
        };
        let benches = (1..=count)
            .map(|id| {
                (
                    id,
                    Bench {
                        id,
                        specimens: Vec::new(),
                        running: None,
                    },
                )
            })
            .collect();
        self.laboratories.insert(
            id,
            Laboratory {
                id,
                region,
                site,
                researchers,
                benches,
                wages_paid: true,
            },
        );
        self.next_lab = next;
        Ok(id)
    }
    pub fn hire(&mut self, lab: LaboratoryId) -> Result<()> {
        let l = self
            .laboratories
            .get_mut(&lab)
            .ok_or_else(|| error("missing laboratory"))?;
        require(
            l.researchers < self.config.maximum_researchers,
            "researcher limit",
        )?;
        l.researchers += 1;
        Ok(())
    }
    pub fn dismiss(&mut self, lab: LaboratoryId) -> Result<()> {
        let l = self
            .laboratories
            .get_mut(&lab)
            .ok_or_else(|| error("missing laboratory"))?;
        let active = l.benches.values().filter(|b| b.running.is_some()).count();
        require(l.researchers as usize > active, "researcher is working")?;
        l.researchers -= 1;
        Ok(())
    }
    pub fn expand<A: WorkAccount>(&mut self, lab: LaboratoryId, account: &mut A) -> Result<u32> {
        let l = self
            .laboratories
            .get_mut(&lab)
            .ok_or_else(|| error("missing laboratory"))?;
        require(
            l.benches.len() < self.config.maximum_benches as usize,
            "bench limit",
        )?;
        let id = l.benches.keys().next_back().copied().unwrap_or(0) + 1;
        require(
            account.construction(lab, l.region, self.config.bench_cost)?,
            "insufficient construction funds",
        )?;
        l.benches.insert(
            id,
            Bench {
                id,
                specimens: Vec::new(),
                running: None,
            },
        );
        Ok(id)
    }
    /// Backend custody handoff. Callers move, rather than copy, real material.
    pub fn deposit(
        &mut self,
        id: SpecimenId,
        region: u32,
        artifact: ExperimentRecord,
    ) -> Result<()> {
        require(
            id > 0
                && region > 0
                && !self.specimens.contains_key(&id)
                && self.specimens.len() < 4096,
            "specimen ID/region/limit",
        )?;
        Lab::replay(&artifact).map_err(error)?;
        self.specimens.insert(
            id,
            Specimen {
                region,
                bench: None,
                transit: None,
                artifact,
            },
        );
        Ok(())
    }
    pub fn transport(&mut self, id: SpecimenId, to: u32, arrival_day: u64) -> Result<()> {
        let s = self
            .specimens
            .get_mut(&id)
            .ok_or_else(|| error("missing specimen"))?;
        require(
            s.bench.is_none() && s.transit.is_none() && to > 0 && arrival_day > self.day,
            "specimen transport",
        )?;
        s.transit = Some((to, arrival_day));
        Ok(())
    }
    pub fn clear_bench(&mut self, lab: LaboratoryId, bench: u32) -> Result<()> {
        let b = self
            .laboratories
            .get_mut(&lab)
            .and_then(|l| l.benches.get_mut(&bench))
            .ok_or_else(|| error("missing bench"))?;
        require(b.running.is_none(), "bench is running")?;
        for id in std::mem::take(&mut b.specimens) {
            self.specimens
                .get_mut(&id)
                .ok_or_else(|| error("missing specimen"))?
                .bench = None;
        }
        Ok(())
    }
    pub fn enqueue(&mut self, draft: JobDraft) -> Result<JobId> {
        require(!draft.operations.iter().any(|op| matches!(crate::PlayerOperation::from(op),crate::PlayerOperation::ModelConfiguration)),"backend configuration is not a research draft")?;
        require(!serde_json::to_string(&draft.operations).map_err(error)?.contains("__delivered__"),"delivered material is not available")?;
        let l = self
            .laboratories
            .get(&draft.laboratory)
            .ok_or_else(|| error("missing laboratory"))?;
        require(l.benches.contains_key(&draft.bench), "missing bench")?;
        require(
            !draft.specimens.is_empty()
                && draft.specimens.len() <= self.config.instruments_per_bench as usize
                && draft
                    .specimens
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
                    .len()
                    == draft.specimens.len(),
            "batch instrument capacity or duplicate specimen",
        )?;
        require(
            !draft.operations.is_empty()
                && draft.operations.len() <= self.config.maximum_operations
                && self.jobs.len() < self.config.maximum_jobs,
            "work size limit",
        )?;
        require(
            !draft.method.trim().is_empty()
                && draft.method.len() <= 1024
                && draft.purpose.len() <= 4096,
            "work description",
        )?;
        if let Some(t) = draft.pilot_residence_seconds {
            require(
                t.is_finite() && t > 0.0 && t <= 86_400.0 * 365.0,
                "pilot residence time",
            )?;
        }
        let id = self.next_job;
        self.next_job = id.checked_add(1).ok_or_else(|| error("job ID overflow"))?;
        self.jobs.insert(
            id,
            Job {
                id,
                draft,
                status: JobStatus::Queued,
                waiting: None,
                queued_day: self.day,
                started_day: None,
                completed_day: None,
                expected_day: None,
                timing: None,
                elapsed_seconds: 0.0,
                records: Vec::new(),
                charged: false,
                cancel_at_seconds: None,
                execution: BTreeMap::new(),
            },
        );
        self.queue.push(id);
        Ok(id)
    }
    pub fn reorder(&mut self, id: JobId, position: usize) -> Result<()> {
        let old = self
            .queue
            .iter()
            .position(|&x| x == id)
            .ok_or_else(|| error("job is not queued"))?;
        require(position < self.queue.len(), "queue position")?;
        self.queue.remove(old);
        self.queue.insert(position, id);
        Ok(())
    }
    pub fn start_ready<A: WorkAccount>(&mut self, account: &mut A) -> Result<()> {
        let mut blocked = BTreeSet::new();
        for id in self.queue.clone() {
            let draft = self.jobs[&id].draft.clone();
            let key = (draft.laboratory, draft.bench);
            let l = &self.laboratories[&key.0];
            let b = &l.benches[&key.1];
            let reason = if !blocked.insert(key) || b.running.is_some() {
                Some(WaitReason::Bench)
            } else if l.benches.values().filter(|b| b.running.is_some()).count()
                >= l.researchers as usize
            {
                Some(WaitReason::Researchers)
            } else if !l.wages_paid {
                Some(WaitReason::Funds)
            } else if !b.specimens.is_empty() && b.specimens != draft.specimens {
                Some(WaitReason::Bench)
            } else if draft.specimens.iter().any(|id| {
                self.specimens.get(id).is_none_or(|s| {
                    s.region != l.region || s.transit.is_some() || s.bench.is_some_and(|x| x != key)
                })
            }) {
                Some(WaitReason::Sample)
            } else {
                None
            };
            self.jobs.get_mut(&id).unwrap().waiting = reason;
            if reason.is_some() {
                continue;
            }
            // Compute in isolated labs. An invalid draft commits no chemistry/cash.
            let (execution, timing) = match self.plan(id, &draft) {
                Ok(plan) => plan,
                Err(_) => {
                    // Invalid user conditions must not roll back the world's
                    // entire daily tick or stop unrelated laboratories.
                    self.jobs.get_mut(&id).unwrap().waiting = Some(WaitReason::Conditions);
                    continue;
                }
            };
            let days = (timing.total_seconds() / 86_400.0).ceil().max(1.0) as u64;
            let expected = self
                .day
                .checked_add(days)
                .ok_or_else(|| error("work end overflow"))?;
            let region = self.laboratories[&key.0].region;
            let runs: Vec<_> = execution
                .values()
                .map(|e| MaterialRun {
                    origin: &e.origin,
                    artifact: &e.artifact,
                    stages: &e.stages,
                })
                .collect();
            if !account.materials(id, region, &runs)? {
                self.jobs.get_mut(&id).unwrap().waiting = Some(WaitReason::Funds);
                continue;
            }
            for s in &draft.specimens {
                self.specimens.get_mut(s).unwrap().bench = Some(key);
            }
            let b = self
                .laboratories
                .get_mut(&key.0)
                .unwrap()
                .benches
                .get_mut(&key.1)
                .unwrap();
            b.specimens = draft.specimens.clone();
            b.running = Some(id);
            let j = self.jobs.get_mut(&id).unwrap();
            j.status = JobStatus::Running;
            j.started_day = Some(self.day);
            j.expected_day = Some(expected);
            j.timing = Some(timing);
            j.execution = execution;
            j.charged = true;
            self.queue.retain(|&x| x != id);
        }
        Ok(())
    }
    /// Called AFTER the host's factory/logistics/environment day. No view-region
    /// argument: every laboratory advances. Starts happen after publications.
    pub fn advance_day<A: WorkAccount>(&mut self, day: u64, account: &mut A) -> Result<()> {
        require(
            self.day.checked_add(1) == Some(day),
            "nonconsecutive research day",
        )?;
        self.day = day;
        for l in self.laboratories.values_mut() {
            let amount = u64::from(l.researchers)
                .checked_mul(self.config.daily_wage)
                .ok_or_else(|| error("wage overflow"))?;
            l.wages_paid = amount == 0 || account.wages(l.id, l.region, amount)?;
        }
        for s in self.specimens.values_mut() {
            if let Some((region, arrival)) = s.transit
                && arrival <= day
            {
                s.region = region;
                s.transit = None;
            }
        }
        let active: Vec<_> = self
            .jobs
            .values()
            .filter(|j| j.status == JobStatus::Running)
            .map(|j| j.id)
            .collect();
        for id in active {
            let j = self.jobs.get_mut(&id).unwrap();
            let end = j
                .cancel_at_seconds
                .unwrap_or(j.timing.as_ref().unwrap().total_seconds());
            j.elapsed_seconds = (j.elapsed_seconds + 86_400.0).min(end);
            for (sample, e) in &mut j.execution {
                let finished = e
                    .ends
                    .iter()
                    .take_while(|&&t| t <= j.elapsed_seconds)
                    .count();
                if finished > e.published {
                    let mut artifact = e.artifact.clone();
                    artifact.steps.truncate(e.prefix + finished);
                    artifact.final_state = e.stages[finished - 1].clone();
                    self.specimens.get_mut(sample).unwrap().artifact = artifact;
                    e.published = finished;
                }
            }
            if j.elapsed_seconds >= end {
                let status = if j.cancel_at_seconds.is_some() {
                    JobStatus::Cancelled
                } else {
                    JobStatus::Completed
                };
                self.finish(id, status)?;
            }
        }
        self.start_ready(account)
    }
    pub fn cancel(&mut self, id: JobId) -> Result<()> {
        let status = self
            .jobs
            .get(&id)
            .ok_or_else(|| error("missing job"))?
            .status;
        require(
            matches!(status, JobStatus::Queued | JobStatus::Running),
            "job already settled",
        )?;
        if status == JobStatus::Queued {
            self.queue.retain(|&j| j != id);
            let j = self.jobs.get_mut(&id).unwrap();
            j.status = JobStatus::Cancelled;
            j.completed_day = Some(self.day);
            j.waiting = None;
        } else {
            let j = &self.jobs[&id];
            // The chemical model's operations are the safe checkpoints. Do
            // not roll back a partially elapsed heating/distillation/pilot.
            // Stop at the current operation's boundary, never execute later
            // operations or publish their precomputed observations.
            let next = j
                .execution
                .values()
                .next()
                .and_then(|e| e.ends.get(e.published))
                .copied();
            if let Some(end) = next.filter(|_| j.elapsed_seconds > 0.0) {
                let j = self.jobs.get_mut(&id).unwrap();
                j.cancel_at_seconds = Some(end);
                j.expected_day = j
                    .started_day
                    .unwrap()
                    .checked_add((end / 86_400.0).ceil().max(1.0) as u64);
            } else {
                self.finish(id, JobStatus::Cancelled)?;
            }
        }
        Ok(())
    }
    fn finish(&mut self, id: JobId, status: JobStatus) -> Result<()> {
        let j = &self.jobs[&id];
        let draft = j.draft.clone();
        let mut ids = Vec::new();
        // Only committed physical prefixes are projected into knowledge.
        for sample in &draft.specimens {
            let e = &self.jobs[&id].execution[sample];
            let artifact = &self.specimens[sample].artifact;
            let mut public = NotebookRecord::from_lab(
                artifact,
                RecordMetadata {
                    id: RecordId(
                        self.notebook
                            .records()
                            .map(|r| r.metadata.id.0)
                            .max()
                            .unwrap_or(0)
                            + 1,
                    ),
                    date: GameDateTime {
                        day: self.day,
                        second_of_day: 0,
                    },
                    purpose: draft.purpose.clone(),
                    method: draft.method.clone(),
                    aliquot: format!("research-{id}-sample-{sample}"),
                    conditions: BTreeMap::new(),
                    notes: String::new(),
                },
            )?;
            public.steps = public.steps.into_iter().skip(e.prefix).collect();
            public = NotebookRecord::from_player_steps(public.metadata, public.steps)?;
            ids.push(public.metadata.id);
            self.notebook.insert_record(public)?;
        }
        let j = self.jobs.get_mut(&id).unwrap();
        j.status = status;
        j.completed_day = Some(self.day);
        j.waiting = None;
        j.records = ids;
        self.laboratories
            .get_mut(&draft.laboratory)
            .unwrap()
            .benches
            .get_mut(&draft.bench)
            .unwrap()
            .running = None;
        Ok(())
    }
    pub fn save_json(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(error)?;
        require(
            bytes.len() <= 32 * 1024 * 1024,
            "research archive too large",
        )?;
        Ok(bytes)
    }
    pub fn load_json(bytes: &[u8]) -> Result<Self> {
        require(
            bytes.len() <= 32 * 1024 * 1024,
            "research archive too large",
        )?;
        let s: Self = serde_json::from_slice(bytes).map_err(error)?;
        s.validate()?;
        Ok(s)
    }
    pub fn validate(&self) -> Result<()> {
        self.config.validate()?;
        require(
            self.schema == 1
                && self.day > 0
                && self.laboratories.contains_key(&1)
                && self.jobs.len() <= self.config.maximum_jobs
                && self.specimens.len() <= 4096,
            "research state schema/limits",
        )?;
        require(
            self.next_job > self.jobs.keys().next_back().copied().unwrap_or(0)
                && self.next_lab > self.laboratories.keys().next_back().copied().unwrap_or(0),
            "research next ID",
        )?;
        require(
            self.queue.iter().copied().collect::<BTreeSet<_>>().len() == self.queue.len(),
            "duplicate queue entry",
        )?;
        for (&id, l) in &self.laboratories {
            require(
                id == l.id
                    && l.region > 0
                    && !l.benches.is_empty()
                    && l.benches.len() <= self.config.maximum_benches as usize
                    && l.researchers <= self.config.maximum_researchers,
                "laboratory state",
            )?;
            for (&n, b) in &l.benches {
                require(
                    n == b.id
                        && n > 0
                        && b.specimens.len() <= self.config.instruments_per_bench as usize,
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
                                && j.draft.specimens == b.specimens
                        }),
                        "running bench reference",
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
            if let Some((to, day)) = s.transit {
                require(
                    s.bench.is_none() && to > 0 && day > self.day,
                    "specimen transit",
                )?;
            }
            Lab::replay(&s.artifact).map_err(error)?;
        }
        for (&id, j) in &self.jobs {
            require(
                self.laboratories
                    .get(&j.draft.laboratory)
                    .is_some_and(|l| l.benches.contains_key(&j.draft.bench))
                    && !j.draft.specimens.is_empty()
                    && j.draft.specimens.len() <= self.config.instruments_per_bench as usize
                    && j.draft
                        .specimens
                        .iter()
                        .copied()
                        .collect::<BTreeSet<_>>()
                        .len()
                        == j.draft.specimens.len()
                    && !j.draft.operations.is_empty(),
                "job target/batch",
            )?;
            require(
                id == j.id
                    && j.queued_day > 0
                    && j.queued_day <= self.day
                    && j.elapsed_seconds.is_finite()
                    && j.elapsed_seconds >= 0.0
                    && j.draft.operations.len() <= self.config.maximum_operations,
                "job state",
            )?;
            require(
                self.queue.contains(&id) == (j.status == JobStatus::Queued),
                "job queue state",
            )?;
            require(
                j.charged == j.started_day.is_some(),
                "job charge/start state",
            )?;
            require(
                match j.status {
                    JobStatus::Queued => {
                        !j.charged
                            && j.completed_day.is_none()
                            && j.execution.is_empty()
                            && j.elapsed_seconds == 0.0
                            && j.records.is_empty()
                            && j.timing.is_none()
                            && j.expected_day.is_none()
                            && j.cancel_at_seconds.is_none()
                    }
                    JobStatus::Running => {
                        j.charged
                            && j.completed_day.is_none()
                            && j.records.is_empty()
                            && self.laboratories[&j.draft.laboratory].benches[&j.draft.bench]
                                .running
                                == Some(id)
                    }
                    JobStatus::Completed => {
                        j.charged
                            && j.completed_day.is_some_and(|d| {
                                d <= self.day && d >= j.started_day.unwrap_or(u64::MAX)
                            })
                    }
                    JobStatus::Cancelled => j
                        .completed_day
                        .is_some_and(|d| d <= self.day && d >= j.queued_day),
                },
                "job lifecycle",
            )?;
            if let Some(start) = j.started_day {
                let timing = j.timing.as_ref().ok_or_else(|| error("missing timing"))?;
                timing.validate()?;
                require(
                    start <= self.day
                        && j.elapsed_seconds <= timing.total_seconds()
                        && j.expected_day
                            == start.checked_add(
                                (j.cancel_at_seconds.unwrap_or(timing.total_seconds()) / 86_400.0)
                                    .ceil()
                                    .max(1.0) as u64,
                            )
                        && j.execution.len() == j.draft.specimens.len(),
                    "job timing/execution",
                )?;
                if let Some(end) = j.cancel_at_seconds {
                    require(
                        end.is_finite()
                            && end >= j.elapsed_seconds
                            && end <= timing.total_seconds(),
                        "cancellation checkpoint",
                    )?;
                }
                for sample in &j.draft.specimens {
                    let e = j
                        .execution
                        .get(sample)
                        .ok_or_else(|| error("missing execution"))?;
                    require(
                        e.stages.len() == j.draft.operations.len()
                            && e.ends.len() == e.stages.len()
                            && e.published <= e.stages.len()
                            && e.ends.windows(2).all(|w| w[0] <= w[1])
                            && e.ends.iter().all(|x| {
                                x.is_finite() && *x >= 0.0 && *x <= timing.total_seconds()
                            }),
                        "execution stages",
                    )?;
                    require(e.prefix == e.origin.steps.len(), "execution prefix")?;
                    let mut replay = Lab::replay(&e.origin).map_err(error)?;
                    for (op, state) in j.draft.operations.iter().zip(&e.stages) {
                        replay.execute(op.clone()).map_err(error)?;
                        require(replay.state() == state, "execution physical state")?;
                    }
                    require(replay.record() == e.artifact, "execution artifact")?;
                }
            }
            for r in &j.records {
                require(self.notebook.record(*r).is_some(), "missing completed note")?;
            }
        }
        self.notebook.validate()
    }
    fn plan(&self, id: JobId, draft: &JobDraft) -> Result<Planned> {
        let mut execution = BTreeMap::new();
        let mut per_sample = Vec::new();
        for sample in &draft.specimens {
            let artifact = &self.specimens[sample].artifact;
            let mut lab = Lab::replay(artifact).map_err(error)?;
            // Measurement RNG is replay's isolated per-sample seed/history; no
            // shared RNG is consumed by queue order or a second laboratory.
            let mut stages = Vec::new();
            let mut parts = Vec::new();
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
            execution.insert(
                *sample,
                Execution {
                    origin: artifact.clone(),
                    artifact: lab.record(),
                    stages,
                    ends: Vec::new(),
                    published: 0,
                    prefix: artifact.steps.len(),
                },
            );
            per_sample.push(parts);
        }
        let timing = batch_time(
            &per_sample,
            draft.pilot_residence_seconds,
            &self.config.time,
        )?;
        let mut t = timing.prepare_seconds;
        for step in 0..draft.operations.len() {
            t += per_sample
                .iter()
                .map(|p| p[step].physical_seconds)
                .fold(0.0_f64, f64::max)
                + per_sample
                    .iter()
                    .map(|p| p[step].handling_seconds + p[step].analysis_seconds)
                    .sum::<f64>();
            for e in execution.values_mut() {
                e.ends.push(t);
            }
        }
        // Startup is before the campaign, never added as a second campaign.
        for e in execution.values_mut() {
            for end in &mut e.ends {
                *end += timing.startup_seconds;
            }
        }
        let _ = id;
        Ok((execution, timing))
    }
}

type Planned = (BTreeMap<SpecimenId, Execution>, TimeBreakdown);
pub(crate) fn error(e: impl std::fmt::Display) -> ResearchError {
    ResearchError::Invalid(e.to_string())
}

/// Public projection deliberately excludes protocols, seeds, private artifacts
/// and future measurements. UI wording is supplied by RT1c.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct JobView {
    pub id: JobId,
    pub laboratory: LaboratoryId,
    pub bench: u32,
    pub sample_count: usize,
    pub status: JobStatus,
    pub waiting: Option<WaitReason>,
    pub started_day: Option<u64>,
    pub expected_day: Option<u64>,
    pub completed_day: Option<u64>,
    pub timing: Option<TimeBreakdown>,
    pub records: Vec<RecordId>,
    pub cancel_requested: bool,
}
impl Job {
    pub fn player_view(&self) -> JobView {
        JobView {
            id: self.id,
            laboratory: self.draft.laboratory,
            bench: self.draft.bench,
            sample_count: self.draft.specimens.len(),
            status: self.status,
            waiting: self.waiting,
            started_day: self.started_day,
            expected_day: self.expected_day,
            completed_day: self.completed_day,
            timing: self.timing.clone(),
            records: self.records.clone(),
            cancel_requested: self.cancel_at_seconds.is_some(),
        }
    }
}

/// Used by consumers that only need already-published instrument readouts.
pub fn reports(record: &NotebookRecord) -> impl Iterator<Item = &PlayerReport> {
    record.steps.iter().map(|s| &s.report)
}
