//! RT1b-1: the research work queue's boundary for the screens (RT1c wires
//! them; no GDScript calls these yet). Every command is all or nothing on a
//! candidate state. Views carry numbers and codes only; the screens word
//! them (docs/design/rt1c-screens.md).
use super::*;
use chemifacta_economy::research::ResearchRuntime;
use chemifacta_research::ResearchError;
use chemifacta_research::work::{
    AnalysisResult, CENTRAL_LABORATORY, JobDraft, PanelWork, refusal_code,
};

impl State {
    /// A save from before RT1: its institute starts today, nothing is paid
    /// for the days already played.
    pub(super) fn ensure_research(&mut self) -> Result<(), String> {
        if self.research_work.is_none() {
            self.research_work = Some(ResearchRuntime::migrate(self.economy.day()).map_err(err)?);
        }
        Ok(())
    }
    pub(super) fn research_mut(&mut self) -> Result<&mut ResearchRuntime, String> {
        self.ensure_research()?;
        self.research_work
            .as_mut()
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())
    }
    /// Every research station on the planet has its laboratory (idempotent).
    pub(super) fn sync_research_laboratories(&mut self, planet: &World) -> Result<(), String> {
        let work = &mut self.research_mut()?.work;
        for &region in planet.regions().keys() {
            for base in &planet
                .knowledge()
                .region(region)
                .map_err(planet_error)?
                .bases
            {
                if base.kind == chemifacta_planet::BaseKind::ResearchStation {
                    work.ensure_station(region, base.site).map_err(err)?;
                }
            }
        }
        Ok(())
    }
    /// The research part of the day, after the factories, freight and
    /// environment of every region (the economy is on the new day).
    pub(super) fn advance_research(&mut self, planet: Option<&World>) -> Result<(), String> {
        if let Some(planet) = planet {
            self.sync_research_laboratories(planet)?;
        }
        self.ensure_research()?;
        let economy = &mut self.economy;
        self.research_work
            .as_mut()
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?
            .advance_day(economy)
            .map_err(err)
    }
}

/// PH1c: the researchers the institute may employ (None: no phase limits).
fn institute_researcher_limit(economy: &Economy) -> Result<Option<u32>, String> {
    Ok(chemifacta_planet::GreatWorkData::bundled()
        .map_err(planet_error)?
        .researcher_limit(economy))
}

fn research_view(state: &State) -> Result<Value, String> {
    let research = state
        .research_work
        .as_ref()
        .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
    let work = &research.work;
    let jobs: Vec<_> = work.jobs().values().map(|j| j.player_view()).collect();
    let running = jobs
        .iter()
        .filter(|j| j.status == chemifacta_research::work::JobStatus::Running)
        .count();
    let mut view = json!({
        "ok": true,
        "day": work.day(),
        "daily_wage": work.config().daily_wage,
        "bench_cost": work.config().bench_cost,
        "instruments_per_bench": work.config().instruments_per_bench,
        "laboratories": work.laboratories().values().collect::<Vec<_>>(),
        "jobs": jobs,
        "queue": work.queue(),
        "running_count": running,
        "waiting_count": work.queue().len(),
                "specimens": work.specimen_views(),
        "unpublished_records": work.outbox().len(),
        "panels": chemifacta_research::work::PANELS
            .iter()
            .map(|p| (p.to_string(), json!(work.panel_pending(p))))
            .collect::<serde_json::Map<String, Value>>(),
        "deliveries": work
            .deliveries()
            .iter()
            .map(|d| json!({"job": d.job, "panel": d.panel, "cancelled": d.cancelled,
                "completed_day": d.completed_day, "has_result": d.after.is_some()}))
            .collect::<Vec<_>>(),
    });
    // PH1c: only a game with phase limits has the two fields.
    if let Some(limit) = institute_researcher_limit(&state.economy)? {
        view["institute_researchers"] = json!(work.institute_researchers());
        view["institute_researcher_limit"] = json!(limit);
    }
    Ok(view)
}

/// A JSON array of strings (the panel's exports after each stage).
fn parse_exports(input: &GString) -> Result<Vec<String>, String> {
    let input = input.to_string();
    if input.len() > 64 * chemifacta_research::work::MAXIMUM_PANEL_BYTES {
        return Err(crate::translation::source("RUST_COMMON_ERROR_SAVE_LIMIT").into());
    }
    serde_json::from_str(&input).map_err(err)
}

fn panel_work(
    panel: &GString,
    before: &GString,
    afters: &GString,
    action: &GString,
) -> Result<chemifacta_research::work::PanelWork, ResearchFailure> {
    let before = before.to_string();
    let checkpoints = chemifacta_research::work::checkpoints(&before, parse_exports(afters)?)?;
    Ok(chemifacta_research::work::PanelWork {
        panel: panel.to_string(),
        before,
        checkpoints,
        action: action.to_string(),
        analysis: None,
    })
}

/// What panel work would take (`research_estimate_panel`).
fn panel_estimate_view(
    state: &State,
    panel: &str,
    laboratory: i64,
    before: &str,
    afters_json: &str,
) -> Result<Value, ResearchFailure> {
    let lab = u64::try_from(laboratory).map_err(err)?;
    if afters_json.len() > 64 * chemifacta_research::work::MAXIMUM_PANEL_BYTES {
        return Err(crate::translation::source("RUST_COMMON_ERROR_SAVE_LIMIT")
            .to_string()
            .into());
    }
    let afters: Vec<String> = serde_json::from_str(afters_json).map_err(err)?;
    let work = chemifacta_research::work::PanelWork {
        panel: panel.into(),
        before: before.into(),
        checkpoints: chemifacta_research::work::checkpoints(before, afters)?,
        action: "estimate".into(),
        analysis: None,
    };
    let research = state
        .research_work
        .as_ref()
        .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
    let (estimate, cost) = research.estimate_panel(lab, &work, &state.economy)?;
    Ok(
        json!({"ok": true, "timing": estimate.timing, "days": estimate.days,
        "result_day": research.work.day() + estimate.days, "cost": cost,
        "minimum": estimate.minimum}),
    )
}

/// A refusal the player can act on carries its code; the screen words it.
fn research_response(r: Result<Value, ResearchFailure>) -> VarDictionary {
    match r {
        Ok(v) => response(Ok(v)),
        Err(ResearchFailure::Refused(code)) => dictionary(json!({"ok": false, "error": {
            "kind": "research", "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}})),
        Err(ResearchFailure::Other(e)) => response(Err(e)),
    }
}

pub(crate) enum ResearchFailure {
    Refused(&'static str),
    Other(String),
}

impl From<String> for ResearchFailure {
    fn from(e: String) -> Self {
        Self::Other(e)
    }
}

impl From<&str> for ResearchFailure {
    fn from(e: &str) -> Self {
        Self::Other(e.into())
    }
}

impl From<ResearchError> for ResearchFailure {
    fn from(e: ResearchError) -> Self {
        match refusal_code(&e) {
            Some(code) => Self::Refused(code),
            None => Self::Other(e.to_string()),
        }
    }
}

/// `research_estimate`'s result on `state`.
fn estimate_view(state: &State, draft: &JobDraft) -> Result<Value, ResearchFailure> {
    let research = state
        .research_work
        .as_ref()
        .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
    let (estimate, cost) = research.estimate(draft, &state.economy)?;
    Ok(
        json!({"ok": true, "timing": estimate.timing, "days": estimate.days,
        "result_day": research.work.day() + estimate.days, "cost": cost,
        "after_pending_work": estimate.after_pending_work, "at_hand": estimate.at_hand,
        "minimum": estimate.minimum}),
    )
}

fn parse_draft(input: &GString) -> Result<JobDraft, String> {
    let input = input.to_string();
    if input.len() > 1024 * 1024 || input.contains("__delivered__") {
        return Err(crate::translation::source("RUST_ECONOMY_ERROR_PROCEDURE").into());
    }
    serde_json::from_str(&input)
        .map_err(|_| crate::translation::source("RUST_ECONOMY_ERROR_PROCEDURE").into())
}

/// RES3b: what the water bench asks of the research queue.
impl EconomySession {
    /// Fuel's heat to the vessel (J/kg), for the materials of an analysis.
    pub(crate) fn water_fuel_j_per_kg(&self) -> Result<f64, String> {
        let research = self
            .live()?
            .research_work
            .as_ref()
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
        Ok(research.work.config().materials.fuel_effective_j_per_kg)
    }
    /// What the analysis would take and cost if it started now.
    pub(crate) fn water_estimate(&self, work: &PanelWork) -> Result<Value, ResearchFailure> {
        let state = self.live()?;
        let research = state
            .research_work
            .as_ref()
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
        let (estimate, cost) = research.estimate_panel(CENTRAL_LABORATORY, work, &state.economy)?;
        Ok(json!({"ok": true, "days": estimate.days,
            "result_day": research.work.day() + estimate.days, "cost": cost,
            "timing": estimate.timing}))
    }
    /// Queue the analysis at the central laboratory; the job's number.
    pub(crate) fn water_enqueue(&mut self, work: PanelWork) -> Result<u64, ResearchFailure> {
        if let Some(refused) = self.refuse_while_busy() {
            let _ = refused;
            return Err("busy".into());
        }
        let mut next = self.live()?.clone();
        next.ensure_research()?;
        let research = next
            .research_work
            .as_mut()
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
        let id = research.enqueue_analysis(CENTRAL_LABORATORY, work, &mut next.economy)?;
        next.validate()?;
        self.state = Some(next);
        Ok(id)
    }
    /// The analyses that have ended and wait for the water bench.
    pub(crate) fn water_results(&self) -> Result<Vec<AnalysisResult>, String> {
        Ok(self
            .live()?
            .research_work
            .as_ref()
            .map(|r| r.work.analysis_results().to_vec())
            .unwrap_or_default())
    }
    /// The water bench has taken in the end of the analysis `job`.
    pub(crate) fn water_confirm(&mut self, job: u64) -> Result<(), ResearchFailure> {
        let mut next = self.live()?.clone();
        next.research_mut()?.work.confirm_analysis(job)?;
        next.validate()?;
        self.state = Some(next);
        Ok(())
    }
    /// Where an analysis job is: its status, why it waits, the day it ends.
    pub(crate) fn water_job(&self, job: u64) -> Option<Value> {
        let research = self.live().ok()?.research_work.as_ref()?;
        let j = research.work.jobs().get(&job)?.player_view();
        Some(
            json!({"status": j.status, "waiting": j.waiting, "expected_day": j.expected_day,
            "started_day": j.started_day, "paid_silver": j.paid_silver}),
        )
    }
    /// The result is in its panels (`peer_current` for a transfer's other
    /// bench): forget the delivery.
    fn confirm_delivered(
        &mut self,
        job: i64,
        current: &GString,
        peer_current: Option<&GString>,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let job = u64::try_from(job).map_err(err)?;
            let mut next = self.live()?.clone();
            let research = next.research_mut()?;
            let d = research
                .work
                .deliveries()
                .iter()
                .find(|d| d.job == job)
                .ok_or_else(|| err("delivery"))?;
            let expected = d.after.as_deref().unwrap_or(&d.before);
            let peer_expected = d
                .peer
                .as_ref()
                .map(|p| p.after.as_deref().unwrap_or(&p.before));
            let current = current.to_string();
            let peer_current = peer_current.map(|c| c.to_string());
            if current != expected || peer_current.as_deref() != peer_expected {
                return Err(err("panel state").into());
            }
            research.work.confirm_delivery(job)?;
            next.validate()?;
            self.state = Some(next);
            Ok(json!({"ok": true}))
        })())
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// Laboratories, benches, researchers, jobs (views), the queue and where
    /// each specimen is. No procedure, chemistry or future reading.
    #[func]
    fn research_state(&self) -> VarDictionary {
        response((|| research_view(self.live()?))())
    }
    /// The days of every published research record, by notebook record id
    /// (「第 %d 日 開始 → 第 %d 日 完了」, cancelled records).
    #[func]
    fn research_record_dates(&self) -> VarDictionary {
        response((|| {
            let research =
                self.live()?.research_work.as_ref().ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            let records: BTreeMap<_, _> = research
                .work
                .published()
                .iter()
                .map(|(id, d)| (id.0.to_string(), d))
                .collect();
            Ok(json!({"ok": true, "records": records}))
        })())
    }
    /// Move the bench session's specimen (its complete replay) into the
    /// central institute's storage. The session is emptied: the material is
    /// moved, never copied.
    #[func]
    fn research_deposit(&mut self, mut lab: Gd<LabSession>) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let artifact = lab
                .bind()
                .research_record()
                .ok_or(crate::translation::source(
                    "RUST_ECONOMY_ERROR_LAB_CONNECTION",
                ))?;
            let host = lab.bind().research_host();
            let mut next = self.live()?.clone();
            let id = next.research_mut()?.work.deposit_hosted(
                chemifacta_research::work::CENTRAL_REGION,
                artifact,
                host,
            )?;
            next.validate()?;
            lab.bind_mut().release_to_research(id);
            self.state = Some(next);
            Ok(json!({"ok": true, "specimen": id}))
        })())
    }
    /// What a draft would take if it started now: the time by component,
    /// the day of the result and the price of the materials to buy.
    #[func]
    fn research_estimate(&self, draft_json: GString) -> VarDictionary {
        research_response((|| estimate_view(self.live()?, &parse_draft(&draft_json)?))())
    }
    /// UI3: `research_estimate` off the main thread. A newer draft replaces
    /// the one still estimated (its result is discarded).
    /// `poll_research_estimate` returns exactly what `research_estimate`
    /// would have returned. Changes nothing.
    #[func]
    fn start_research_estimate(&mut self, draft_json: GString) -> VarDictionary {
        self.estimating = None;
        let work = match (|| {
            Ok::<_, ResearchFailure>((self.live()?.clone(), parse_draft(&draft_json)?))
        })() {
            Ok((state, draft)) => crate::background::Background::spawn("estimate", move || {
                estimate_view(&state, &draft)
            }),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => {
                self.estimating = Some(work);
                dictionary(json!({"ok": true}))
            }
            Err(e) => response(Err(e)),
        }
    }
    #[func]
    fn poll_research_estimate(&mut self) -> VarDictionary {
        let Some(work) = self.estimating.as_mut() else {
            return response(Err(crate::translation::source(
                "RUST_PROCESS_ERROR_WORKER_MISSING",
            )
            .into()));
        };
        match work.poll() {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                self.estimating = None;
                research_response(result.map_err(ResearchFailure::Other).and_then(|r| r))
            }
        }
    }
    /// UI3: the start of a request (`research_enqueue`) prepared off the
    /// main thread: the procedure is carried out there on a copy (the work's
    /// plan memo keeps it), then `poll_research_enqueue` requests it on the
    /// institution as it is (the same plan, at once) and returns exactly what
    /// `research_enqueue` returns. Refused while a day is calculated; the
    /// clock starts no day while a request is prepared (`research_preparing`).
    #[func]
    fn start_research_enqueue(&mut self, draft_json: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        if self.preparing.is_some() {
            return response(Err(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into()
            ));
        }
        let copy = parse_draft(&draft_json)
            .ok()
            .and_then(|draft| Some((self.live().ok()?.research_work.clone()?, draft)));
        let work = match copy {
            Some((research, draft)) => crate::background::Background::spawn("request", move || {
                // Only the plan is wanted (kept by the memo); the refusals
                // come from the request itself.
                let _ = research.work.estimate(&draft);
            }),
            None => Ok(crate::background::Background::ready(())),
        };
        match work {
            Ok(work) => {
                self.preparing = Some((work, draft_json));
                dictionary(json!({"ok": true}))
            }
            Err(e) => response(Err(e)),
        }
    }
    /// Pending while the start is prepared (and while a day is calculated);
    /// then the request's result (once).
    #[func]
    fn poll_research_enqueue(&mut self) -> VarDictionary {
        let Some((work, _)) = self.preparing.as_mut() else {
            return response(Err(crate::translation::source(
                "RUST_PROCESS_ERROR_WORKER_MISSING",
            )
            .into()));
        };
        if !work.is_finished() || self.advancing.is_some() {
            return dictionary(json!({"ok": true, "pending": true}));
        }
        let Some((mut work, draft_json)) = self.preparing.take() else {
            return response(Err(
                crate::translation::source("RUST_COMMON_ERROR_DATA").into()
            ));
        };
        if let Some(Err(e)) = work.poll() {
            return response(Err(e));
        }
        self.research_enqueue(draft_json)
    }
    /// Whether a request's start is being prepared (the clock waits).
    #[func]
    fn research_preparing(&self) -> bool {
        self.preparing.is_some()
    }
    /// Queue a job (`JobDraft` JSON); it starts at once if its bench is free.
    #[func]
    fn research_enqueue(&mut self, draft_json: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let draft = parse_draft(&draft_json)?;
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            let research = next
                .research_work
                .as_mut()
                .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
            let id = research.enqueue(draft, &mut next.economy)?;
            next.validate()?;
            let view = research_view(&next)?;
            self.state = Some(next);
            Ok(json!({"ok": true, "job": id, "research": view, "state": self.player_view()?}))
        })())
    }
    /// `hire` / `dismiss` / `expand` (laboratory), `cancel` / `earlier` /
    /// `later` / `reorder` (target = job, position for reorder), `clear`
    /// (laboratory, target = bench). Then whatever can start starts.
    #[func]
    fn research_command(
        &mut self,
        command: GString,
        laboratory: i64,
        target: i64,
        position: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            let lab = u64::try_from(laboratory).map_err(err)?;
            let target = u64::try_from(target).map_err(err)?;
            let position = usize::try_from(position).map_err(err)?;
            let command = command.to_string();
            // PH1c: the institute's researcher limit of the current phase.
            let limit = institute_researcher_limit(&next.economy)?;
            let research = next
                .research_work
                .as_mut()
                .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
            match command.as_str() {
                "expand" => {
                    research.expand(lab, &mut next.economy)?;
                }
                "hire" | "dismiss" | "cancel" | "earlier" | "later" | "reorder" | "clear" => {
                    research.command(&mut next.economy, |w| match command.as_str() {
                        "hire" => match limit {
                            Some(limit) => w.hire_within(lab, limit),
                            None => w.hire(lab),
                        },
                        "dismiss" => w.dismiss(lab),
                        "cancel" => w.cancel(target),
                        "earlier" => w.shift(target, true),
                        "later" => w.shift(target, false),
                        "reorder" => w.reorder(target, position),
                        _ => w.clear_bench(
                            lab,
                            u32::try_from(target)
                                .map_err(|_| ResearchError::Missing("bench".into()))?,
                        ),
                    })?;
                }
                _ => return Err(err("research command").into()),
            }
            next.validate()?;
            let view = research_view(&next)?;
            self.state = Some(next);
            Ok(json!({"ok": true, "research": view, "state": self.player_view()?}))
        })())
    }
    /// Send a stored specimen to `laboratory`'s region by the planet's routes
    /// (the same days as a field sample's carriage).
    #[func]
    fn research_transport_quote(&self, specimen: i64, laboratory: i64) -> VarDictionary {
        research_response((|| {
            let id = u64::try_from(specimen).map_err(err)?;
            let lab = u64::try_from(laboratory).map_err(err)?;
            let research =
                self.live()?.research_work.as_ref().ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            let from = research
                .work
                .specimen_view(id)
                .ok_or_else(|| err("specimen"))?
                .region;
            let to = research
                .work
                .laboratories()
                .get(&lab)
                .ok_or_else(|| err("laboratory"))?
                .region;
            let days = planet_config()?
                .route_days_between(from, to)
                .ok_or_else(|| err("route"))?;
            Ok(json!({"ok": true, "arrival_day": research.work.day() + days.max(1)}))
        })())
    }
    #[func]
    fn research_transport(&mut self, specimen: i64, laboratory: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let id = u64::try_from(specimen).map_err(err)?;
            let lab = u64::try_from(laboratory).map_err(err)?;
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            let research = next
                .research_work
                .as_mut()
                .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
            let from = research
                .work
                .specimen_view(id)
                .ok_or_else(|| err("specimen"))?
                .region;
            let to = research
                .work
                .laboratories()
                .get(&lab)
                .ok_or_else(|| err("laboratory"))?
                .region;
            let days = planet_config()?
                .route_days_between(from, to)
                .ok_or_else(|| err("route"))?;
            let arrival = research.work.day() + days.max(1);
            research.command(&mut next.economy, |w| w.transport(id, to, arrival))?;
            next.validate()?;
            let view = research_view(&next)?;
            self.state = Some(next);
            Ok(json!({"ok": true, "arrival_day": arrival, "research": view}))
        })())
    }
    /// The specimen a bench session mirrors (0: the session is live material),
    /// and where it is.
    #[func]
    fn research_bench(&self, lab: Gd<LabSession>) -> VarDictionary {
        response((|| {
            let Some(id) = lab.bind().view_of() else {
                return Ok(json!({"ok": true, "specimen": 0}));
            };
            let research =
                self.live()?.research_work.as_ref().ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            Ok(json!({"ok": true, "specimen": id, "view": research.work.specimen_view(id)}))
        })())
    }
    /// Mark a bench session (restored from a save) as the mirror of the
    /// specimen it was saved as (its record must be the specimen's).
    #[func]
    fn research_mirror(&self, mut lab: Gd<LabSession>, specimen: i64) -> VarDictionary {
        response((|| {
            let id = u64::try_from(specimen).map_err(err)?;
            let research =
                self.live()?.research_work.as_ref().ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            let record = research
                .work
                .specimen_record(id)
                .ok_or_else(|| err("specimen"))?
                .clone();
            let mut guard = lab.bind_mut();
            let mirrored = guard.mirror_record().ok_or_else(|| err("mirror"))?;
            if record.steps.len() < mirrored.steps.len()
                || record.steps[..mirrored.steps.len()] != mirrored.steps[..]
            {
                return Err(err("mirror and specimen differ"));
            }
            guard.release_to_research(id);
            guard.advance_mirror(&record)?;
            Ok(json!({"ok": true, "specimen": id}))
        })())
    }
    /// RT1b-3: show a research specimen's bench in `lab` (a read-only copy,
    /// for the bench screen's other benches).
    #[func]
    fn research_view_into(&self, mut lab: Gd<LabSession>, specimen: i64) -> VarDictionary {
        response((|| {
            let id = u64::try_from(specimen).map_err(err)?;
            let research =
                self.live()?.research_work.as_ref().ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            let record = research
                .work
                .specimen_record(id)
                .ok_or_else(|| err("specimen"))?;
            let host = research
                .work
                .specimen_host(id)
                .ok_or_else(|| err("specimen host"))?;
            let session = crate::lab_session::Session::from_specimen(host, record).map_err(err)?;
            lab.bind_mut().show_specimen(id, session);
            Ok(json!({"ok": true, "specimen": id}))
        })())
    }
    /// After work on the mirrored specimen finished: show its new state
    /// (the same operations carried out on the mirror and checked).
    #[func]
    fn research_sync_view(&self, mut lab: Gd<LabSession>) -> VarDictionary {
        response((|| {
            let Some(id) = lab.bind().view_of() else {
                return Ok(json!({"ok": true, "specimen": 0}));
            };
            let research =
                self.live()?.research_work.as_ref().ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            let record = research
                .work
                .specimen_record(id)
                .ok_or_else(|| err("specimen"))?
                .clone();
            lab.bind_mut().advance_mirror(&record)?;
            Ok(json!({"ok": true, "specimen": id}))
        })())
    }
    /// Take the mirrored specimen back out of research custody, so the bench
    /// session is material again (to deliver an order from it).
    #[func]
    fn research_checkout(&mut self, mut lab: Gd<LabSession>) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let Some(id) = lab.bind().view_of() else {
                return Ok(json!({"ok": true, "specimen": 0}));
            };
            let mut next = self.live()?.clone();
            let record = next.research_mut()?.work.withdraw(id)?;
            if lab.bind().mirror_record().as_ref() != Some(&record) {
                return Err(err("mirror and specimen differ").into());
            }
            next.validate()?;
            lab.bind_mut().take_back();
            self.state = Some(next);
            Ok(json!({"ok": true, "specimen": id}))
        })())
    }
    /// What panel work would take: `afters_json` is the JSON array of the
    /// panel's exports after each stage of the work, `before` its export
    /// before the work (the caller puts the panel back to `before`).
    #[func]
    fn research_estimate_panel(
        &self,
        panel: GString,
        laboratory: i64,
        before: GString,
        afters_json: GString,
    ) -> VarDictionary {
        research_response((|| {
            panel_estimate_view(
                self.live()?,
                &panel.to_string(),
                laboratory,
                &before.to_string(),
                &afters_json.to_string(),
            )
        })())
    }
    /// MET1c-2: `research_estimate_panel` off the main thread (it replays
    /// the panel's records): a ticket for `poll_research_estimate_panel`.
    #[func]
    fn start_research_estimate_panel(
        &mut self,
        panel: GString,
        laboratory: i64,
        before: GString,
        afters_json: GString,
    ) -> VarDictionary {
        let state = match self.live() {
            Ok(state) => state.clone(),
            Err(e) => return response(Err(e)),
        };
        let (panel, before, afters) = (
            panel.to_string(),
            before.to_string(),
            afters_json.to_string(),
        );
        let work = crate::background::Background::spawn("estimate", move || {
            panel_estimate_view(&state, &panel, laboratory, &before, &afters)
        });
        match work {
            Ok(work) => {
                dictionary(json!({"ok": true, "ticket": self.panel_estimates.insert(work)}))
            }
            Err(e) => response(Err(e)),
        }
    }
    /// The estimate of `start_research_estimate_panel` (`pending` until it
    /// is done; then what `research_estimate_panel` returns, once).
    #[func]
    fn poll_research_estimate_panel(&mut self, ticket: i64) -> VarDictionary {
        match self.panel_estimates.poll(ticket) {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                research_response(result.map_err(ResearchFailure::Other).and_then(|r| r))
            }
        }
    }
    #[func]
    fn discard_research_estimate_panel(&mut self, ticket: i64) {
        self.panel_estimates.discard(ticket);
    }
    /// Request panel work (see `research_estimate_panel`). The result is held
    /// until the work has physically finished; the panel shows `before`.
    #[func]
    fn research_request_panel(
        &mut self,
        panel: GString,
        laboratory: i64,
        before: GString,
        afters_json: GString,
        action: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let lab = u64::try_from(laboratory).map_err(err)?;
            let work = panel_work(&panel, &before, &afters_json, &action)?;
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            let research = next
                .research_work
                .as_mut()
                .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
            let id = research.enqueue_panel(lab, work, &mut next.economy)?;
            next.validate()?;
            let view = research_view(&next)?;
            let job = next
                .research_work
                .as_ref()
                .and_then(|r| r.work.jobs().get(&id))
                .map(|j| j.player_view());
            self.state = Some(next);
            Ok(
                json!({"ok": true, "job": id, "view": job, "research": view, "state": self.player_view()?}),
            )
        })())
    }
    /// FIX5: request carrying a lot to another bench: `before` and `afters`
    /// are the panel it leaves, `peer_*` the panel it goes to.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn research_request_transfer(
        &mut self,
        panel: GString,
        laboratory: i64,
        before: GString,
        afters_json: GString,
        action: GString,
        peer_panel: GString,
        peer_before: GString,
        peer_after: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let lab = u64::try_from(laboratory).map_err(err)?;
            let work = panel_work(&panel, &before, &afters_json, &action)?;
            let peer = chemifacta_research::work::Peer {
                panel: peer_panel.to_string(),
                before: peer_before.to_string(),
                after: peer_after.to_string(),
            };
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            let research = next
                .research_work
                .as_mut()
                .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
            let id = research.enqueue_transfer(lab, work, peer, &mut next.economy)?;
            next.validate()?;
            let view = research_view(&next)?;
            self.state = Some(next);
            Ok(json!({"ok": true, "job": id, "research": view, "state": self.player_view()?}))
        })())
    }
    /// The tests of the waiting screens: only work up to `seconds` is done on
    /// the spot (0: every request waits in the queue).
    #[func]
    fn research_set_working_day(&mut self, seconds: f64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            self.live_mut()?.ensure_research()?;
            self.live_mut()?
                .research_mut()?
                .work
                .set_same_day_seconds(seconds)
                .map_err(err)?;
            Ok(json!({"ok": true}))
        })())
    }
    /// The panel's unfinished work (job view) and whether its result arrived.
    #[func]
    fn research_panel_state(&self, panel: GString) -> VarDictionary {
        response((|| {
            let research =
                self.live()?.research_work.as_ref().ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            let work = &research.work;
            let panel = panel.to_string();
            let job = work
                .panel_pending(&panel)
                .and_then(|id| work.jobs().get(&id))
                .map(|j| j.player_view());
            let delivery = work.delivery(&panel).map(|d| {
                json!({"job": d.job, "cancelled": d.cancelled, "has_result": d.after.is_some()})
            });
            Ok(json!({"ok": true, "job": job, "delivery": delivery}))
        })())
    }
    /// The panel's arrived result: the export to restore (`after`, null when
    /// it stopped before anything was done) and the export it replaces.
    #[func]
    fn research_delivery(&self, panel: GString) -> VarDictionary {
        response((|| {
            let research =
                self.live()?.research_work.as_ref().ok_or_else(|| {
                    crate::translation::source("RUST_COMMON_ERROR_DATA").to_string()
                })?;
            match research.work.delivery(&panel.to_string()) {
                None => Ok(json!({"ok": true, "job": 0})),
                Some(d) => Ok(json!({"ok": true, "job": d.job, "before": d.before,
                    "after": d.after, "cancelled": d.cancelled,
                    "peer": d.peer.as_ref().map(|p| json!({"panel": p.panel,
                        "before": p.before, "after": p.after}))})),
            }
        })())
    }
    /// The result is in the panel: `current` is the panel's export now (the
    /// delivered `after`, or `before` when nothing was done).
    #[func]
    fn research_confirm_delivery(&mut self, job: i64, current: GString) -> VarDictionary {
        self.confirm_delivered(job, &current, None)
    }
    /// FIX5: `research_confirm_delivery` of a transfer, with the other
    /// panel's export now.
    #[func]
    fn research_confirm_transfer(
        &mut self,
        job: i64,
        current: GString,
        peer_current: GString,
    ) -> VarDictionary {
        self.confirm_delivered(job, &current, Some(&peer_current))
    }
    /// Notices since the last call (finished work, work that cannot be paid
    /// for), with the laboratory and bench to name. Not saved.
    #[func]
    fn research_notices(&mut self) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let notices = self.live_mut()?.research_mut()?.work.take_notices();
            Ok(json!({"ok": true, "notices": notices}))
        })())
    }
    /// Write the finished jobs' records into the notebook, once (call after
    /// each day). Both are committed together or not at all.
    #[func]
    fn research_publish(&mut self, mut notebook: Gd<NotebookSession>) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        research_response((|| {
            let mut next = self.live()?.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let work = &mut next.research_mut()?.work;
            // Started work keeps its place among the notebook's events.
            work.bind_start_events(|| note.reserve_event())?;
            let ids = work.publish(&mut note)?;
            next.validate()?;
            notebook.bind_mut().commit_recovery_notebook(note);
            self.state = Some(next);
            let ids: Vec<_> = ids.iter().map(|id| id.0).collect();
            Ok(json!({"ok": true, "imported_count": ids.len(), "records": ids}))
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_save_gets_its_institute_today_without_back_pay() {
        let mut state = State::new(17).unwrap();
        state.economy.advance_day(0).unwrap();
        state.advance_research(None).unwrap();
        let mut old = serde_json::to_value(&state).unwrap();
        old.as_object_mut().unwrap().remove("research_work");
        let mut loaded: State = serde_json::from_value(old).unwrap();
        loaded.validate().unwrap();
        let money = loaded.economy.funds();
        loaded.ensure_research().unwrap();
        assert_eq!(loaded.economy.funds(), money);
        let work = &loaded.research_work.as_ref().unwrap().work;
        assert_eq!(work.day(), 2);
        assert!(work.jobs().is_empty());
        assert_eq!(work.laboratories()[&1].benches.len(), 2);
        assert_eq!(work.laboratories()[&1].researchers, 2);
        loaded.economy.advance_day(0).unwrap();
        loaded.advance_research(None).unwrap();
        let wage = loaded
            .research_work
            .as_ref()
            .unwrap()
            .work
            .config()
            .daily_wage;
        assert_eq!(loaded.economy.funds(), money - 2 * wage);
        loaded.validate().unwrap();
        let restored: State =
            serde_json::from_slice(&serde_json::to_vec(&loaded).unwrap()).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.research_work, loaded.research_work);
    }

    #[test]
    fn the_save_still_starts_with_its_version_and_keeps_research_apart() {
        let state = State::new(3).unwrap();
        let text = serde_json::to_string(&state).unwrap();
        assert!(
            text.starts_with("{\"version\":2,\"ledger\":"),
            "{}",
            &text[..40]
        );
        let value: Value = serde_json::from_str(&text).unwrap();
        assert!(value["research_work"]["work"]["laboratories"]["1"].is_object());
        assert!(value["ledger"].get("research").is_none());
    }

    #[test]
    fn research_runs_after_the_planet_and_stations_join_once() {
        let mut state = State::new(18).unwrap();
        let mut region = chemifacta_world::Region::generate(8141).unwrap();
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut planet = single_region_planet(region, runtime, state.economy.clone()).unwrap();
        planet
            .establish(HOME_REGION, chemifacta_planet::BaseKind::ResearchStation)
            .unwrap();
        state.economy = planet.economy().clone();
        state.sync_research_laboratories(&planet).unwrap();
        state.sync_research_laboratories(&planet).unwrap();
        let work = &state.research_work.as_ref().unwrap().work;
        assert_eq!(work.laboratories().len(), 2);
        planet.advance_day().unwrap();
        state.economy = planet.economy().clone();
        let before = state.economy.funds();
        state.advance_research(Some(&planet)).unwrap();
        let wage = state
            .research_work
            .as_ref()
            .unwrap()
            .work
            .config()
            .daily_wage;
        assert_eq!(state.economy.funds(), before - 3 * wage);
        assert_eq!(
            state.research_work.as_ref().unwrap().work.day(),
            planet.day() + 1
        );
        state.validate().unwrap();
        // The same day twice is refused.
        assert!(state.advance_research(Some(&planet)).is_err());
    }

    #[test]
    fn a_job_in_progress_survives_the_economy_document() {
        use chemifacta_lab::{ChemicalAmount, Lab, Phase, Selection};
        let mut state = State::new(6).unwrap();
        let mut bench = chemifacta_lab::Bench::default();
        let mut soda = Vessel::empty(VesselSpec::beaker(0.002));
        soda.inventory.push(ChemicalAmount {
            formula: "Na2CO3".into(),
            phase: Phase::Solid,
            mol: 0.1,
        });
        bench.vessels.insert("sodium-carbonate".into(), soda);
        bench
            .vessels
            .insert("beaker".into(), Vessel::empty(VesselSpec::beaker(0.002)));
        bench.heaters.insert(
            "heater".into(),
            chemifacta_lab::Heater {
                maximum_power_w: 1000.0,
                vessel: None,
                power_w: 0.0,
                evaporation_fraction: 0.0,
            },
        );
        let record = Lab::new(bench, 1).unwrap().record();
        let research = state.research_work.as_mut().unwrap();
        let specimen = research.work.deposit(1, record).unwrap();
        let mut ops = vec![Operation::Transfer {
            from: "sodium-carbonate".into(),
            to: "beaker".into(),
            fraction: 0.5,
            selection: Selection::Solid,
        }];
        // Two days of standing (the lab clock steps through it once).
        ops.extend((0..2).map(|_| Operation::Advance { seconds: 86_400.0 }));
        let draft = JobDraft {
            laboratory: 1,
            bench: 1,
            specimens: vec![specimen],
            samples: Vec::new(),
            sample: None,
            operations: ops,
            purpose: String::new(),
            method: "standing".into(),
        };
        let job = research.enqueue(draft, &mut state.economy).unwrap();
        state.economy.advance_day(0).unwrap();
        state.advance_research(None).unwrap();
        state.validate().unwrap();
        let text = serde_json::to_string(&state).unwrap();
        let mut restored: State = serde_json::from_str(&text).unwrap();
        restored.validate().unwrap();
        restored
            .research_work
            .as_ref()
            .unwrap()
            .validate_deep(restored.economy.day())
            .unwrap();
        for s in [&mut state, &mut restored] {
            for _ in 0..2 {
                s.economy.advance_day(0).unwrap();
                s.advance_research(None).unwrap();
            }
        }
        let work = &restored.research_work.as_ref().unwrap().work;
        assert_eq!(
            work.jobs()[&job].status,
            chemifacta_research::work::JobStatus::Completed
        );
        assert_eq!(work.outbox().len(), 1);
        assert_eq!(
            serde_json::to_string(&restored).unwrap(),
            serde_json::to_string(&state).unwrap()
        );
    }

    #[test]
    fn refusals_the_player_can_act_on_carry_codes() {
        let mut config = chemifacta_research::work::WorkConfig::bundled().unwrap();
        config.maximum_researchers = 2;
        let mut research = ResearchRuntime::with_config(1, config).unwrap();
        let e = research.work.hire(1).unwrap_err();
        assert!(matches!(
            ResearchFailure::from(e),
            ResearchFailure::Refused("researcher_limit")
        ));
        // A missing job is a data error, not a player refusal.
        let e = research.work.cancel(9).unwrap_err();
        assert!(matches!(
            ResearchFailure::from(e),
            ResearchFailure::Other(_)
        ));
    }
}
