//! RT1b-1: boundary functions only; no screen wiring until RT1b-2.
use super::*;
use chemifacta_economy::research::ResearchRuntime;
use chemifacta_research::work::JobDraft;

impl State {
    pub(super) fn ensure_research(&mut self) -> Result<(), String> {
        if self.research_work.is_none() {
            self.research_work =
                Some(ResearchRuntime::migrate(self.economy.day(), 0).map_err(err)?);
        }
        Ok(())
    }
    pub(super) fn sync_research_laboratories(&mut self, planet: &World) -> Result<(), String> {
        self.ensure_research()?;
        let work = &mut self.research_work.as_mut().unwrap().work;
        for &region in planet.regions().keys() {
            for base in &planet
                .knowledge()
                .region(region)
                .map_err(planet_error)?
                .bases
            {
                if base.kind == chemifacta_planet::BaseKind::ResearchStation
                    && !work
                        .laboratories()
                        .values()
                        .any(|l| l.region == region && l.site == base.site)
                {
                    work.add_laboratory(region, base.site, false).map_err(err)?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn advance_research(&mut self, planet: Option<&World>) -> Result<(), String> {
        if let Some(planet) = planet {
            self.sync_research_laboratories(planet)?;
        }
        self.ensure_research()?;
        self.research_work
            .as_mut()
            .unwrap()
            .advance_day(&mut self.economy)
            .map_err(err)
    }
}

#[godot_api(secondary)]
impl EconomySession {
    #[func]
    fn research_state(&self) -> VarDictionary {
        response((|| {
            let state = self.live()?;
            let research = state
                .research_work
                .as_ref()
                .ok_or("research state missing")?;
            let jobs: Vec<_> = research
                .work
                .jobs()
                .values()
                .map(|j| j.player_view())
                .collect();
            Ok(
                json!({"ok":true,"day":research.work.day(),"laboratories":research.work.laboratories(),
                "jobs":jobs,"queue":research.work.queue(),"daily_wage":research.work.config().daily_wage,
                "bench_cost":research.work.config().bench_cost,"instruments_per_bench":research.work.config().instruments_per_bench}),
            )
        })())
    }
    /// Takes custody of an existing LAB session; it cannot be used twice.
    #[func]
    fn research_deposit(
        &mut self,
        mut lab: Gd<LabSession>,
        specimen: i64,
        region: i64,
    ) -> VarDictionary {
        response((|| {
            let id = u64::try_from(specimen).map_err(err)?;
            let region = region_number(region)?;
            if region != HOME_REGION
                && !self
                    .planet
                    .as_ref()
                    .ok_or("missing planet")?
                    .regions()
                    .contains_key(&region)
            {
                return Err("research specimen region unavailable".into());
            }
            let artifact = lab.bind().research_record().ok_or("missing specimen session")?;
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            next.research_work
                .as_mut()
                .unwrap()
                .work
                .deposit(id, region, artifact)
                .map_err(err)?;
            lab.bind_mut().release_to_research();
            self.state = Some(next);
            Ok(json!({"ok":true,"specimen":id}))
        })())
    }
    #[func]
    fn research_enqueue(&mut self, draft_json: GString) -> VarDictionary {
        response((|| {
            let input = draft_json.to_string();
            if input.len() > 1024 * 1024 {
                return Err("research draft limit".into());
            }
            let draft: JobDraft = serde_json::from_str(&input).map_err(err)?;
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            let id = next
                .research_work
                .as_mut()
                .unwrap()
                .enqueue(draft, &mut next.economy)
                .map_err(err)?;
            self.state = Some(next);
            Ok(json!({"ok":true,"job":id}))
        })())
    }
    /// Commands carry internal codes; RT1c supplies all user-facing wording.
    #[func]
    fn research_command(
        &mut self,
        command: GString,
        laboratory: i64,
        target: i64,
        position: i64,
    ) -> VarDictionary {
        response((|| {
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            let lab = u64::try_from(laboratory).map_err(err)?;
            let target = u64::try_from(target).map_err(err)?;
            let research = next.research_work.as_mut().unwrap();
            match command.to_string().as_str() {
                "hire" => research.work.hire(lab).map_err(err)?,
                "dismiss" => research.work.dismiss(lab).map_err(err)?,
                "expand" => {
                    research.expand(lab, &mut next.economy).map_err(err)?;
                }
                "cancel" => research.work.cancel(target).map_err(err)?,
                "reorder" => research
                    .work
                    .reorder(target, usize::try_from(position).map_err(err)?)
                    .map_err(err)?,
                "clear" => research
                    .work
                    .clear_bench(lab, u32::try_from(target).map_err(err)?)
                    .map_err(err)?,
                _ => return Err("unknown research command".into()),
            }
            research.start_ready(&mut next.economy).map_err(err)?;
            self.state = Some(next);
            Ok(json!({"ok":true}))
        })())
    }
    /// Idempotently copy only completed/cancelled observations into the shared
    /// notebook. RT1's own notebook was already committed by the daily tick.
    #[func]
    fn research_publish(&mut self, mut notebook: Gd<NotebookSession>) -> VarDictionary {
        response((|| {
            let mut next = self.live()?.clone();
            next.ensure_research()?;
            let mut note = notebook.bind().recovery_notebook().clone();
            let mut serial = note.records().map(|r| r.metadata.id.0).max().unwrap_or(0);
            let mut count = 0;
            for record in next
                .research_work
                .as_ref()
                .unwrap()
                .work
                .notebook()
                .records()
            {
                if let Some(id) = next.research_note_links.get(&record.metadata.id) {
                    let actual = note.record(*id).ok_or("missing imported research record")?;
                    let mut expected = record.clone();
                    expected.metadata.id = *id;
                    if actual != &expected {
                        return Err("research notebook mismatch".into());
                    }
                    continue;
                }
                serial = serial
                    .checked_add(1)
                    .ok_or("research notebook ID overflow")?;
                let mut imported = record.clone();
                imported.metadata.id = RecordId(serial);
                note.insert_record(imported).map_err(err)?;
                next.research_note_links
                    .insert(record.metadata.id, RecordId(serial));
                count += 1;
            }
            notebook.bind_mut().commit_recovery_notebook(note);
            self.state = Some(next);
            Ok(json!({"ok":true,"imported_count":count}))
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_research_field_migrates_today_without_retroactive_payroll() {
        let mut state = State::new(17).unwrap();
        state.economy.advance_day(0).unwrap();
        let mut old = serde_json::to_value(&state).unwrap();
        old.as_object_mut().unwrap().remove("research_work");
        let mut loaded: State = serde_json::from_value(old).unwrap();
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
        assert_eq!(loaded.economy.funds(), money - 200);
        loaded.validate().unwrap();
        let restored: State =
            serde_json::from_slice(&serde_json::to_vec(&loaded).unwrap()).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.research_work, loaded.research_work);
    }

    #[test]
    fn research_runs_after_planet_and_station_census_is_idempotent() {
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
        assert_eq!(
            state
                .research_work
                .as_ref()
                .unwrap()
                .work
                .laboratories()
                .len(),
            2
        );
        planet.advance_day().unwrap();
        state.economy = planet.economy().clone();
        let before = state.economy.funds();
        state.advance_research(Some(&planet)).unwrap();
        assert_eq!(state.economy.funds(), before - 300);
        assert_eq!(
            state.research_work.as_ref().unwrap().work.day(),
            planet.day() + 1
        );
        state.validate().unwrap();
        assert!(state.advance_research(Some(&planet)).is_err());
    }
}
