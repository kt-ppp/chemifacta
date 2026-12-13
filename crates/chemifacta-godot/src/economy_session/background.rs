//! UI3 (docs/design/ui3-background-compute.md): the day, the construction
//! quotes and the start of a research request, calculated off the Godot
//! main thread (`crate::background`). Each is split into its inputs (read on
//! the main thread: clones of the planet, the economy and the region), a
//! pure calculation (the code the synchronous entry runs, here or on a
//! worker) and, for the day, the commit on the main thread. The result is
//! therefore bit for bit the synchronous one.
//!
//! While a day is being calculated the world must not change under it
//! (its commit replaces the planet, the economy and region 1's world):
//! every command that changes the world is refused with
//! 「日を進めている間は、この操作はできません。」 (`refuse_while_busy`). What
//! the screen shows (camera, screens, panels, the shown region) stays free;
//! the shown region chosen meanwhile is kept at the commit (simulation never
//! depends on it, `chemifacta-planet` `set_displayed`).
use super::*;
use crate::background::Background;
use crate::process_session::DailyProduction;

/// A calculation whose inputs were read on the main thread.
pub(crate) type Job = Box<dyn FnOnce() -> Result<Value, String> + Send>;

/// The day's inputs, read on the main thread.
pub(crate) struct DayInputs {
    snapshot: crate::world_session::WorldState,
    next: State,
    runtime: RegionalIndustry,
    /// A copy of the session's planet (region 1's parts are lent in by the
    /// day, at the place the synchronous day did).
    planet: Option<World>,
    production: Option<DailyProduction>,
    equipment: u64,
    notices: Vec<PlanetNotice>,
}

/// The day, calculated: everything the commit puts back.
pub(crate) struct DayOutcome {
    snapshot: crate::world_session::WorldState,
    next: State,
    runtime: RegionalIndustry,
    planet: World,
    notices: Vec<PlanetNotice>,
    market_flows: BTreeMap<u32, BTreeMap<chemifacta_logistics::LinkId, transport::MarketFlow>>,
    produced: bool,
    /// PH1d: what the day did for the great works.
    great_works: Option<Value>,
}

/// A day being calculated, with the world session it commits into.
pub(crate) struct PendingDay {
    work: Background<Result<DayOutcome, String>>,
    world: Gd<WorldSession>,
}

impl EconomySession {
    /// UI3: refuse a command that changes the world while a day is being
    /// calculated (the refusal is counted for the screen's notice).
    pub(crate) fn refuse_while_busy(&mut self) -> Option<VarDictionary> {
        self.advancing.as_ref()?;
        self.refused = self.refused.saturating_add(1);
        Some(dictionary(json!({"ok": false, "error": {
            "kind": "advancing",
            "message": crate::translation::source("RUST_ECONOMY_ERROR_ADVANCING")}})))
    }

    /// Read the day's inputs (the planet with region 1's current parts).
    pub(crate) fn day_inputs(
        &self,
        world: &Gd<WorldSession>,
        process: Option<Gd<ProcessSession>>,
        equipment_count: i64,
    ) -> Result<DayInputs, String> {
        let snapshot = world.bind().world_snapshot()?;
        let next = self.live()?.clone();
        let runtime = self
            .regional
            .clone()
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION"))?;
        let equipment = u64::try_from(equipment_count).map_err(err)?;
        let production = process.map(|p| p.bind().daily_product()).transpose()?;
        Ok(DayInputs {
            snapshot,
            next,
            runtime,
            planet: self.planet.clone(),
            production,
            equipment,
            notices: self.notices.clone(),
        })
    }

    /// Put the calculated day back (main thread). `with_view`: the result
    /// carries the player's view (`advance_regional_day`'s; the day off the
    /// main thread leaves it out, its screen reads `get_state`).
    pub(crate) fn commit_day(
        &mut self,
        world: &mut Gd<WorldSession>,
        outcome: DayOutcome,
        with_view: bool,
    ) -> Result<Value, String> {
        let DayOutcome {
            snapshot,
            next,
            runtime,
            mut planet,
            notices,
            market_flows,
            produced,
            great_works,
        } = outcome;
        // The shown region chosen while the day was calculated.
        if let Some(live) = &self.planet
            && live.displayed() != planet.displayed()
        {
            planet
                .set_displayed(live.displayed())
                .map_err(planet_error)?;
        }
        world.bind_mut().replace_world(snapshot);
        self.state = Some(next);
        self.regional = Some(runtime);
        self.planet = Some(planet);
        self.notices = notices;
        self.market_flows = market_flows;
        let mut value = if !with_view {
            json!({"ok": true, "produced": produced})
        } else {
            json!({"ok":true,"produced":produced,"state":self.player_view()?})
        };
        if let Some(great_works) = great_works {
            value["great_works"] = great_works;
        }
        Ok(value)
    }
}

/// The day itself: pure on its inputs (no session, no Godot object).
pub(crate) fn compute_day(inputs: DayInputs) -> Result<DayOutcome, String> {
    let DayInputs {
        mut snapshot,
        mut next,
        runtime,
        planet,
        production,
        equipment,
        mut notices,
    } = inputs;
    // Check the old explicit pilot boundary before reserving its labor.
    let mut reserve = next.economy.clone();
    let can_run = if let Some(p) = &production {
        reserve
            .advance_day(equipment)
            .map_err(econ_error)?
            .labor_paid
            && charge_pilot(&mut reserve, p).is_ok()
    } else {
        false
    };
    let mut freight_states = Vec::new();
    if let Some(saved) = &next.logistics_json {
        freight_states.push(LogisticsState::load_json(saved.as_bytes()).map_err(err)?);
    }
    for freight in &next.regional_market_freight {
        freight_states
            .push(LogisticsState::load_json(freight.logistics_json.as_bytes()).map_err(err)?);
    }
    // T1b: the market lots' freight entering each link today, read
    // before today's arrivals leave their freight states.
    let offset = usize::from(next.logistics_json.is_some());
    let market_flows = transport::market_flows(
        next.regional_market_freight
            .iter()
            .map(|f| f.region)
            .zip(&freight_states[offset..]),
    )?;
    // W2: every established region advances in the planet's fixed daily
    // order (regions, one economy booking, inter-region freight,
    // expeditions, audit), whichever region the player is looking at.
    let mut planet = assemble_planet(
        planet,
        snapshot.region.clone(),
        runtime,
        next.economy.clone(),
    )?;
    let day = planet
        .advance_day_with_host(equipment, &mut freight_states)
        .map_err(planet_error)?;
    let great_works = super::great_works::day_value(&day.great_works);
    let report = day
        .home_report()
        .ok_or(crate::translation::source("RUST_COMMON_ERROR_DATA"))?;
    notices.extend(day.arrivals.iter().map(|a| PlanetNotice::Arrived {
        day: day.day,
        from: a.from,
        to: a.to,
        cargo: a.cargo.clone(),
        kg: a.micrograms as f64 / 1e9,
    }));
    notices.extend(day.surveyed.iter().map(|&region| PlanetNotice::Surveyed {
        day: day.day,
        region,
    }));
    notices.extend(
        day.standing
            .unpaid
            .iter()
            .map(|s| PlanetNotice::StandingUnpaid {
                day: day.day,
                from: s.from,
                to: s.to,
                cargo: s.cargo.clone(),
                seam: s.seam.clone(),
            }),
    );
    notices.extend(day.standing.met.iter().filter_map(|s| {
        let chemifacta_planet::StandingRule::GreatWork { work } = &s.rule else {
            return None;
        };
        Some(PlanetNotice::StandingMet {
            day: day.day,
            from: s.from,
            to: s.to,
            cargo: s.cargo.clone(),
            work: work.clone(),
        })
    }));
    if planet.economy().soap_market_started() {
        for &n in day.regions.keys() {
            if let Ok(Some(view)) = planet.economy().soap_market_view(n, 0.0) {
                for (order_kg, last, cargo) in [
                    (view.tallow_order_kg_per_day, view.last_tallow_buy, "tallow"),
                    (
                        view.coconut_oil_order_kg_per_day,
                        view.last_coconut_buy,
                        "coconut_oil",
                    ),
                ] {
                    if order_kg <= 0.0 {
                        continue;
                    }
                    match last {
                        Some(chemifacta_economy::FeedBuyOutcome::ShortSupply {
                            bought_kg, ..
                        }) => {
                            notices.push(PlanetNotice::SoapFeedShort {
                                day: day.day,
                                region: n,
                                cargo: cargo.into(),
                                bought_kg,
                            });
                        }
                        Some(chemifacta_economy::FeedBuyOutcome::InsufficientFunds { .. }) => {
                            notices.push(PlanetNotice::SoapFeedNoFunds {
                                day: day.day,
                                region: n,
                                cargo: cargo.into(),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    if let Some(import) = planet.economy().rubber_import()
        && import.order_kg_per_day > 0.0
    {
        let region = import.settings.port_region;
        let cargo = chemifacta_economy::regional::works::CRUDE_RUBBER.to_owned();
        match import.last_buy {
            Some(chemifacta_economy::FeedBuyOutcome::ShortSupply { bought_kg, .. }) => {
                notices.push(PlanetNotice::RubberFeedShort {
                    day: day.day,
                    region,
                    cargo,
                    bought_kg,
                });
            }
            Some(chemifacta_economy::FeedBuyOutcome::InsufficientFunds { .. }) => {
                notices.push(PlanetNotice::RubberFeedNoFunds {
                    day: day.day,
                    region,
                    cargo,
                });
            }
            _ => {}
        }
    }
    if planet.economy().fertilizer_market_started() {
        for &n in day.regions.keys() {
            if let Ok(Some(view)) = planet.economy().fertilizer_view(n) {
                for (order_kg, last, cargo) in [
                    (
                        view.phosphate_rock_order_kg_per_day,
                        view.last_rock_buy,
                        "phosphate_rock",
                    ),
                    (
                        view.bone_ash_order_kg_per_day,
                        view.last_bone_ash_buy,
                        "bone_ash",
                    ),
                ] {
                    if order_kg <= 0.0 {
                        continue;
                    }
                    match last {
                        Some(chemifacta_economy::FertilizerBuyOutcome::ShortSupply {
                            bought_kg,
                            ..
                        }) => {
                            notices.push(PlanetNotice::FertilizerFeedShort {
                                day: day.day,
                                region: n,
                                cargo: cargo.into(),
                                bought_kg,
                            });
                        }
                        Some(chemifacta_economy::FertilizerBuyOutcome::InsufficientFunds {
                            ..
                        }) => {
                            notices.push(PlanetNotice::FertilizerFeedNoFunds {
                                day: day.day,
                                region: n,
                                cargo: cargo.into(),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    for (&region_num, r_day) in &day.regions {
        notices.extend(r_day.camp_moves.iter().map(|m| PlanetNotice::CampMoved {
            day: day.day,
            region: region_num,
            distance_m: m.distance_m,
            days: m.ready_day - m.day,
        }));
        for inc in &r_day.incidents {
            notices.push(PlanetNotice::Incident {
                day: day.day,
                region: region_num,
                facility_kind: inc.kind,
                mineral: inc
                    .mineral
                    .map(|m| crate::economy_session::mines::mineral_code(m).to_owned()),
                cause: inc.cause,
                lost_kg: inc.lost_kg,
                nearby_damaged: inc.nearby_damaged,
                city_compensation_silver: inc.city_compensation_silver,
            });
        }
    }
    let excess = notices
        .len()
        .saturating_sub(crate::planet_view::NOTICE_LIMIT);
    notices.drain(..excess);
    let (region, runtime, economy) = home_parts(&planet)?;
    snapshot.region = region;
    next.economy = economy;
    // This gate is essential: a quote, stopped plant or waiting day is
    // never evidence. Readouts are acquired only for committed output.
    let (recovery, limestone, purification_usage) =
        measure_factory_day(&runtime, &report.produced, HOME_REGION)?;
    next.factory_recovery_history.extend(recovery);
    next.factory_limestone_history.extend(limestone);
    purification::upsert_usage(&mut next.factory_purification_actual, purification_usage);
    // W3.1: the other regions' factories are read the same way.
    for (&n, region_day) in day.regions.iter().filter(|(n, _)| **n != HOME_REGION) {
        let industry = planet.region(n).map_err(planet_error)?.industry();
        let (recovery, limestone, purification_usage) =
            measure_factory_day(industry, &region_day.produced, n)?;
        next.factory_recovery_history.extend(recovery);
        next.factory_limestone_history.extend(limestone);
        purification::upsert_usage(&mut next.factory_purification_actual, purification_usage);
    }
    // CH1b: the lead-chamber works' days, read the same way.
    for (&n, region_day) in &day.regions {
        let industry = if n == HOME_REGION {
            &runtime
        } else {
            planet.region(n).map_err(planet_error)?.industry()
        };
        next.factory_acid_history.extend(acid::measure_factory_acid(
            industry,
            &region_day.produced,
            n,
        )?);
    }
    // OPS1: keep the codes of why each factory did not produce today.
    next.factory_days.clear();
    for (&n, region_day) in &day.regions {
        let regional_day = if n == HOME_REGION {
            runtime.day()
        } else {
            planet.region(n).map_err(planet_error)?.industry().day()
        };
        let codes = crate::regional_view::saved_factory_days(regional_day, &region_day.factories);
        if !codes.is_empty() {
            next.factory_days.insert(n, codes);
        }
    }
    let mut produced = !report.produced.is_empty();
    if can_run
        && report.economy.labor_paid
        && let Some(p) = &production
    {
        let mut paid = next.economy.clone();
        if charge_pilot(&mut paid, p).is_ok() {
            merge(&mut next.product, &p.product)?;
            next.economy = paid;
            produced = true;
        }
    }
    let mut freight_states = freight_states.into_iter();
    if next.logistics_json.is_some() {
        let freight = freight_states
            .next()
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        next.logistics_json =
            Some(String::from_utf8(freight.save_json().map_err(err)?).map_err(err)?);
    }
    for freight in &mut next.regional_market_freight {
        let transport = freight_states
            .next()
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        freight.logistics_json =
            String::from_utf8(transport.save_json().map_err(err)?).map_err(err)?;
        if transport.shipments().is_empty() {
            freight.material.inventory.clear();
        }
    }
    snapshot.industrial_ore = runtime.industrial_ore_extracted().clone();
    snapshot.publish_surveys()?;
    snapshot.validate_samples()?;
    // W3: other regions' samples report by the same rule on their due day.
    for (&n, ledger) in &mut next.region_samples {
        *ledger = regions::publish_region_samples(&mut planet, n, ledger)?;
    }
    if next.economy.player_view().day != snapshot.region.truth().day() + 1 {
        return Err(crate::translation::source("RUST_ECONOMY_ERROR_LOGISTICS_DAY").into());
    }
    // Factories, freight and environment have committed into candidates.
    // Research then consumes/publishes and starts each bench's next job.
    next.advance_research(Some(&planet))?;
    planet
        .with_region(HOME_REGION, |_, _, economy| {
            *economy = next.economy.clone();
            Ok(())
        })
        .map_err(planet_error)?;
    Ok(DayOutcome {
        snapshot,
        next,
        runtime,
        planet,
        notices,
        market_flows,
        produced,
        great_works,
    })
}

fn pending() -> VarDictionary {
    dictionary(json!({"ok": true, "pending": true}))
}

fn started(
    work: Result<Background<Result<Value, String>>, String>,
    quotes: &mut crate::background::Tickets<Result<Value, String>>,
) -> VarDictionary {
    match work {
        Ok(work) => dictionary(json!({"ok": true, "ticket": quotes.insert(work)})),
        Err(e) => response(Err(e)),
    }
}

fn quote_work(job: Result<Job, String>) -> Result<Background<Result<Value, String>>, String> {
    match job {
        Ok(job) => Background::spawn("quote", job),
        Err(e) => Ok(Background::ready(Err(e))),
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// UI3: `quote_factory_purification_in` off the main thread. Returns a
    /// `ticket`; `poll_quote(ticket)` returns exactly the dictionary the
    /// synchronous quote would have returned (its error too). Quotes change
    /// nothing, so they also run while a day is being calculated (on the
    /// world before that day, as a quote opened before it).
    #[func]
    #[allow(clippy::too_many_arguments)] // The synchronous quote's inputs.
    fn start_quote_factory_purification_in(
        &mut self,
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
        let job = self.factory_quote_job(
            &world,
            region,
            candidate,
            &method.to_string(),
            &conditions_json.to_string(),
            &purification_json.to_string(),
            capacity_factor,
            &notebook,
            intake,
        );
        started(quote_work(job), &mut self.quotes)
    }

    /// UI3: `quote_lead_chamber_in` off the main thread (`poll_quote`).
    #[func]
    #[allow(clippy::too_many_arguments)] // The synchronous quote's inputs.
    fn start_quote_lead_chamber_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        conditions_json: GString,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
        intake: i64,
    ) -> VarDictionary {
        let job = self.lead_chamber_quote_job(
            &world,
            region,
            candidate,
            &conditions_json,
            capacity_factor,
            &notebook,
            intake,
        );
        started(quote_work(job), &mut self.quotes)
    }

    /// UI3: `quote_saltworks_in` off the main thread (`poll_quote`).
    #[func]
    fn start_quote_saltworks_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        candidate: i64,
        conditions_json: GString,
        capacity_factor: f64,
        intake: i64,
    ) -> VarDictionary {
        let job = self.saltworks_quote_job(
            &world,
            region,
            candidate,
            &conditions_json,
            capacity_factor,
            intake,
        );
        started(quote_work(job), &mut self.quotes)
    }

    /// `{"ok": true, "pending": true}` while the quote runs, then its result
    /// (once).
    #[func]
    fn poll_quote(&mut self, ticket: i64) -> VarDictionary {
        match self.quotes.poll(ticket) {
            None => pending(),
            Some(result) => response(result.and_then(|r| r)),
        }
    }

    /// A quote the screen no longer shows (its result is discarded).
    #[func]
    fn discard_quote(&mut self, ticket: i64) {
        self.quotes.discard(ticket);
    }

    /// UI3: `advance_regional_day` off the main thread. The inputs are read
    /// now; `poll_advance_regional_day` commits the same day. Until then
    /// every command that changes the world is refused
    /// (`refuse_while_busy`).
    #[func]
    fn start_advance_regional_day(
        &mut self,
        world: Gd<WorldSession>,
        process: Option<Gd<ProcessSession>>,
        equipment_count: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let work = match self.day_inputs(&world, process, equipment_count) {
            Ok(inputs) => Background::spawn("day", move || compute_day(inputs)),
            Err(e) => Ok(Background::ready(Err(e))),
        };
        match work {
            Ok(work) => {
                self.advancing = Some(PendingDay { work, world });
                dictionary(json!({"ok": true}))
            }
            Err(e) => response(Err(e)),
        }
    }

    /// `{"ok": true, "pending": true}` while the day is calculated; then the
    /// day is committed and its result returned once: `advance_regional_day`'s
    /// without the player's view (`state`; the screen reads `get_state`).
    #[func]
    fn poll_advance_regional_day(&mut self) -> VarDictionary {
        let Some(day) = self.advancing.as_mut() else {
            return response(Err(crate::translation::source(
                "RUST_PROCESS_ERROR_WORKER_MISSING",
            )
            .into()));
        };
        let Some(result) = day.work.poll() else {
            return pending();
        };
        let Some(PendingDay { mut world, .. }) = self.advancing.take() else {
            return response(Err(
                crate::translation::source("RUST_COMMON_ERROR_DATA").into()
            ));
        };
        response(
            result
                .and_then(|r| r)
                .and_then(|outcome| self.commit_day(&mut world, outcome, false)),
        )
    }

    /// Whether a day is being calculated.
    #[func]
    fn advancing(&self) -> bool {
        self.advancing.is_some()
    }

    /// The commands refused while a day was calculated since the last call
    /// (the screen shows one notice for them).
    #[func]
    fn take_refused(&mut self) -> i64 {
        i64::from(std::mem::take(&mut self.refused))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(
        state: &State,
        snapshot: &crate::world_session::WorldState,
        planet: &World,
    ) -> DayInputs {
        let (region, runtime, _) = home_parts(planet).unwrap();
        let mut snapshot = snapshot.clone();
        snapshot.region = region;
        DayInputs {
            snapshot,
            next: state.clone(),
            runtime,
            planet: Some(planet.clone()),
            production: None,
            equipment: 0,
            notices: Vec::new(),
        }
    }

    fn digest(o: &DayOutcome) -> (String, String, Vec<u8>, bool) {
        (
            serde_json::to_string(&o.next).unwrap(),
            o.snapshot.save_json().unwrap(),
            o.planet.save_json().unwrap(),
            o.produced,
        )
    }

    /// UI3: a day calculated on a worker (`start_advance_regional_day`) is
    /// the synchronous day (`advance_regional_day`), bit for bit: the
    /// institution's state, region 1's world and the planet, three days on.
    #[test]
    fn a_day_off_the_main_thread_is_the_synchronous_day() {
        let mut snapshot = crate::world_session::WorldState::generate(8141).unwrap();
        let state = State::new(123).unwrap();
        let runtime = RegionalIndustry::new(&mut snapshot.region).unwrap();
        let planet =
            single_region_planet(snapshot.region.clone(), runtime, state.economy.clone()).unwrap();
        let (mut here, mut there) = (
            (state.clone(), snapshot.clone(), planet.clone()),
            (state, snapshot, planet),
        );
        for _ in 0..3 {
            let a = compute_day(inputs(&here.0, &here.1, &here.2)).unwrap();
            let worker_inputs = inputs(&there.0, &there.1, &there.2);
            let b = Background::spawn("test", move || compute_day(worker_inputs))
                .unwrap()
                .wait()
                .unwrap()
                .unwrap();
            assert_eq!(digest(&a), digest(&b));
            here = (a.next, a.snapshot, a.planet);
            there = (b.next, b.snapshot, b.planet);
        }
    }
}
