//! W3: the regional screens' operations for any established planet region.
//!
//! Every function takes a planet region number. Region 1 runs the same code
//! as before W3 (its M10 world is lent to the WorldSession, its M14 runtime
//! to `regional`), so its results do not change. Regions 2.. act on their
//! part of the planet World only: the region's M10 world and M14 runtime from
//! the World, its held field samples from the economy document
//! (`State::region_samples`) and the one institution economy. A command
//! commits the region, its samples and the economy together, or nothing.
use super::*;
use crate::planet_view::Refusal;
use crate::world_session::{SURVEY_DAYS, WorldState};
use chemifacta_planet::{BaseKind, RegionNumber, ledger_region};

/// Days from sampling to the analysis result in region `n` (W3 design 2):
/// 2 at the central laboratory (region 1) or with a research station there;
/// otherwise the sample travels to the central laboratory first, 2 days plus
/// the fewest planet-route days from `n` to region 1.
pub(crate) fn analysis_days(planet: &World, n: RegionNumber) -> Result<u64, String> {
    if n == HOME_REGION
        || planet
            .knowledge()
            .region(n)
            .map_err(planet_error)?
            .bases
            .iter()
            .any(|b| b.kind == BaseKind::ResearchStation)
    {
        return Ok(SURVEY_DAYS);
    }
    let travel = planet
        .config()
        .route_days_between(n, HOME_REGION)
        .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
    Ok(SURVEY_DAYS + travel)
}

/// Region `n`'s M10 world joined with its held samples (n ≥ 2).
pub(super) fn region_world(
    planet: &World,
    n: RegionNumber,
    ledger: SampleLedger,
) -> Result<WorldState, String> {
    let state = planet
        .region(n)
        .map_err(|_| crate::translation::source("RUST_REGION_ERROR_NO_BASE").to_string())?;
    Ok(WorldState::with_samples(
        state.region().clone(),
        ledger,
        state.industry().industrial_ore_extracted().clone(),
        analysis_days(planet, n)?,
    ))
}

/// After a planet day: publish region `n`'s due analyses into its world.
pub(super) fn publish_region_samples(
    planet: &mut World,
    n: RegionNumber,
    ledger: &SampleLedger,
) -> Result<SampleLedger, String> {
    let mut world = region_world(planet, n, ledger.clone())?;
    world.publish_surveys()?;
    world.validate_samples()?;
    let ledger = world.ledger();
    let region = world.region;
    planet
        .with_region(n, |r, _, _| {
            *r = region;
            Ok(())
        })
        .map_err(planet_error)?;
    Ok(ledger)
}

/// OPS1: a water intake chosen on the screen by its logistics node; a
/// negative value takes the site's default intake.
fn intake_arg(intake: i64) -> Result<Option<NodeId>, String> {
    if intake < 0 {
        return Ok(None);
    }
    Ok(Some(NodeId(u32::try_from(intake).map_err(err)?)))
}

pub(crate) fn region_arg(region: i64) -> Result<RegionNumber, String> {
    region_number(region)
}

fn node_arg(node: i64) -> Result<NodeId, String> {
    Ok(NodeId(u32::try_from(node).map_err(err)?))
}

/// A region other than 1, taken out of the planet for one command.
pub(super) struct Remote {
    pub(super) number: RegionNumber,
    pub(super) world: WorldState,
    pub(super) runtime: RegionalIndustry,
    pub(super) map: crate::regional_view::RegionalMap,
}

pub(crate) fn check_remote_market_component(component: &str, exported: bool) -> Result<(), String> {
    let allowed = if exported {
        matches!(component, "Na2CO3" | "H2SO4")
    } else {
        matches!(component, "Na2CO3" | "H2SO4" | "NaCl")
    };
    if allowed {
        Ok(())
    } else {
        Err(crate::translation::source("RUST_ECONOMY_ERROR_DRY_PRODUCT").into())
    }
}

impl EconomySession {
    pub(super) fn planet_ref(&self) -> Result<&World, String> {
        self.planet
            .as_ref()
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION").into())
    }
    pub(super) fn remote(&self, n: RegionNumber) -> Result<Remote, String> {
        let planet = self.planet_ref()?;
        let ledger = self
            .live()?
            .region_samples
            .get(&n)
            .cloned()
            .unwrap_or_default();
        let world = region_world(planet, n, ledger)?;
        let runtime = planet.region(n).map_err(planet_error)?.industry().clone();
        let map = crate::regional_view::RegionalMap::new(&world.region);
        Ok(Remote {
            number: n,
            world,
            runtime,
            map,
        })
    }
    /// Commit a remote region, its samples and the economy document together.
    pub(super) fn commit_remote(&mut self, mut next: State, remote: Remote) -> Result<(), String> {
        remote.world.validate_samples()?;
        remote
            .runtime
            .validate(&remote.world.region)
            .map_err(regional_error)?;
        let ledger = remote.world.ledger();
        let mut planet = self.planet_ref()?.clone();
        let (region, runtime) = (remote.world.region, remote.runtime);
        planet
            .with_region(remote.number, |r, i, _| {
                *r = region;
                *i = runtime;
                Ok(())
            })
            .map_err(planet_error)?;
        if ledger.is_empty() {
            next.region_samples.remove(&remote.number);
        } else {
            next.region_samples.insert(remote.number, ledger);
        }
        next.validate()?;
        self.planet = Some(planet);
        self.state = Some(next);
        Ok(())
    }
    /// OPS1 「休止」 (`resume` false) or 「再開」 of a factory of any region.
    fn factory_command(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        factory: i64,
        resume: bool,
    ) -> VarDictionary {
        let (n, id) = match (region_arg(region), u64::try_from(factory).map_err(err)) {
            (Ok(n), Ok(id)) => (n, id),
            (Err(e), _) | (_, Err(e)) => return response(Err(e)),
        };
        let result = self.planet_command(world, |planet| {
            let start_day = if resume {
                Some(
                    planet
                        .resume_factory(n, id)
                        .map_err(crate::planet_view::refusal)?,
                )
            } else {
                planet
                    .pause_factory(n, id)
                    .map_err(crate::planet_view::refusal)?;
                None
            };
            Ok(json!({"factory_id": id, "region": n, "start_day": start_day}))
        });
        match result {
            Ok(v) => dictionary(v),
            Err(Refusal::Player(message)) => failure("sandbox", &message),
            Err(Refusal::Internal(detail)) => response(Err(detail)),
        }
    }
    /// The screen rule for building a factory outside region 1 (W3 design 2):
    /// the region needs a factory site.
    pub(crate) fn factory_site_in(&self, n: RegionNumber) -> Result<(), String> {
        self.factory_site(n)
    }
    fn factory_site(&self, n: RegionNumber) -> Result<(), String> {
        let bases = &self
            .planet_ref()?
            .knowledge()
            .region(n)
            .map_err(planet_error)?
            .bases;
        if bases.iter().any(|b| b.kind == BaseKind::FactorySite) {
            Ok(())
        } else {
            Err(crate::translation::source("RUST_REGION_ERROR_FACTORY_SITE").into())
        }
    }
    #[allow(clippy::too_many_arguments)] // The quote inputs plus intake and purification.
    #[allow(clippy::too_many_arguments)] // The quote inputs plus intake, purification and salt source.
    fn region_factory_quote(
        &self,
        n: RegionNumber,
        candidate: i64,
        route: chemifacta_process::soda::SodaRoute,
        settings: chemifacta_process::soda::SodaSettings,
        capacity_factor: f64,
        intake: Option<NodeId>,
        purification: Option<chemifacta_core::brine_purification::PurificationSettings>,
        dissolved_salt: bool,
    ) -> Result<
        (
            chemifacta_economy::regional::KnownFactoryQuote,
            chemifacta_world::Region,
        ),
        String,
    > {
        self.factory_site(n)?;
        let planet = self.planet_ref()?;
        let quote = planet
            .quote_factory_known_with_salt(
                n,
                NodeId(u32::try_from(candidate).map_err(err)?),
                route,
                settings,
                chemifacta_economy::regional::FactorySize::Pilot,
                capacity_factor,
                intake,
                purification,
                dissolved_salt,
            )
            .map_err(planet_error)?;
        Ok((
            quote,
            planet.region(n).map_err(planet_error)?.region().clone(),
        ))
    }
    #[allow(clippy::too_many_arguments)] // The build inputs plus intake, purification and salt source.
    fn region_factory_build(
        &mut self,
        world: Gd<WorldSession>,
        n: RegionNumber,
        candidate: i64,
        route: chemifacta_process::soda::SodaRoute,
        settings: chemifacta_process::soda::SodaSettings,
        capacity_factor: f64,
        intake: Option<NodeId>,
        purification: Option<chemifacta_core::brine_purification::PurificationSettings>,
        dissolved_salt: bool,
    ) -> VarDictionary {
        if let Err(e) = self.factory_site(n) {
            return response(Err(e));
        }
        let candidate = match u32::try_from(candidate) {
            Ok(c) => NodeId(c),
            Err(e) => return response(Err(err(e))),
        };
        let result = self.planet_command(world, |planet| {
            let id = planet
                .build_factory_purification_with_salt(
                    n,
                    candidate,
                    route,
                    settings,
                    chemifacta_economy::regional::FactorySize::Pilot,
                    capacity_factor,
                    intake,
                    purification,
                    dissolved_salt,
                )
                .map_err(|e| Refusal::from(planet_error(e)))?;
            let start_day = planet
                .region(n)
                .map_err(crate::planet_view::refusal)?
                .industry()
                .factories()[&id]
                .start_day;
            Ok(json!({"factory_id": id, "start_day": start_day, "region": n}))
        });
        match result {
            Ok(v) => dictionary(v),
            Err(Refusal::Player(message)) => failure("sandbox", &message),
            Err(Refusal::Internal(detail)) => response(Err(detail)),
        }
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// Regions with a base, for 「表示中の地域」: number, name keys, base
    /// kinds and analysis days. Cheap (no planet view). Region 1 only before
    /// the regional game starts.
    #[func]
    fn region_list(&self) -> VarDictionary {
        response((|| {
            let Some(planet) = &self.planet else {
                let slot = planet_config()?.slot(HOME_REGION).map_err(planet_error)?;
                return Ok(json!({"ok": true, "displayed": HOME_REGION, "regions": [
                    {"region": HOME_REGION, "name_key": slot.name_key,
                     "city_name_key": slot.city_name_key, "has_factory_site": false,
                     "has_research_station": false, "analysis_days": SURVEY_DAYS}]}));
            };
            let mut regions = Vec::new();
            for &n in planet.regions().keys() {
                let slot = planet.config().slot(n).map_err(planet_error)?;
                let bases = &planet.knowledge().region(n).map_err(planet_error)?.bases;
                regions.push(json!({"region": n, "name_key": slot.name_key,
                    "city_name_key": slot.city_name_key,
                    "has_factory_site": bases.iter().any(|b| b.kind == BaseKind::FactorySite),
                    "has_research_station": bases.iter().any(|b| b.kind == BaseKind::ResearchStation),
                    "analysis_days": analysis_days(planet, n)?}));
            }
            Ok(
                json!({"ok": true, "displayed": planet.displayed().unwrap_or(HOME_REGION),
                "regions": regions}),
            )
        })())
    }

    /// Fill `target` with region `region`'s map, observations and pending
    /// samples (n ≥ 2; region 1's view is the WorldSession itself). The
    /// snapshot is for display and the location comparison only.
    #[func]
    fn load_region_view(&self, mut target: Gd<WorldSession>, region: i64) -> VarDictionary {
        response((|| {
            let n = region_arg(region)?;
            if n == HOME_REGION {
                return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
            }
            let remote = self.remote(n)?;
            target.bind_mut().replace_world(remote.world);
            let mut view = target.bind().public_view()?;
            view["region"] = json!(n);
            Ok(view)
        })())
    }

    /// 試料の採取 in any region with a base. Outside region 1 without a
    /// research station the result arrives later (`analysis_days`).
    #[func]
    fn request_regional_survey_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let n = match region_arg(region) {
            Ok(n) => n,
            Err(e) => return response(Err(e)),
        };
        if n == HOME_REGION {
            return self.request_regional_survey(world, x_m, z_m);
        }
        response((|| {
            let Remote {
                number,
                mut world,
                mut runtime,
                map,
            } = self.remote(n)?;
            let mut next = self.live()?.clone();
            // RES3a: the exact solutes of a water sample.
            let mut solutes = None;
            world.request_survey_with(x_m, z_m, true, |region, position, liters| {
                let (parcel, drawn) = runtime
                    .extract_surface_water_solutes(region, position, liters)
                    .map_err(regional_error)?;
                solutes = Some(drawn);
                region.surface_water_sample(position, parcel).map_err(err)
            })?;
            if let Some(solutes) = solutes {
                world.set_last_sample_solutes(solutes)?;
            }
            if let Some(ore) = world.last_sample_ore()? {
                runtime.record_ore_survey(&ore).map_err(regional_error)?;
            }
            next.economy
                .charge_survey_in(ledger_region(number))
                .map_err(econ_error)?;
            let due_day = world.last_due_day().ok_or("sample")?;
            let analysis = world.analysis_days;
            self.commit_remote(
                next,
                Remote {
                    number,
                    world,
                    runtime,
                    map,
                },
            )?;
            let mut view = self.remote(n)?.world.view()?;
            view["region"] = json!(n);
            view["analysis_days"] = json!(analysis);
            view["due_day"] = json!(due_day);
            Ok(view)
        })())
    }

    #[func]
    #[allow(clippy::too_many_arguments)] // The region-1 quote inputs plus the region.
    fn quote_factory_known_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
    ) -> VarDictionary {
        self.quote_factory_intake_in(
            world,
            region,
            candidate,
            method,
            conditions_json,
            capacity_factor,
            notebook,
            -1,
        )
    }

    /// OPS1: `quote_factory_known_in` with the water intake chosen by its
    /// logistics node (`intake` < 0: the default intake of the site).
    #[func]
    #[allow(clippy::too_many_arguments)] // The known quote inputs plus the intake.
    fn quote_factory_intake_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
        intake: i64,
    ) -> VarDictionary {
        self.quote_factory_purification_in(
            world,
            region,
            candidate,
            method,
            conditions_json,
            GString::new(),
            capacity_factor,
            notebook,
            intake,
        )
    }

    /// PROC5c: `quote_factory_intake_in` with player-chosen `PurificationSettings` JSON.
    #[func]
    #[allow(clippy::too_many_arguments)] // The known quote inputs plus purification and intake.
    fn quote_factory_purification_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        purification_json: GString,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
        intake: i64,
    ) -> VarDictionary {
        response(
            self.factory_quote_job(
                &world,
                region,
                candidate,
                &method.to_string(),
                &conditions_json.to_string(),
                &purification_json.to_string(),
                capacity_factor,
                &notebook,
                intake,
            )
            .and_then(|job| job()),
        )
    }

    #[func]
    fn build_factory_conditions_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.build_factory_intake_in(
            world,
            region,
            candidate,
            method,
            conditions_json,
            capacity_factor,
            -1,
        )
    }

    /// OPS1: `build_factory_conditions_in` with the water intake (as in
    /// `quote_factory_intake_in`). The intake is saved with the factory.
    #[func]
    #[allow(clippy::too_many_arguments)] // The build inputs plus the intake.
    fn build_factory_intake_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
        intake: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.build_factory_purification_in(
            world,
            region,
            candidate,
            method,
            conditions_json,
            GString::new(),
            capacity_factor,
            intake,
        )
    }

    /// PROC5c: `build_factory_intake_in` with player-chosen `PurificationSettings` JSON.
    #[func]
    #[allow(clippy::too_many_arguments)] // The build inputs plus purification and intake.
    fn build_factory_purification_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        purification_json: GString,
        capacity_factor: f64,
        intake: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let (n, intake) = match (region_arg(region), intake_arg(intake)) {
            (Ok(n), Ok(intake)) => (n, intake),
            (Err(e), _) | (_, Err(e)) => return response(Err(e)),
        };
        let (purification, dissolved_salt) =
            match purification::parse_settings_and_salt(&purification_json.to_string()) {
                Ok(parsed) => parsed,
                Err(e) => return response(Err(e)),
            };
        if n == HOME_REGION {
            return self.build_conditions_with_purification_salt(
                world,
                candidate,
                method,
                conditions_json,
                purification,
                dissolved_salt,
                capacity_factor,
                intake,
            );
        }
        match factory_conditions(&method.to_string(), &conditions_json.to_string()) {
            Ok((route, settings)) => self.region_factory_build(
                world,
                n,
                candidate,
                route,
                settings,
                capacity_factor,
                intake,
                purification,
                dissolved_salt,
            ),
            Err(e) => response(Err(e)),
        }
    }

    /// OPS1 「休止」 of factory `factory` in region `region`: the crew is
    /// disbanded (no wages); the upkeep is still paid.
    #[func]
    fn pause_factory_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        factory: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.factory_command(world, region, factory, false)
    }

    /// OPS1 「再開」: the crew is reassembled; `start_day` is the first day
    /// the factory may produce.
    #[func]
    fn resume_factory_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        factory: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.factory_command(world, region, factory, true)
    }

    #[func]
    fn quote_factory_scaled_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: GString,
        recovery: f64,
        capacity_factor: f64,
    ) -> VarDictionary {
        let n = match region_arg(region) {
            Ok(n) => n,
            Err(e) => return response(Err(e)),
        };
        if n == HOME_REGION {
            return self.quote_factory_scaled(world, candidate, method, recovery, capacity_factor);
        }
        response((|| {
            let (route, settings) = factory_settings(&method.to_string(), recovery)?;
            let (quote, region) = self.region_factory_quote(
                n,
                candidate,
                route,
                settings,
                capacity_factor,
                None,
                None,
                false,
            )?;
            let mut value = crate::regional_view::known_quote_view(
                &quote,
                self.live()?.economy.player_view().day,
                &region,
            );
            value["region"] = json!(n);
            Ok(value)
        })())
    }

    #[func]
    fn build_factory_scaled_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: GString,
        recovery: f64,
        capacity_factor: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let n = match region_arg(region) {
            Ok(n) => n,
            Err(e) => return response(Err(e)),
        };
        if n == HOME_REGION {
            return self.build_factory_scaled(world, candidate, method, recovery, capacity_factor);
        }
        match factory_settings(&method.to_string(), recovery) {
            Ok((route, settings)) => self.region_factory_build(
                world,
                n,
                candidate,
                route,
                settings,
                capacity_factor,
                None,
                None,
                false,
            ),
            Err(e) => response(Err(e)),
        }
    }

    #[func]
    fn environment_view_in(&self, region: i64, mode: GString) -> VarDictionary {
        let n = match region_arg(region) {
            Ok(n) => n,
            Err(e) => return response(Err(e)),
        };
        if n == HOME_REGION {
            return self.environment_view(mode);
        }
        response((|| {
            let remote = self.remote(n)?;
            crate::regional_view::environment_view(&remote.runtime, &remote.map, &mode.to_string())
        })())
    }

    /// W3.1: the display class of region `n`'s water body (`sea`,
    /// `salt_lake`) for the 3D shore band and legend, read from the
    /// simulated lake once its water belongs to the region's environment.
    #[func]
    fn water_body_in(&self, region: i64) -> VarDictionary {
        response((|| {
            let n = region_arg(region)?;
            if n == HOME_REGION {
                let runtime = self
                    .regional
                    .as_ref()
                    .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
                let salt_lake = crate::world_session::lake_is_salty(runtime.environment());
                return Ok(json!({"ok":true,"sea":false,"salt_lake":salt_lake}));
            }
            let state = self.planet_ref()?.region(n).map_err(planet_error)?;
            let mut body = crate::world_session::water_body(
                state.region(),
                Some(state.industry().environment()),
            );
            body["ok"] = json!(true);
            Ok(body)
        })())
    }

    /// FIX14: where the city of region `n` takes its water (`intake: {x_m,
    /// z_m, downstream_x_m, downstream_z_m}`), for the maps' mark. The next
    /// point downstream gives the river's direction there.
    #[func]
    fn town_intake_in(&self, region: i64) -> VarDictionary {
        response((|| {
            let n = region_arg(region)?;
            let environment = if n == HOME_REGION {
                self.regional
                    .as_ref()
                    .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?
                    .environment()
            } else {
                self.planet_ref()?
                    .region(n)
                    .map_err(planet_error)?
                    .industry()
                    .environment()
            };
            let intake = environment.intakes().first().and_then(|intake| {
                let at = environment.water_node_position(intake.water_node)?;
                let next = environment
                    .water_node_downstream(intake.water_node)
                    .flatten()
                    .and_then(|id| environment.water_node_position(id))
                    .unwrap_or(at);
                Some(json!({"x_m":at.x_m,"z_m":at.z_m,
                    "downstream_x_m":next.x_m,"downstream_z_m":next.z_m}))
            });
            Ok(json!({"ok":true,"intake":intake}))
        })())
    }

    /// Factories and warehouse of a region, with its city's market and
    /// merchant (the screen's sale dialogs and their limits).
    #[func]
    fn get_regional_state_known_in(&self, region: i64) -> VarDictionary {
        let n = match region_arg(region) {
            Ok(n) => n,
            Err(e) => return response(Err(e)),
        };
        if n == HOME_REGION {
            return response((|| {
                let state = self.live()?;
                let mut view = crate::regional_view::industry_view(
                    self.regional.as_ref(),
                    &state.product,
                    state.factory_days.get(&HOME_REGION),
                )?;
                sanitize_factory_state(
                    &mut view,
                    self.regional.as_ref(),
                    &state.factory_recovery_history,
                    HOME_REGION,
                );
                limestone::add_history(&mut view, &state.factory_limestone_history, HOME_REGION);
                purification::add_actual(
                    &mut view,
                    &state.factory_purification_actual,
                    HOME_REGION,
                );
                view["market"] = serde_json::to_value(state.economy.market_view()).map_err(err)?;
                view["exports"] = serde_json::to_value(state.economy.export_view()).map_err(err)?;
                // ECON2b-2: the city's merchant sulfuric acid and ammonia.
                view["chemical_market"] =
                    serde_json::to_value(state.economy.chemical_market_view(HOME_REGION))
                        .map_err(err)?;
                view["region"] = json!(HOME_REGION);
                econ4e_rows(
                    &mut view,
                    &state.economy,
                    self.regional.as_ref(),
                    HOME_REGION,
                );
                Ok(view)
            })());
        }
        response((|| {
            let remote = self.remote(n)?;
            let empty = Vessel::empty(VesselSpec::beaker(1e6));
            let mut view = crate::regional_view::industry_view(
                Some(&remote.runtime),
                &empty,
                self.live()?.factory_days.get(&n),
            )?;
            // W3.1: this region's own factory recovery readouts.
            sanitize_factory_state(
                &mut view,
                Some(&remote.runtime),
                &self.live()?.factory_recovery_history,
                n,
            );
            limestone::add_history(&mut view, &self.live()?.factory_limestone_history, n);
            purification::add_actual(&mut view, &self.live()?.factory_purification_actual, n);
            let economy = &self.live()?.economy;
            view["market"] = serde_json::to_value(economy.market_view_in(n).map_err(econ_error)?)
                .map_err(err)?;
            view["exports"] = serde_json::to_value(economy.export_view_in(n).map_err(econ_error)?)
                .map_err(err)?;
            view["chemical_market"] =
                serde_json::to_value(economy.chemical_market_view(n)).map_err(err)?;
            view["region"] = json!(n);
            econ4e_rows(&mut view, economy, Some(&remote.runtime), n);
            Ok(view)
        })())
    }

    #[func]
    fn market_quote_component_in(&self, region: i64, component: GString) -> VarDictionary {
        self.region_quote(region, component, false)
    }
    #[func]
    fn export_quote_component_in(&self, region: i64, component: GString) -> VarDictionary {
        self.region_quote(region, component, true)
    }
    #[func]
    fn sell_market_component_in(&mut self, region: i64, component: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.region_sale(region, component, false)
    }
    #[func]
    fn sell_export_component_in(&mut self, region: i64, component: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.region_sale(region, component, true)
    }

    /// Deliver an order from the shown region's warehouse (`vessel` =
    /// "warehouse") or from a bench vessel (region 1's central laboratory).
    /// An order is delivered only in its city's region: otherwise the reply
    /// is `{"ok": false, "error": {"kind": "order_region", "order_region": n}}`
    /// and the screen writes the sentence (W3 design 4).
    #[func]
    fn submit_order_in(
        &mut self,
        id: GString,
        lab: Gd<LabSession>,
        vessel: GString,
        region: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let n = match region_arg(region) {
            Ok(n) => n,
            Err(e) => return response(Err(e)),
        };
        let from = if vessel == "warehouse" {
            n
        } else {
            HOME_REGION
        };
        let order_region = self.live().ok().and_then(|s| {
            s.economy
                .player_view()
                .orders
                .into_iter()
                .find(|o| o.id == id.to_string())
                .map(|o| o.region)
        });
        if let Some(order_region) = order_region
            && order_region != from
        {
            return dictionary(json!({"ok": false, "error": {"kind": "order_region",
                "message": "", "order_region": order_region, "region": from}}));
        }
        if from == HOME_REGION {
            return self.submit_order(id, lab, vessel);
        }
        response((|| {
            let mut remote = self.remote(n)?;
            let mut next = self.live()?.clone();
            let material = crate::regional_view::warehouse_vessel(&remote.runtime)?;
            let report = next
                .economy
                .submit_order_in(&id.to_string(), &material, n)
                .map_err(econ_error)?;
            if report.consume_submission {
                consume_product(
                    &mut remote.runtime,
                    chemifacta_economy::regional::FactoryProduct::SodaAsh,
                )?;
            }
            let conditions = next
                .economy
                .player_view()
                .orders
                .into_iter()
                .find(|o| o.id == id.to_string())
                .ok_or("order")?;
            let messages = crate::challenge_session::failure_messages(
                &report.inspection,
                chemifacta_challenge::AcceptanceConditions {
                    minimum_nacl_mass_fraction: conditions.minimum_mass_fraction,
                    minimum_mass_kg: conditions.minimum_mass_kg,
                },
            );
            let view = next.view()?;
            self.commit_remote(next, remote)?;
            Ok(
                json!({"ok":true,"report":report.inspection,"credited_funds":report.credited_funds,
                "failure_messages":messages,"region":n,"state":view}),
            )
        })())
    }

    /// 研究ノートの「現地の記録」(W3 design 6): every expedition report, as
    /// codes (region, climate zone, geology classes, resource kinds) ordered
    /// by day and region. The screen writes the sentences from its catalog.
    /// They are not observations or measurements and never claim evidence.
    #[func]
    fn field_records(&self, world: Gd<WorldSession>) -> VarDictionary {
        planet_response((|| {
            let planet = self.assembled(&world)?;
            let mut reports: Vec<_> = planet
                .knowledge()
                .regions()
                .values()
                .filter_map(|k| k.report.clone())
                .collect();
            reports.sort_by_key(|r| (r.day, r.region));
            let records = reports
                .iter()
                .enumerate()
                .map(|(index, r)| {
                    let slot = planet.config().slot(r.region).map_err(err)?;
                    Ok(
                        json!({"number": index + 1, "region": r.region, "day": r.day,
                        "name_key": slot.name_key, "city_name_key": slot.city_name_key,
                        "climate": serde_json::to_value(r.climate_zone).map_err(err)?,
                        "geology": r.geology.iter().map(|(g, p)| Ok(json!({
                            "code": serde_json::to_value(g).map_err(err)?, "percent": p})))
                            .collect::<Result<Vec<_>, String>>()?,
                        "resources": serde_json::to_value(&r.resources).map_err(err)?,
                        // PET1b: signs of oil seen at the surface (yes or no).
                        "oil_signs": planet.petroleum_signs(r.region).map_err(planet_error)?}),
                    )
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(json!({"ok": true, "records": records}))
        })())
    }

    /// T1a 「交通を建設する」の見積り: a pipeline (`kind` "pipeline", `cargo`
    /// an M11 liquid id such as "water" or "brine") or a wagonway ("wagonway",
    /// `cargo` empty) between two freight-network nodes of region `region`.
    /// Read only. Refusals are codes in `error.code`: `no_line_route`,
    /// `no_pipe` (with `cargo`); a kind and cargo that do not go together
    /// get the common 「この操作はいまはできません。」.
    #[func]
    fn quote_line_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        cargo: GString,
        from: i64,
        to: i64,
    ) -> VarDictionary {
        use super::transport::*;
        line_response((|| {
            let n = region_arg(region)?;
            let kind = line_kind(&kind.to_string())?;
            let cargo = line_cargo(kind, &cargo.to_string())?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_line(n, kind, cargo.as_deref(), node_arg(from)?, node_arg(to)?)
                .map_err(line_refusal)?;
            Ok(quote_view(&quote, n))
        })())
    }

    /// BAL7b B2: estimate a pipeline sized automatically to factory demand
    /// (`diameter_mm <= 0`) or to a specific bore (`diameter_mm > 0`).
    #[func]
    fn quote_pipeline_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        cargo: GString,
        from: i64,
        to: i64,
        diameter_mm: i64,
    ) -> VarDictionary {
        use super::transport::*;
        line_response((|| {
            let n = region_arg(region)?;
            let cargo = line_cargo(
                chemifacta_economy::regional::LineKind::Pipeline,
                &cargo.to_string(),
            )?
            .ok_or_else(|| Refusal::Internal("pipeline cargo required".into()))?;
            let (from, to) = (node_arg(from)?, node_arg(to)?);
            let planet = self.assembled(&world)?;
            let quote = if diameter_mm <= 0 {
                let flow = planet
                    .suggested_pipeline_flow(n, &cargo, from, to)
                    .map_err(crate::planet_view::refusal)?;
                planet
                    .quote_pipeline_for_flow(n, &cargo, from, to, flow)
                    .map_err(line_refusal)?
            } else {
                let d = u32::try_from(diameter_mm)
                    .map_err(|_| Refusal::Internal("diameter_mm".into()))?;
                planet
                    .quote_line_sized(
                        n,
                        chemifacta_economy::regional::LineKind::Pipeline,
                        Some(&cargo),
                        from,
                        to,
                        Some(d),
                    )
                    .map_err(line_refusal)?
            };
            Ok(quote_view(&quote, n))
        })())
    }

    /// T1a 「建設する」: build the quoted line (ledger 「建設（{地域名}）」).
    /// Returns `line_id`, `length_km` and `construction_silver` for the
    /// screen's 「{種類} を建設しました（{長さ} km、{費用} 銀）。」. Funds refusals
    /// use the existing 「資金が足りません（必要 {費用} 銀）。」.
    #[func]
    fn build_line_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        cargo: GString,
        from: i64,
        to: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.build_line_with(world, region, kind, cargo, from, to, None)
    }

    /// BAL7b B2: build a pipeline auto-sized (`diameter_mm <= 0`) or with a
    /// chosen bore (`diameter_mm > 0`).
    #[func]
    fn build_pipeline_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        cargo: GString,
        from: i64,
        to: i64,
        diameter_mm: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.build_line_with(
            world,
            region,
            "pipeline".into(),
            cargo,
            from,
            to,
            Some(diameter_mm),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build_line_with(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        cargo: GString,
        from: i64,
        to: i64,
        pipeline_diameter_mm: Option<i64>,
    ) -> VarDictionary {
        use super::transport::*;
        line_response((|| {
            let n = region_arg(region)?;
            let kind = line_kind(&kind.to_string())?;
            let cargo = line_cargo(kind, &cargo.to_string())?;
            let (from, to) = (node_arg(from)?, node_arg(to)?);
            let mut refusal = None;
            let result = self.planet_command(world, |planet| {
                let built = match pipeline_diameter_mm {
                    None => planet.build_line(n, kind, cargo.as_deref(), from, to),
                    Some(d) if d <= 0 => {
                        let Some(id) = cargo.as_deref() else {
                            return Err(Refusal::Internal("pipeline cargo required".into()));
                        };
                        match planet.suggested_pipeline_flow(n, id, from, to) {
                            Ok(flow) => planet.build_pipeline_for_flow(n, id, from, to, flow),
                            Err(e) => Err(e),
                        }
                    }
                    Some(d) => match u32::try_from(d) {
                        Ok(d_u32) => planet.build_line_sized(
                            n,
                            kind,
                            cargo.as_deref(),
                            from,
                            to,
                            Some(d_u32),
                        ),
                        Err(_) => {
                            return Err(Refusal::Internal("invalid pipe diameter".into()));
                        }
                    },
                };
                match built {
                    Ok(id) => {
                        let line = &planet
                            .region(n)
                            .map_err(crate::planet_view::refusal)?
                            .industry()
                            .lines()[&id];
                        Ok(json!({"line_id": id, "region": n, "kind": kind.code(),
                            "length_km": line.length_mm as f64 / 1e6,
                            "construction_silver": line.construction_silver,
                            "diameter_mm": line.diameter_mm}))
                    }
                    Err(e) => match line_refusal(e) {
                        LineRefusal::Code(code) => {
                            refusal = Some(code);
                            Err(Refusal::Internal(String::new()))
                        }
                        LineRefusal::Other(r) => Err(r),
                    },
                }
            });
            match (result, refusal) {
                (Ok(v), _) => Ok(v),
                (Err(_), Some(code)) => Err(LineRefusal::Code(code)),
                (Err(r), None) => Err(LineRefusal::Other(r)),
            }
        })())
    }

    /// T1a 「撤去」: remove line `line` of region `region`. Nothing is
    /// refunded. Refused with `error.code` `line_in_use` while a lot on its
    /// way uses it.
    #[func]
    fn remove_line_in(&mut self, world: Gd<WorldSession>, region: i64, line: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        use super::transport::*;
        line_response((|| {
            let n = region_arg(region)?;
            let id = u64::try_from(line).map_err(err)?;
            let mut refusal = None;
            let result = self.planet_command(world, |planet| match planet.remove_line(n, id) {
                Ok(()) => Ok(json!({"line_id": id, "region": n})),
                Err(e) => match line_refusal(e) {
                    LineRefusal::Code(code) => {
                        refusal = Some(code);
                        Err(Refusal::Internal(String::new()))
                    }
                    LineRefusal::Other(r) => Err(r),
                },
            });
            match (result, refusal) {
                (Ok(v), _) => Ok(v),
                (Err(_), Some(code)) => Err(LineRefusal::Code(code)),
                (Err(r), None) => Err(LineRefusal::Other(r)),
            }
        })())
    }

    /// T1a 建てた交通の一覧: every line of region `region` (kind, cargo,
    /// end nodes, grid points, length, capacity, construction, upkeep) with
    /// today's freight on it (`today_t`), and the liquids a pipeline may be
    /// built for (`pipeline_cargo`). Read only.
    #[func]
    fn lines_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        planet_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            Ok(super::transport::lines_view(
                state.industry(),
                state.region(),
                self.market_flows.get(&n),
            )?)
        })())
    }

    /// T1a 「今日、荷が通った経路」: the freight that entered each link of
    /// region `region` on the last advanced day (cart roads included): end
    /// points, mode, line, tonnes, nominal load and capacity. Read only;
    /// empty right after loading a save until the next day.
    #[func]
    fn day_flows_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        planet_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            Ok(super::transport::flows_view(state.industry()))
        })())
    }

    /// T1b: the points a line may end at in region `region` (nodes of its
    /// freight network of today; the screen snaps a map click to the
    /// nearest). Read only.
    #[func]
    fn line_ends_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        planet_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            Ok(super::transport::line_ends_view(
                state.industry(),
                state.region(),
            )?)
        })())
    }

    /// T1b 「今日、荷が通った経路」 of the market and merchant lots: the
    /// freight of the lots sold to the city of region `region` that entered
    /// each link on the last advanced day, in the shape of `day_flows_in`.
    /// They travel apart from the region's freight and share no daily
    /// capacity with it (W3); the screen adds them to the overlay. Read
    /// only; empty right after loading a save until the next day.
    #[func]
    fn market_flows_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        planet_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            Ok(super::transport::market_flows_view(
                state.industry(),
                self.market_flows.get(&n),
            ))
        })())
    }
}

impl EconomySession {
    fn region_quote(&self, region: i64, component: GString, exported: bool) -> VarDictionary {
        let n = match region_arg(region) {
            Ok(n) => n,
            Err(e) => return response(Err(e)),
        };
        if n == HOME_REGION {
            return if exported {
                self.export_quote_component(component)
            } else {
                self.market_quote_component(component)
            };
        }
        response((|| {
            // Outside region 1 a warehouse holds soda ash, acid, or salt (city market).
            check_remote_market_component(&component.to_string(), exported)?;
            let remote = self.remote(n)?;
            regional_quote(
                self.live()?,
                &remote.runtime,
                &remote.world.region,
                &remote.map,
                n,
                &component.to_string(),
                exported,
            )
        })())
    }
    fn region_sale(&mut self, region: i64, component: GString, exported: bool) -> VarDictionary {
        let n = match region_arg(region) {
            Ok(n) => n,
            Err(e) => return response(Err(e)),
        };
        if n == HOME_REGION {
            return if exported {
                self.sell_export_component(component)
            } else {
                self.sell_market_component(component)
            };
        }
        response((|| {
            check_remote_market_component(&component.to_string(), exported)?;
            let mut remote = self.remote(n)?;
            let mut next = self.live()?.clone();
            let (runtime, mut result) = regional_sale(
                &mut next,
                remote.runtime.clone(),
                &remote.world.region,
                &remote.map,
                n,
                &component.to_string(),
                exported,
            )?;
            remote.runtime = runtime;
            self.commit_remote(next, remote)?;
            result["state"] = self.live()?.view()?;
            Ok(result)
        })())
    }
}

impl EconomySession {
    /// UI3: `quote_factory_purification_in` as a job (`home_quote_job`).
    #[allow(clippy::too_many_arguments)] // The known quote inputs plus purification and intake.
    pub(crate) fn factory_quote_job(
        &self,
        world: &Gd<WorldSession>,
        region: i64,
        candidate: i64,
        method: &str,
        conditions_json: &str,
        purification_json: &str,
        capacity_factor: f64,
        notebook: &Gd<NotebookSession>,
        intake: i64,
    ) -> Result<super::background::Job, String> {
        let (n, intake) = (region_arg(region)?, intake_arg(intake)?);
        let (purification, dissolved_salt) =
            purification::parse_settings_and_salt(purification_json)?;
        if n == HOME_REGION {
            return self.home_quote_job(
                world,
                candidate,
                method,
                conditions_json,
                purification,
                dissolved_salt,
                capacity_factor,
                notebook,
                intake,
            );
        }
        let (route, settings) = factory_conditions(method, conditions_json)?;
        let conditions = settings
            .ammonia_recovery_conditions
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        self.factory_site(n)?;
        let planet = self.planet_ref()?.clone();
        let day = self.live()?.economy.player_view().day;
        let prediction = crate::industry_session::known_recovery_prediction(
            notebook.bind().notebook(),
            &conditions,
        );
        Ok(Box::new(move || {
            let quote = planet
                .quote_factory_known_with_salt(
                    n,
                    NodeId(u32::try_from(candidate).map_err(err)?),
                    route,
                    settings,
                    chemifacta_economy::regional::FactorySize::Pilot,
                    capacity_factor,
                    intake,
                    purification,
                    dissolved_salt,
                )
                .map_err(planet_error)?;
            let region = planet.region(n).map_err(planet_error)?.region().clone();
            let mut value = known_factory_quote(&quote, day, prediction, &region);
            value["region"] = json!(n);
            Ok(value)
        }))
    }
}

/// ECON4e: the city's new methods (capacity M, the prices' origins) and the
/// merchants' yearly limits and what is left, for the market screen. Keys and
/// numbers only. A save without the new methods has no `new_methods`; a table
/// without limits has no `merchant_limits`.
fn econ4e_rows(
    view: &mut Value,
    economy: &Economy,
    runtime: Option<&RegionalIndustry>,
    region: u32,
) {
    if let Some(methods) = economy.new_method_view(region) {
        view["new_methods"] = serde_json::to_value(methods).unwrap_or(Value::Null);
    }
    let Some(runtime) = runtime else {
        return;
    };
    let Ok(prices) = runtime.input_prices() else {
        return;
    };
    let day = runtime.day() + 1;
    let limits: Vec<Value> = prices
        .annual_cap_kg
        .iter()
        .filter_map(|(code, cap)| {
            let left = runtime.merchant_left_kg(code, day).ok().flatten()?;
            Some(json!({"code": code, "cap_kg": cap, "left_kg": left}))
        })
        .collect();
    if !limits.is_empty() {
        view["merchant_limits"] = Value::Array(limits);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_economy::LedgerCategory;
    use chemifacta_world::Position;

    /// A funded planet whose port (region 2) has a factory site.
    fn port_planet() -> (World, State) {
        let mut state = State::new(123).unwrap();
        // Pre-RT1 save fixture: this helper advances the planet alone.
        state.research_work = None;
        state
            .economy
            .credit(LedgerCategory::Sale, 100_000_000, "W3 test capital")
            .unwrap();
        let mut planet = World::new(
            planet_config().unwrap().clone(),
            8141,
            state.economy.clone(),
        )
        .unwrap();
        planet.send_expedition(2).unwrap();
        while planet.knowledge().region(2).unwrap().report.is_none() {
            planet.advance_day().unwrap();
        }
        planet.establish(2, BaseKind::FactorySite).unwrap();
        state.economy = planet.economy().clone();
        (planet, state)
    }

    fn city(planet: &World, n: RegionNumber) -> Position {
        planet.region(n).unwrap().region().truth().cities()[0].position
    }

    #[test]
    fn analysis_days_follow_the_bases_and_the_routes() {
        let (mut planet, _) = port_planet();
        assert_eq!(analysis_days(&planet, 1).unwrap(), SURVEY_DAYS);
        // 460 km of road at 32 km/day (BAL4): 15 days.
        assert_eq!(analysis_days(&planet, 2).unwrap(), SURVEY_DAYS + 15);
        planet.establish(2, BaseKind::ResearchStation).unwrap();
        assert_eq!(analysis_days(&planet, 2).unwrap(), SURVEY_DAYS);
        assert!(region_world(&planet, 3, SampleLedger::default()).is_err());
    }

    #[test]
    fn a_remote_sample_reports_on_its_due_day_and_survives_the_document() {
        let (mut planet, mut state) = port_planet();
        let home = planet.region(1).unwrap().region().save_json().unwrap();
        let mut world = region_world(&planet, 2, SampleLedger::default()).unwrap();
        let mut runtime = planet.region(2).unwrap().industry().clone();
        let at = city(&planet, 2);
        world
            .request_survey_with(
                i64::from(at.x_m) + 500,
                i64::from(at.z_m) - 500,
                true,
                |region, position, liters| {
                    let parcel = runtime
                        .extract_surface_water(region, position, liters)
                        .map_err(regional_error)?;
                    region.surface_water_sample(position, parcel).map_err(err)
                },
            )
            .unwrap();
        let due = world.last_due_day().unwrap();
        assert_eq!(due, planet.day() + SURVEY_DAYS + 15);
        let ledger = world.ledger();
        let (region, industry) = (world.region, runtime);
        planet
            .with_region(2, |r, i, _| {
                *r = region;
                *i = industry;
                Ok(())
            })
            .unwrap();
        state.region_samples.insert(2, ledger);
        // The economy document keeps the sample with its 17-day delay.
        let document = serde_json::to_string(&state).unwrap();
        assert!(
            document.contains("\"region_samples\"") && document.contains("\"analysis_days\":17")
        );
        let mut restored: State = serde_json::from_str(&document).unwrap();
        let mut ledger = restored.region_samples[&2].clone();
        while planet.day() < due {
            assert!(
                region_world(&planet, 2, ledger.clone())
                    .unwrap()
                    .region
                    .knowledge()
                    .reports()
                    .is_empty()
            );
            planet.advance_day().unwrap();
            ledger = publish_region_samples(&mut planet, 2, &ledger).unwrap();
        }
        let reported = region_world(&planet, 2, ledger.clone()).unwrap();
        assert_eq!(reported.region.knowledge().reports().len(), 1);
        assert_eq!(reported.region.knowledge().reports()[0].day, due);
        reported.validate_samples().unwrap();
        restored.region_samples.insert(2, ledger);
        restored.validate().unwrap();
        // Region 1's world only advanced; it took no sample.
        assert_ne!(
            planet.region(1).unwrap().region().save_json().unwrap(),
            home
        );
        assert!(
            planet
                .region(1)
                .unwrap()
                .region()
                .knowledge()
                .reports()
                .is_empty()
        );
        // Samples belong to regions 2.. only.
        let mut wrong = restored.clone();
        wrong
            .region_samples
            .insert(1, restored.region_samples[&2].clone());
        assert!(wrong.validate().is_err());
    }

    /// RES2: take a 1 kg sample at a deposit of region 2 (no water) and
    /// commit it to the planet; the ledger of the region's samples.
    fn take_deposit_sample(planet: &mut World, ledger: SampleLedger) -> SampleLedger {
        let mut world = region_world(planet, 2, ledger).unwrap();
        let mut runtime = planet.region(2).unwrap().industry().clone();
        let deposit = world
            .region
            .truth()
            .deposits()
            .iter()
            .find(|d| {
                let mut probe = world.clone();
                probe
                    .request_survey_with(
                        i64::from(d.position.x_m),
                        i64::from(d.position.z_m),
                        true,
                        |region, position, liters| {
                            let parcel = runtime
                                .clone()
                                .extract_surface_water(region, position, liters)
                                .map_err(regional_error)?;
                            region.surface_water_sample(position, parcel).map_err(err)
                        },
                    )
                    .is_ok()
            })
            .unwrap()
            .position;
        world
            .request_survey_with(
                i64::from(deposit.x_m),
                i64::from(deposit.z_m),
                true,
                |region, position, liters| {
                    let parcel = runtime
                        .extract_surface_water(region, position, liters)
                        .map_err(regional_error)?;
                    region.surface_water_sample(position, parcel).map_err(err)
                },
            )
            .unwrap();
        if let Some(ore) = world.last_sample_ore().unwrap() {
            runtime
                .record_ore_survey(&ore)
                .map_err(regional_error)
                .unwrap();
        }
        let ledger = world.ledger();
        let (region, industry) = (world.region, runtime);
        planet
            .with_region(2, |r, i, _| {
                *r = region;
                *i = industry;
                Ok(())
            })
            .unwrap();
        ledger
    }

    fn advance(planet: &mut World, ledger: &mut SampleLedger, days: u64) {
        for _ in 0..days {
            planet.advance_day().unwrap();
            *ledger = publish_region_samples(planet, 2, ledger).unwrap();
        }
    }

    #[test]
    fn a_sample_without_a_station_is_at_the_laboratory_when_its_travel_is_done() {
        let (mut planet, _) = port_planet();
        let mut ledger = take_deposit_sample(&mut planet, SampleLedger::default());
        // Not sent by hand, never "at the station": it travels with its
        // analysis (15 days of road), then waits for the 2 days of assay.
        let at = |planet: &World, ledger: &SampleLedger| {
            region_world(planet, 2, ledger.clone())
                .unwrap()
                .bench_sample_lot(1)
        };
        advance(&mut planet, &mut ledger, 14);
        assert_eq!(at(&planet, &ledger).err(), Some("not_reported"));
        let mut world = region_world(&planet, 2, ledger.clone()).unwrap();
        assert_eq!(world.ship_sample(1, 15, 3).err(), Some("not_reported"));
        advance(&mut planet, &mut ledger, 3);
        // Reported and arrived: the lot is the 1 kg that was taken.
        let lot = at(&planet, &ledger).unwrap();
        let e = chemifacta_core::element::ElementTable::builtin().unwrap();
        assert!((lot.mass_kg(&e).unwrap() - 1.0).abs() < 1e-9);
        // Never at a station, so it cannot be "sent".
        world = region_world(&planet, 2, ledger.clone()).unwrap();
        assert_eq!(world.ship_sample(1, 15, 3).err(), Some("not_at_station"));
        world.mark_sample_transferred(1).unwrap();
        assert_eq!(world.bench_sample_lot(1).err(), Some("already_received"));
        world.validate_samples().unwrap();
    }

    #[test]
    fn a_station_sample_waits_there_until_it_is_sent_and_then_travels() {
        let (mut planet, _) = port_planet();
        planet.establish(2, BaseKind::ResearchStation).unwrap();
        let mut ledger = take_deposit_sample(&mut planet, SampleLedger::default());
        let before = serde_json::to_string(&ledger).unwrap();
        assert!(
            !before.contains("shipment"),
            "earlier saves keep their bytes"
        );
        advance(&mut planet, &mut ledger, SURVEY_DAYS);
        let mut world = region_world(&planet, 2, ledger.clone()).unwrap();
        // The assay is done at the station; the sample is still there.
        assert_eq!(world.bench_sample_lot(1).err(), Some("at_station"));
        let arrive = world.ship_sample(1, 15, 3).unwrap();
        assert_eq!(arrive, planet.day() + 15);
        assert_eq!(world.ship_sample(1, 15, 3).err(), Some("not_at_station"));
        assert_eq!(world.bench_sample_lot(1).err(), Some("in_transit"));
        world.validate_samples().unwrap();
        ledger = world.ledger();
        assert!(serde_json::to_string(&ledger).unwrap().contains("shipment"));
        // The sent sample survives the document and arrives on its day.
        let restored: SampleLedger =
            serde_json::from_str(&serde_json::to_string(&ledger).unwrap()).unwrap();
        ledger = restored;
        advance(&mut planet, &mut ledger, 14);
        let world = region_world(&planet, 2, ledger.clone()).unwrap();
        assert_eq!(world.bench_sample_lot(1).err(), Some("in_transit"));
        advance(&mut planet, &mut ledger, 1);
        assert!(
            region_world(&planet, 2, ledger.clone())
                .unwrap()
                .bench_sample_lot(1)
                .is_ok()
        );
        // RES2b: the notebook's record has only what happened.
        let mut world = region_world(&planet, 2, ledger.clone()).unwrap();
        let trips = world.remote_sample_trips();
        assert_eq!(trips.len(), 1);
        assert_eq!(trips[0]["arrive_day"], arrive);
        assert_eq!(trips[0]["silver"], 3);
        assert_eq!(trips[0]["sent_day"], arrive - 15);
        assert!(trips[0].get("received_day").is_none());
        world.mark_sample_transferred(1).unwrap();
        assert_eq!(world.remote_sample_trips()[0]["received_day"], planet.day());
        world.validate_samples().unwrap();
        let saved = serde_json::to_string(&world.ledger()).unwrap();
        assert!(saved.contains("received_day"));
    }

    /// RES3a: take a 10 L sample of region 2's lake with its exact solutes.
    fn take_lake_sample(planet: &mut World, ledger: SampleLedger) -> SampleLedger {
        let mut world = region_world(planet, 2, ledger).unwrap();
        let mut runtime = planet.region(2).unwrap().industry().clone();
        let minimum = world.region.truth().lakes()[0].minimum;
        let at = world.region.truth().terrain().position(minimum).unwrap();
        let mut solutes = None;
        world
            .request_survey_with(
                i64::from(at.x_m),
                i64::from(at.z_m),
                true,
                |region, position, liters| {
                    let (parcel, drawn) = runtime
                        .extract_surface_water_solutes(region, position, liters)
                        .map_err(regional_error)?;
                    solutes = Some(drawn);
                    region.surface_water_sample(position, parcel).map_err(err)
                },
            )
            .unwrap();
        world.set_last_sample_solutes(solutes.unwrap()).unwrap();
        let ledger = world.ledger();
        let (region, industry) = (world.region, runtime);
        planet
            .with_region(2, |r, i, _| {
                *r = region;
                *i = industry;
                Ok(())
            })
            .unwrap();
        ledger
    }

    #[test]
    fn a_water_sample_keeps_its_exact_solutes_and_waits_for_the_central_laboratory() {
        let (mut planet, _) = port_planet();
        let mut ledger = take_lake_sample(&mut planet, SampleLedger::default());
        assert!(serde_json::to_string(&ledger).unwrap().contains("solutes"));
        advance(&mut planet, &mut ledger, SURVEY_DAYS + 14);
        let world = region_world(&planet, 2, ledger.clone()).unwrap();
        assert_eq!(world.bench_water_lot(1).err(), Some("not_reported"));
        advance(&mut planet, &mut ledger, 1);
        let mut world = region_world(&planet, 2, ledger.clone()).unwrap();
        // Not a land sample for the other benches; a water lot for this one.
        assert_eq!(world.bench_sample_lot(1).err(), Some("water"));
        let lot = world.bench_water_lot(1).unwrap();
        assert!(!lot.coarse);
        assert!((lot.liters - 10.0).abs() < 1e-9);
        let total: f64 =
            lot.composition.salts_mg_per_l.values().sum::<f64>() + lot.composition.other_mg_per_l;
        assert!(total > 0.0, "a lake is not distilled water");
        world.mark_sample_transferred(1).unwrap();
        assert_eq!(world.bench_water_lot(1).err(), Some("already_received"));
        world.validate_samples().unwrap();
    }

    #[test]
    fn a_water_sample_of_an_earlier_save_has_no_solutes_and_keeps_its_bytes() {
        let (mut planet, _) = port_planet();
        let mut ledger = take_lake_sample(&mut planet, SampleLedger::default());
        // The same ledger as an earlier build wrote it: no `solutes`.
        let mut value = serde_json::to_value(&ledger).unwrap();
        let mut stripped = 0;
        value
            .pointer_mut("/samples")
            .and_then(|s| s.as_array_mut())
            .unwrap()
            .iter_mut()
            .for_each(|held| {
                stripped += held.as_object_mut().unwrap().remove("solutes").is_some() as u32;
            });
        assert_eq!(stripped, 1);
        ledger = serde_json::from_value(value.clone()).unwrap();
        // It writes back exactly what it read (the same JSON, no new field).
        let again = serde_json::to_string(&ledger).unwrap();
        assert!(!again.contains("solutes"));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&again).unwrap(),
            value
        );
        advance(&mut planet, &mut ledger, SURVEY_DAYS + 15);
        assert!(!serde_json::to_string(&ledger).unwrap().contains("solutes"));
        let world = region_world(&planet, 2, ledger).unwrap();
        let lot = world.bench_water_lot(1).unwrap();
        assert!(lot.coarse);
        world.validate_samples().unwrap();
    }

    #[test]
    fn a_station_water_sample_is_sent_like_a_land_sample() {
        let (mut planet, _) = port_planet();
        planet.establish(2, BaseKind::ResearchStation).unwrap();
        let mut ledger = take_lake_sample(&mut planet, SampleLedger::default());
        advance(&mut planet, &mut ledger, SURVEY_DAYS);
        let mut world = region_world(&planet, 2, ledger.clone()).unwrap();
        assert_eq!(world.bench_water_lot(1).err(), Some("at_station"));
        let arrive = world.ship_sample(1, 15, 3).unwrap();
        assert_eq!(arrive, planet.day() + 15);
        assert_eq!(world.bench_water_lot(1).err(), Some("in_transit"));
        ledger = world.ledger();
        advance(&mut planet, &mut ledger, 15);
        assert!(
            region_world(&planet, 2, ledger)
                .unwrap()
                .bench_water_lot(1)
                .is_ok()
        );
    }

    #[test]
    fn a_port_sale_is_recorded_for_the_port_and_leaves_region_one_alone() {
        let (mut planet, mut state) = port_planet();
        let fresh = planet.config().generate_region(planet.seed(), 2).unwrap();
        let knowledge = chemifacta_industry::scenario::fully_surveyed_knowledge(&fresh).unwrap();
        planet
            .with_region(2, |r, i, _| {
                for report in knowledge.reports() {
                    i.apply_survey(r, report.clone())?;
                }
                Ok(())
            })
            .unwrap();
        let topology = chemifacta_industry::public::PublicScenario::build(
            planet.region(2).unwrap().region(),
            planet.region(2).unwrap().region().knowledge(),
        )
        .unwrap();
        let at = city(&planet, 2);
        let node = topology
            .network
            .nodes()
            .values()
            .find(|n| n.position == at)
            .unwrap()
            .id;
        planet
            .build_factory(
                2,
                node,
                chemifacta_process::soda::SodaRoute::Solvay,
                Default::default(),
                chemifacta_economy::regional::FactorySize::Pilot,
                0.1,
            )
            .unwrap();
        while crate::regional_view::warehouse_vessel(planet.region(2).unwrap().industry())
            .unwrap()
            .inventory
            .is_empty()
        {
            planet.advance_day().unwrap();
        }
        state.economy = planet.economy().clone();
        let home_market = state.economy.market_view();
        let runtime = planet.region(2).unwrap().industry().clone();
        let port = planet.region(2).unwrap().region().clone();
        let map = crate::regional_view::RegionalMap::new(&port);
        let quote = regional_quote(&state, &runtime, &port, &map, 2, "Na2CO3", true).unwrap();
        // BAL7b / BAL6 P9: 70.74 (remote price) - 1.2 (1,000 km of sea beyond
        // the port at 0.72 silver/kg per 600 km) - 1 (margin) = 68.54 silver/kg
        // for the first kilogram; ECON1b: the lot is paid the mean remote
        // price over its own quantity at the shared remote market.
        let first = state.economy.export_view_in(2).unwrap()[0].export_price_per_kg;
        assert!((first - (70.74 - 0.72 / 600.0 * 1000.0 - 1.0)).abs() < 1e-9);
        let price = quote["base_price_per_kg"].as_f64().unwrap();
        assert!(price < first && price > 0.9 * first, "{price}");
        let (runtime, sale) =
            regional_sale(&mut state, runtime, &port, &map, 2, "Na2CO3", false).unwrap();
        assert_eq!(sale["region"], json!(2));
        assert!(
            crate::regional_view::warehouse_vessel(&runtime)
                .unwrap()
                .inventory
                .is_empty()
        );
        assert_eq!(state.economy.market_view(), home_market);
        assert!(soda_supplied(&state.economy, 2) > 0.0);
        let freight = state.regional_market_freight.last().unwrap();
        let receipt = state.market_receipts.last().unwrap();
        assert_eq!((freight.region, receipt.region), (2, 2));
        let document = serde_json::to_string(&state).unwrap();
        let restored: State = serde_json::from_str(&document).unwrap();
        assert_eq!(restored.market_receipts.last().unwrap().region, 2);
        restored.validate().unwrap();
        // Region-1 receipts and freight keep their pre-W3 form.
        let mut home = State::new(123).unwrap();
        home.market_receipts.push(MarketReceipt {
            component: "Na2CO3".into(),
            mass_kg: 1.0,
            amount: 1,
            arrival_day: 2,
            exported: false,
            region: HOME_REGION,
        });
        // (RT1b-1: the research laboratories carry their own region.)
        let receipts = serde_json::to_value(&home).unwrap()["market_receipts"].to_string();
        assert!(!receipts.contains("\"region\""));
    }

    fn soda_supplied(economy: &Economy, region: u32) -> f64 {
        economy
            .market_view_in(region)
            .unwrap()
            .into_iter()
            .find(|v| v.component == "Na2CO3")
            .unwrap()
            .supplied_today_kg
    }
}
