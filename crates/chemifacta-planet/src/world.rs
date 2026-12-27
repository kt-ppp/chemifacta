//! The multi-region `World`: every established region's M14 integration
//! (`RegionalIndustry`) advances by the same rules whether or not it is shown,
//! one institution economy pays for all of them, and lots travel between
//! regions over planet routes. Fixed daily order (phase3-planet.md):
//! planet date -> each region in number order (world -> factories -> regional
//! freight -> environment) -> one economy booking for all regions -> inter-
//! region freight (arrivals) -> expeditions -> conservation audit of all
//! regions plus lots in transit. City markets (W3) advance inside the
//! economy's day update, founding region first, then by region number.
use std::collections::BTreeMap;
use std::sync::Arc;

use chemifacta_economy::regional::raw::RawSource;
use chemifacta_economy::{
    CityMarketSettings, DayReport, DemandMultiplier, Economy, ExportSettings, FertilizerFeedstock,
    FertilizerMarketSettings, FertilizerMarketView, FertilizerQuote, LedgerCategory, LedgerRegion,
    MerchantChemical, RegionSoilProfile,
    regional::{
        CRUST_SALT_PROVENANCE, FactoryDay, FactoryDesign, FactoryQuote, FactorySize,
        LocalTraditionalSalt, MERCHANT_SALT_PROVENANCE, MaterialAudit, MerchantPrices,
        MerchantSalt, PendingStage, PurificationSettings, RegionalDayReport, RegionalIndustry,
        ShipmentSource, StagedDay, local_traditional_salt,
        works::{ChlorAlkaliInput, PowerHouseInput, SuperphosphateInput, WorksQuote},
    },
    saved,
};
use chemifacta_environment::{Chemical, Micrograms, Stock};
use chemifacta_logistics::{LogisticsState, NodeId};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Geology, Mineral, Position, Region, RegionKind, Site, SiteId};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::{
    Arrival, BaseKind, EstablishedBase, Expedition, GreatWorkData, GreatWorkDay, GreatWorkRefusal,
    GreatWorks, HOME_REGION, InterRegionNetwork, KnowledgeStage, PlanetConfig, PlanetError,
    PlanetKnowledge, RegionNumber, RegionSummary, Result, RouteKind, ShipmentQuote, ensure,
};

const SAVE_VERSION: u32 = 1;
const MAX_SAVE_BYTES: usize = 512 * 1024 * 1024;

/// Ledger attribution of a region (slot 1 is the default home attribution).
pub fn ledger_region(number: RegionNumber) -> LedgerRegion {
    if number == HOME_REGION {
        LedgerRegion::HOME
    } else {
        LedgerRegion::region(number)
    }
}

/// One established region: its M10 world and its M14 integration.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionState {
    region: Region,
    industry: RegionalIndustry,
}

impl RegionState {
    pub fn region(&self) -> &Region {
        &self.region
    }
    pub fn industry(&self) -> &RegionalIndustry {
        &self.industry
    }
}

/// Physical day results of one region (economy booked once for all regions).
#[derive(Debug, Clone, PartialEq)]
pub struct RegionDay {
    pub produced: Vec<u64>,
    pub arrived_shipments: Vec<u64>,
    pub environment: chemifacta_environment::DayReport,
    /// What each factory did today and why it did not produce (BAL3; report
    /// only, never saved).
    pub factories: BTreeMap<u64, FactoryDay>,
    /// T1: freight that entered each link of the region today (report only).
    pub link_flows: BTreeMap<chemifacta_logistics::LinkId, chemifacta_logistics::LinkFlow>,
    /// ACID2e: accidents recorded today in this region.
    pub incidents: Vec<chemifacta_economy::regional::works::IncidentRecord>,
    /// FOR1: the logging camps that moved today (report only).
    pub camp_moves: Vec<chemifacta_economy::regional::works::CampMove>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanetDayReport {
    /// Economy day after the update (the new "today").
    pub day: u64,
    pub regions: BTreeMap<RegionNumber, RegionDay>,
    pub economy: DayReport,
    pub arrivals: Vec<Arrival>,
    /// Regions whose expedition report arrived today.
    pub surveyed: Vec<RegionNumber>,
    /// PH1b: what the day did to the great works.
    pub great_works: GreatWorkDay,
    /// LOG1: what the day's standing shipments did.
    pub standing: crate::StandingDay,
}

impl PlanetDayReport {
    /// The M14 report of the founding region, as a single-region host sees it.
    pub fn home_report(&self) -> Option<RegionalDayReport> {
        let home = self.regions.get(&HOME_REGION)?;
        Some(RegionalDayReport {
            day: self.day,
            produced: home.produced.clone(),
            arrived_shipments: home.arrived_shipments.clone(),
            environment: home.environment.clone(),
            economy: self.economy.clone(),
            factories: home.factories.clone(),
            link_flows: home.link_flows.clone(),
            incidents: home.incidents.clone(),
        })
    }
}

/// Planet material balance: every region's M14 audit plus lots in transit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanetAudit {
    pub balanced: bool,
    pub regions: BTreeMap<RegionNumber, MaterialAudit>,
    /// Σ lots sent = Σ lots received + Σ lots in transit, chemical by chemical.
    pub transit_closed: bool,
    pub sent: Micrograms,
    pub received: Micrograms,
    pub in_transit: Micrograms,
    /// Whole planet: initial + inputs (natural, purchased, ocean) [+ rounding]
    /// = present (regions + transit) + exports [+ |negative rounding|],
    /// with inter-region transfers cancelled out.
    pub initial: Micrograms,
    pub inputs: Micrograms,
    pub present: Micrograms,
    pub exported: Micrograms,
    pub process_rounding_ug: i128,
}

#[derive(Debug, Clone, PartialEq)]
pub struct World {
    config: PlanetConfig,
    seed: u64,
    knowledge: PlanetKnowledge,
    regions: BTreeMap<RegionNumber, RegionState>,
    economy: Economy,
    network: InterRegionNetwork,
    /// PH1b: the great works (absent, and not saved, until one is chosen).
    pub(crate) great_works: Option<GreatWorks>,
    /// PH1b: the data the great works are read from (never saved).
    pub(crate) great_work_data: Arc<GreatWorkData>,
    /// Screen state only: which region the player is looking at. No
    /// simulation step reads it.
    displayed: Option<RegionNumber>,
    /// How the day is computed (W4). Never saved and never part of equality:
    /// the parallel and sequential paths give the same result.
    execution: Execution,
}

/// Whether the environments of the regions of one day run on separate threads
/// (W4). Each region's environment depends only on its own state and today's
/// forcing, so both paths compute exactly the same day. Builds without
/// threads (the browser, wasm32) always run sequentially.
#[derive(Debug, Clone, Copy)]
struct Execution {
    parallel: bool,
}
impl Default for Execution {
    fn default() -> Self {
        Self {
            parallel: cfg!(not(target_arch = "wasm32")),
        }
    }
}
impl PartialEq for Execution {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The per-region batch refresh (`prepare_stage`) of each established region
/// (PERF3 1-F), on one thread per region when `parallel`; results in region order.
fn prepare_regions(
    states: &mut [&mut RegionState],
    economy: &Economy,
    parallel: bool,
) -> Vec<chemifacta_economy::regional::Result<()>> {
    #[cfg(not(target_arch = "wasm32"))]
    if parallel && states.len() > 1 {
        return std::thread::scope(|scope| {
            let handles: Vec<_> = states
                .iter_mut()
                .map(|state| {
                    scope.spawn(move || state.industry.prepare_stage(&state.region, economy))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect()
        });
    }
    let _ = parallel;
    states
        .iter_mut()
        .map(|state| state.industry.prepare_stage(&state.region, economy))
        .collect()
}

/// The environment part of each staged region (W4), on one thread per region
/// when `parallel`; results in region order.
fn run_environments(
    states: &mut [&mut RegionState],
    pending: &mut [(RegionNumber, PendingStage)],
    parallel: bool,
) -> Vec<chemifacta_economy::regional::Result<()>> {
    #[cfg(not(target_arch = "wasm32"))]
    if parallel && states.len() > 1 {
        return std::thread::scope(|scope| {
            let handles: Vec<_> = states
                .iter_mut()
                .zip(pending.iter_mut())
                .map(|(state, (_, p))| scope.spawn(move || state.industry.stage_environment(p)))
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect()
        });
    }
    let _ = parallel;
    states
        .iter_mut()
        .zip(pending.iter_mut())
        .map(|(state, (_, p))| state.industry.stage_environment(p))
        .collect()
}

fn sum_stock(a: &Stock, b: &Stock) -> Result<Stock> {
    Ok(Stock::new(
        a.entries()
            .iter()
            .chain(b.entries())
            .map(|(c, m)| (c.clone(), *m)),
    )?)
}
fn total(stock: &Stock) -> Result<u128> {
    Ok(stock.total()?.0)
}
fn add(a: u128, b: u128) -> Result<u128> {
    a.checked_add(b).ok_or(PlanetError::Overflow)
}
fn kg_micrograms(kg: f64) -> Result<u128> {
    ensure(kg.is_finite() && kg > 0.0 && kg < 1e15, "shipment amount")?;
    Ok((kg * 1e9).floor() as u128)
}

/// SALT1b-4 (rules 1-3): the city merchant's prices for every slot of
/// `(config, seed)` at world generation (day 0). Each city merchant sells the
/// cheapest delivered traditional boiled salt across all salt-producing
/// regions `s` (`c(s) + f_local(s) + f_planet(s -> r)`, no margin); a crust
/// lake (region 6) keeps its local raked-crust composition and takes the
/// cheapest imported price as an upper bound (decision 2b).
fn planet_merchant_prices(
    config: &PlanetConfig,
    seed: u64,
    number: RegionNumber,
) -> Result<MerchantPrices> {
    type Entry = ((u64, Vec<u8>), BTreeMap<RegionNumber, MerchantPrices>);
    static MEMO: std::sync::Mutex<Vec<Entry>> = std::sync::Mutex::new(Vec::new());
    let key = (
        seed,
        serde_json::to_vec(config).map_err(|e| PlanetError::Invalid(e.to_string()))?,
    );
    if let Some(found) = MEMO.lock().ok().and_then(|m| {
        m.iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| v.get(&number).cloned())
    }) {
        return Ok(found);
    }
    let catalog = chemifacta_logistics::Catalog::bundled()?;
    let mut boiled: Vec<(RegionNumber, MerchantSalt)> = Vec::new();
    let mut crusts: BTreeMap<RegionNumber, Stock> = BTreeMap::new();
    let mut acid_sources: Vec<RegionNumber> = Vec::new();
    for slot in &config.slots {
        if !slot.kind.generation_implemented() {
            continue;
        }
        let region = config.generate_region(seed, slot.number)?;
        match local_traditional_salt(&region)? {
            Some(LocalTraditionalSalt::Boiled(salt)) => boiled.push((slot.number, salt)),
            Some(LocalTraditionalSalt::Crust(crust)) => {
                crusts.insert(slot.number, crust);
            }
            None => {}
        }
        if region
            .truth()
            .deposits()
            .iter()
            .any(|d| matches!(d.mineral, Mineral::NativeSulfur | Mineral::Pyrite))
        {
            acid_sources.push(slot.number);
        }
    }
    let mut all = BTreeMap::new();
    for slot in &config.slots {
        let r = slot.number;
        let export = InterRegionNetwork::export_freight(config, &catalog, r)?;
        let mut best: Option<(f64, RegionNumber, f64, &MerchantSalt)> = None;
        for (s, source_salt) in &boiled {
            let inter = if *s == r {
                0.0
            } else {
                InterRegionNetwork::salt_freight(config, &catalog, *s, r)?.freight_per_kg
            };
            let delivered = source_salt.production_silver_per_kg
                + source_salt.local_freight_silver_per_kg
                + inter;
            if best.as_ref().is_none_or(|b| (delivered, *s) < (b.0, b.1)) {
                best = Some((delivered, *s, inter, source_salt));
            }
        }
        let acid_inter = if acid_sources.is_empty() {
            0.0
        } else {
            let mut best_inter: Option<f64> = None;
            for s in &acid_sources {
                let inter = if *s == r {
                    0.0
                } else {
                    InterRegionNetwork::acid_freight(config, &catalog, *s, r)?.freight_per_kg
                };
                if best_inter.is_none_or(|b| inter < b) {
                    best_inter = Some(inter);
                }
            }
            best_inter.unwrap_or(0.0)
        };
        let prices = match best {
            Some((delivered, s_star, inter, source_salt)) => {
                let (template, provenance) = match crusts.get(&r) {
                    Some(crust) => (crust.clone(), CRUST_SALT_PROVENANCE),
                    None => (source_salt.template.clone(), MERCHANT_SALT_PROVENANCE),
                };
                MerchantPrices::with_salt(
                    export.freight_per_kg,
                    MerchantSalt {
                        template,
                        silver_per_kg: delivered,
                        source_region: Some(s_star),
                        production_silver_per_kg: source_salt.production_silver_per_kg,
                        local_freight_silver_per_kg: source_salt.local_freight_silver_per_kg,
                        interregion_freight_silver_per_kg: inter,
                        provenance,
                    },
                )?
            }
            None => MerchantPrices::with_import_freight(export.freight_per_kg)?,
        };
        let base_acid = prices.sulfuric_acid_per_kg;
        let mut prices = prices.with_sulfuric_acid(base_acid + acid_inter)?;
        // ECON2b-1: the merchant chemical markets add this freight to both
        // of the city's acid prices.
        prices.sulfuric_acid_freight_per_kg = acid_inter;
        all.insert(r, prices);
    }
    let out = all
        .get(&number)
        .cloned()
        .ok_or(PlanetError::Missing("region slot"))?;
    if let Ok(mut memo) = MEMO.lock() {
        if memo.len() >= 16 {
            memo.remove(0);
        }
        memo.push((key, all));
    }
    Ok(out)
}

/// MET2S-2: the quote of selling the warehouse's cement copper, blister copper or anode slime
/// to the outside buyer.
#[derive(Debug, Clone, PartialEq)]
pub struct CopperTradeQuote {
    pub held_kg: f64,
    pub room_kg: f64,
    pub sell_kg: f64,
    pub amount: u64,
    pub freight: u64,
}

impl World {
    /// A new planet: region 1 is the M10 salt-lake basin of `seed` (exactly
    /// `Region::generate(seed)`), established with the central laboratory.
    pub fn new(config: PlanetConfig, seed: u64, economy: Economy) -> Result<Self> {
        config.validate()?;
        ensure(economy.day() == 1, "a new planet starts on economy day 1")?;
        let mut region = config.generate_region(seed, HOME_REGION)?;
        let industry = RegionalIndustry::new_with(
            &mut region,
            config.hard_water.as_ref(),
            config.town_water.as_ref(),
        )?;
        let knowledge = PlanetKnowledge::new(&config);
        let mut world = Self {
            config,
            seed,
            knowledge,
            regions: BTreeMap::from([(HOME_REGION, RegionState { region, industry })]),
            economy,
            network: InterRegionNetwork::default(),
            great_works: None,
            great_work_data: GreatWorkData::bundled()?,
            displayed: Some(HOME_REGION),
            execution: Execution::default(),
        };
        world.check_calendar()?;
        if !world.economy.is_legacy_archive() {
            let home_soil = world.soil_profile(HOME_REGION)?;
            let matches_home = world
                .economy
                .fertilizer_view(HOME_REGION)?
                .is_some_and(|v| {
                    v.soil_weights == home_soil.weights
                        && v.arable_ha_per_person == home_soil.arable_ha_per_person
                });
            if !matches_home {
                world.ensure_fertilizer_markets()?;
            }
        }
        // ECON2b-1: a new game trades sulfuric acid and ammonia in the
        // merchant chemical markets from its first day.
        world.ensure_chemical_markets()?;
        // ECON4d: a new game's cities learn the new method of the basic
        // chemicals from the player's sales (an older save is never given it).
        world.adopt_new_methods()?;
        Ok(world)
    }
    /// Wrap an existing single-region game (M14/PERF1/BAL2 state, Workspace
    /// schema 3) as "a planet with only region 1". The planet seed is the
    /// region's seed. Cheap: the parts are trusted as validated by their
    /// owners; use `validate` (or `migrate_single_region_json`) for archives.
    pub fn from_single_region(
        config: PlanetConfig,
        region: Region,
        industry: RegionalIndustry,
        economy: Economy,
    ) -> Result<Self> {
        ensure(
            region.truth().kind() == RegionKind::SaltLakeBasin
                && config.slot(HOME_REGION)?.kind == RegionKind::SaltLakeBasin
                && region.water_is_delegated(),
            "single-region game must be the delegated M14 salt-lake basin",
        )?;
        let seed = region.truth().seed();
        let knowledge = PlanetKnowledge::new(&config);
        let world = Self {
            config,
            seed,
            knowledge,
            regions: BTreeMap::from([(HOME_REGION, RegionState { region, industry })]),
            economy,
            network: InterRegionNetwork::default(),
            great_works: None,
            great_work_data: GreatWorkData::bundled()?,
            displayed: Some(HOME_REGION),
            execution: Execution::default(),
        };
        world.check_calendar()?;
        Ok(world)
    }
    /// Return the parts of a planet that still has only region 1 and no
    /// planet-level state beyond the initial rumours (the W1 Godot bridge).
    pub fn into_single_region(self) -> Result<(Region, RegionalIndustry, Economy)> {
        ensure(
            self.regions.len() == 1
                && self.network.shipments().is_empty()
                && self.great_works.is_none()
                && self.knowledge == PlanetKnowledge::new(&self.config),
            "planet has more than the founding region",
        )?;
        let mut regions = self.regions;
        let state = regions
            .remove(&HOME_REGION)
            .ok_or(PlanetError::Missing("region 1"))?;
        Ok((state.region, state.industry, self.economy))
    }
    /// Validated migration of the three pre-W1 archives (M10 Region save,
    /// RegionalIndustry save version 3, Economy save) into a one-region planet.
    pub fn migrate_single_region_json(
        config: PlanetConfig,
        region_json: &[u8],
        runtime_json: &[u8],
        economy_json: &[u8],
    ) -> Result<Self> {
        // RES3b: a game that began before the bicarbonate rivers keeps rivers
        // without them, in the regions it establishes later too.
        let mut config = config;
        config.hard_water = None;
        config.town_water = None;
        let region = Region::load_json(region_json)?;
        let industry = RegionalIndustry::load_json(runtime_json, &region)?;
        let economy: Economy = serde_json::from_slice(economy_json)
            .map_err(|e| PlanetError::Invalid(e.to_string()))?;
        let mut world = Self::from_single_region(config, region, industry, economy)?;
        world.validate()?;
        if !world.economy.is_legacy_archive() {
            world.ensure_fertilizer_markets()?;
        }
        Ok(world)
    }

    pub fn config(&self) -> &PlanetConfig {
        &self.config
    }
    pub fn seed(&self) -> u64 {
        self.seed
    }
    /// Completed planet days (every region's M10/M14 day).
    pub fn day(&self) -> u64 {
        self.economy.day() - 1
    }
    /// The economy's current day: the player's "第 {日} 日".
    pub fn today(&self) -> u64 {
        self.economy.day()
    }
    pub fn economy(&self) -> &Economy {
        &self.economy
    }
    /// Institution-level economy commands (loans, orders, markets).
    pub fn economy_mut(&mut self) -> &mut Economy {
        &mut self.economy
    }
    pub fn knowledge(&self) -> &PlanetKnowledge {
        &self.knowledge
    }
    pub fn network(&self) -> &InterRegionNetwork {
        &self.network
    }
    pub(crate) fn network_mut(&mut self) -> &mut InterRegionNetwork {
        &mut self.network
    }
    pub fn regions(&self) -> &BTreeMap<RegionNumber, RegionState> {
        &self.regions
    }
    pub fn region(&self, number: RegionNumber) -> Result<&RegionState> {
        self.regions
            .get(&number)
            .ok_or_else(|| self.stage_error(number))
    }
    pub fn summaries(&self) -> Result<Vec<RegionSummary>> {
        self.knowledge.summaries(&self.config)
    }
    pub fn displayed(&self) -> Option<RegionNumber> {
        self.displayed
    }
    /// Run the regions' environments of each day on separate threads (W4;
    /// on by default where threads exist). The result is the same either way.
    /// Without threads (wasm32) the day always runs sequentially.
    pub fn set_parallel(&mut self, parallel: bool) {
        self.execution.parallel = parallel && cfg!(not(target_arch = "wasm32"));
    }
    pub fn parallel(&self) -> bool {
        self.execution.parallel
    }
    /// Change only what the screen shows. Simulation results never depend on it.
    pub fn set_displayed(&mut self, region: Option<RegionNumber>) -> Result<()> {
        if let Some(n) = region {
            self.region(n)?;
        }
        self.displayed = region;
        Ok(())
    }

    fn stage_error(&self, number: RegionNumber) -> PlanetError {
        match self.knowledge.region(number) {
            Ok(k) => PlanetError::Stage {
                region: number,
                stage: k.stage,
            },
            Err(e) => e,
        }
    }
    fn check_calendar(&self) -> Result<()> {
        for (n, s) in &self.regions {
            ensure(
                s.region.truth().day() == self.day() && s.industry.day() == self.day(),
                &format!("region {n} calendar differs from the planet"),
            )?;
        }
        Ok(())
    }

    /// Atomic operation inside one region with the shared economy (W2 uses
    /// this for M10 surveys, sales and other regional commands).
    pub fn with_region<T>(
        &mut self,
        number: RegionNumber,
        f: impl FnOnce(&mut Region, &mut RegionalIndustry, &mut Economy) -> Result<T>,
    ) -> Result<T> {
        let mut state = self.region(number)?.clone();
        let mut economy = self.economy.clone();
        let value = f(&mut state.region, &mut state.industry, &mut economy)?;
        ensure(
            state.region.truth().day() == self.day()
                && state.industry.day() == self.day()
                && economy.day() == self.economy.day(),
            "regional operation changed the planet calendar",
        )?;
        self.regions.insert(number, state);
        self.economy = economy;
        Ok(value)
    }

    /// W3.1 (same rule as the regional screens): outside region 1 a factory of
    /// any size needs a factory site. A pilot base is a base for surveys; its
    /// own facility screen comes later.
    pub(crate) fn factory_allowed(&self, number: RegionNumber) -> Result<()> {
        if number == HOME_REGION {
            return Ok(());
        }
        let bases = &self.knowledge.region(number)?.bases;
        if bases.iter().any(|b| b.kind == BaseKind::FactorySite) {
            Ok(())
        } else {
            Err(PlanetError::Stage {
                region: number,
                stage: KnowledgeStage::Established,
            })
        }
    }
    #[allow(clippy::too_many_arguments)] // RegionalIndustry quote inputs plus the region.
    pub fn quote_factory(
        &self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
    ) -> Result<FactoryQuote> {
        self.quote_factory_intake(
            number,
            candidate,
            route,
            settings,
            size,
            design_factor,
            None,
        )
    }
    /// `quote_factory` with the water intake chosen by its logistics node
    /// (OPS1); None takes the default intake.
    #[allow(clippy::too_many_arguments)] // quote_factory plus the intake.
    pub fn quote_factory_intake(
        &self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
    ) -> Result<FactoryQuote> {
        self.quote_factory_design(
            number,
            candidate,
            FactoryDesign::Soda {
                route,
                settings: Box::new(settings),
            },
            size,
            design_factor,
            intake,
        )
    }
    /// Build an M14 factory in a region. Outside region 1 this needs a
    /// factory site (W3.1: a pilot base is not enough).
    #[allow(clippy::too_many_arguments)] // RegionalIndustry build inputs plus the region.
    pub fn build_factory(
        &mut self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
    ) -> Result<u64> {
        self.build_factory_intake(
            number,
            candidate,
            route,
            settings,
            size,
            design_factor,
            None,
        )
    }
    /// `build_factory` with the water intake chosen as in
    /// `quote_factory_intake` (OPS1).
    #[allow(clippy::too_many_arguments)] // build_factory plus the intake.
    pub fn build_factory_intake(
        &mut self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
    ) -> Result<u64> {
        self.build_factory_design(
            number,
            candidate,
            FactoryDesign::Soda {
                route,
                settings: Box::new(settings),
            },
            size,
            design_factor,
            intake,
        )
    }
    /// PROC5c boundary quote helper passing caller-selected `PurificationSettings`.
    #[allow(clippy::too_many_arguments)] // quote_factory_intake plus purification settings.
    pub fn quote_factory_purification(
        &self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        mut settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
    ) -> Result<FactoryQuote> {
        self.factory_allowed(number)?;
        let prices = self.merchant_prices(number)?;
        let state = self.region(number)?;
        state
            .industry
            .apply_purification(&state.region, route, &mut settings, purification)?;
        Ok(state.industry.quote_build_design(
            &state.region,
            candidate,
            FactoryDesign::Soda {
                route,
                settings: Box::new(settings),
            },
            size,
            design_factor,
            intake,
            Some(prices),
        )?)
    }
    /// LOC2 player-facing quote helper bound to `region.knowledge()` water
    /// analyses (never reading true lake stock).
    #[allow(clippy::too_many_arguments)] // quote_factory_purification bound to knowledge.
    pub fn quote_factory_known(
        &self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
    ) -> Result<chemifacta_economy::regional::KnownFactoryQuote> {
        self.factory_allowed(number)?;
        let prices = self.merchant_prices(number)?;
        let state = self.region(number)?;
        Ok(state.industry.quote_build_known_with_prices(
            &state.region,
            candidate,
            route,
            settings,
            size,
            design_factor,
            intake,
            purification,
            Some(prices),
        )?)
    }
    /// SALT1c: Player-knowledge construction quote for Solvay, allowing `dissolved_salt`
    /// (`merchant_dissolved_salt_design`, public per SALT1b-3 without lake analysis).
    #[allow(clippy::too_many_arguments)]
    pub fn quote_factory_known_with_salt(
        &self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
        dissolved_salt: bool,
    ) -> Result<chemifacta_economy::regional::KnownFactoryQuote> {
        self.factory_allowed(number)?;
        let prices = self.merchant_prices(number)?;
        let state = self.region(number)?;
        Ok(state.industry.quote_build_known_with_salt(
            &state.region,
            candidate,
            route,
            settings,
            size,
            design_factor,
            intake,
            purification,
            dissolved_salt,
            Some(prices),
        )?)
    }
    /// SALT1c (LOC2): Player-knowledge construction quote for a saltworks.
    pub fn quote_factory_saltworks(
        &self,
        number: RegionNumber,
        candidate: NodeId,
        conditions: chemifacta_economy::regional::SaltworksConditions,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
    ) -> Result<chemifacta_economy::regional::KnownFactoryQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state.industry.quote_saltworks_known(
            &state.region,
            candidate,
            conditions,
            size,
            design_factor,
            intake,
        )?)
    }
    /// PROC5c boundary build helper passing caller-selected `PurificationSettings`.
    #[allow(clippy::too_many_arguments)] // build_factory_intake plus purification settings.
    pub fn build_factory_purification(
        &mut self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
    ) -> Result<u64> {
        self.build_factory_purification_with_salt(
            number,
            candidate,
            route,
            settings,
            size,
            design_factor,
            intake,
            purification,
            false,
        )
    }
    /// SALT1c: Boundary build helper passing caller-selected `PurificationSettings`
    /// and `dissolved_salt`.
    #[allow(clippy::too_many_arguments)]
    pub fn build_factory_purification_with_salt(
        &mut self,
        number: RegionNumber,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
        dissolved_salt: bool,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        let prices = self.merchant_prices(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_with_purification_and_salt_in(
                region,
                candidate,
                route,
                settings,
                size,
                design_factor,
                intake,
                purification,
                dissolved_salt,
                Some(prices),
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// CH1b / SALT1b-4: prices a factory of region `number` pays its city
    /// merchant: imported nitre (remote price + freight + margin) and the
    /// city merchant's traditional salt (cheapest delivered `c(s)` + freight
    /// across the planet's salt-producing regions at world generation).
    pub fn merchant_prices(&self, number: RegionNumber) -> Result<MerchantPrices> {
        let mut prices = planet_merchant_prices(&self.config, self.seed, number)?;
        // ECON2c: pre-adopt older saves keep the legacy remote nitre price.
        if self.economy.merchant_price_review_pending() {
            let legacy_nitre_remote = 9.8421;
            let current_nitre_remote = chemifacta_economy::bundled_remote_nitre_price_per_kg()?;
            prices.nitre_per_kg += legacy_nitre_remote - current_nitre_remote;
        }
        // ECON2b-1: quotes meet today's merchant chemical market.
        prices.market = self.economy.merchant_quote_book(number);
        Ok(prices)
    }
    /// ECON2b-1: the sulfuric acid price per kg a location comparison counts
    /// for a works buying `h2so4_kg_per_day`: the mean over that day's lot
    /// added to today's merchant market (before the markets: the city's flat
    /// price).
    pub(crate) fn quoted_acid_price(
        &self,
        number: RegionNumber,
        h2so4_kg_per_day: f64,
    ) -> Result<f64> {
        let prices = self.merchant_prices(number)?;
        Ok(match &prices.market {
            Some(book) => {
                book.quote(MerchantChemical::SulfuricAcid, h2so4_kg_per_day)?
                    .silver_per_kg
            }
            None => prices.sulfuric_acid_per_kg,
        })
    }
    /// ECON2c: the urban caustic soda price of a location estimate: the
    /// incumbents' causticizing cost at the reference soda ash price
    /// (ELEC2d decision 2; the same rule as the caustic ware's reference
    /// price), not the stand-alone placeholder of the chlor-alkali file.
    pub(crate) fn caustic_soda_price() -> Result<f64> {
        let soda_ash = chemifacta_economy::EconomyConfig::bundled()?
            .market_prices
            .iter()
            .find(|p| p.component == "Na2CO3")
            .map(|p| p.silver_per_kg)
            .ok_or(PlanetError::Missing("market price"))?;
        let settings =
            chemifacta_economy::WareSettings::bundled(chemifacta_economy::Ware::Caustic)?;
        Ok(match settings.causticizing {
            Some(cost) => cost.silver_per_kg(soda_ash),
            None => settings.reference_price_per_kg,
        })
    }
    /// ECON2b-1: start the merchant chemical markets (sulfuric acid and
    /// ammonia) of a game that has none, each open city with its acid freight
    /// (one replayed command). A new game starts them on its first day; an
    /// older save on its next day. Returns whether they started.
    pub fn ensure_chemical_markets(&mut self) -> Result<bool> {
        if !self.economy.chemical_markets_pending() {
            return Ok(false);
        }
        let mut freight = BTreeMap::new();
        for slot in &self.config.slots {
            if self.economy.has_city_market(slot.number) {
                let prices = planet_merchant_prices(&self.config, self.seed, slot.number)?;
                freight.insert(slot.number, prices.sulfuric_acid_freight_per_kg);
            }
        }
        Ok(self.economy.adopt_chemical_markets(&freight)?)
    }
    /// ECON4d: start the new method of the three basic chemicals in a new game
    /// (one replayed command; not called for an older save).
    pub fn adopt_new_methods(&mut self) -> Result<bool> {
        Ok(self.economy.adopt_new_methods()?)
    }
    /// ECON2c: adopt the revised merchant/reagent/operating/fertilizer prices
    /// and annual outside supply caps on an older save's next day.
    pub fn ensure_merchant_price_review(&mut self) -> Result<bool> {
        Ok(self.economy.adopt_merchant_price_review()?)
    }
    /// CH1b: `RegionalIndustry::compare_lead_chamber_sites` in region
    /// `number` with its merchant prices.
    pub fn compare_lead_chamber_sites(
        &self,
        number: RegionNumber,
        conditions: chemifacta_economy::regional::LeadChamberPilotConditions,
        size: FactorySize,
        design_factor: f64,
        conversion: Option<f64>,
    ) -> Result<chemifacta_economy::regional::LeadChamberComparison> {
        let prices = self.merchant_prices(number)?;
        let state = self.region(number)?;
        Ok(state.industry.compare_lead_chamber_sites(
            &state.region,
            conditions,
            size,
            design_factor,
            prices,
            conversion,
        )?)
    }
    /// SALT1c (LOC2): Compare candidate sites for a saltworks on analyzed brine.
    pub fn compare_saltworks_sites(
        &self,
        number: RegionNumber,
        conditions: chemifacta_economy::regional::SaltworksConditions,
    ) -> Result<chemifacta_economy::regional::SaltworksComparison> {
        let state = self.region(number)?;
        Ok(state
            .industry
            .compare_saltworks_sites(&state.region, conditions)?)
    }
    /// CH1b: the quote of any factory design in region `number`
    /// (`quote_factory_intake` for a general design).
    #[allow(clippy::too_many_arguments)] // RegionalIndustry quote inputs plus the region.
    pub fn quote_factory_design(
        &self,
        number: RegionNumber,
        candidate: NodeId,
        design: FactoryDesign,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
    ) -> Result<FactoryQuote> {
        self.factory_allowed(number)?;
        let prices = self.merchant_prices(number)?;
        let state = self.region(number)?;
        Ok(state.industry.quote_build_design(
            &state.region,
            candidate,
            design,
            size,
            design_factor,
            intake,
            Some(prices),
        )?)
    }
    /// CH1b: build any factory design in region `number`.
    #[allow(clippy::too_many_arguments)] // RegionalIndustry build inputs plus the region.
    pub fn build_factory_design(
        &mut self,
        number: RegionNumber,
        candidate: NodeId,
        design: FactoryDesign,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        let prices = self.merchant_prices(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_design_in(
                region,
                candidate,
                design,
                size,
                design_factor,
                intake,
                Some(prices),
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// T1: estimate a pipeline (with its liquid, an M11 cargo id) or a
    /// wagonway (no cargo) between two nodes of region `number`'s freight
    /// network. Read only.
    pub fn quote_line(
        &self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
    ) -> Result<chemifacta_economy::regional::LineQuote> {
        self.quote_line_sized(number, kind, cargo, from, to, None)
    }
    /// BAL7b B2: estimate a line with an explicit pipeline bore (mm).
    pub fn quote_line_sized(
        &self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
        diameter_mm: Option<u32>,
    ) -> Result<chemifacta_economy::regional::LineQuote> {
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_line_sized(&state.region, kind, cargo, from, to, diameter_mm)?)
    }
    /// BAL7b B2: estimate the smallest pipeline bore covering `daily_grams`.
    pub fn quote_pipeline_for_flow(
        &self,
        number: RegionNumber,
        cargo: &str,
        from: NodeId,
        to: NodeId,
        daily_grams: u64,
    ) -> Result<chemifacta_economy::regional::LineQuote> {
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_pipeline_for_flow(&state.region, cargo, from, to, daily_grams)?)
    }
    /// BAL7b B2: suggested daily flow (g/day) from built factories between `from` and `to`.
    pub fn suggested_pipeline_flow(
        &self,
        number: RegionNumber,
        cargo: &str,
        from: NodeId,
        to: NodeId,
    ) -> Result<u64> {
        let state = self.region(number)?;
        Ok(state
            .industry
            .suggested_pipeline_flow_grams_per_day(cargo, from, to))
    }
    /// T1: build the quoted line in region `number`, paying its construction
    /// (ledger 「建設（{地域名}）」). Returns the line's ID in that region.
    pub fn build_line(
        &mut self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
    ) -> Result<u64> {
        self.build_line_sized(number, kind, cargo, from, to, None)
    }
    /// BAL7b B2: build a line with an explicit pipeline bore (mm).
    pub fn build_line_sized(
        &mut self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
        diameter_mm: Option<u32>,
    ) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_line_sized(
                region,
                kind,
                cargo,
                from,
                to,
                diameter_mm,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// BAL7b B2: build a pipeline sized to `daily_grams`.
    pub fn build_pipeline_for_flow(
        &mut self,
        number: RegionNumber,
        cargo: &str,
        from: NodeId,
        to: NodeId,
        daily_grams: u64,
    ) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_pipeline_for_flow(
                region,
                cargo,
                from,
                to,
                daily_grams,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// T1: remove line `line` of region `number` (nothing is refunded;
    /// refused while a lot on its way uses it).
    pub fn remove_line(&mut self, number: RegionNumber, line: u64) -> Result<()> {
        self.with_region(number, |_, industry, _| Ok(industry.remove_line(line)?))
    }
    /// OPS1 「休止」 of a factory in region `number`.
    pub fn pause_factory(&mut self, number: RegionNumber, factory: u64) -> Result<()> {
        self.with_region(number, |_, industry, _| Ok(industry.pause(factory)?))
    }
    /// OPS1 「再開」: returns the first day the factory may produce.
    pub fn resume_factory(&mut self, number: RegionNumber, factory: u64) -> Result<u64> {
        self.with_region(number, |_, industry, _| Ok(industry.resume(factory)?))
    }
    /// ACID2d-2 「塩酸の吸収塔を付ける（建設費 %s 銀）」: attach packed HCl absorber to a Leblanc factory.
    pub fn add_hcl_absorber(&mut self, number: RegionNumber, factory: u64) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.add_hcl_absorber(factory, region, economy, ledger_region(number))?)
        })
    }
    /// ACID2d-2 「吸収塔の水 %s t/日」: adjust water feed ratio on a Leblanc HCl absorber.
    pub fn set_hcl_absorber_water(
        &mut self,
        number: RegionNumber,
        factory: u64,
        water_kg_per_day: f64,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_hcl_absorber_water(factory, water_kg_per_day)?)
        })
    }

    /// MINE1 「採掘所を建てる」の見積り in region `number` (outside region 1
    /// a factory site is needed, as for factories).
    pub fn quote_mine(
        &self,
        number: RegionNumber,
        deposit: chemifacta_world::DepositId,
        ore_grams_per_day: u64,
    ) -> Result<chemifacta_economy::regional::MineQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_mine(&state.region, &self.economy, deposit, ore_grams_per_day)?)
    }
    /// MINE1 「建設する」: build a mine in region `number`.
    pub fn build_mine(
        &mut self,
        number: RegionNumber,
        deposit: chemifacta_world::DepositId,
        ore_grams_per_day: u64,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        let id = self.with_region(number, |region, industry, economy| {
            Ok(industry.build_mine_in(
                region,
                deposit,
                ore_grams_per_day,
                economy,
                ledger_region(number),
            )?)
        })?;
        // PH1g: a great work's ore comes as lots, issued by itself.
        self.auto_issue_mines(number, Some(id))?;
        Ok(id)
    }
    /// MINE1: change a mine's daily ore; returns the first day of the new rate.
    pub fn set_mine_rate(
        &mut self,
        number: RegionNumber,
        mine: u64,
        ore_grams_per_day: u64,
    ) -> Result<u64> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_mine_rate(mine, ore_grams_per_day)?)
        })
    }
    /// ACID2e: set blasting explosive choice on a mine.
    pub fn set_mine_explosive(
        &mut self,
        number: RegionNumber,
        mine: u64,
        choice: chemifacta_economy::regional::works::ExplosiveChoice,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_mine_explosive(mine, choice)?)
        })
    }
    /// MINE1 「休止」 of a mine.
    pub fn pause_mine(&mut self, number: RegionNumber, mine: u64) -> Result<()> {
        self.with_region(number, |_, industry, _| Ok(industry.pause_mine(mine)?))
    }
    /// MINE1 「再開」 of a mine: returns the first day it digs.
    pub fn resume_mine(&mut self, number: RegionNumber, mine: u64) -> Result<u64> {
        self.with_region(number, |_, industry, _| Ok(industry.resume_mine(mine)?))
    }
    /// MINE1 「撤去」 of a mine.
    pub fn remove_mine(&mut self, number: RegionNumber, mine: u64) -> Result<()> {
        self.with_region(number, |_, industry, _| Ok(industry.remove_mine(mine)?))
    }

    /// MET1d-1 「施設を建てる」の見積り of a works in region `number`.
    pub fn quote_works(
        &self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
        temperature_c: Option<u32>,
        furnace: Option<chemifacta_economy::regional::works::FurnaceInput>,
    ) -> Result<chemifacta_economy::regional::works::WorksQuote> {
        self.quote_kiln_works(
            number,
            kind,
            position,
            grams_per_day,
            temperature_c,
            furnace,
            None,
        )
    }
    /// CER1d: 「施設を建てる」の見積り with a glassworks' or lime kiln's form.
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    pub fn quote_kiln_works(
        &self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
        temperature_c: Option<u32>,
        furnace: Option<chemifacta_economy::regional::works::FurnaceInput>,
        kiln: Option<chemifacta_economy::regional::works::KilnForm>,
    ) -> Result<chemifacta_economy::regional::works::WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state.industry.quote_works(
            &state.region,
            &self.economy,
            kind,
            position,
            grams_per_day,
            temperature_c,
            furnace,
            kiln,
        )?)
    }
    /// MET1d-1 「建設する」: build a works in region `number`.
    pub fn build_works(
        &mut self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
        temperature_c: Option<u32>,
        furnace: Option<chemifacta_economy::regional::works::FurnaceInput>,
    ) -> Result<u64> {
        self.build_kiln_works(
            number,
            kind,
            position,
            grams_per_day,
            temperature_c,
            furnace,
            None,
        )
    }
    /// CER1d 「建設する」 with a glassworks' or lime kiln's form.
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    pub fn build_kiln_works(
        &mut self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
        temperature_c: Option<u32>,
        furnace: Option<chemifacta_economy::regional::works::FurnaceInput>,
        kiln: Option<chemifacta_economy::regional::works::KilnForm>,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        let id = self.with_region(number, |region, industry, economy| {
            Ok(industry.build_works_in(
                region,
                kind,
                position,
                grams_per_day,
                temperature_c,
                furnace,
                kiln,
                economy,
                ledger_region(number),
            )?)
        })?;
        // PH1g: mines built before the kiln issue their lots too.
        if kind == chemifacta_economy::regional::works::WorksKind::LimeKiln {
            self.auto_issue_mines(number, None)?;
        }
        Ok(id)
    }
    /// CER1d: a glassworks' batch and fuel (from the next day).
    pub fn set_glassworks(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: chemifacta_economy::regional::works::GlassInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_glassworks(works, input)?)
        })
    }
    /// CER1d: a lime kiln's fuel (from the next day).
    pub fn set_lime_kiln_fuel(
        &mut self,
        number: RegionNumber,
        works: u64,
        fuel: chemifacta_economy::regional::works::KilnFuel,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_lime_kiln_fuel(works, fuel)?)
        })
    }
    /// GEO1d-5: a porcelain kiln's body, firing and fuel (from the next day).
    pub fn set_porcelain_kiln(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: chemifacta_economy::regional::works::PorcelainInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_porcelain_kiln(works, input)?)
        })
    }
    /// ELEC2d 「見積もる」 for a power house in region `number`.
    pub fn quote_power_house(
        &self,
        number: RegionNumber,
        position: Position,
        input: PowerHouseInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_power_house(&state.region, &self.economy, position, input)?)
    }
    /// ELEC2d: build a power house.
    pub fn build_power_house(
        &mut self,
        number: RegionNumber,
        position: Position,
        input: PowerHouseInput,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_power_house_in(
                region,
                position,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// ELEC2d: a steam power house's fuel.
    pub fn set_power_house_fuel(
        &mut self,
        number: RegionNumber,
        works: u64,
        fuel: chemifacta_economy::regional::works::KilnFuel,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_power_house_fuel(works, fuel)?)
        })
    }
    /// ELEC2d 「見積もる」 for a salt electrolysis works in region `number`.
    pub fn quote_chlor_alkali_works(
        &self,
        number: RegionNumber,
        position: Position,
        input: ChlorAlkaliInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_chlor_alkali_works(&self.economy, position, input)?)
    }
    /// ELEC2d: build a salt electrolysis works.
    pub fn build_chlor_alkali_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        input: ChlorAlkaliInput,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_chlor_alkali_works_in(
                region,
                position,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// ELEC2d: the draw-off strength and finishing of an electrolysis works.
    pub fn set_chlor_alkali(
        &mut self,
        number: RegionNumber,
        works: u64,
        draw_centimol_per_l: u32,
        finish: chemifacta_economy::regional::works::CausticFinish,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_chlor_alkali(works, draw_centimol_per_l, finish)?)
        })
    }
    /// ELEC2d 「さらし粉の室を付ける」: the silver paid.
    pub fn add_bleach_chamber(
        &mut self,
        number: RegionNumber,
        works: u64,
        floor_m2: u32,
    ) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_bleach_chamber(works, floor_m2, economy, ledger_region(number))?)
        })
    }
    /// HP1d 「見積もる」 for an ammonia synthesis works.
    pub fn quote_ammonia_works(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::AmmoniaWorksInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_ammonia_works(&self.economy, position, grams_per_day, input)?)
    }
    /// HP1d: build an ammonia synthesis works.
    pub fn build_ammonia_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::AmmoniaWorksInput,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_ammonia_works_in(
                region,
                position,
                grams_per_day,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// HP1d: the pressure, bed temperature and drive of an ammonia works.
    pub fn set_ammonia_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: chemifacta_economy::regional::works::AmmoniaWorksInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_ammonia_works(works, input)?)
        })
    }
    /// HP1d 「触媒を入れ替える（%s 銀）」: the price.
    pub fn ammonia_catalyst_silver(&self, number: RegionNumber, works: u64) -> Result<u64> {
        Ok(self
            .region(number)?
            .industry
            .ammonia_catalyst_silver(works)?)
    }
    /// HP1d 「触媒を入れ替える」: the silver paid.
    pub fn replace_ammonia_catalyst(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.replace_ammonia_catalyst(works, economy, ledger_region(number))?)
        })
    }
    /// HP1d: the freight of the warehouse's liquid ammonia to the city.
    pub fn ammonia_sale_freight(&self, number: RegionNumber) -> Result<u64> {
        let state = self.region(number)?;
        Ok(state.industry.item_sale_freight(
            &state.region,
            chemifacta_economy::regional::works::LIQUID_AMMONIA,
        )?)
    }
    /// HP1d: the pure ammonia of the warehouse's liquid ammonia, µg (all of
    /// it is sold at once).
    fn ammonia_goods(industry: &RegionalIndustry) -> Result<u64> {
        let ug = (industry.liquid_ammonia_nh3_kg()? * 1e9).floor();
        if ug < 1.0 {
            return Err(PlanetError::Regional(
                chemifacta_economy::regional::RegionalError::Works(
                    chemifacta_economy::regional::works::WorksRefusal::NoLiquidAmmonia,
                ),
            ));
        }
        Ok(ug as u64)
    }
    /// HP1d 「市場で売る」: the quote of the region's liquid ammonia.
    pub fn quote_ammonia_sale(
        &self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketQuote> {
        let ug = Self::ammonia_goods(&self.region(number)?.industry)?;
        Ok(self.economy.ammonia_quote_in(number, ug)?)
    }
    /// HP1d: sell it at the city (paid on arrival); the freight comes out of
    /// the receipt.
    pub fn sell_ammonia(
        &mut self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let freight = industry
                .item_sale_freight(region, chemifacta_economy::regional::works::LIQUID_AMMONIA)?;
            let ug = Self::ammonia_goods(industry)?;
            let sale = economy.sell_ammonia_in(number, ug, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_liquid_ammonia_for_sale()?;
            Ok(sale)
        })
    }
    /// ORG1f: the estimate of a tar distillery or an alizarin works.
    pub fn quote_dyestuff_works(
        &self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_dyestuff_works(&self.economy, kind, position, grams_per_day)?)
    }
    /// ORG1f: build a tar distillery or an alizarin works (the dye market
    /// starts with the first alizarin works).
    pub fn build_dyestuff_works(
        &mut self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
    ) -> Result<u64> {
        self.quote_dyestuff_works(number, kind, position, grams_per_day)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_dyestuff_works_in(
                region,
                kind,
                position,
                grams_per_day,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// ORG1f 「実験台へ送る」: `grams` of the region's alizarin paste leave
    /// its warehouse: the alizarin and water, mol.
    pub fn issue_alizarin_paste(&mut self, number: RegionNumber, grams: u64) -> Result<(f64, f64)> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.issue_alizarin_paste(grams)?)
        })
    }
    /// ACID2e: quote a powder magazine in region `number`.
    pub fn quote_magazine(
        &self,
        number: RegionNumber,
        position: Position,
        input: chemifacta_economy::regional::works::MagazineInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_magazine(&state.region, &self.economy, position, input)?)
    }
    /// ACID2e: build a powder magazine in region `number`.
    pub fn build_magazine(
        &mut self,
        number: RegionNumber,
        position: Position,
        input: chemifacta_economy::regional::works::MagazineInput,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_magazine_in(
                region,
                position,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// ACID2e: add a lightning conductor to a powder magazine.
    pub fn add_magazine_lightning(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_magazine_lightning(works, economy, ledger_region(number))?)
        })
    }
    /// ACID2e: build an earth mound around a powder magazine.
    pub fn add_magazine_mound(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_magazine_mound(works, economy, ledger_region(number))?)
        })
    }
    /// ACID2e: build a bund around a refinery.
    pub fn add_refinery_bund(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_refinery_bund(works, economy, ledger_region(number))?)
        })
    }
    /// ACID2e: add a lightning conductor to a refinery.
    pub fn add_refinery_lightning(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_refinery_lightning(works, economy, ledger_region(number))?)
        })
    }
    /// ACID2e: configure standing city-merchant explosive order (`kg_per_day == 0` stops it).
    pub fn set_explosive_order(
        &mut self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::ExplosiveKind,
        kg_per_day: f64,
    ) -> Result<()> {
        if !(0.0..=1e9).contains(&kg_per_day) {
            return Err(PlanetError::Regional(
                chemifacta_economy::regional::RegionalError::Works(
                    chemifacta_economy::regional::works::WorksRefusal::InvalidExplosiveOrder,
                ),
            ));
        }
        let grams = (kg_per_day * 1000.0).round() as u64;
        self.factory_allowed(number)?;
        self.with_region(number, |_, industry, _| {
            let price = industry.input_prices()?.explosive(kind);
            Ok(industry.set_explosive_order(kind, grams, price)?)
        })
    }
    /// ACID2e: repair a damaged works in region `number`.
    pub fn repair_works(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.repair_works(works, economy, ledger_region(number))?)
        })
    }
    /// ACID2e: repair a damaged factory in region `number`.
    pub fn repair_factory(&mut self, number: RegionNumber, factory: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.repair_factory(factory, economy, ledger_region(number))?)
        })
    }
    /// ACID2e: repair a damaged mine in region `number`.
    pub fn repair_mine(&mut self, number: RegionNumber, mine: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.repair_mine(mine, economy, ledger_region(number))?)
        })
    }
    /// PET1d: the estimate of a refinery.
    pub fn quote_refinery(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: &chemifacta_economy::regional::works::RefineryInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_refinery(&self.economy, position, grams_per_day, input)?)
    }
    /// PET1d: build a refinery (the lamp oil, wax and naphtha markets start
    /// with the first).
    pub fn build_refinery(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: &chemifacta_economy::regional::works::RefineryInput,
    ) -> Result<u64> {
        self.quote_refinery(number, position, grams_per_day, input)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_refinery_in(
                region,
                position,
                grams_per_day,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// PET1d: a refinery's settings.
    pub fn set_refinery(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: &chemifacta_economy::regional::works::RefineryInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_refinery(works, input)?)
        })
    }
    /// POLY1e: the estimate of a rubber works.
    pub fn quote_rubber_works(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        cure: chemifacta_core::rubber::works::Cure,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_rubber_works(&self.economy, position, grams_per_day, cure)?)
    }
    /// POLY1e: build a rubber works (the rubber goods and ebonite markets and
    /// the port's crude rubber start with the first).
    pub fn build_rubber_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        cure: chemifacta_core::rubber::works::Cure,
    ) -> Result<u64> {
        self.quote_rubber_works(number, position, grams_per_day, cure)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_rubber_works_in(
                region,
                position,
                grams_per_day,
                cure,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// POLY1e: a rubber works' cure (from the next day).
    pub fn set_rubber_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        cure: chemifacta_core::rubber::works::Cure,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_rubber_works(works, cure)?)
        })
    }
    /// POLY1e: the daily order of crude rubber, placed in the port region
    /// only.
    pub fn set_rubber_order(&mut self, number: RegionNumber, kg_per_day: f64) -> Result<()> {
        let port = self
            .economy
            .rubber_import()
            .ok_or(PlanetError::Missing("rubber import"))?
            .settings
            .port_region;
        if number != port {
            return Err(PlanetError::Invalid(
                "crude rubber is ordered in the port region".into(),
            ));
        }
        Ok(self.economy.set_rubber_order(kg_per_day)?)
    }
    /// POLY1c-2: the climate class of a region as the dairy supply reads it.
    pub fn milk_profile(
        &self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MilkRegionProfile> {
        Ok(chemifacta_economy::MilkRegionProfile {
            climate_zone: self.config.slot(number)?.climate_zone.code().to_owned(),
        })
    }
    /// POLY1c-2: start the dairy skim milk supply of every open region if it has
    /// not started (at the first casein plastic works).
    pub fn ensure_milk_supply(&mut self) -> Result<bool> {
        if self.economy.milk_supply_started() {
            return Ok(false);
        }
        let mut profiles = Vec::new();
        for &n in self.regions.keys() {
            profiles.push((n, self.milk_profile(n)?));
        }
        Ok(self.economy.ensure_milk_supply(profiles)?)
    }
    /// POLY1c-2: a region's daily standing order of skim milk, kg (0 stops).
    pub fn set_milk_order(&mut self, number: RegionNumber, kg_per_day: f64) -> Result<()> {
        self.ensure_milk_supply()?;
        Ok(self.economy.set_milk_order(number, kg_per_day)?)
    }
    /// FERM1-2: a region's standing daily order of a crop (穂実・甘根・丸芋),
    /// kg/day (0 stops). The region's climate class is the supply's tier.
    pub fn set_crop_order(
        &mut self,
        number: RegionNumber,
        crop: &str,
        kg_per_day: f64,
    ) -> Result<()> {
        let zone = self.config.slot(number)?.climate_zone.code().to_owned();
        Ok(self
            .economy
            .set_crop_order(number, crop, kg_per_day, &zone)?)
    }
    /// FERM3: a region's standing daily order of hide pieces, bones or meat,
    /// kg/day (0 stops).
    pub fn set_animal_order(
        &mut self,
        number: RegionNumber,
        supply: &str,
        kg_per_day: f64,
    ) -> Result<()> {
        self.config.slot(number)?;
        Ok(self.economy.set_animal_order(number, supply, kg_per_day)?)
    }
    /// FERM3: a region's animal supplies as the order panel reads them.
    pub fn animal_supply_view(
        &self,
        number: RegionNumber,
    ) -> Result<Option<chemifacta_economy::AnimalRegionView>> {
        self.config.slot(number)?;
        Ok(self.economy.animal_supply_view(number)?)
    }
    /// FERM1-2: a region's crop supply as the order panel reads it.
    pub fn crop_supply_view(
        &self,
        number: RegionNumber,
    ) -> Result<Option<chemifacta_economy::CropRegionView>> {
        let zone = self.config.slot(number)?.climate_zone.code().to_owned();
        Ok(self.economy.crop_supply_view(number, Some(&zone))?)
    }
    /// FERM1-2: the estimate of a fermentation works.
    pub fn quote_ferm_works(
        &self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
        state: chemifacta_economy::regional::works::FermState,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let region = self.region(number)?;
        Ok(region
            .industry
            .quote_ferm_works(&self.economy, kind, position, grams_per_day, state)?)
    }
    /// FERM1-2: build a fermentation works (the pre-treatment works, the
    /// distillery or the vinegar works). The ethanol, pressed yeast and acetic
    /// acid markets start with the first of their works.
    pub fn build_ferm_works(
        &mut self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
        state: chemifacta_economy::regional::works::FermState,
    ) -> Result<u64> {
        self.quote_ferm_works(number, kind, position, grams_per_day, state)?;
        let id = self.with_region(number, |region, industry, economy| {
            Ok(industry.build_ferm_works_in(
                region,
                kind,
                position,
                grams_per_day,
                state,
                economy,
                ledger_region(number),
            )?)
        })?;
        // PH1g: coal mines built before the works issue their lots too.
        self.auto_issue_mines(number, None)?;
        Ok(id)
    }
    /// FERM1-2: a fermentation works' method and strains (from the next day).
    pub fn set_ferm_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        setting: chemifacta_economy::regional::works::FermState,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_ferm_works(works, setting)?)
        })
    }
    /// FERM1-2: a distillery's bund / lightning conductor (ACID2e's prices).
    pub fn add_distillery_bund(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_distillery_bund(works, economy, ledger_region(number))?)
        })
    }
    pub fn add_distillery_lightning(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_distillery_lightning(works, economy, ledger_region(number))?)
        })
    }
    /// ENV2S: fit ventilation or sealing to a chlorosilane or fluoride works (silver paid).
    pub fn add_leak_safeguard(
        &mut self,
        number: RegionNumber,
        works: u64,
        safeguard: chemifacta_economy::regional::works::LeakSafeguard,
    ) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_leak_safeguard(works, safeguard, economy, ledger_region(number))?)
        })
    }
    /// POLY1c-2: the estimate of a resin works.
    pub fn quote_resin_works(
        &self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
        state: chemifacta_economy::regional::works::ResinState,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let region = self.region(number)?;
        Ok(region.industry.quote_resin_works(
            &self.economy,
            kind,
            position,
            grams_per_day,
            state,
        )?)
    }
    /// POLY1c-2: build a resin works (no research opens or closes any of the six,
    /// the synthetic phenol works included). The phenolic resin and casein plastic
    /// markets start with the first of their works, and the dairy supply with
    /// the first casein plastic works.
    pub fn build_resin_works(
        &mut self,
        number: RegionNumber,
        kind: chemifacta_economy::regional::works::WorksKind,
        position: Position,
        grams_per_day: u64,
        state: chemifacta_economy::regional::works::ResinState,
    ) -> Result<u64> {
        self.quote_resin_works(number, kind, position, grams_per_day, state)?;
        if kind == chemifacta_economy::regional::works::WorksKind::CaseinPlasticWorks {
            self.ensure_milk_supply()?;
        }
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_resin_works_in(
                region,
                kind,
                position,
                grams_per_day,
                state,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// POLY1c-2: a phenolic resin works' method and filling (from the next day).
    pub fn set_phenolic_resin_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        setting: chemifacta_economy::regional::works::PhenolicSetting,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_phenolic_resin_works(works, setting)?)
        })
    }
    /// POLY1d-2: estimate & build & configure pulp mill, CS2 works (with ACID2e safeguards),
    /// viscose works, and cuprammonium works (equipment-only recovery, no research unlock).
    pub fn quote_pulp_mill(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        setting: chemifacta_economy::regional::works::PulpMillState,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let region = self.region(number)?;
        Ok(region
            .industry
            .quote_pulp_mill(&self.economy, position, grams_per_day, setting)?)
    }
    pub fn build_pulp_mill(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        setting: chemifacta_economy::regional::works::PulpMillState,
    ) -> Result<u64> {
        self.quote_pulp_mill(number, position, grams_per_day, setting)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_pulp_mill_in(
                region,
                position,
                grams_per_day,
                setting,
                economy,
                ledger_region(number),
            )?)
        })
    }
    pub fn set_pulp_mill(
        &mut self,
        number: RegionNumber,
        works: u64,
        setting: chemifacta_economy::regional::works::PulpMillState,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_pulp_mill(works, setting)?)
        })
    }
    pub fn quote_cs2_works(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::Cs2WorksInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let region = self.region(number)?;
        Ok(region
            .industry
            .quote_cs2_works(&self.economy, position, grams_per_day, input)?)
    }
    pub fn build_cs2_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::Cs2WorksInput,
    ) -> Result<u64> {
        self.quote_cs2_works(number, position, grams_per_day, input)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_cs2_works_in(
                region,
                position,
                grams_per_day,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    pub fn add_cs2_water_seal(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_cs2_water_seal(works, economy, ledger_region(number))?)
        })
    }
    pub fn add_cs2_ventilation(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_cs2_ventilation(works, economy, ledger_region(number))?)
        })
    }
    pub fn add_cs2_lightning(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_cs2_lightning(works, economy, ledger_region(number))?)
        })
    }
    pub fn quote_viscose_works(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        setting: chemifacta_economy::regional::works::ViscoseState,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let region = self.region(number)?;
        Ok(region
            .industry
            .quote_viscose_works(&self.economy, position, grams_per_day, setting)?)
    }
    pub fn build_viscose_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        setting: chemifacta_economy::regional::works::ViscoseState,
    ) -> Result<u64> {
        self.quote_viscose_works(number, position, grams_per_day, setting)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_viscose_works_in(
                region,
                position,
                grams_per_day,
                setting,
                economy,
                ledger_region(number),
            )?)
        })
    }
    pub fn set_viscose_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        setting: chemifacta_economy::regional::works::ViscoseState,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_viscose_works(works, setting)?)
        })
    }
    pub fn quote_cuprammonium_works(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        setting: chemifacta_economy::regional::works::CuprammoniumState,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let region = self.region(number)?;
        Ok(region.industry.quote_cuprammonium_works(
            &self.economy,
            position,
            grams_per_day,
            setting,
        )?)
    }
    pub fn build_cuprammonium_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        setting: chemifacta_economy::regional::works::CuprammoniumState,
    ) -> Result<u64> {
        self.quote_cuprammonium_works(number, position, grams_per_day, setting)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_cuprammonium_works_in(
                region,
                position,
                grams_per_day,
                setting,
                economy,
                ledger_region(number),
            )?)
        })
    }
    pub fn set_cuprammonium_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        wash_temp_c: u32,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_cuprammonium_works(works, wash_temp_c)?)
        })
    }
    pub fn add_cuprammonium_recovery_vats(
        &mut self,
        number: RegionNumber,
        works: u64,
    ) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_cuprammonium_recovery_vats(works, economy, ledger_region(number))?)
        })
    }
    /// PET1d: the estimate of a shale retort works.
    pub fn quote_shale_retort(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::ShaleRetortInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_shale_retort(&self.economy, position, grams_per_day, input)?)
    }
    /// PET1d: build a shale retort works.
    pub fn build_shale_retort(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::ShaleRetortInput,
    ) -> Result<u64> {
        self.quote_shale_retort(number, position, grams_per_day, input)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_shale_retort_in(
                region,
                position,
                grams_per_day,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// PET1d: a shale retort works' rock.
    pub fn set_shale_retort(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: chemifacta_economy::regional::works::ShaleRetortInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_shale_retort(works, input)?)
        })
    }
    /// HP1e-2: the estimate of a nitric acid works.
    pub fn quote_nitric_works(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::NitricWorksInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_nitric_works(&self.economy, position, grams_per_day, input)?)
    }
    /// HP1e-2: build a nitric acid works (the nitric acid market starts with
    /// the first).
    pub fn build_nitric_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::NitricWorksInput,
    ) -> Result<u64> {
        self.quote_nitric_works(number, position, grams_per_day, input)?;
        self.ensure_chemical_markets()?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_nitric_works_in(
                region,
                position,
                grams_per_day,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// HP1e-2: the towers, their water and the soda tower of a nitric acid
    /// works.
    pub fn set_nitric_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: chemifacta_economy::regional::works::NitricWorksInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_nitric_works(works, input)?)
        })
    }
    /// HP1e-2 「網を入れ替える（%s 銀）」: the price.
    pub fn nitric_gauze_silver(&self, number: RegionNumber, works: u64) -> Result<u64> {
        Ok(self.region(number)?.industry.nitric_gauze_silver(works)?)
    }
    /// HP1e-2 「網を入れ替える」: the silver paid.
    pub fn replace_nitric_gauze(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.replace_nitric_gauze(works, economy, ledger_region(number))?)
        })
    }
    /// HP1e-2: the city merchants' price of soda nitre, silver per kg (the
    /// price a standing order is set at).
    pub fn nitre_price(&self, number: RegionNumber) -> Result<f64> {
        Ok(self.merchant_prices(number)?.nitre_per_kg)
    }
    /// HP1e-2 「硝石（都市の商人から買う）」: the standing order, kg a day
    /// (0 stops it), at today's price.
    pub fn set_nitre_order(&mut self, number: RegionNumber, kg_per_day: f64) -> Result<()> {
        if !(0.0..=1e9).contains(&kg_per_day) {
            return Err(PlanetError::Regional(
                chemifacta_economy::regional::RegionalError::Works(
                    chemifacta_economy::regional::works::WorksRefusal::InvalidNitreOrder,
                ),
            ));
        }
        let grams = (kg_per_day * 1000.0).round() as u64;
        let price = self.nitre_price(number)?;
        self.factory_allowed(number)?;
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_nitre_order(grams, price)?)
        })
    }
    /// HP1e-2: the freight of the warehouse's nitric acid to the city.
    pub fn nitric_sale_freight(&self, number: RegionNumber) -> Result<u64> {
        let state = self.region(number)?;
        Ok(state.industry.item_sale_freight(
            &state.region,
            chemifacta_economy::regional::works::NITRIC_ACID,
        )?)
    }
    /// HP1e-2: the pure HNO3 of the warehouse's nitric acid, µg (all of it
    /// is sold at once).
    fn nitric_goods(industry: &RegionalIndustry) -> Result<u64> {
        let ug = (industry.nitric_acid_hno3_kg()? * 1e9).floor();
        if ug < 1.0 {
            return Err(PlanetError::Regional(
                chemifacta_economy::regional::RegionalError::Works(
                    chemifacta_economy::regional::works::WorksRefusal::NoNitricAcid,
                ),
            ));
        }
        Ok(ug as u64)
    }
    /// HP1e-2 「市場で売る」: the quote of the region's nitric acid.
    pub fn quote_nitric_sale(
        &self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketQuote> {
        let ug = Self::nitric_goods(&self.region(number)?.industry)?;
        Ok(self.economy.nitric_acid_quote_in(number, ug)?)
    }
    /// HP1e-2: sell it at the city (paid on arrival); the freight comes out
    /// of the receipt.
    pub fn sell_nitric_acid(
        &mut self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let freight = industry
                .item_sale_freight(region, chemifacta_economy::regional::works::NITRIC_ACID)?;
            let ug = Self::nitric_goods(industry)?;
            let sale = economy.sell_nitric_acid_in(number, ug, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_nitric_acid_for_sale()?;
            Ok(sale)
        })
    }
    /// HP1e-2 「窒素の酸化物」: a lead chamber's nitre pot or ammonia.
    pub fn set_lead_chamber_ammonia(
        &mut self,
        number: RegionNumber,
        factory: u64,
        ammonia: bool,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_lead_chamber_ammonia(factory, ammonia)?)
        })
    }
    /// FAT1e: what the glycerin recovery of a soap works would cost.
    pub fn quote_glycerin_recovery(&self, number: RegionNumber, works: u64) -> Result<u64> {
        Ok(self
            .region(number)?
            .industry
            .glycerin_recovery_quote(works)?)
    }
    /// FAT1e 「グリセリンの回収を付ける」: the silver paid.
    pub fn add_glycerin_recovery(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        // The glycerin market follows the soap market's cities.
        self.region(number)?
            .industry
            .glycerin_recovery_quote(works)?;
        self.ensure_soap_markets()?;
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_glycerin_recovery(works, economy, ledger_region(number))?)
        })
    }
    /// ELEC2d 「陽極を取り替える」: the silver paid.
    pub fn replace_anodes(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.replace_anodes(works, economy, ledger_region(number))?)
        })
    }
    /// ACID2d-1: quote building a superphosphate works in region `number`.
    pub fn quote_superphosphate_works(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: SuperphosphateInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state.industry.quote_superphosphate_works(
            &state.region,
            &self.economy,
            position,
            grams_per_day,
            input,
        )?)
    }
    /// ACID2d-1: build a superphosphate works in region `number`.
    pub fn build_superphosphate_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: SuperphosphateInput,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_superphosphate_works_in(
                region,
                position,
                grams_per_day,
                input,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// ACID2d-1: change a superphosphate works' feed or curing days.
    pub fn set_superphosphate_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: SuperphosphateInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_superphosphate_works(works, input)?)
        })
    }
    /// ACID2d-2: quote building an ammonium sulfate works in region `number`.
    pub fn quote_ammonium_sulfate_works(
        &self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::AmmoniumSulfateInput,
    ) -> Result<WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state.industry.quote_ammonium_sulfate_works(
            &state.region,
            &self.economy,
            position,
            grams_per_day,
            input,
        )?)
    }
    /// ACID2d-2: build an ammonium sulfate works in region `number`, ensuring fertilizer markets exist.
    pub fn build_ammonium_sulfate_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        grams_per_day: u64,
        input: chemifacta_economy::regional::works::AmmoniumSulfateInput,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        let id = self.with_region(number, |region, industry, economy| {
            Ok(industry.build_ammonium_sulfate_works_in(
                region,
                position,
                grams_per_day,
                input,
                economy,
                ledger_region(number),
            )?)
        })?;
        self.ensure_fertilizer_markets()?;
        Ok(id)
    }
    /// ACID2d-2: change an ammonium sulfate works' boiler fuel.
    pub fn set_ammonium_sulfate_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: chemifacta_economy::regional::works::AmmoniumSulfateInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_ammonium_sulfate_works(works, input)?)
        })
    }
    /// MET3S: change a lead blast furnace's iron flux and flux ratios.
    pub fn set_lead_blast_flux(
        &mut self,
        number: RegionNumber,
        works: u64,
        iron_flux: chemifacta_economy::regional::works::IronFlux,
        ratios: chemifacta_economy::regional::works::FluxRatios,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_lead_blast_flux(works, iron_flux, ratios)?)
        })
    }
    /// MET2S-2: change which gases of a dry copper smelter go to the acid works on its cell.
    pub fn set_copper_smelter_gas_route(
        &mut self,
        number: RegionNumber,
        works: u64,
        route: chemifacta_economy::regional::works::GasRoute,
    ) -> Result<()> {
        self.with_region(number, |region, industry, _| {
            Ok(industry.set_copper_smelter_gas_route(region, works, route)?)
        })
    }
    /// MET2S-2: whether an electrolytic refinery buys blister copper when the anode copper
    /// runs short.
    pub fn set_electrolytic_blister_purchase(
        &mut self,
        number: RegionNumber,
        works: u64,
        buy: bool,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_electrolytic_blister_purchase(works, buy)?)
        })
    }
    /// MET2S-2: what selling `kg` of the warehouse's cement copper (`cement_copper`), blister
    /// copper (`blister_copper`) or anode slime (`anode_slime`) to the outside buyer would
    /// bring today (read only): the kilograms held, the room left in today's cap, the
    /// kilograms that would sell, the price and the freight.
    pub fn quote_copper_trade(
        &self,
        number: RegionNumber,
        item: &str,
        kg: f64,
    ) -> Result<CopperTradeQuote> {
        use chemifacta_economy::regional::works::{ANODE_SLIME, BLISTER_COPPER, CEMENT_COPPER};
        let state = self.region(number)?;
        let industry = state.industry();
        let economy = self.economy();
        let freight_all = industry.item_sale_freight(state.region(), item)?;
        let (held, room, quote, refusal) = match item {
            CEMENT_COPPER => {
                let held = industry.works_item_kg(item)?;
                let room = economy.cement_copper_room_kg()?;
                let sell = kg.min(held).min(room);
                let fraction = industry.cement_copper_fraction()?;
                (
                    held,
                    room,
                    if sell > 0.0 {
                        Some((sell, economy.cement_copper_quote_in(sell, fraction)?))
                    } else {
                        None
                    },
                    WorksRefusal::NoCementCopper,
                )
            }
            BLISTER_COPPER => {
                let (held, copper, silver, gold) = industry.blister_held()?;
                let room = economy.blister_copper_room_kg()?;
                let sell = kg.min(held).min(room);
                let share = if held > 0.0 { sell / held } else { 0.0 };
                (
                    held,
                    room,
                    if sell > 0.0 {
                        Some((
                            sell,
                            economy.blister_copper_quote_in(
                                sell,
                                copper * share,
                                silver * share,
                                gold * share,
                            )?,
                        ))
                    } else {
                        None
                    },
                    WorksRefusal::NoBlisterCopper,
                )
            }
            ANODE_SLIME => {
                let (held, silver, gold) = industry.anode_slime_held()?;
                let room = economy.anode_slime_room_kg()?;
                let sell = kg.min(held).min(room);
                let share = if held > 0.0 { sell / held } else { 0.0 };
                (
                    held,
                    room,
                    if sell > 0.0 {
                        Some((
                            sell,
                            economy.anode_slime_quote_in(sell, silver * share, gold * share)?,
                        ))
                    } else {
                        None
                    },
                    WorksRefusal::NoAnodeSlime,
                )
            }
            _ => return Err(works_refusal(WorksRefusal::NoCementCopper)),
        };
        if held <= 0.0 {
            return Err(works_refusal(refusal));
        }
        let (sell_kg, amount) = quote.map_or((0.0, 0), |(s, q)| (s, q.amount));
        let freight = if held > 0.0 {
            (freight_all as f64 * sell_kg / held).round() as u64
        } else {
            0
        };
        Ok(CopperTradeQuote {
            held_kg: held,
            room_kg: room,
            sell_kg,
            amount,
            freight,
        })
    }
    /// MET2b-3.1: change a dry copper smelter's iron flux and roast air ratio.
    pub fn set_copper_smelter_flux(
        &mut self,
        number: RegionNumber,
        works: u64,
        iron_flux: chemifacta_economy::regional::works::IronFlux,
        roast_air: chemifacta_economy::regional::works::RoastAir,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_copper_smelter_flux(works, iron_flux, roast_air)?)
        })
    }
    /// ACID2d-1: read region `number`'s fertilizer market state, soil deficiency weights and
    /// arable area, and standing feedstock purchase pools.
    pub fn fertilizer_market_view(
        &self,
        number: RegionNumber,
    ) -> Result<Option<FertilizerMarketView>> {
        Ok(self.economy.fertilizer_view(number)?)
    }
    /// ACID2d-1: set standing daily purchase rate (kg/day) of phosphate rock (R2 port) or urban bone ash.
    pub fn set_fertilizer_feed_order(
        &mut self,
        number: RegionNumber,
        feedstock: FertilizerFeedstock,
        kg_per_day: f64,
    ) -> Result<()> {
        self.economy
            .set_fertilizer_feed_order(number, feedstock, kg_per_day)?;
        Ok(())
    }
    /// ACID2d-1 / ACID2d-2: quote selling region `number`'s warehouse fertilizer (`superphosphate` or `ammonium_sulfate`) at its city market.
    pub fn quote_fertilizer_for(
        &self,
        number: RegionNumber,
        item: &str,
    ) -> Result<FertilizerQuote> {
        let state = self.region(number)?;
        let lot = state.industry.fertilizer_lot(item)?;
        Ok(self.economy.fertilizer_quote_lot_in(number, lot)?)
    }
    /// ACID2d-1 / ACID2d-2: freight of hauling region `number`'s warehouse fertilizer (`superphosphate` or `ammonium_sulfate`) to its city.
    pub fn fertilizer_sale_freight_for(&self, number: RegionNumber, item: &str) -> Result<u64> {
        let state = self.region(number)?;
        Ok(state
            .industry
            .fertilizer_sale_freight(&state.region, item)?)
    }
    /// ACID2d-1 / ACID2d-2: sell region `number`'s warehouse fertilizer (`superphosphate` or `ammonium_sulfate`) on its city market.
    pub fn sell_fertilizer_for(
        &mut self,
        number: RegionNumber,
        item: &str,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let lot = industry.fertilizer_lot(item)?.clone();
            let freight = industry.fertilizer_sale_freight(region, item)?;
            let sale = economy.sell_fertilizer_lot_in(number, &lot, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_fertilizer_for_sale(item)?;
            Ok(sale)
        })
    }
    /// MET2a-2: sell region `number`'s warehouse cement copper to the outside
    /// refiner, up to the refiner's daily cap, paid for the copper the lot holds;
    /// the freight is charged on the share sold of the warehouse's cement copper.
    pub fn sell_cement_copper(
        &mut self,
        number: RegionNumber,
        kg: f64,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let item = chemifacta_economy::regional::works::CEMENT_COPPER;
            let held = industry.works_item_kg(item)?;
            if held <= 0.0 {
                return Err(works_refusal(WorksRefusal::NoCementCopper));
            }
            let sell = kg.min(held).min(economy.cement_copper_room_kg()?);
            // The refiner pays for the copper the warehouse's cake holds.
            let fraction = industry.cement_copper_fraction()?;
            let freight_all = industry.cement_copper_sale_freight(region)?;
            let freight = if held > 0.0 {
                (freight_all as f64 * sell / held).round() as u64
            } else {
                0
            };
            let sale = economy.sell_cement_copper_in(sell, fraction, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_cement_copper_for_sale(sell)?;
            Ok(sale)
        })
    }
    /// ELEC3d: sell region `number`'s warehouse anode slime to the merchant, up to the merchant's
    /// daily cap, paid for the silver and the gold the lot holds; the freight is charged on the
    /// share sold.
    pub fn sell_anode_slime(
        &mut self,
        number: RegionNumber,
        kg: f64,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let item = chemifacta_economy::regional::works::ANODE_SLIME;
            let (held, silver, gold) = industry.anode_slime_held()?;
            if held <= 0.0 {
                return Err(works_refusal(WorksRefusal::NoAnodeSlime));
            }
            let sell = kg.min(held).min(economy.anode_slime_room_kg()?);
            let share = sell / held;
            let freight_all = industry.item_sale_freight(region, item)?;
            let freight = (freight_all as f64 * share).round() as u64;
            let sale = economy.sell_anode_slime_in(sell, silver * share, gold * share, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_anode_slime_for_sale(sell)?;
            Ok(sale)
        })
    }
    /// MET2b-3: sell region `number`'s warehouse blister copper to the merchant, up to the
    /// merchant's daily cap, paid for the copper, the silver and the gold the lot holds at the
    /// blister buying terms; the freight is charged on the share sold.
    pub fn sell_blister_copper(
        &mut self,
        number: RegionNumber,
        kg: f64,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let item = chemifacta_economy::regional::works::BLISTER_COPPER;
            let (held, copper, silver, gold) = industry.blister_held()?;
            if held <= 0.0 {
                return Err(works_refusal(WorksRefusal::NoBlisterCopper));
            }
            let sell = kg.min(held).min(economy.blister_copper_room_kg()?);
            let share = sell / held;
            let freight_all = industry.item_sale_freight(region, item)?;
            let freight = (freight_all as f64 * share).round() as u64;
            let sale = economy.sell_blister_copper_in(
                sell,
                copper * share,
                silver * share,
                gold * share,
                0,
            )?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_blister_for_sale(sell)?;
            Ok(sale)
        })
    }
    /// ACID2d-1: quote selling region `number`'s warehouse superphosphate at its city market.
    pub fn quote_fertilizer(&self, number: RegionNumber) -> Result<FertilizerQuote> {
        self.quote_fertilizer_for(number, chemifacta_economy::regional::works::SUPERPHOSPHATE)
    }
    /// ACID2d-1: freight of hauling region `number`'s warehouse superphosphate to its city.
    pub fn fertilizer_sale_freight(&self, number: RegionNumber) -> Result<u64> {
        self.fertilizer_sale_freight_for(
            number,
            chemifacta_economy::regional::works::SUPERPHOSPHATE,
        )
    }
    /// ACID2d-1: sell region `number`'s warehouse superphosphate on its city market.
    pub fn sell_fertilizer(
        &mut self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.sell_fertilizer_for(number, chemifacta_economy::regional::works::SUPERPHOSPHATE)
    }
    /// CER1d 「蓄熱式の窯にする」 on a built glassworks: returns the silver
    /// paid.
    pub fn make_regenerative(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.make_regenerative(works, economy, ledger_region(number))?)
        })
    }
    /// FAT1d: quote building a soap works in region `number`.
    pub fn quote_soap_works(
        &self,
        number: RegionNumber,
        position: Position,
        soap: chemifacta_economy::regional::works::SoapInput,
    ) -> Result<chemifacta_economy::regional::works::WorksQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry
            .quote_soap_works(&state.region, &self.economy, position, soap)?)
    }
    /// FAT1d: build a soap works in region `number`, opening the soap market on
    /// first build.
    pub fn build_soap_works(
        &mut self,
        number: RegionNumber,
        position: Position,
        soap: chemifacta_economy::regional::works::SoapInput,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        let id = self.with_region(number, |region, industry, economy| {
            Ok(industry.build_soap_works_for_planet_in(
                region,
                position,
                soap,
                economy,
                ledger_region(number),
            )?)
        })?;
        self.ensure_soap_markets()?;
        Ok(id)
    }
    /// FAT1d: update a built soap works' next batch size, tallow blend, and fuel.
    pub fn set_soapworks(
        &mut self,
        number: RegionNumber,
        works: u64,
        soap: chemifacta_economy::regional::works::SoapInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_soapworks(works, soap)?)
        })
    }
    /// FAT1d 「泥とかすを処分する」 silver cost in region `number`.
    pub fn mud_scum_disposal_silver(&self, number: RegionNumber) -> Result<u64> {
        Ok(self.region(number)?.industry.mud_scum_disposal_silver()?)
    }
    /// FAT1d 「泥とかすを処分する」 in region `number`: returns silver paid.
    pub fn dispose_works_mud_scum(&mut self, number: RegionNumber) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.dispose_works_mud_scum(region, economy, ledger_region(number))?)
        })
    }
    /// FAT1d: city river intake water hardness (`mg/L` as `CaCO3`). Generated for
    /// unestablished slots with the exact same `Environment::from_region` function
    /// (FIX14: with the town intake rule, as the region would be established).
    pub fn city_water_hardness_mg_l(&self, number: RegionNumber) -> Result<f64> {
        if let Some(state) = self.regions.get(&number) {
            return Ok(crate::soap_site::region_city_intake_hardness(
                &state.region,
                state.industry.environment(),
            )?
            .1);
        }
        let region = self.config.generate_region(self.seed, number)?;
        let env = match &self.config.town_water {
            Some(rule) => chemifacta_environment::Environment::from_region_with(
                region.truth(),
                chemifacta_environment::AirModel::bundled()?,
                self.config.hard_water.as_ref(),
            )?
            .with_town_water(region.truth(), rule)?,
            None => chemifacta_environment::Environment::from_region(region.truth())?,
        };
        Ok(crate::soap_site::region_city_intake_hardness(&region, &env)?.1)
    }
    /// FAT1d: whether region `number`'s city water intake target has been
    /// analyzed (`CaCl2` and `MgCl2`) in `region.knowledge()`.
    pub fn city_water_analyzed(&self, number: RegionNumber) -> Result<bool> {
        let Some(state) = self.regions.get(&number) else {
            return Ok(false);
        };
        let env = state.industry.environment();
        let (intake_node, _) = crate::soap_site::region_city_intake_hardness(&state.region, env)?;
        let analyzed = crate::soap_site::analyzed_water_targets(&state.region);
        Ok(
            crate::soap_site::water_targets_at(&state.region, env, intake_node)?
                .is_some_and(|ts| ts.iter().any(|t| analyzed.contains(t))),
        )
    }
    /// FAT1d: analyzed city river water hardness (`None` until analyzed).
    pub fn analyzed_city_water_hardness_mg_l(&self, number: RegionNumber) -> Result<Option<f64>> {
        if self.city_water_analyzed(number)? {
            Ok(Some(self.city_water_hardness_mg_l(number)?))
        } else {
            Ok(None)
        }
    }
    /// FAT1d: start the wash-based soap market if not started yet.
    pub fn ensure_soap_markets(&mut self) -> Result<bool> {
        if self.economy.soap_market_started() {
            return Ok(false);
        }
        let mut hardness = BTreeMap::new();
        for &n in self.regions.keys() {
            hardness.insert(n, self.city_water_hardness_mg_l(n)?);
        }
        Ok(self.economy.ensure_soap_market(hardness)?)
    }
    /// FAT1d: read-only soap & feedstock view of region `number`'s city.
    pub fn soap_market_view(
        &self,
        number: RegionNumber,
    ) -> Result<Option<chemifacta_economy::SoapMarketView>> {
        let hardness = self.city_water_hardness_mg_l(number)?;
        Ok(self.economy.soap_market_view(number, hardness)?)
    }
    /// FAT1d: set daily buying rate (`kg/day`, 0 stops) of tallow or coconut oil
    /// in region `number`.
    pub fn set_soap_feed_order(
        &mut self,
        number: RegionNumber,
        feedstock: chemifacta_economy::Feedstock,
        kg_per_day: f64,
    ) -> Result<()> {
        self.ensure_soap_markets()?;
        Ok(self
            .economy
            .set_soap_feed_order(number, feedstock, kg_per_day)?)
    }
    /// FAT1d: quote selling region `number`'s soap at its city market.
    pub fn quote_soap_sale(&self, number: RegionNumber) -> Result<chemifacta_economy::SoapQuote> {
        let state = self.region(number)?;
        let (kg, active, mean_mm, free_alkali) = state.industry.soap_sale_properties()?;
        Ok(self
            .economy
            .soap_quote_in(number, kg, active, mean_mm, free_alkali)?)
    }
    /// FAT1d: freight of region `number`'s soap from its places to its city.
    pub fn soap_sale_freight(&self, number: RegionNumber) -> Result<u64> {
        let state = self.region(number)?;
        Ok(state
            .industry
            .item_sale_freight(&state.region, chemifacta_economy::regional::works::SOAP)?)
    }
    /// FAT1d: sell region `number`'s warehouse soap at its city market, booking
    /// regional haul freight after the receipt.
    pub fn sell_soap(
        &mut self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let item = chemifacta_economy::regional::works::SOAP;
            let kg = industry.works_item_kg(item)?;
            let freight = industry.item_sale_freight(region, item)?;
            let (_, active, mean_mm, free_alkali) = industry.soap_sale_properties()?;
            let sale = economy.sell_soap_in(number, kg, active, mean_mm, free_alkali, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_soap_for_sale()?;
            Ok(sale)
        })
    }
    /// CER1d 「市場で売る」 the region's glass or quicklime (all of it) at its
    /// city: the quote, read only.
    pub fn quote_ware(
        &self,
        number: RegionNumber,
        ware: chemifacta_economy::Ware,
    ) -> Result<chemifacta_economy::MarketQuote> {
        let state = self.region(number)?;
        let item = ware_item(ware);
        let (kg, grades) = ware_goods(&state.industry, ware, item)?;
        Ok(self.economy.ware_quote_in(ware, number, kg, &grades)?)
    }
    /// ELEC2d: the quote of the region's caustic soda or cell liquor at its
    /// city, by its pure NaOH.
    pub fn quote_caustic(
        &self,
        number: RegionNumber,
        item: &str,
    ) -> Result<chemifacta_economy::MarketQuote> {
        let state = self.region(number)?;
        let (kg, grades) = ware_goods(&state.industry, chemifacta_economy::Ware::Caustic, item)?;
        Ok(self
            .economy
            .ware_quote_in(chemifacta_economy::Ware::Caustic, number, kg, &grades)?)
    }
    /// ELEC2d: the freight of the region's caustic item to its city (by the
    /// lot's mass).
    pub fn caustic_sale_freight(&self, number: RegionNumber, item: &str) -> Result<u64> {
        let state = self.region(number)?;
        Ok(state.industry.item_sale_freight(&state.region, item)?)
    }
    /// ELEC2d: sell the region's caustic soda or cell liquor.
    pub fn sell_caustic(
        &mut self,
        number: RegionNumber,
        item: &str,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.sell_ware_item(number, chemifacta_economy::Ware::Caustic, item)
    }
    /// CER1d: the freight of the region's glass or quicklime to its city.
    pub fn ware_sale_freight(
        &self,
        number: RegionNumber,
        ware: chemifacta_economy::Ware,
    ) -> Result<u64> {
        let state = self.region(number)?;
        Ok(state
            .industry
            .item_sale_freight(&state.region, ware_item(ware))?)
    }
    /// CER1d: sell the region's glass or quicklime at its city (paid on
    /// arrival); the freight from its places is booked after the receipt,
    /// out of it (「都市までの運賃 %s 銀（代金から引きます）」, as pig iron).
    pub fn sell_ware(
        &mut self,
        number: RegionNumber,
        ware: chemifacta_economy::Ware,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.sell_ware_item(number, ware, ware_item(ware))
    }

    fn sell_ware_item(
        &mut self,
        number: RegionNumber,
        ware: chemifacta_economy::Ware,
        item: &str,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let freight = industry.item_sale_freight(region, item)?;
            let (kg, grades) = ware_goods(industry, ware, item)?;
            // FERM3: a starch works older than the starch market sells too.
            if ware == chemifacta_economy::Ware::Starch {
                economy.ensure_ware_market(ware)?;
            }
            let sale = economy.sell_ware_in(ware, number, kg, &grades, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            use chemifacta_economy::regional::works::WorksRefusal;
            match ware {
                chemifacta_economy::Ware::Glass => {
                    industry.take_glass_for_sale()?;
                }
                chemifacta_economy::Ware::Lime => {
                    industry.take_quicklime_for_sale()?;
                }
                chemifacta_economy::Ware::BleachingPowder => {
                    industry.take_item_for_sale(item, WorksRefusal::NoBleachingPowder)?;
                }
                chemifacta_economy::Ware::Caustic => {
                    industry.take_item_for_sale(item, WorksRefusal::NoCaustic)?;
                }
                chemifacta_economy::Ware::Glycerin => {
                    industry.take_item_for_sale(item, WorksRefusal::NoGlycerin)?;
                }
                chemifacta_economy::Ware::LampOil => {
                    industry.take_item_for_sale(item, WorksRefusal::NoLampOil)?;
                }
                chemifacta_economy::Ware::ParaffinWax => {
                    industry.take_item_for_sale(item, WorksRefusal::NoParaffinWax)?;
                }
                chemifacta_economy::Ware::Naphtha => {
                    industry.take_item_for_sale(item, WorksRefusal::NoNaphtha)?;
                }
                chemifacta_economy::Ware::Dye => {
                    industry.take_item_for_sale(item, WorksRefusal::NoAlizarinPaste)?;
                }
                chemifacta_economy::Ware::RubberGoods => {
                    industry.take_item_for_sale(item, WorksRefusal::NoRubberGoods)?;
                }
                chemifacta_economy::Ware::Ebonite => {
                    industry.take_item_for_sale(item, WorksRefusal::NoEbonite)?;
                }
                chemifacta_economy::Ware::PhenolicResin => {
                    industry.take_item_for_sale(item, WorksRefusal::NoPhenolicResin)?;
                }
                chemifacta_economy::Ware::CaseinPlastic => {
                    industry.take_item_for_sale(item, WorksRefusal::NoCaseinPlastic)?;
                }
                chemifacta_economy::Ware::Ethanol => {
                    industry.take_item_for_sale(item, WorksRefusal::NoEthanol)?;
                }
                chemifacta_economy::Ware::AceticAcid => {
                    industry.take_item_for_sale(item, WorksRefusal::NoAceticAcid)?;
                }
                chemifacta_economy::Ware::PressedYeast => {
                    industry.take_item_for_sale(item, WorksRefusal::NoPressedYeast)?;
                }
                chemifacta_economy::Ware::SalicylicAcid => {
                    industry.take_item_for_sale(item, WorksRefusal::NoSalicylicAcidStock)?;
                }
                chemifacta_economy::Ware::Aspirin => {
                    industry.take_item_for_sale(item, WorksRefusal::NoAspirin)?;
                }
                chemifacta_economy::Ware::Acetanilide => {
                    industry.take_item_for_sale(item, WorksRefusal::NoAcetanilide)?;
                }
                chemifacta_economy::Ware::Ether => {
                    industry.take_item_for_sale(item, WorksRefusal::NoEther)?;
                }
                chemifacta_economy::Ware::Chloroform => {
                    industry.take_item_for_sale(item, WorksRefusal::NoChloroform)?;
                }
                chemifacta_economy::Ware::GranulatedSugar => {
                    industry.take_item_for_sale(item, WorksRefusal::NoGranulatedSugar)?;
                }
                chemifacta_economy::Ware::AnimalGlue => {
                    industry.take_item_for_sale(item, WorksRefusal::NoAnimalGlue)?;
                }
                chemifacta_economy::Ware::EdibleGelatin => {
                    industry.take_item_for_sale(item, WorksRefusal::NoEdibleGelatin)?;
                }
                chemifacta_economy::Ware::Starch => {
                    industry.take_item_for_sale(item, WorksRefusal::NoStarchStock)?;
                }
                chemifacta_economy::Ware::PreservedFood => {
                    industry.take_item_for_sale(item, WorksRefusal::NoPreservedFood)?;
                }
                // MET4: smelted zinc by weight.
                chemifacta_economy::Ware::Zinc => {
                    industry.take_item_for_sale(item, WorksRefusal::NoZinc)?;
                }
                // MET5: tin, gunmetal, tinplate, mercury and vermilion by weight.
                chemifacta_economy::Ware::Tin => {
                    industry.take_item_for_sale(item, WorksRefusal::NoTin)?;
                }
                chemifacta_economy::Ware::Bronze => {
                    industry.take_item_for_sale(item, WorksRefusal::NoBronze)?;
                }
                chemifacta_economy::Ware::Tinplate => {
                    industry.take_item_for_sale(item, WorksRefusal::NoTinplate)?;
                }
                chemifacta_economy::Ware::Mercury => {
                    industry.take_item_for_sale(item, WorksRefusal::NoMercury)?;
                }
                chemifacta_economy::Ware::Vermilion => {
                    industry.take_item_for_sale(item, WorksRefusal::NoVermilion)?;
                }
                chemifacta_economy::Ware::Porcelain => {
                    industry.take_porcelain_for_sale()?;
                }
                chemifacta_economy::Ware::RayonFiber => {
                    industry.take_item_for_sale(item, WorksRefusal::NoRayonFiber)?;
                }
                chemifacta_economy::Ware::Cellophane => {
                    industry.take_item_for_sale(item, WorksRefusal::NoCellophane)?;
                }
                chemifacta_economy::Ware::RefinedCopper => {
                    industry.take_item_for_sale(item, WorksRefusal::NoRefinedCopper)?;
                }
                chemifacta_economy::Ware::Bluestone => {
                    industry.take_item_for_sale(item, WorksRefusal::NoBluestone)?;
                }
                // MET3a-2: the whole bullion leaves, its silver with it
                // (unpaid until MET3b).
                chemifacta_economy::Ware::Lead => {
                    industry.take_item_for_sale(item, WorksRefusal::NoLeadBullion)?;
                }
                // MET3b-2: litharge by weight.
                chemifacta_economy::Ware::Litharge => {
                    industry.take_item_for_sale(item, WorksRefusal::NoLitharge)?;
                }
                // ADV1e: the advanced materials, after the buyers' inspection.
                chemifacta_economy::Ware::Accumulator => {
                    industry.take_item_for_sale(item, WorksRefusal::NoAccumulator)?;
                }
                chemifacta_economy::Ware::PhotoPaper => {
                    industry.take_item_for_sale(item, WorksRefusal::NoPhotoPaper)?;
                }
                chemifacta_economy::Ware::SiliconMetal => {
                    industry.take_item_for_sale(item, WorksRefusal::NoSiliconMetalStock)?;
                }
                chemifacta_economy::Ware::SiliconCarbide => {
                    industry.take_item_for_sale(item, WorksRefusal::NoSiliconCarbideStock)?;
                }
                chemifacta_economy::Ware::Chlorosilane => {
                    industry.take_item_for_sale(item, WorksRefusal::NoChlorosilane)?;
                }
                // NUC1e: the ore works' products, after the buyers' inspection.
                chemifacta_economy::Ware::UraniumYellow => {
                    industry.take_item_for_sale(item, WorksRefusal::NoUraniumYellow)?;
                }
                chemifacta_economy::Ware::ThoriumNitrate => {
                    industry.take_item_for_sale(item, WorksRefusal::NoThoriumNitrate)?;
                }
                chemifacta_economy::Ware::RareEarthOxalate => {
                    industry.take_item_for_sale(item, WorksRefusal::NoRareEarthOxalate)?;
                }
                chemifacta_economy::Ware::RadiumChloride => {
                    industry.take_item_for_sale(item, WorksRefusal::NoRadiumChloride)?;
                }
                // ELEC4-3: the aluminium ingot, after the buyers' inspection.
                chemifacta_economy::Ware::Aluminium => {
                    industry.take_item_for_sale(item, WorksRefusal::NoAluminium)?;
                }
            }
            Ok(sale)
        })
    }
    /// MET3b-2: sell the region's poor lead (the silver refinery's crystals) at its city as lead
    /// (by weight; the silver left in it is not paid for).
    pub fn sell_poor_lead(
        &mut self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.sell_ware_item(
            number,
            chemifacta_economy::Ware::Lead,
            chemifacta_economy::regional::works::POOR_LEAD,
        )
    }
    /// MET3b-2: sell the region's litharge at its city (by weight).
    pub fn sell_litharge(
        &mut self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.sell_ware(number, chemifacta_economy::Ware::Litharge)
    }
    /// MET3b-2: the silver of region `number`'s warehouse silver bullion the mint takes today,
    /// and the lot's silver and gold: (kg of the lot to sell, silver kg, gold kg).
    fn silver_bullion_lot(&self, number: RegionNumber, kg: f64) -> Result<(f64, f64, f64)> {
        let state = self.region(number)?;
        let (held, silver, gold) = state.industry.silver_bullion_held()?;
        if held <= 0.0 {
            return Err(works_refusal(WorksRefusal::NoSilverBullion));
        }
        let room = self.economy.mint_room_kg(number)?;
        // The cap is on the silver of the day; the lot sold is in proportion.
        let by_cap = if silver > 0.0 {
            held * room / silver
        } else {
            held
        };
        let sell = kg.min(held).min(by_cap);
        let share = sell / held;
        Ok((sell, silver * share, gold * share))
    }
    /// MET3b-2: quote selling up to `kg` of region `number`'s silver bullion to the mint.
    pub fn quote_silver_bullion(
        &self,
        number: RegionNumber,
        kg: f64,
    ) -> Result<chemifacta_economy::MarketQuote> {
        let (sell, silver, gold) = self.silver_bullion_lot(number, kg)?;
        Ok(self
            .economy
            .silver_bullion_quote_in(number, sell, silver, gold)?)
    }
    /// MET3b-2: sell up to `kg` of region `number`'s silver bullion (and the gold of a doré) to the
    /// mint at the parity, up to the mint's daily cap; the rest stays in the warehouse. The
    /// freight is charged on the share sold.
    pub fn sell_silver_bullion(
        &mut self,
        number: RegionNumber,
        kg: f64,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        let (sell, silver, gold) = self.silver_bullion_lot(number, kg)?;
        self.with_region(number, |region, industry, economy| {
            let item = chemifacta_economy::regional::works::SILVER_BULLION;
            let (held, _, _) = industry.silver_bullion_held()?;
            let freight_all = industry.item_sale_freight(region, item)?;
            let freight = (freight_all as f64 * sell / held).round() as u64;
            let sale = economy.sell_silver_bullion_in(number, sell, silver, gold, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_silver_bullion_for_sale(sell)?;
            Ok(sale)
        })
    }
    /// MET3b-2: change a silver refinery's settings (from the next day).
    pub fn set_silver_refinery(
        &mut self,
        number: RegionNumber,
        works: u64,
        state: chemifacta_economy::regional::works::SilverRefineryState,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_silver_refinery(works, state)?)
        })
    }
    /// MET5: the share of a mercury works' mercury made into vermilion (from the next day).
    pub fn set_mercury_works(
        &mut self,
        number: RegionNumber,
        works: u64,
        state: chemifacta_economy::regional::works::MercuryWorksState,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_mercury_works(works, state)?)
        })
    }
    /// MET6: a silver patio works' heap days, salt, blue vitriol and quicksilver (from the next
    /// heap).
    pub fn set_silver_patio(
        &mut self,
        number: RegionNumber,
        works: u64,
        input: chemifacta_economy::regional::works::SilverPatioInput,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_silver_patio(works, input)?)
        })
    }
    /// MET1d-2: a blast furnace's fuel, limestone and blast temperature
    /// (from the next day).
    pub fn set_furnace(
        &mut self,
        number: RegionNumber,
        works: u64,
        fuel: chemifacta_economy::regional::works::FurnaceFuel,
        limestone_kg_per_t: u32,
        blast_c: Option<u32>,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_furnace(works, fuel, limestone_kg_per_t, blast_c)?)
        })
    }
    /// MET1d-2 「熱風炉をつける」 on a built furnace: returns the silver paid.
    pub fn add_stove(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_stove(works, economy, ledger_region(number))?)
        })
    }
    /// ECON5: the merchant's offer for the raw good lying at `source` in
    /// region `number`'s warehouse (read only): all of it, or what the
    /// merchant still takes this year.
    pub fn quote_raw(&self, number: RegionNumber, source: &RawSource) -> Result<RawSaleQuote> {
        let state = self.region(number)?;
        raw_quote(
            &state.region,
            &state.industry,
            &self.economy,
            number,
            source,
        )
    }
    /// ECON5: sell it (paid on arrival); the freight to the city is booked
    /// out of the receipt. The days on the road are not counted
    /// [simplification, as pig iron].
    /// The merchant's price of wood and the cart freight from `at` to the
    /// city, silver per kg (None: no road): wood cut where the freight eats
    /// the price is not bought. The tutorial's logging camp asks this.
    pub fn wood_price_and_freight(
        &self,
        number: RegionNumber,
        at: Position,
    ) -> Result<(f64, Option<f64>)> {
        let state = self.region(number)?;
        let price = self.economy.raw_terms_in(number, "wood")?.price_per_kg;
        let mut road = state.industry.haul(&state.region)?;
        let city = road.at(None);
        Ok((price, road.per_kg(&state.region, at, city)?))
    }
    pub fn sell_raw(&mut self, number: RegionNumber, source: &RawSource) -> Result<RawSaleQuote> {
        self.with_region(number, |region, industry, economy| {
            let quote = raw_quote(region, industry, economy, number, source)?;
            economy.sell_raw_in(number, &quote.code, quote.lot_kg, quote.counted_kg, 0)?;
            if quote.freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    quote.freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_raw_for_sale(region, source, quote.lot_kg)?;
            Ok(quote)
        })
    }
    /// MET1d-2 「市場で売る」 the region's pig iron (all of it) at its city:
    /// the quote, read only.
    pub fn quote_pig_iron(&self, number: RegionNumber) -> Result<chemifacta_economy::MarketQuote> {
        let state = self.region(number)?;
        let kg = state.industry.pig_iron_kg()?;
        Ok(self.economy.pig_iron_quote_in(number, kg)?)
    }
    /// MET1d-3: the freight of the region's pig iron from its places to the
    /// city market (silver).
    pub fn pig_iron_sale_freight(&self, number: RegionNumber) -> Result<u64> {
        let state = self.region(number)?;
        Ok(state.industry.pig_iron_sale_freight(&state.region)?)
    }
    /// MET1d-2: sell the region's pig iron at its city (paid on arrival).
    /// MET1d-3 (Q1 B): the freight from the places it lies at to the city
    /// is paid (ledger 「輸送」); the days on the road are not counted
    /// [simplification]. MET1d-3.1 (design 「MET1d-3 の文言とデザイン」3,
    /// 「都市までの運賃 %s 銀（代金から引きます）」): the freight is booked
    /// after the sale's receipt, out of it.
    pub fn sell_pig_iron(
        &mut self,
        number: RegionNumber,
    ) -> Result<chemifacta_economy::MarketSaleReport> {
        self.with_region(number, |region, industry, economy| {
            let kg = industry.pig_iron_kg()?;
            let freight = industry.pig_iron_sale_freight(region)?;
            let sale = economy.sell_pig_iron_in(number, kg, 0)?;
            if freight > 0 {
                economy.expense_in(
                    LedgerCategory::Transport,
                    freight,
                    saved::LEDGER_TRANSPORT,
                    ledger_region(number),
                )?;
            }
            industry.take_pig_iron_for_sale()?;
            Ok(sale)
        })
    }
    /// MET1d-1: change a works' daily amount; returns its first day.
    pub fn set_works_rate(
        &mut self,
        number: RegionNumber,
        works: u64,
        grams_per_day: u64,
    ) -> Result<u64> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_works_rate(works, grams_per_day)?)
        })
    }
    /// FOR1 「伐り尽くしたら、近くの森へ移る」 of a logging camp.
    pub fn set_camp_auto_move(&mut self, number: RegionNumber, works: u64, on: bool) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_camp_auto_move(works, on)?)
        })
    }
    /// MET1d-1: a kiln's final temperature.
    pub fn set_kiln_temperature(
        &mut self,
        number: RegionNumber,
        works: u64,
        temperature_c: u32,
    ) -> Result<()> {
        self.with_region(number, |region, industry, _| {
            Ok(industry.set_kiln_temperature(region, works, temperature_c)?)
        })
    }
    /// MET1d-1 「休止」 of a works. PH1g: returns the codes of the daily
    /// orders that stopped because no running works takes them any more.
    pub fn pause_works(&mut self, number: RegionNumber, works: u64) -> Result<Vec<String>> {
        let codes = self.works_order_codes(number, works);
        self.with_region(number, |_, industry, _| Ok(industry.pause_works(works)?))?;
        self.stop_unused_orders(&codes)
    }
    /// MET1d-1 「再開」 of a works: returns the first working day.
    pub fn resume_works(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, _| Ok(industry.resume_works(works)?))
    }
    /// MET1d-1.1 「撤去する」 of a works (its construction cost is not
    /// returned). PH1g: returns the codes of the daily orders that stopped.
    pub fn remove_works(&mut self, number: RegionNumber, works: u64) -> Result<Vec<String>> {
        let codes = self.works_order_codes(number, works);
        self.with_region(number, |_, industry, _| Ok(industry.remove_works(works)?))?;
        self.stop_unused_orders(&codes)
    }
    /// MET1d-1 「副産物を処分する」 in region `number`: returns the silver paid.
    pub fn dispose_works_byproducts(&mut self, number: RegionNumber) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.dispose_works_byproducts(region, economy, ledger_region(number))?)
        })
    }
    /// MET1d-2b 「スラグを処分する」 in region `number`: returns the silver
    /// paid.
    pub fn dispose_works_slag(&mut self, number: RegionNumber) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.dispose_works_slag(region, economy, ledger_region(number))?)
        })
    }
    /// ACID2d-2 「ガスの洗浄塔を付ける」 on built coke ovens: returns the silver paid.
    pub fn add_scrubber(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_scrubber(works, economy, ledger_region(number))?)
        })
    }
    /// ACID2d-2 「タールを処分する（%s 銀）」 in region `number`: returns silver paid.
    pub fn dispose_works_tar(&mut self, number: RegionNumber) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.dispose_works_tar(region, economy, ledger_region(number))?)
        })
    }
    /// ACID2d-2 「アンモニア水を処分する（%s 銀）」 in region `number`: returns silver paid.
    pub fn dispose_works_liquor(&mut self, number: RegionNumber) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.dispose_works_liquor(region, economy, ledger_region(number))?)
        })
    }

    /// NUC1e 「放射性の残渣を処分する」 in region `number`, on the land at (`x_m`, `z_m`):
    /// returns the silver paid.
    pub fn dispose_radioactive_stores(
        &mut self,
        number: RegionNumber,
        x_m: u32,
        z_m: u32,
    ) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.dispose_radioactive_stores(
                region,
                economy,
                ledger_region(number),
                chemifacta_world::Position { x_m, z_m },
            )?)
        })
    }
    /// NUC1e: the sites radioactive stores were put at in region `number`.
    pub fn radioactive_sites(
        &self,
        number: RegionNumber,
    ) -> Result<Vec<chemifacta_economy::regional::works::RadioactiveSite>> {
        let state = self.region(number)?;
        Ok(state.industry().radioactive_sites(state.region())?)
    }
    /// NUC1f 「遮へいを置く」 at a station of a nuclear works: the silver paid.
    pub fn set_nuc_shield(
        &mut self,
        number: RegionNumber,
        works: u64,
        station: chemifacta_economy::regional::works::NucStation,
        shield: Option<chemifacta_core::nuclear::dose::Shield>,
    ) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.set_nuc_shield(works, station, shield, economy, ledger_region(number))?)
        })
    }
    /// NUC1f: the working distance of a station, m.
    pub fn set_nuc_distance(
        &mut self,
        number: RegionNumber,
        works: u64,
        station: chemifacta_economy::regional::works::NucStation,
        metres: f64,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_nuc_distance(works, station, metres)?)
        })
    }
    /// NUC1d: the air changes an hour of a nuclear works' room.
    pub fn set_nuc_ventilation(
        &mut self,
        number: RegionNumber,
        works: u64,
        per_hour: f64,
    ) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_nuc_ventilation(works, per_hour)?)
        })
    }
    /// NUC1f: the roster of radiation workers over the hands a day takes.
    pub fn set_nuc_roster(&mut self, number: RegionNumber, works: u64, factor: f64) -> Result<()> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_nuc_roster(works, factor)?)
        })
    }
    /// NUC1f: fit a drip tray or a dust enclosure: the silver paid.
    pub fn add_nuc_safeguard(
        &mut self,
        number: RegionNumber,
        works: u64,
        safeguard: chemifacta_economy::regional::works::NucSafeguard,
    ) -> Result<u64> {
        self.with_region(number, |_, industry, economy| {
            Ok(industry.add_nuc_safeguard(works, safeguard, economy, ledger_region(number))?)
        })
    }
    /// NUC1f 「床を片づける」: the silver paid.
    pub fn clean_nuc_floor(&mut self, number: RegionNumber, works: u64) -> Result<u64> {
        self.with_region(number, |region, industry, economy| {
            Ok(industry.clean_nuc_floor(region, works, economy, ledger_region(number))?)
        })
    }

    /// The W3 market settings of `number`'s city: the slot's provisional
    /// multipliers and merchant terms (the bundled slot's for planet saves
    /// written before W3) on the city's actual population.
    pub fn city_market_settings(&self, number: RegionNumber) -> Result<CityMarketSettings> {
        let state = self.region(number)?;
        let population = state
            .region
            .truth()
            .cities()
            .first()
            .ok_or(PlanetError::Missing("region city"))?
            .population;
        let market = match &self.config.slot(number)?.market {
            Some(market) => market.clone(),
            None => PlanetConfig::bundled()?
                .slot(number)?
                .market
                .clone()
                .ok_or(PlanetError::Missing("slot market"))?,
        };
        // BAL6 P9: the merchant's freight follows the planet's routes (a
        // slot's fixed figure of an older save is not used).
        let freight = InterRegionNetwork::export_freight(
            &self.config,
            &chemifacta_logistics::Catalog::bundled()?,
            number,
        )?;
        let mut exports = ExportSettings::bundled()?;
        for product in &mut exports.products {
            if product.component == "Na2CO3" {
                product.remote_freight_per_kg = freight.freight_per_kg;
                product.monthly_cap_kg = market.export_monthly_cap_kg;
            }
        }
        // CH1b: one multiplier for every product of the save's markets (a
        // save before CH1b trades no acid).
        let acid = market
            .sulfuric_acid_demand_multiplier
            .or_else(|| {
                PlanetConfig::bundled()
                    .ok()?
                    .slot(number)
                    .ok()?
                    .market
                    .as_ref()?
                    .sulfuric_acid_demand_multiplier
            })
            .unwrap_or(1.0);
        let demand_multipliers = self
            .economy
            .market_components()
            .into_iter()
            .map(|component| {
                let multiplier = match component.as_str() {
                    "NaCl" => market.salt_demand_multiplier,
                    "Na2CO3" => market.soda_ash_demand_multiplier,
                    _ => acid,
                };
                DemandMultiplier {
                    component,
                    multiplier,
                }
            })
            .collect();
        let merchant = self.merchant_prices(number)?;
        let salt_price_per_kg = merchant
            .salt
            .as_ref()
            .map(|s| s.halite_silver_per_kg())
            .transpose()?;
        Ok(CityMarketSettings {
            population,
            demand_multipliers,
            exports,
            // Absent in slot settings saved before W4.1: the founding cap.
            maximum_active_orders: market.maximum_active_orders,
            salt_price_per_kg,
            sulfuric_acid_price_per_kg: Some(merchant.sulfuric_acid_per_kg),
        })
    }
    /// ACID2d-1: derive soil nutrient deficiency weights & arable ha/person for slot `number`
    /// from its geology proportions and climate P/E ratio.
    pub fn soil_profile(&self, number: RegionNumber) -> Result<RegionSoilProfile> {
        let slot = self.config.slot(number)?;
        let cfg = self.config.generation_config(number)?;
        let mut geology = BTreeMap::new();
        for &(g, share) in &slot.geology {
            *geology.entry(geology_key(g).to_owned()).or_insert(0.0) += f64::from(share);
        }
        let pe_ratio =
            f64::from(cfg.annual_precipitation_mm) / f64::from(cfg.annual_evaporation_mm.max(1));
        let settings = FertilizerMarketSettings::bundled()?;
        Ok(settings.soil_profile(&geology, pe_ratio)?)
    }
    /// ACID2d-1: initialize or synchronize regional fertilizer markets on open regions.
    pub fn ensure_fertilizer_markets(&mut self) -> Result<bool> {
        if self.economy.is_legacy_archive() {
            return Ok(false);
        }
        let mut soil = BTreeMap::new();
        for &n in self.regions.keys() {
            soil.insert(n, self.soil_profile(n)?);
        }
        Ok(self.economy.ensure_fertilizer_markets(soil)?)
    }
    /// Open the city market of every established region beyond the founding
    /// one that has none yet (planet saves from before W3), then (ECON1b)
    /// start the soda-ash residual market in a save that began with P7, and
    /// ensure ACID2d-1 fertilizer markets. Returns whether anything changed.
    pub fn ensure_city_markets(&mut self) -> Result<bool> {
        let missing: Vec<RegionNumber> = self
            .regions
            .keys()
            .copied()
            .filter(|&n| n != HOME_REGION && !self.economy.has_city_market(n))
            .collect();
        let adopt = self.economy.residual_market_pending();
        let mut changed = false;
        if !missing.is_empty() || adopt {
            let mut economy = self.economy.clone();
            for n in missing {
                let settings = self.city_market_settings(n)?;
                let soil = (!economy.is_legacy_archive())
                    .then(|| self.soil_profile(n))
                    .transpose()?;
                let hardness = self.city_water_hardness_mg_l(n)?;
                let freight = planet_merchant_prices(&self.config, self.seed, n)?
                    .sulfuric_acid_freight_per_kg;
                economy.open_city_market_with_region_markets(
                    n,
                    settings,
                    soil,
                    Some(hardness),
                    freight,
                    Some(self.milk_profile(n)?),
                )?;
            }
            economy.ensure_residual_market()?;
            self.economy = economy;
            changed = true;
        }
        if self.ensure_fertilizer_markets()? {
            changed = true;
        }
        Ok(changed)
    }

    /// Survey party cost and dates for a rumoured region (not sent).
    pub fn quote_expedition(&self, number: RegionNumber) -> Result<Expedition> {
        let k = self.knowledge.region(number)?;
        if k.stage != KnowledgeStage::Rumor || k.expedition.is_some() {
            return Err(PlanetError::Stage {
                region: number,
                stage: k.stage,
            });
        }
        self.check_survey_region(number)?;
        let distance = self
            .config
            .route_distance_km(HOME_REGION, number)
            .ok_or(PlanetError::Unreachable(number))?;
        let e = &self.config.expedition;
        let days = 2 * distance.div_ceil(u64::from(e.speed_km_per_day)) + u64::from(e.survey_days);
        let cost = distance
            .checked_mul(e.cost_silver_per_km)
            .and_then(|n| n.checked_add(e.base_cost_silver))
            .ok_or(PlanetError::Overflow)?;
        Ok(Expedition {
            departure_day: self.today(),
            arrival_day: self.today() + days.max(1),
            cost_silver: cost,
            distance_km: distance,
        })
    }
    /// 踏査隊を送る: pay now, receive the coarse report on the arrival day.
    pub fn send_expedition(&mut self, number: RegionNumber) -> Result<Expedition> {
        let expedition = self.quote_expedition(number)?;
        let mut economy = self.economy.clone();
        economy.expense_in(
            LedgerCategory::Survey,
            expedition.cost_silver,
            saved::LEDGER_SURVEY,
            ledger_region(number),
        )?;
        self.knowledge.region_mut(number)?.expedition = Some(expedition.clone());
        self.economy = economy;
        Ok(expedition)
    }

    pub fn quote_base(&self, number: RegionNumber, kind: BaseKind) -> Result<u64> {
        let k = self.knowledge.region(number)?;
        let slot = self.config.slot(number)?;
        if k.stage == KnowledgeStage::Rumor {
            return Err(PlanetError::Stage {
                region: number,
                stage: k.stage,
            });
        }
        if !slot.kind.generation_implemented() {
            return Err(PlanetError::Unsupported(slot.kind.code()));
        }
        self.check_survey_region(number)?;
        Ok(self.config.base(kind)?.cost_silver)
    }
    /// PH1c: in a game with phase limits, a survey party and a base go only to
    /// the regions of the current phase.
    fn check_survey_region(&self, number: RegionNumber) -> Result<()> {
        if self
            .society_limits()
            .is_some_and(|p| !p.survey_regions.contains(&number))
        {
            return Err(crate::great_work::refuse(GreatWorkRefusal::RegionLocked));
        }
        Ok(())
    }
    /// 拠点を置く. The first base generates the region deterministically from
    /// the planet seed and slot number (never from earlier commands), lets its
    /// natural M10 hydrology run to today, and starts its daily M14 update.
    pub fn establish(&mut self, number: RegionNumber, kind: BaseKind) -> Result<EstablishedBase> {
        let cost = self.quote_base(number, kind)?;
        let definition = self.config.base(kind)?.clone();
        let mut state = match self.regions.get(&number) {
            Some(state) => state.clone(),
            None => {
                let mut region = self.config.generate_region(self.seed, number)?;
                for _ in 0..self.day() {
                    region.advance_day()?;
                }
                let industry = RegionalIndustry::new_with(
                    &mut region,
                    self.config.hard_water.as_ref(),
                    self.config.town_water.as_ref(),
                )?;
                RegionState { region, industry }
            }
        };
        let site = state
            .region
            .truth()
            .sites()
            .iter()
            .map(|s| s.id.0)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(PlanetError::Overflow)?;
        let position = state
            .region
            .truth()
            .cities()
            .first()
            .ok_or(PlanetError::Missing("region city"))?
            .position;
        state.region.place_site(Site {
            id: SiteId(site),
            position,
            kind: definition.site,
            facility_ids: Vec::new(),
        })?;
        let mut economy = self.economy.clone();
        economy.expense_in(
            LedgerCategory::Construction,
            cost,
            saved::LEDGER_CONSTRUCTION,
            ledger_region(number),
        )?;
        let new_region = !self.regions.contains_key(&number);
        let base = EstablishedBase {
            kind,
            day: self.today(),
            site,
        };
        let mut next = self.clone();
        let k = next.knowledge.region_mut(number)?;
        k.stage = KnowledgeStage::Established;
        k.bases.push(base.clone());
        next.regions.insert(number, state);
        next.economy = economy;
        // The city's market opens with the region (W3).
        if new_region && number != HOME_REGION && !next.economy.has_city_market(number) {
            let settings = next.city_market_settings(number)?;
            let soil = (!next.economy.is_legacy_archive())
                .then(|| next.soil_profile(number))
                .transpose()?;
            let hardness = next.city_water_hardness_mg_l(number)?;
            let freight = planet_merchant_prices(&next.config, next.seed, number)?
                .sulfuric_acid_freight_per_kg;
            let milk = next.milk_profile(number)?;
            next.economy.open_city_market_with_region_markets(
                number,
                settings,
                soil,
                Some(hardness),
                freight,
                Some(milk),
            )?;
        }
        *self = next;
        Ok(base)
    }

    fn lot_size(&self, from: RegionNumber, source: &ShipmentSource, max_kg: f64) -> Result<u128> {
        let (_, held) = self.region(from)?.industry.shipment_micrograms(source)?;
        let mut amount = kg_micrograms(max_kg)?.min(held);
        // PET1d-2: a tank gives out whole grams.
        if matches!(source, ShipmentSource::CrudeTank { .. }) {
            amount -= amount % 1_000_000;
        }
        ensure(amount > 0, "nothing to ship")?;
        Ok(amount)
    }
    /// MET1d-3: whether a source is a warehouse lot or a works item (sent
    /// with its composition-preserving lot, hauled to the city first).
    fn lot_source(source: &ShipmentSource) -> bool {
        matches!(
            source,
            ShipmentSource::DepotLot { .. }
                | ShipmentSource::WorksItem { .. }
                | ShipmentSource::CrudeTank { .. }
        )
    }
    fn quote_lot(
        &self,
        from: RegionNumber,
        to: RegionNumber,
        kind: RouteKind,
        cargo: &str,
        micrograms: u128,
    ) -> Result<ShipmentQuote> {
        ensure(from != to, "inter-region shipment needs two regions")?;
        self.region(to)?;
        let grams =
            u64::try_from(micrograms.div_ceil(1_000_000)).map_err(|_| PlanetError::Overflow)?;
        self.network.quote(
            &self.config,
            self.region(from)?.industry.logistics().catalog(),
            from,
            to,
            kind,
            cargo,
            grams,
            self.today(),
        )
    }
    /// PET1d-2: the item the crude in region `from`'s tank of `well` travels
    /// as: its region and family.
    pub(crate) fn crude_tank_item(&self, from: RegionNumber, well: u64) -> Result<&'static str> {
        let state = self.region(from)?;
        let family = state.industry.crude_tank_family(&state.region, well)?;
        chemifacta_economy::regional::works::crude_item(from, family)
            .ok_or(PlanetError::Missing("crude origin"))
    }
    /// Estimate for 「{日数} 日で届きます。輸送費 {費用} 銀。」 (not sent).
    pub fn quote_shipment(
        &self,
        from: RegionNumber,
        to: RegionNumber,
        kind: RouteKind,
        source: &ShipmentSource,
        max_kg: f64,
    ) -> Result<ShipmentQuote> {
        let amount = self.lot_size(from, source, max_kg)?;
        let state = self.region(from)?;
        let cargo = match source {
            ShipmentSource::CrudeTank { well } => self.crude_tank_item(from, *well)?.to_owned(),
            _ => state.industry.shipment_stock(source)?.0,
        };
        let mut quote = self.quote_lot(from, to, kind, &cargo, amount)?;
        // MET1d-3: a lot or works item is hauled to the city first.
        if Self::lot_source(source) {
            let haul = state
                .industry
                .shipment_haul(&state.region, source, amount)?;
            quote.haul_silver = haul;
            quote.cost_silver = quote
                .cost_silver
                .checked_add(haul)
                .ok_or(PlanetError::Overflow)?;
        }
        Ok(quote)
    }
    /// 別の地域へ送る: the lot leaves the source warehouse today, travels
    /// `days`, and enters the destination region's depot on its arrival day.
    /// The freight charge is booked now as 「輸送（{地域名} → {地域名}）」.
    pub fn send(
        &mut self,
        from: RegionNumber,
        to: RegionNumber,
        kind: RouteKind,
        source: ShipmentSource,
        max_kg: f64,
    ) -> Result<u64> {
        let amount = self.lot_size(from, &source, max_kg)?;
        self.send_micrograms(from, to, kind, source, amount)
    }
    /// `send` of exactly `amount` µg (no more than the source holds).
    pub(crate) fn send_micrograms(
        &mut self,
        from: RegionNumber,
        to: RegionNumber,
        kind: RouteKind,
        source: ShipmentSource,
        amount: u128,
    ) -> Result<u64> {
        let mut industry = self.region(from)?.industry.clone();
        let (lot, metal_lot, quote) = if Self::lot_source(&source) {
            // MET1d-3 (decision 2): hauled from its places to the city, then
            // by the inter-region route; one charge.
            let crude = match &source {
                ShipmentSource::CrudeTank { well } => Some(self.crude_tank_item(from, *well)?),
                _ => None,
            };
            let region = &self.region(from)?.region;
            let mut d = industry.dispatch_interregion_lot(region, &source, amount)?;
            if let Some(item) = crude {
                d.cargo = item.into();
            }
            let mut quote = self.quote_lot(from, to, kind, &d.cargo, amount)?;
            quote.haul_silver = d.haul_silver;
            quote.cost_silver = quote
                .cost_silver
                .checked_add(d.haul_silver)
                .ok_or(PlanetError::Overflow)?;
            (d.stock, Some(d.lot), quote)
        } else {
            let (cargo, lot) = industry.dispatch_interregion(&source, amount)?;
            let quote = self.quote_lot(from, to, kind, &cargo, total(&lot)?)?;
            (lot, None, quote)
        };
        // PET1d-2: tank crude travels, and arrives, as its family's item.
        let source = match source {
            ShipmentSource::CrudeTank { .. } => ShipmentSource::WorksItem {
                item: quote.cargo.clone(),
            },
            other => other,
        };
        let mut economy = self.economy.clone();
        if quote.cost_silver > 0 {
            economy.expense_in(
                LedgerCategory::Transport,
                quote.cost_silver,
                saved::LEDGER_TRANSPORT,
                LedgerRegion::route(from, to),
            )?;
        }
        let mut network = self.network.clone();
        let id = network.insert(quote, source, lot, metal_lot)?;
        self.regions
            .get_mut(&from)
            .ok_or(PlanetError::Missing("source region"))?
            .industry = industry;
        self.economy = economy;
        self.network = network;
        Ok(id)
    }

    pub fn advance_day(&mut self) -> Result<PlanetDayReport> {
        self.advance_day_with_host(0, &mut [])
    }
    /// One planet day in the fixed order. `extra_equipment_count` and
    /// `external` are the host's LAB wages and legacy freight, both in region 1
    /// (as `RegionalIndustry::advance_day_with_logistics`). Atomic.
    pub fn advance_day_with_host(
        &mut self,
        extra_equipment_count: u64,
        external: &mut [LogisticsState],
    ) -> Result<PlanetDayReport> {
        let mut next = self.clone();
        let mut freight = external.to_vec();
        let report = next.advance_inner(extra_equipment_count, &mut freight)?;
        *self = next;
        external.clone_from_slice(&freight);
        Ok(report)
    }
    fn advance_inner(
        &mut self,
        extra: u64,
        external: &mut [LogisticsState],
    ) -> Result<PlanetDayReport> {
        self.check_calendar()?;
        // Planet saves from before W3: open the missing city markets first.
        self.ensure_city_markets()?;
        // ECON2b-1 / ECON2c: an older save starts the merchant chemical markets
        // and adopts revised prices and annual outside caps on its next day.
        self.ensure_chemical_markets()?;
        self.ensure_merchant_price_review()?;
        if self.economy.soap_market_started() {
            let mut hardness = BTreeMap::new();
            for &n in self.regions.keys() {
                hardness.insert(n, self.city_water_hardness_mg_l(n)?);
            }
            self.economy.update_soap_hardness(hardness)?;
        }
        // Regions in number order share one budget of committable silver.
        let mut budget = RegionalIndustry::day_budget(&self.economy, extra)?;
        let staged = self.stage_regions(extra, external, &mut budget)?;
        let booking: Vec<_> = staged.iter().map(|(n, d)| (ledger_region(*n), d)).collect();
        let economy = RegionalIndustry::book_days(&mut self.economy, &booking)?;
        for delivery in &economy.fertilizer_deliveries {
            let state = self
                .regions
                .get_mut(&delivery.region)
                .ok_or(PlanetError::Missing("fertilizer delivery region"))?;
            let city = state
                .region
                .truth()
                .cities()
                .first()
                .ok_or(PlanetError::Missing("region city"))?
                .position;
            state.industry.receive_fertilizer_feedstock(
                delivery.feedstock,
                delivery.micrograms,
                city,
            )?;
        }
        let today = self.economy.day();
        for d in &economy.crop_deliveries {
            self.regions
                .get_mut(&d.region)
                .ok_or(PlanetError::Missing("crop region"))?
                .industry
                .receive_crop(&d.crop, d.micrograms, today)?;
        }
        for d in &economy.animal_deliveries {
            self.regions
                .get_mut(&d.region)
                .ok_or(PlanetError::Missing("animal supply region"))?
                .industry
                .receive_animal(&d.supply, d.micrograms)?;
        }
        for d in &economy.milk_deliveries {
            self.regions
                .get_mut(&d.region)
                .ok_or(PlanetError::Missing("milk region"))?
                .industry
                .receive_skim_milk(d.micrograms, today)?;
        }
        if let Some(d) = &economy.rubber_delivery {
            self.regions
                .get_mut(&d.region)
                .ok_or(PlanetError::Missing("rubber port region"))?
                .industry
                .receive_crude_rubber(d.micrograms, today)?;
        }
        for d in &economy.feedstock_deliveries {
            let state = self
                .regions
                .get_mut(&d.region)
                .ok_or(PlanetError::Missing("feedstock destination region"))?;
            state
                .industry
                .receive_feedstock(d.feedstock, d.micrograms, today)?;
        }
        let mut arrivals = Vec::new();
        for shipment in self.network.take_arrivals(today) {
            let q = &shipment.quote;
            let micrograms = shipment.micrograms()?;
            let industry = &mut self
                .regions
                .get_mut(&q.to)
                .ok_or(PlanetError::Missing("destination region"))?
                .industry;
            // MET1d-3: lots and works items keep their composition.
            match (&shipment.source, &shipment.metal_lot) {
                (ShipmentSource::DepotLot { key }, Some(lot)) => {
                    industry.receive_interregion_lot(q.from, key, &shipment.lot, lot)?
                }
                (ShipmentSource::WorksItem { item }, Some(lot)) => {
                    industry.receive_works_item(item, lot)?
                }
                _ => industry.receive_interregion(&q.cargo, &shipment.lot)?,
            }
            arrivals.push(Arrival {
                shipment: shipment.id,
                from: q.from,
                to: q.to,
                cargo: q.cargo.clone(),
                micrograms,
            });
        }
        let mut surveyed = Vec::new();
        let numbers: Vec<_> = self.knowledge.regions().keys().copied().collect();
        for number in numbers {
            let k = self.knowledge.region_mut(number)?;
            if let Some(e) = k.expedition.clone()
                && e.arrival_day <= today
            {
                k.expedition = None;
                k.stage = KnowledgeStage::Surveyed;
                k.report = Some(PlanetKnowledge::report_for(
                    &self.config,
                    number,
                    e.arrival_day,
                )?);
                surveyed.push(number);
            }
        }
        // City markets (W3) rolled their supply and raised their orders in
        // the economy's day update above, region by region.
        let great_works = self.advance_great_works()?;
        // LOG1: after the great works, which take from their own region first.
        let standing = self.advance_standing_shipments()?;
        ensure(
            self.conservation_audit()?.balanced,
            "planet material conservation",
        )?;
        Ok(PlanetDayReport {
            day: today,
            regions: staged
                .into_iter()
                .map(|(n, d)| {
                    (
                        n,
                        RegionDay {
                            produced: d.produced,
                            arrived_shipments: d.arrived_shipments,
                            environment: d.environment,
                            factories: d.factories,
                            link_flows: d.link_flows,
                            incidents: d.incidents,
                            camp_moves: d.camp_moves,
                        },
                    )
                })
                .collect(),
            economy,
            arrivals,
            surveyed,
            great_works,
            standing,
        })
    }

    /// Every region's physical day, as `RegionalIndustry::stage_day` region by
    /// region in number order (W4). The first part of each region's day draws
    /// on the shared budget and runs in number order; the environments, which
    /// depend only on their own region, may then run concurrently; the last
    /// parts run in number order. The first error in the sequential order of
    /// parts (region by region: begin, environment, finish) is returned: a
    /// region's first part depends only on its own region and the budget left
    /// by the regions before it, so the result and the error are those of
    /// the sequential day. On error the caller discards this day copy.
    fn stage_regions(
        &mut self,
        extra: u64,
        external: &mut [LogisticsState],
        budget: &mut u64,
    ) -> Result<BTreeMap<RegionNumber, StagedDay>> {
        let mut all_states: Vec<_> = self.regions.values_mut().collect();
        let prep_results = prepare_regions(&mut all_states, &self.economy, self.execution.parallel);
        let mut pending = Vec::with_capacity(self.regions.len());
        let mut begin_error = None;
        for ((&number, state), prep) in self.regions.iter_mut().zip(prep_results) {
            if let Err(e) = prep {
                begin_error = Some(e);
                break;
            }
            let (people, freight): (u64, &mut [LogisticsState]) = if number == HOME_REGION {
                (extra, &mut *external)
            } else {
                (0, &mut [])
            };
            match state.industry.begin_stage_prepared_in(
                ledger_region(number).region,
                &mut state.region,
                &self.economy,
                people,
                freight,
                budget,
            ) {
                Ok(p) => pending.push((number, p)),
                Err(e) => {
                    begin_error = Some(e);
                    break;
                }
            }
        }
        let mut states: Vec<_> = self
            .regions
            .iter_mut()
            .take(pending.len())
            .map(|(_, s)| s)
            .collect();
        let results = run_environments(&mut states, &mut pending, self.execution.parallel);
        let mut staged = BTreeMap::new();
        for ((state, (number, p)), result) in states.into_iter().zip(pending).zip(results) {
            result?;
            staged.insert(number, state.industry.finish_stage(&mut state.region, p)?);
        }
        match begin_error {
            Some(e) => Err(e.into()),
            None => Ok(staged),
        }
    }

    pub fn conservation_audit(&self) -> Result<PlanetAudit> {
        let mut regions = BTreeMap::new();
        let mut sent = Stock::default();
        let mut received = Stock::default();
        let mut balanced = true;
        let (mut initial, mut inputs, mut present, mut exported) = (0u128, 0u128, 0u128, 0u128);
        let mut rounding = 0i128;
        for (&n, s) in &self.regions {
            let audit = s.industry.conservation_audit(&s.region)?;
            balanced &= audit.balanced;
            sent = sum_stock(&sent, s.industry.interregion_out())?;
            received = sum_stock(&received, s.industry.interregion_in())?;
            initial = add(initial, audit.initial.0)?;
            inputs = add(
                inputs,
                audit
                    .external_inputs
                    .0
                    .checked_sub(audit.interregion_in.0)
                    .ok_or(PlanetError::Overflow)?,
            )?;
            present = add(present, audit.present.0)?;
            exported = add(
                exported,
                audit
                    .exported
                    .0
                    .checked_sub(audit.interregion_out.0)
                    .ok_or(PlanetError::Overflow)?,
            )?;
            rounding = rounding
                .checked_add(audit.process_rounding_ug)
                .ok_or(PlanetError::Overflow)?;
            regions.insert(n, audit);
        }
        let mut transit = Stock::default();
        for shipment in self.network.shipments().values() {
            transit = sum_stock(&transit, &shipment.lot)?;
        }
        let arrived_or_moving = sum_stock(&received, &transit)?;
        let by_chemical = |s: &Stock| -> BTreeMap<Chemical, Micrograms> { s.entries().clone() };
        let transit_closed =
            by_chemical(&sent) == by_chemical(&arrived_or_moving) && self.works_transit_closed()?;
        let in_transit = total(&transit)?;
        let present = add(present, in_transit)?;
        let (mut lhs, mut rhs) = (add(initial, inputs)?, add(present, exported)?);
        if rounding >= 0 {
            lhs = add(lhs, rounding as u128)?;
        } else {
            rhs = add(rhs, rounding.unsigned_abs())?;
        }
        Ok(PlanetAudit {
            balanced: balanced && transit_closed && lhs == rhs,
            regions,
            transit_closed,
            sent: Micrograms(total(&sent)?),
            received: Micrograms(total(&received)?),
            in_transit: Micrograms(in_transit),
            initial: Micrograms(initial),
            inputs: Micrograms(inputs),
            present: Micrograms(present),
            exported: Micrograms(exported),
            process_rounding_ug: rounding,
        })
    }

    /// MET1d-3: the works items sent between regions: Σ shipped = Σ
    /// received + Σ on the way, element by element (relative 1e-9; the
    /// works' accounts are f64 lots).
    fn works_transit_closed(&self) -> Result<bool> {
        use chemifacta_economy::regional::works::Tally;
        let (mut shipped, mut received) = (Tally::default(), Tally::default());
        for s in self.regions.values() {
            let a = s.industry.works_account();
            shipped = shipped.plus(&a.shipped);
            received = received.plus(&a.received);
        }
        for s in self.network.shipments().values() {
            if let (ShipmentSource::WorksItem { .. }, Some(lot)) = (&s.source, &s.metal_lot) {
                received
                    .add_lot(lot)
                    .map_err(|e| PlanetError::Invalid(e.to_string()))?;
            }
        }
        let scale = shipped
            .element_mol
            .values()
            .chain(received.element_mol.values())
            .fold(0.0_f64, |a, b| a.max(*b));
        let keys: std::collections::BTreeSet<&String> = shipped
            .element_mol
            .keys()
            .chain(received.element_mol.keys())
            .chain(shipped.unresolved_kg.keys())
            .chain(received.unresolved_kg.keys())
            .collect();
        Ok(keys.into_iter().all(|k| {
            let a = shipped.element_mol.get(k).copied().unwrap_or(0.0)
                + shipped.unresolved_kg.get(k).copied().unwrap_or(0.0);
            let b = received.element_mol.get(k).copied().unwrap_or(0.0)
                + received.unresolved_kg.get(k).copied().unwrap_or(0.0);
            (a - b).abs() <= 1e-9 * scale.max(1e-9)
        }))
    }

    /// Full validation (archives): configuration, every region archive,
    /// planet knowledge, shipments, bases and the planet material balance.
    pub fn validate(&self) -> Result<()> {
        self.config.validate()?;
        self.economy.validate()?;
        self.check_calendar()?;
        ensure(self.regions.contains_key(&HOME_REGION), "region 1")?;
        for (&n, s) in &self.regions {
            let slot = self.config.slot(n)?;
            ensure(
                s.region.truth().seed() == PlanetConfig::region_seed(self.seed, n)
                    && s.region.truth().kind() == slot.kind,
                "region seed/kind differs from its planet slot",
            )?;
            s.industry.validate(&s.region)?;
            for base in &self.knowledge.region(n)?.bases {
                let site = self.config.base(base.kind)?.site;
                ensure(
                    s.region
                        .truth()
                        .sites()
                        .iter()
                        .any(|x| x.id.0 == base.site && x.kind == site),
                    "planet base site",
                )?;
            }
        }
        self.knowledge.validate(&self.config, self.today())?;
        for (&n, k) in self.knowledge.regions() {
            ensure(
                (k.stage == KnowledgeStage::Established) == self.regions.contains_key(&n),
                "established regions are exactly the simulated regions",
            )?;
        }
        self.network.validate(&self.config, self.today())?;
        self.validate_standing_shipments()?;
        if let Some(great_works) = &self.great_works {
            great_works.validate(&self.great_work_data, self.today())?;
        }
        for s in self.network.shipments().values() {
            ensure(
                self.regions.contains_key(&s.quote.from) && self.regions.contains_key(&s.quote.to),
                "shipment regions",
            )?;
        }
        ensure(
            self.displayed.is_none_or(|n| self.regions.contains_key(&n)),
            "displayed region",
        )?;
        ensure(
            self.conservation_audit()?.balanced,
            "planet material conservation",
        )
    }

    /// Whole planet: configuration, knowledge, every region (M10 world and
    /// M14 runtime archives, embedded byte-exact), shipments in transit and
    /// the economy.
    pub fn save_json(&self) -> Result<Vec<u8>> {
        self.save_with(false)
    }
    /// The planet archive with every embedded part in its pre-W4 form (M10
    /// world version 1, environment version 2), byte for byte what the pre-W4
    /// implementation wrote for the same state when the economy is a legacy
    /// archive (fixtures that compare with it). `load_json` reads both.
    #[doc(hidden)]
    pub fn save_json_legacy(&self) -> Result<Vec<u8>> {
        self.save_with(true)
    }
    fn save_with(&self, legacy: bool) -> Result<Vec<u8>> {
        #[derive(Serialize)]
        struct RegionOut {
            number: RegionNumber,
            world: Box<RawValue>,
            runtime: Box<RawValue>,
        }
        #[derive(Serialize)]
        struct Out<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            ledger: Option<chemifacta_core::ledger::LedgerStamp>,
            version: u32,
            seed: u64,
            config: &'a PlanetConfig,
            knowledge: &'a PlanetKnowledge,
            network: &'a InterRegionNetwork,
            #[serde(skip_serializing_if = "Option::is_none")]
            great_works: Option<&'a GreatWorks>,
            #[serde(skip_serializing_if = "Option::is_none")]
            displayed: Option<RegionNumber>,
            economy: Box<RawValue>,
            regions: Vec<RegionOut>,
        }
        let raw = |bytes: Vec<u8>| -> Result<Box<RawValue>> {
            RawValue::from_string(
                String::from_utf8(bytes).map_err(|e| PlanetError::Invalid(e.to_string()))?,
            )
            .map_err(|e| PlanetError::Invalid(e.to_string()))
        };
        let regions = self
            .regions
            .iter()
            .map(|(&number, s)| {
                Ok(RegionOut {
                    number,
                    world: raw(if legacy {
                        s.region.save_json_legacy()?
                    } else {
                        s.region.save_json()?
                    })?,
                    runtime: raw(if legacy {
                        s.industry.save_json_legacy()?
                    } else {
                        s.industry.save_json()?
                    })?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let bytes = serde_json::to_vec(&Out {
            ledger: (!legacy).then(chemifacta_core::ledger::LedgerStamp::current),
            version: SAVE_VERSION,
            seed: self.seed,
            config: &self.config,
            knowledge: &self.knowledge,
            network: &self.network,
            great_works: self.great_works.as_ref(),
            displayed: self.displayed,
            economy: raw(serde_json::to_vec(&self.economy)
                .map_err(|e| PlanetError::Invalid(e.to_string()))?)?,
            regions,
        })
        .map_err(|e| PlanetError::Invalid(e.to_string()))?;
        ensure(bytes.len() <= MAX_SAVE_BYTES, "planet save too large")?;
        Ok(bytes)
    }
    pub fn load_json(bytes: &[u8]) -> Result<Self> {
        ensure(bytes.len() <= MAX_SAVE_BYTES, "planet save too large")?;
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct RegionIn {
            number: RegionNumber,
            world: Box<RawValue>,
            runtime: Box<RawValue>,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct In {
            #[serde(default)]
            ledger: Option<chemifacta_core::ledger::LedgerStamp>,
            version: u32,
            seed: u64,
            config: PlanetConfig,
            knowledge: PlanetKnowledge,
            network: InterRegionNetwork,
            #[serde(default)]
            great_works: Option<GreatWorks>,
            #[serde(default)]
            displayed: Option<RegionNumber>,
            economy: Box<RawValue>,
            regions: Vec<RegionIn>,
        }
        let save: In =
            serde_json::from_slice(bytes).map_err(|e| PlanetError::Invalid(e.to_string()))?;
        if save.ledger.as_ref().is_some_and(|h| h.validate().is_err()) {
            return Err(PlanetError::SaveVersion);
        }
        if save.version != SAVE_VERSION {
            return Err(PlanetError::SaveVersion);
        }
        save.config.validate()?;
        let economy: Economy = serde_json::from_str(save.economy.get())
            .map_err(|e| PlanetError::Invalid(e.to_string()))?;
        let mut regions = BTreeMap::new();
        for r in save.regions {
            let region = Region::load_json(r.world.get().as_bytes())?;
            let prices = planet_merchant_prices(&save.config, save.seed, r.number)?;
            let industry = RegionalIndustry::load_json_with_prices(
                r.runtime.get().as_bytes(),
                &region,
                Some(prices),
            )?;
            ensure(
                regions
                    .insert(r.number, RegionState { region, industry })
                    .is_none(),
                "duplicate region",
            )?;
        }
        let mut world = Self {
            config: save.config,
            seed: save.seed,
            knowledge: save.knowledge,
            regions,
            economy,
            network: save.network,
            great_works: save.great_works,
            great_work_data: GreatWorkData::bundled()?,
            displayed: save.displayed,
            execution: Execution::default(),
        };
        world.validate()?;
        if !world.economy.is_legacy_archive() {
            world.ensure_fertilizer_markets()?;
        }
        Ok(world)
    }
}

fn geology_key(g: Geology) -> &'static str {
    match g {
        Geology::Evaporite => "evaporite",
        Geology::Alluvium => "alluvium",
        Geology::CarbonateHills => "carbonate_hills",
        Geology::CoalBearingSediments => "coal_bearing_sediments",
        // GEO1 [simplification]: the soil of granite is counted as sandstone's.
        Geology::Sandstone | Geology::Granite => "sandstone",
        Geology::Volcanic => "volcanic",
    }
}

/// CER1d: the warehouse item of a ware (caustic soda's 50 % item; the cell
/// liquor is sold by `sell_caustic`).
fn ware_item(ware: chemifacta_economy::Ware) -> &'static str {
    use chemifacta_economy::regional::works;
    match ware {
        chemifacta_economy::Ware::Glass => works::GLASS,
        chemifacta_economy::Ware::Lime => works::QUICKLIME,
        chemifacta_economy::Ware::BleachingPowder => works::BLEACHING_POWDER,
        chemifacta_economy::Ware::Caustic => works::CAUSTIC_SODA,
        chemifacta_economy::Ware::Glycerin => works::GLYCERIN,
        chemifacta_economy::Ware::LampOil => works::LAMP_OIL,
        chemifacta_economy::Ware::ParaffinWax => works::PARAFFIN_WAX,
        chemifacta_economy::Ware::Naphtha => works::NAPHTHA,
        chemifacta_economy::Ware::Dye => works::ALIZARIN_PASTE,
        chemifacta_economy::Ware::RubberGoods => works::RUBBER_GOODS,
        chemifacta_economy::Ware::Ebonite => works::EBONITE,
        chemifacta_economy::Ware::PhenolicResin => works::PHENOLIC_RESIN,
        chemifacta_economy::Ware::CaseinPlastic => works::CASEIN_PLASTIC,
        chemifacta_economy::Ware::Ethanol => works::ETHANOL,
        chemifacta_economy::Ware::AceticAcid => works::ACETIC_ACID,
        chemifacta_economy::Ware::PressedYeast => works::PRESSED_YEAST,
        chemifacta_economy::Ware::SalicylicAcid => works::SALICYLIC_ACID,
        chemifacta_economy::Ware::Aspirin => works::ASPIRIN,
        chemifacta_economy::Ware::Acetanilide => works::ACETANILIDE,
        chemifacta_economy::Ware::Ether => works::ETHER,
        chemifacta_economy::Ware::Chloroform => works::CHLOROFORM,
        chemifacta_economy::Ware::GranulatedSugar => works::GRANULATED_SUGAR,
        chemifacta_economy::Ware::RayonFiber => works::RAYON_FIBER,
        chemifacta_economy::Ware::Cellophane => works::CELLOPHANE,
        chemifacta_economy::Ware::RefinedCopper => works::REFINED_COPPER,
        chemifacta_economy::Ware::Bluestone => works::BLUESTONE,
        chemifacta_economy::Ware::Lead => works::LEAD_BULLION,
        chemifacta_economy::Ware::Litharge => works::LITHARGE,
        chemifacta_economy::Ware::Accumulator => works::ACCUMULATOR,
        chemifacta_economy::Ware::PhotoPaper => works::PHOTO_PAPER,
        chemifacta_economy::Ware::SiliconMetal => works::SILICON_METAL,
        chemifacta_economy::Ware::SiliconCarbide => works::SILICON_CARBIDE,
        chemifacta_economy::Ware::Chlorosilane => works::CHLOROSILANE,
        chemifacta_economy::Ware::UraniumYellow => works::URANIUM_YELLOW,
        chemifacta_economy::Ware::ThoriumNitrate => works::THORIUM_NITRATE,
        chemifacta_economy::Ware::RareEarthOxalate => works::RARE_EARTH_OXALATE,
        chemifacta_economy::Ware::RadiumChloride => works::RADIUM_CHLORIDE,
        chemifacta_economy::Ware::Aluminium => works::ALUMINIUM,
        chemifacta_economy::Ware::AnimalGlue => works::ANIMAL_GLUE,
        chemifacta_economy::Ware::EdibleGelatin => works::EDIBLE_GELATIN,
        chemifacta_economy::Ware::Starch => works::DRIED_STARCH,
        chemifacta_economy::Ware::PreservedFood => works::PRESERVED_FOOD,
        chemifacta_economy::Ware::Zinc => works::ZINC,
        chemifacta_economy::Ware::Tin => works::TIN,
        chemifacta_economy::Ware::Bronze => works::BRONZE,
        chemifacta_economy::Ware::Tinplate => works::TINPLATE,
        chemifacta_economy::Ware::Mercury => works::QUICKSILVER,
        chemifacta_economy::Ware::Vermilion => works::VERMILION,
        chemifacta_economy::Ware::Porcelain => works::PORCELAIN,
    }
}

/// What a sale of `item` puts on a ware's market: kg (caustic soda: its
/// pure NaOH) and the quality the market reads.
fn ware_goods(
    industry: &RegionalIndustry,
    ware: chemifacta_economy::Ware,
    item: &str,
) -> Result<(f64, std::collections::BTreeMap<String, f64>)> {
    Ok(match ware {
        chemifacta_economy::Ware::Glass => (
            industry.works_item_kg(item)?,
            industry.glass_grades().clone(),
        ),
        chemifacta_economy::Ware::Lime => (industry.works_item_kg(item)?, Default::default()),
        chemifacta_economy::Ware::BleachingPowder => {
            (industry.works_item_kg(item)?, industry.bleach_grades()?)
        }
        chemifacta_economy::Ware::Caustic => (industry.caustic_naoh_kg(item)?, Default::default()),
        chemifacta_economy::Ware::Glycerin => {
            let kg = industry.crude_glycerin_pure_kg()?;
            if kg <= 0.0 {
                return Err(PlanetError::Regional(
                    chemifacta_economy::regional::RegionalError::Works(
                        chemifacta_economy::regional::works::WorksRefusal::NoGlycerin,
                    ),
                ));
            }
            (kg, Default::default())
        }
        // PET1d.1: kerosene below the standard is kept apart, so all of the
        // lamp oil meets it.
        chemifacta_economy::Ware::LampOil => (
            held(industry, item, WorksRefusal::NoLampOil)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::ParaffinWax => (
            held(industry, item, WorksRefusal::NoParaffinWax)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Naphtha => (
            held(industry, item, WorksRefusal::NoNaphtha)?,
            Default::default(),
        ),
        // ORG1f: the paste sold by its alizarin.
        chemifacta_economy::Ware::Dye => {
            let kg = industry.alizarin_paste_dye_kg()?;
            if kg <= 0.0 {
                return Err(works_refusal(WorksRefusal::NoAlizarinPaste));
            }
            (kg, Default::default())
        }
        chemifacta_economy::Ware::RubberGoods => (
            held(industry, item, WorksRefusal::NoRubberGoods)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Ebonite => (
            held(industry, item, WorksRefusal::NoEbonite)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::PhenolicResin => (
            held(industry, item, WorksRefusal::NoPhenolicResin)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::CaseinPlastic => (
            held(industry, item, WorksRefusal::NoCaseinPlastic)?,
            Default::default(),
        ),
        // FERM1-2: the spirit is sold by its ethanol; wood spirit in it is
        // refused at the shipping inspection. The vinegar and the wood acid
        // are one item, sold by the pure acid.
        chemifacta_economy::Ware::Ethanol => {
            held(industry, item, WorksRefusal::NoEthanol)?;
            industry.inspect_ethanol_stock()?;
            (industry.ethanol_pure_kg()?, Default::default())
        }
        chemifacta_economy::Ware::AceticAcid => {
            held(industry, item, WorksRefusal::NoAceticAcid)?;
            (industry.acetic_pure_kg()?, Default::default())
        }
        chemifacta_economy::Ware::PressedYeast => (
            held(industry, item, WorksRefusal::NoPressedYeast)?,
            Default::default(),
        ),
        // FERM2-3: the pharmacopoeial wares are sold only when the whole stock
        // meets the standard (the buyer's test by its true composition); the
        // granulated sugar that does not fetches the raw sugar's share.
        chemifacta_economy::Ware::SalicylicAcid => {
            industry.inspect_pharma_stock(item, WorksRefusal::NoSalicylicAcidStock)?;
            (
                held(industry, item, WorksRefusal::NoSalicylicAcidStock)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::Aspirin => {
            industry.inspect_pharma_stock(item, WorksRefusal::NoAspirin)?;
            (
                held(industry, item, WorksRefusal::NoAspirin)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::Acetanilide => {
            industry.inspect_pharma_stock(item, WorksRefusal::NoAcetanilide)?;
            (
                held(industry, item, WorksRefusal::NoAcetanilide)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::Ether => {
            industry.inspect_pharma_stock(item, WorksRefusal::NoEther)?;
            (
                held(industry, item, WorksRefusal::NoEther)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::Chloroform => {
            industry.inspect_pharma_stock(item, WorksRefusal::NoChloroform)?;
            (
                held(industry, item, WorksRefusal::NoChloroform)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::GranulatedSugar => {
            let kg = held(industry, item, WorksRefusal::NoGranulatedSugar)?;
            let ratio = industry.sugar_price_ratio()?;
            (
                kg,
                std::collections::BTreeMap::from([(
                    chemifacta_economy::SUGAR_PRICE_RATIO.to_owned(),
                    ratio,
                )]),
            )
        }
        // FERM3: the shipping inspection; glue and preserved food carry their
        // share of the reference price.
        chemifacta_economy::Ware::AnimalGlue | chemifacta_economy::Ware::PreservedFood => {
            let none = if ware == chemifacta_economy::Ware::AnimalGlue {
                WorksRefusal::NoAnimalGlue
            } else {
                WorksRefusal::NoPreservedFood
            };
            industry.inspect_provision_stock(item, none)?;
            (
                held(industry, item, none)?,
                std::collections::BTreeMap::from([(
                    chemifacta_economy::SUGAR_PRICE_RATIO.to_owned(),
                    industry.provision_price_ratio(item)?,
                )]),
            )
        }
        chemifacta_economy::Ware::EdibleGelatin => {
            industry.inspect_provision_stock(item, WorksRefusal::NoEdibleGelatin)?;
            (
                held(industry, item, WorksRefusal::NoEdibleGelatin)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::Starch => {
            industry.inspect_provision_stock(item, WorksRefusal::NoStarchStock)?;
            (
                held(industry, item, WorksRefusal::NoStarchStock)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::RayonFiber => (
            held(industry, item, WorksRefusal::NoRayonFiber)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Cellophane => (
            held(industry, item, WorksRefusal::NoCellophane)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::RefinedCopper => (
            held(industry, item, WorksRefusal::NoRefinedCopper)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Bluestone => (
            held(industry, item, WorksRefusal::NoBluestone)?,
            Default::default(),
        ),
        // MET3a-2: the bullion is sold by weight; the silver in it is not
        // paid for (MET3b).
        chemifacta_economy::Ware::Lead => (
            held(industry, item, WorksRefusal::NoLeadBullion)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Litharge => (
            held(industry, item, WorksRefusal::NoLitharge)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Zinc => (
            held(industry, item, WorksRefusal::NoZinc)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Tin => (
            held(industry, item, WorksRefusal::NoTin)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Bronze => (
            held(industry, item, WorksRefusal::NoBronze)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Tinplate => (
            held(industry, item, WorksRefusal::NoTinplate)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Mercury => (
            held(industry, item, WorksRefusal::NoMercury)?,
            Default::default(),
        ),
        chemifacta_economy::Ware::Vermilion => (
            held(industry, item, WorksRefusal::NoVermilion)?,
            Default::default(),
        ),
        // GEO1d-5: porcelain by weight and the grades of its absorption.
        chemifacta_economy::Ware::Porcelain => (
            held(industry, item, WorksRefusal::NoPorcelain)?,
            industry.porcelain_grades().clone(),
        ),
        // ADV1e: sold only when the whole stock meets the buyers' standard
        // (the shipping inspection by its true composition).
        chemifacta_economy::Ware::Accumulator => {
            industry.inspect_adv1_stock(item, WorksRefusal::NoAccumulator)?;
            (
                held(industry, item, WorksRefusal::NoAccumulator)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::PhotoPaper => {
            industry.inspect_adv1_stock(item, WorksRefusal::NoPhotoPaper)?;
            (
                held(industry, item, WorksRefusal::NoPhotoPaper)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::SiliconMetal => {
            industry.inspect_adv1_stock(item, WorksRefusal::NoSiliconMetalStock)?;
            (
                held(industry, item, WorksRefusal::NoSiliconMetalStock)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::SiliconCarbide => {
            industry.inspect_adv1_stock(item, WorksRefusal::NoSiliconCarbideStock)?;
            (
                held(industry, item, WorksRefusal::NoSiliconCarbideStock)?,
                Default::default(),
            )
        }
        chemifacta_economy::Ware::Chlorosilane => {
            industry.inspect_adv1_stock(item, WorksRefusal::NoChlorosilane)?;
            (
                held(industry, item, WorksRefusal::NoChlorosilane)?,
                Default::default(),
            )
        }
        // NUC1e: the ore works' products are bought by their true composition;
        // the radium chloride is sold by its radium (the barium goes with it).
        chemifacta_economy::Ware::UraniumYellow => {
            industry.inspect_nuc1_stock(item, WorksRefusal::NoUraniumYellow)?;
            (industry.nuc1_sale_kg(item)?, Default::default())
        }
        chemifacta_economy::Ware::ThoriumNitrate => {
            industry.inspect_nuc1_stock(item, WorksRefusal::NoThoriumNitrate)?;
            (industry.nuc1_sale_kg(item)?, Default::default())
        }
        chemifacta_economy::Ware::RareEarthOxalate => {
            industry.inspect_nuc1_stock(item, WorksRefusal::NoRareEarthOxalate)?;
            (industry.nuc1_sale_kg(item)?, Default::default())
        }
        chemifacta_economy::Ware::RadiumChloride => {
            industry.inspect_nuc1_stock(item, WorksRefusal::NoRadiumChloride)?;
            (industry.nuc1_sale_kg(item)?, Default::default())
        }
        chemifacta_economy::Ware::Aluminium => {
            industry.inspect_adv1_stock(item, WorksRefusal::NoAluminium)?;
            (
                held(industry, item, WorksRefusal::NoAluminium)?,
                Default::default(),
            )
        }
    })
}

use chemifacta_economy::regional::works::WorksRefusal;

fn works_refusal(refusal: WorksRefusal) -> PlanetError {
    PlanetError::Regional(chemifacta_economy::regional::RegionalError::Works(refusal))
}

/// The kg of a warehouse item held, refused when there is none.
fn held(industry: &RegionalIndustry, item: &str, none: WorksRefusal) -> Result<f64> {
    let kg = industry.works_item_kg(item)?;
    if kg <= 0.0 {
        return Err(works_refusal(none));
    }
    Ok(kg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_core::brine_purification::PurificationMethod;

    #[test]
    fn purification_quote_and_build_round_trip_through_world_save() {
        let mut region = Region::generate(0x4348454d).unwrap();
        for report in chemifacta_industry::scenario::fully_surveyed_knowledge(&region)
            .unwrap()
            .reports()
        {
            region.apply_survey(report.clone()).unwrap();
        }
        let industry = RegionalIndustry::new(&mut region).unwrap();
        let city = region.truth().cities()[0].position;
        let site = industry
            .logistics()
            .network()
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        let mut economy = Economy::new(10).unwrap();
        economy.borrow("medium").unwrap();
        economy.borrow("large").unwrap();
        let mut world =
            World::from_single_region(PlanetConfig::bundled().unwrap(), region, industry, economy)
                .unwrap();

        let mut custom = PurificationSettings::bundled().unwrap();
        custom.lime_stoichiometric_ratio = 1.3;
        custom.soda_stoichiometric_ratio = 1.2;
        custom.settling_time_s = 54000.0;

        let quote = world
            .quote_factory_purification(
                HOME_REGION,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(custom),
            )
            .unwrap();
        assert_eq!(
            quote
                .settings
                .brine_purification
                .as_ref()
                .unwrap()
                .conditions,
            custom
        );

        let custom_id = world
            .build_factory_purification(
                HOME_REGION,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(custom),
            )
            .unwrap();

        let mut bypass = custom;
        bypass.method = PurificationMethod::Bypass;
        let bypass_id = world
            .build_factory_purification(
                HOME_REGION,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(bypass),
            )
            .unwrap();

        let bytes = world.save_json().unwrap();
        let reloaded = World::load_json(&bytes).unwrap();
        let factories = reloaded.region(HOME_REGION).unwrap().industry().factories();
        assert_eq!(
            factories[&custom_id]
                .brine_purification
                .as_ref()
                .unwrap()
                .conditions,
            custom
        );
        assert_eq!(
            factories[&bypass_id]
                .brine_purification
                .as_ref()
                .unwrap()
                .conditions,
            bypass
        );
    }
}

/// ECON5: a merchant's offer for raw goods in a warehouse.
#[derive(Debug, Clone, PartialEq)]
pub struct RawSaleQuote {
    /// The good's code (data/economy/raw-sales.toml).
    pub code: String,
    /// The element the price counts (None: the whole mass).
    pub element: Option<String>,
    /// The mass sold and what stays in the warehouse, kg.
    pub lot_kg: f64,
    pub left_kg: f64,
    /// The counted part of the mass sold, kg.
    pub counted_kg: f64,
    /// Silver before the freight, and the freight taken out of it.
    pub amount: u64,
    pub freight: u64,
    /// The price coefficient of the recent sales.
    pub coefficient: f64,
    /// Counted kg the merchant takes in a year, and still takes this year
    /// (before this sale).
    pub room_kg: f64,
    pub cap_kg: f64,
}

/// ECON5: less than a gram of room is none.
const RAW_ROOM_MIN_KG: f64 = 1e-3;

fn raw_quote(
    region: &Region,
    industry: &RegionalIndustry,
    economy: &Economy,
    number: RegionNumber,
    source: &RawSource,
) -> Result<RawSaleQuote> {
    let held = industry.raw_holding(source)?;
    let terms = economy.raw_terms_in(number, &held.code)?;
    let room = economy.raw_room_kg(number, &terms);
    if room < RAW_ROOM_MIN_KG {
        return Err(works_refusal(WorksRefusal::RawSoldOut));
    }
    if held.counted_kg <= 0.0 {
        return Err(works_refusal(WorksRefusal::RawNoValue));
    }
    let share = (room / held.counted_kg).min(1.0);
    let lot_kg = held.lot_kg * share;
    let counted_kg = (held.counted_kg * share).min(room);
    let offer = economy.raw_offer_in(number, &terms, lot_kg, counted_kg)?;
    if offer.amount == 0 {
        return Err(works_refusal(WorksRefusal::RawNoValue));
    }
    let freight = industry.raw_freight(region, source, lot_kg)?;
    if freight >= offer.amount {
        return Err(works_refusal(WorksRefusal::RawFreight));
    }
    Ok(RawSaleQuote {
        code: held.code,
        element: held.element,
        lot_kg,
        left_kg: (held.lot_kg - lot_kg).max(0.0),
        counted_kg,
        amount: offer.amount,
        freight,
        coefficient: offer.coefficient,
        room_kg: offer.room_kg,
        cap_kg: offer.cap_kg,
    })
}
