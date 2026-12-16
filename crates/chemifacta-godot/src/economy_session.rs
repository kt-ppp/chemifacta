//! Sandbox orchestration boundary. Only public economy/assay DTOs reach screens.
use crate::planet_view::PlanetNotice;
use crate::{
    lab_session::{LabSession, Session, dictionary, failure},
    notebook_session::NotebookSession,
    process_session::ProcessSession,
    world_session::WorldSession,
};
use chemifacta_core::ammonia_recovery::RecoveryConditions;
use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{Economy, EconomyError, InstitutionName, regional::RegionalIndustry};
use chemifacta_lab::{Operation, Vessel, VesselSpec};
use chemifacta_logistics::{FreightRequest, Grams, LogisticsState, NodeId, RouteMetric};
use chemifacta_planet::{HOME_REGION, World};
use chemifacta_research::{GameDateTime, Notebook, RecordId, RecordMetadata};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

use crate::world_session::SampleLedger;

pub(crate) mod acid;
pub(crate) mod adv_works;
pub(crate) mod aluminium_works;
pub(crate) mod ammonia_works;
pub(crate) mod background;
pub(crate) mod cellulose_works;
pub(crate) mod copper_works;
pub(crate) mod dyestuff_works;
pub(crate) mod electro_works;
pub(crate) mod explosives;
pub(crate) mod ferm_works;
pub(crate) mod great_works;
pub(crate) mod lead_works;
pub(crate) mod limestone;
pub(crate) mod mines;
pub(crate) mod nitric_works;
pub(crate) mod nuc_works;
pub(crate) mod petroleum;
pub(crate) mod petroleum_works;
pub(crate) mod purification;
pub(crate) mod regions;
pub(crate) mod research;
pub(crate) mod resin_works;
pub(crate) mod rubber_works;
pub(crate) mod salt;
pub(crate) mod samples;
pub(crate) mod silver_works;
pub(crate) mod transport;
pub(crate) mod works;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    /// NAME1: presentation metadata; absent at the default to preserve old bytes.
    #[serde(default, skip_serializing_if = "InstitutionName::is_default")]
    institution_name: InstitutionName,
    version: u32,
    /// LEDGER1b: kept after `version` so every economy file still starts with
    /// the version number, as older files and the legacy fixtures expect.
    #[serde(
        default = "chemifacta_core::ledger::current_stamp",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "chemifacta_core::ledger::deserialize_stamp"
    )]
    ledger: Option<chemifacta_core::ledger::LedgerStamp>,
    economy: Economy,
    product: Vessel,
    logistics_json: Option<String>,
    from: Option<NodeId>,
    to: Option<NodeId>,
    #[serde(default)]
    market_receipts: Vec<MarketReceipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    regional_json: Option<String>,
    #[serde(default)]
    regional_market_freight: Vec<MarketFreight>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    factory_recovery_history: Vec<FactoryRecoveryMeasurement>,
    /// R3c: the ammonia-route works' limestone readouts of their actual
    /// production days (absent when empty, so older saves keep their bytes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    factory_limestone_history: Vec<limestone::FactoryLimestoneMeasurement>,
    /// CH1b: readouts of the lead-chamber works' actual production days
    /// (absent when empty, so saves before CH1b keep their bytes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    factory_acid_history: Vec<acid::FactoryAcidMeasurement>,
    /// PROC5c: actual daily brine purification reagents used and sludge
    /// emitted on committed production days (absent when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    factory_purification_actual: Vec<purification::FactoryPurificationUsage>,
    /// W2: the whole planet (`World::save_json`) once it holds more than the
    /// founding region (another region, freight or planet knowledge). It then
    /// replaces `regional_json`. A planet with only region 1 is not written,
    /// so a one-region game saves exactly the pre-W2 document, and a pre-W2
    /// document loads through the W1 migration as "a planet with only region 1".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    planet_json: Option<String>,
    /// W3: held field samples of planet regions 2.. by region number (region
    /// 1's are in the WorldSession save). Saved beside the planet document;
    /// each ledger is validated against its region on load.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    region_samples: BTreeMap<u32, SampleLedger>,
    /// OPS1: why each factory did not produce on the last day, as saved codes
    /// by planet region and factory id (only factories with a reason). The
    /// screen builds the sentences from the catalog.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    factory_days: BTreeMap<u32, BTreeMap<u64, crate::regional_view::SavedFactoryDay>>,
    /// RT1b-1: laboratories, specimens and the research work queue, in its
    /// own versioned field after the others (the save keeps starting with
    /// its version, and the ledger stamp of LEDGER1b is not touched).
    /// Absent in a save from before RT1: `ensure_research` starts the
    /// institute on the save's day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    research_work: Option<chemifacta_economy::research::ResearchRuntime>,
}

fn home_region() -> u32 {
    HOME_REGION
}
fn is_home_region(region: &u32) -> bool {
    *region == HOME_REGION
}

/// Persisted instrument readouts from completed production days, never planned
/// performance. Original process streams and exact recovery are not retained.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FactoryRecoveryMeasurement {
    factory_id: u64,
    day: u64,
    /// W3.1: the planet region of the factory (absent: region 1, so saves
    /// written before W3.1 keep their bytes). Factory ids are per region.
    #[serde(default = "home_region", skip_serializing_if = "is_home_region")]
    region: u32,
    conditions: RecoveryConditions,
    feed_water_kg: f64,
    feed_ammonia_mol_per_kg_water: f64,
    recovery: chemifacta_lab::Measurement,
}

impl FactoryRecoveryMeasurement {
    fn aliquot(&self) -> String {
        if self.region == HOME_REGION {
            format!("factory-{}-day-{}", self.factory_id, self.day)
        } else {
            format!(
                "region-{}-factory-{}-day-{}",
                self.region, self.factory_id, self.day
            )
        }
    }
    fn view(&self) -> Value {
        json!({"factory_id":self.factory_id,"region":self.region,"start_day":self.day,"end_day":self.day,
            "recovery_fraction":self.recovery.value,"maximum_error":self.recovery.maximum_error,
            "display":crate::translation::format_source("RUST_ECONOMY_RECOVERY_HISTORY", &[("{:.2}", format!("{:.2}", self.recovery.value*100.0)), ("{}", format!("{}", self.day)), ("{}", format!("{}", self.day))])})
    }
    fn validate(&self, current_day: u64) -> Result<(), String> {
        self.conditions.validate().map_err(err)?;
        let m = &self.recovery;
        if self.factory_id == 0
            || self.region == 0
            || self.day == 0
            || self.day >= current_day
            || !self.feed_water_kg.is_finite()
            || self.feed_water_kg <= 0.0
            || !self.feed_ammonia_mol_per_kg_water.is_finite()
            || self.feed_ammonia_mol_per_kg_water <= 0.0
            || m.vessel != self.aliquot()
            || m.instrument != chemifacta_research::ammonia_recovery::FACTORY_RECOVERY
            || m.time_s != 86400.0
            || m.unit != chemifacta_lab::Unit::Fraction
            || !m.value.is_finite()
            || !(0.0..=1.0).contains(&m.value)
            || m.resolution != 0.001
            || m.maximum_error != 0.0005
            || m.standard_uncertainty != 0.001 / 12.0_f64.sqrt()
            || m.calibration != chemifacta_lab::Calibration::Calibrated
        {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MarketFreight {
    logistics_json: String,
    material: Vessel,
    /// W3: the region whose city the lot travels to (absent: region 1).
    #[serde(default = "home_region", skip_serializing_if = "is_home_region")]
    region: u32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MarketReceipt {
    component: String,
    mass_kg: f64,
    amount: u64,
    arrival_day: u64,
    #[serde(default, skip_serializing_if = "is_false")]
    exported: bool,
    /// W3: the region of the city that bought the lot (absent: region 1).
    #[serde(default = "home_region", skip_serializing_if = "is_home_region")]
    region: u32,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl State {
    fn new(seed: u64) -> Result<Self, String> {
        let economy = Economy::new(seed).map_err(econ_error)?;
        Ok(Self {
            research_work: Some(
                chemifacta_economy::research::ResearchRuntime::new(economy.day()).map_err(err)?,
            ),
            institution_name: InstitutionName::default(),
            ledger: Some(chemifacta_core::ledger::LedgerStamp::current()),
            version: 2,
            economy,
            product: Vessel::empty(VesselSpec::beaker(1e6)),
            logistics_json: None,
            from: None,
            to: None,
            market_receipts: Vec::new(),
            regional_json: None,
            regional_market_freight: Vec::new(),
            factory_recovery_history: Vec::new(),
            factory_limestone_history: Vec::new(),
            factory_acid_history: Vec::new(),
            factory_purification_actual: Vec::new(),
            planet_json: None,
            region_samples: BTreeMap::new(),
            factory_days: BTreeMap::new(),
        })
    }
    fn view(&self) -> Result<Value, String> {
        let mut view = serde_json::to_value(self.economy.player_view()).map_err(err)?;
        view["institution_name"] = json!(self.institution_name.as_str());
        view["market"] = serde_json::to_value(self.economy.market_view()).map_err(err)?;
        view["exports"] = serde_json::to_value(self.economy.export_view()).map_err(err)?;
        view["loan_quotes"] = serde_json::to_value(self.economy.loan_quotes()).map_err(err)?;
        view["labor_per_equipment_day"] = json!(self.economy.labor_quote(1).map_err(econ_error)?);
        view["ok"] = json!(true);
        view["today_balance"] = view["today_net"].clone();
        view["month_income"] = view["month"]["income"].clone();
        view["month_expenses"] = view["month"]["expenses"].clone();
        for order in view["orders"].as_array_mut().into_iter().flatten() {
            order["minimum_purity"] = order["minimum_mass_fraction"].clone();
        }
        view["warehouse_available"] = json!(!self.product.inventory.is_empty());
        view["latest_market_sale"] = serde_json::to_value(
            self.market_receipts
                .iter()
                .rev()
                .find(|r| !r.exported && r.arrival_day <= self.economy.day()),
        )
        .map_err(err)?;
        view["latest_export_sale"] = serde_json::to_value(
            self.market_receipts
                .iter()
                .rev()
                .find(|r| r.exported && r.arrival_day <= self.economy.day()),
        )
        .map_err(err)?;
        // W3: the newest arrived market and merchant sale of every region.
        let mut latest: BTreeMap<(u32, bool), &MarketReceipt> = BTreeMap::new();
        for r in &self.market_receipts {
            if r.arrival_day <= self.economy.day() {
                latest.insert((r.region, r.exported), r);
            }
        }
        view["latest_sales"] = latest
            .into_iter()
            .map(|((region, exported), r)| {
                let mut v = serde_json::to_value(r).map_err(err)?;
                v["region"] = json!(region);
                v["exported"] = json!(exported);
                Ok(v)
            })
            .collect::<Result<Vec<_>, String>>()?
            .into();
        // PERF4: the day and the lots on their way only; loading the whole
        // transport state for them took most of a `get_state`.
        if let Some(saved) = &self.logistics_json {
            let (day, in_transit) =
                LogisticsState::saved_summary(saved.as_bytes()).map_err(err)?;
            view["logistics_day"] = json!(day);
            view["shipments_in_transit"] = json!(in_transit);
        }
        let outbound = self
            .regional_market_freight
            .iter()
            .try_fold(0usize, |sum, f| {
                Ok::<_, String>(
                    sum + LogisticsState::saved_summary(f.logistics_json.as_bytes())
                        .map_err(err)?
                        .1,
                )
            })?;
        if outbound > 0 {
            view["shipments_in_transit"] =
                json!(view["shipments_in_transit"].as_u64().unwrap_or(0) + outbound as u64);
        }
        Ok(view)
    }
    fn validate(&self) -> Result<(), String> {
        if ![1, 2].contains(&self.version) || (self.version == 1 && self.regional_json.is_some()) {
            return Err(crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION").into());
        }
        // Region 1's samples are in the WorldSession; the others need a planet.
        if self
            .region_samples
            .iter()
            .any(|(&n, ledger)| n <= HOME_REGION || ledger.is_empty())
            || (!self.region_samples.is_empty() && self.planet_json.is_none() && self.version == 1)
        {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        self.economy.validate().map_err(econ_error)?;
        let current_day = self.economy.player_view().day;
        if let Some(research) = &self.research_work {
            research.validate(current_day).map_err(err)?;
        }
        // OPS1: reason codes describe a simulated day of a planet region.
        if self.factory_days.iter().any(|(&n, days)| {
            n == 0
                || days
                    .values()
                    .any(|d| d.day >= current_day || d.reasons.is_empty())
        }) {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        acid::validate_history(&self.factory_acid_history, current_day)?;
        limestone::validate_history(&self.factory_limestone_history, current_day)?;
        purification::validate_usage(&self.factory_purification_actual, current_day)?;
        let mut previous = None;
        for measurement in &self.factory_recovery_history {
            measurement.validate(current_day)?;
            let key = (measurement.day, measurement.region, measurement.factory_id);
            if previous.is_some_and(|old| old >= key) {
                return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
            }
            previous = Some(key);
        }
        if self
            .product
            .inventory
            .iter()
            .any(|n| !n.mol.is_finite() || n.mol < 0.0)
        {
            return Err(crate::translation::source("RUST_ECONOMY_ERROR_WAREHOUSE_SAVE").into());
        }
        if let Some(saved) = &self.logistics_json {
            let transport = LogisticsState::load_json(saved.as_bytes()).map_err(err)?;
            if transport.day() + 1 != self.economy.player_view().day
                || !self
                    .from
                    .is_some_and(|id| transport.network().nodes().contains_key(&id))
                || !self
                    .to
                    .is_some_and(|id| transport.network().nodes().contains_key(&id))
            {
                return Err(crate::translation::source("RUST_ECONOMY_ERROR_LOGISTICS_DAY").into());
            }
        }
        for freight in &self.regional_market_freight {
            let transport =
                LogisticsState::load_json(freight.logistics_json.as_bytes()).map_err(err)?;
            if transport.day() + 1 != self.economy.player_view().day
                || freight
                    .material
                    .inventory
                    .iter()
                    .any(|n| !n.mol.is_finite() || n.mol < 0.0)
            {
                return Err(crate::translation::source("RUST_ECONOMY_ERROR_LOGISTICS_DAY").into());
            }
        }
        self.view()?;
        Ok(())
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct EconomySession {
    state: Option<State>,
    regional: Option<RegionalIndustry>,
    regional_map: Option<crate::regional_view::RegionalMap>,
    /// The planet (W2). Its founding region is lent: region 1's M10 world
    /// lives in the WorldSession (samples and region screens use it), its M14
    /// runtime in `regional` and the institution economy in `state`. Every
    /// planet command and every day runs on the World assembled from this
    /// planet and those current parts (`planet_with`), and the parts are
    /// taken back out afterwards, so the World alone owns the daily order,
    /// the other regions, freight between regions, knowledge and the audit.
    planet: Option<World>,
    /// Planet events of recent days for the screen (not saved).
    notices: Vec<PlanetNotice>,
    /// T1b: region 1's world session (set when it is bound): its region
    /// gives the market lots of region 1 today's freight network.
    home_world: Option<Gd<WorldSession>>,
    /// T1b 「今日、荷が通った経路」: the market and merchant lots' freight on
    /// each link on the last advanced day, by planet region, with the link
    /// as their own freight states hold it. Display only; not saved (empty
    /// after loading, until the next day), like the regional day flows.
    market_flows: BTreeMap<u32, BTreeMap<chemifacta_logistics::LinkId, transport::MarketFlow>>,
    /// UI3: construction quotes being calculated off the main thread.
    quotes: crate::background::Tickets<Result<Value, String>>,
    /// UI3: the day being calculated off the main thread; while it is, every
    /// command that changes the world is refused (`background`).
    advancing: Option<background::PendingDay>,
    /// UI3: commands refused while a day was calculated (`take_refused`).
    refused: u32,
    /// UI3: the bench estimate being calculated off the main thread.
    estimating: Option<crate::background::Background<Result<Value, research::ResearchFailure>>>,
    /// MET1c-2: tool-panel estimates being calculated off the main thread.
    panel_estimates: crate::background::Tickets<Result<Value, research::ResearchFailure>>,
    /// UI3: a bench request whose start is being prepared, with its draft.
    preparing: Option<(crate::background::Background<()>, GString)>,
    base: Base<RefCounted>,
}
#[godot_api]
impl IRefCounted for EconomySession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            state: None,
            regional: None,
            regional_map: None,
            planet: None,
            notices: Vec::new(),
            home_world: None,
            market_flows: BTreeMap::new(),
            quotes: Default::default(),
            advancing: None,
            refused: 0,
            estimating: None,
            panel_estimates: crate::background::Tickets::default(),
            preparing: None,
            base,
        }
    }
}
#[godot_api]
impl EconomySession {
    #[func]
    fn start(&mut self, seed: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let state = State::new(u64::try_from(seed).map_err(err)?)?;
            let view = state.view()?;
            self.state = Some(state);
            self.regional = None;
            self.regional_map = None;
            self.planet = None;
            self.notices.clear();
            self.home_world = None;
            self.market_flows.clear();
            Ok(view)
        })())
    }
    #[func]
    fn configure_transport(&mut self, mut world: Gd<WorldSession>) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let (transport, from, to) = world.bind().sandbox_logistics()?;
            let population = world.bind().sandbox_market_population()?;
            let mut next = self.live()?.clone();
            let s = &mut next;
            // S1/S2 archives retain their original rules; new sessions bind the
            // market to this same trading city rather than a second world.
            if !s.economy.market_view().is_empty() {
                s.economy
                    .set_market_population(population)
                    .map_err(econ_error)?;
            }
            s.logistics_json =
                Some(String::from_utf8(transport.save_json().map_err(err)?).map_err(err)?);
            s.from = Some(from);
            s.to = Some(to);
            s.validate()?;
            let mut candidate_world = world.bind().world_snapshot()?;
            let runtime = new_game_runtime(&mut candidate_world.region)?;
            // W2: the new game is a planet whose region 1 is this region.
            let mut planet = single_region_planet(
                candidate_world.region.clone(),
                runtime.clone(),
                next.economy.clone(),
            )?;
            // ECON2b-1: a new game trades sulfuric acid and ammonia in the
            // merchant chemical markets from its first day.
            planet.ensure_chemical_markets().map_err(planet_error)?;
            // ECON4d: a new game's cities learn the new method of the basic
            // chemicals from the player's sales.
            planet.adopt_new_methods().map_err(planet_error)?;
            next.economy = planet.economy().clone();
            self.regional_map = Some(crate::regional_view::RegionalMap::new(
                &candidate_world.region,
            ));
            world.bind_mut().replace_world(candidate_world);
            self.regional = Some(runtime);
            self.planet = Some(planet);
            self.notices.clear();
            self.home_world = Some(world.clone());
            self.market_flows.clear();
            self.state = Some(next);
            self.player_view()
        })())
    }
    #[func]
    fn get_state(&self) -> VarDictionary {
        response(self.player_view())
    }
    /// PERF4: `{ok, day, funds, today_balance, arrears_total}`, the same
    /// values as in `get_state`, for the top bar every screen shows.
    #[func]
    fn bar_state(&self) -> VarDictionary {
        response((|| {
            let bar = self.live()?.economy.bar_view();
            Ok(json!({"ok": true, "day": bar.day, "funds": bar.funds,
                "today_balance": bar.today_net, "arrears_total": bar.arrears_total}))
        })())
    }
    #[func]
    fn set_institution_name(&mut self, name: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        // Parse before mutation: invalid input cannot alter the live save.
        let Ok(name) = InstitutionName::parse(&name.to_string()) else {
            return failure(
                "institution_name",
                crate::translation::source("RUST_ECONOMY_ERROR_INSTITUTION_NAME"),
            );
        };
        response((|| {
            self.live_mut()?.institution_name = name;
            self.player_view()
        })())
    }
    #[func]
    fn borrow_loan(&mut self, kind: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let loan = self
                .live_mut()?
                .economy
                .borrow(&kind.to_string())
                .map_err(econ_error)?;
            Ok(json!({"ok":true,"loan":loan,"state":self.player_view()?}))
        })())
    }
    #[func]
    fn repay_loan(&mut self, kind: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let report = self
                .live_mut()?
                .economy
                .repay_loan(&kind.to_string())
                .map_err(econ_error)?;
            Ok(
                json!({"ok":report.paid,"report":report,"error":{"kind":"sandbox","message":repayment_message(&report)},"state":self.player_view()?}),
            )
        })())
    }
    #[func]
    fn accept_order(&mut self, id: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            self.live_mut()?
                .economy
                .accept_order(&id.to_string())
                .map_err(econ_error)?;
            self.live()?.view()
        })())
    }
    #[func]
    fn decline_order(&mut self, id: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            self.live_mut()?
                .economy
                .decline_order(&id.to_string())
                .map_err(econ_error)?;
            self.live()?.view()
        })())
    }
    #[func]
    fn submit_order(
        &mut self,
        id: GString,
        mut lab: Gd<LabSession>,
        vessel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let mut next = self.live()?.clone();
            let warehouse = vessel == "warehouse";
            let mut runtime = self.regional.clone();
            let report;
            let lab_candidate = if warehouse {
                let component = next
                    .economy
                    .player_view()
                    .orders
                    .into_iter()
                    .find(|o| o.id == id.to_string())
                    .ok_or(crate::translation::source("RUST_ECONOMY_ERROR_ORDER"))?
                    .component;
                let material = if component == "Na2CO3" {
                    crate::regional_view::warehouse_vessel(runtime.as_ref().ok_or(
                        crate::translation::source("RUST_ECONOMY_ERROR_DELIVERY_VESSEL"),
                    )?)?
                } else {
                    next.product.clone()
                };
                report = next
                    .economy
                    .submit_order(&id.to_string(), &material)
                    .map_err(econ_error)?;
                if report.consume_submission {
                    if component == "Na2CO3" {
                        if let Some(runtime) = &mut runtime {
                            consume_product(
                                runtime,
                                chemifacta_economy::regional::FactoryProduct::SodaAsh,
                            )?;
                        }
                    } else {
                        next.product.inventory.clear();
                    }
                }
                None
            } else {
                let guard = lab.bind();
                // RT1b-2: a mirror of a specimen in research is not material.
                if guard.view_of().is_some() {
                    return Err(
                        crate::translation::source("RUST_ECONOMY_ERROR_LAB_CONNECTION").into(),
                    );
                }
                let session = guard.live_session().ok_or(crate::translation::source(
                    "RUST_ECONOMY_ERROR_LAB_CONNECTION",
                ))?;
                let material =
                    session
                        .vessel(&vessel.to_string())
                        .ok_or(crate::translation::source(
                            "RUST_ECONOMY_ERROR_DELIVERY_VESSEL",
                        ))?;
                report = next
                    .economy
                    .submit_order(&id.to_string(), material)
                    .map_err(econ_error)?;
                if report.consume_submission {
                    Some(
                        session
                            .delivery_candidate(&vessel.to_string())
                            .map_err(err)?,
                    )
                } else {
                    None
                }
            };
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
            let result = json!({"ok":true,"report":report.inspection,"credited_funds":report.credited_funds,"failure_messages":messages,"state":next.view()?});
            if let Some(candidate) = lab_candidate {
                lab.bind_mut().replace_session(candidate);
            }
            self.state = Some(next);
            self.regional = runtime;
            Ok(result)
        })())
    }
    #[func]
    fn execute_lab(&mut self, mut lab: Gd<LabSession>, input: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let input = input.to_string();
            if input.len() > 16384 || input.contains("__delivered__") {
                return Err(crate::translation::source("RUST_ECONOMY_ERROR_OPERATION").into());
            }
            let operation: Operation = serde_json::from_str(&input).map_err(err)?;
            let mut guard = lab.bind_mut();
            let current = guard.live_session_mut().ok_or(crate::translation::source(
                "RUST_ECONOMY_ERROR_LAB_CONNECTION",
            ))?;
            let mut economy = self.live()?.economy.clone();
            // Meter the requested dose and authorize its price first. LAB's
            // execute is itself transactional, so a failed operation commits
            // neither chemistry nor the staged ledger. No history replay is
            // needed for an ordinary reagent purchase.
            charge_reagents(&mut economy, current, &operation)?;
            let step = current.execute(operation).map_err(err)?;
            self.live_mut()?.economy = economy;
            let result = json!({"ok":true,"report":step.player_view(),"state":current.player_state().map_err(err)?});
            Ok(result)
        })())
    }
    #[func]
    fn run_template(
        &mut self,
        notebook: Gd<crate::notebook_session::NotebookSession>,
        id: i64,
        mut lab: Gd<LabSession>,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let guard = notebook.bind();
            let (operations, context) = guard.template_execution(id).map_err(|_| {
                crate::translation::source("RUST_ECONOMY_ERROR_PROCEDURE").to_string()
            })?;
            if operations.len() > 5000 {
                return Err(crate::translation::source("RUST_ECONOMY_ERROR_PROCEDURE").into());
            }
            let mut candidate = lab.bind().fresh_for_template(context).map_err(err)?;
            let mut economy = self.live()?.economy.clone();
            for operation in operations {
                charge_reagents(&mut economy, &candidate, &operation)?;
                candidate.execute(operation).map_err(err)?;
            }
            let result = json!({"ok":true,"state":candidate.player_state().map_err(err)?});
            lab.bind_mut().replace_session(candidate);
            self.live_mut()?.economy = economy;
            Ok(result)
        })())
    }
    #[func]
    fn charge_survey(&mut self) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            self.live_mut()?
                .economy
                .charge_survey()
                .map_err(econ_error)?;
            self.live()?.view()
        })())
    }
    #[func]
    fn charge_construction(&mut self, scale: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let scale = match scale.to_string().as_str() {
                "LAB" => chemifacta_process::Scale::Lab,
                "PILOT" => chemifacta_process::Scale::Pilot,
                "INDUSTRY" => chemifacta_process::Scale::Industry,
                _ => return Err(crate::translation::source("RUST_ECONOMY_ERROR_SCALE").into()),
            };
            self.live_mut()?
                .economy
                .charge_construction(
                    &chemifacta_process::Dimensions::preset(scale),
                    &chemifacta_process::ProcessModel::builtin().map_err(err)?,
                    crate::translation::saved::LEDGER_CONSTRUCTION,
                )
                .map_err(econ_error)?;
            self.live()?.view()
        })())
    }
    #[func]
    fn quote_equipment_change(&self, before: GString, after: GString) -> VarDictionary {
        response((|| {
            let amount = equipment_change_cost(
                &self.live()?.economy,
                &before.to_string(),
                &after.to_string(),
            )?;
            Ok(json!({"ok":true,"amount":amount}))
        })())
    }
    #[func]
    fn charge_equipment_change(&mut self, before: GString, after: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let difference = equipment_change_cost(
                &self.live()?.economy,
                &before.to_string(),
                &after.to_string(),
            )?;
            if difference > 0 {
                self.live_mut()?
                    .economy
                    .expense(
                        chemifacta_economy::LedgerCategory::Construction,
                        difference,
                        crate::translation::saved::LEDGER_CONSTRUCTION,
                    )
                    .map_err(econ_error)?;
            }
            self.live()?.view()
        })())
    }
    #[func]
    fn advance_day(
        &mut self,
        process: Option<Gd<ProcessSession>>,
        equipment_count: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let mut next = self.live()?.clone();
            let original = next.economy.clone();
            let mut produced = false;
            if let Some(process) = process {
                let production = process.bind().daily_product()?;
                let attempt = (|| {
                    let day = next
                        .economy
                        .advance_day(u64::try_from(equipment_count).map_err(err)?)
                        .map_err(econ_error)?;
                    if !day.labor_paid {
                        return Ok(day);
                    }
                    if production.fuel_kg > 0.0 {
                        next.economy
                            .charge_operating("fuel", production.fuel_kg)
                            .map_err(econ_error)?;
                    }
                    next.economy
                        .charge_operating("brine", production.brine_kg)
                        .map_err(econ_error)?;
                    if production.water_kg > 0.0 {
                        next.economy
                            .charge_operating("water", production.water_kg)
                            .map_err(econ_error)?;
                    }
                    // The steady-state feed crosses the purchased-material boundary.
                    // No lake withdrawal is invented without a world API for it.
                    Ok::<_, String>(day)
                })();
                if attempt.as_ref().is_ok_and(|r| r.labor_paid) {
                    merge(&mut next.product, &production.product)?;
                    produced = true;
                } else {
                    next.economy = original;
                    next.economy.advance_day(0).map_err(econ_error)?;
                }
            } else {
                next.economy
                    .advance_day(u64::try_from(equipment_count).map_err(err)?)
                    .map_err(econ_error)?;
            }
            if let Some(saved) = &next.logistics_json {
                let mut transport = LogisticsState::load_json(saved.as_bytes()).map_err(err)?;
                transport.advance_day().map_err(err)?;
                next.logistics_json =
                    Some(String::from_utf8(transport.save_json().map_err(err)?).map_err(err)?);
            }
            next.advance_research(None)?;
            let result = json!({"ok":true,"produced":produced,"state":next.view()?});
            self.state = Some(next);
            Ok(result)
        })())
    }
    #[func]
    fn market_quote(&self) -> VarDictionary {
        response((|| {
            let s = self.live()?;
            let quote = s
                .economy
                .market_quote("NaCl", &s.product)
                .map_err(econ_error)?;
            let (request, days) = transport_quote(s, quote.mass_kg.value)?;
            let transport =
                LogisticsState::load_json(s.logistics_json.as_ref().ok_or("transport")?.as_bytes())
                    .map_err(err)?;
            let cost = transport
                .network()
                .route(transport.catalog(), &request)
                .map_err(err)?
                .cost_microcredits
                .div_ceil(1_000_000);
            let mut value = serde_json::to_value(quote).map_err(err)?;
            value["transport_days"] = json!(days);
            value["transport_cost"] = json!(cost);
            value["ok"] = json!(true);
            Ok(value)
        })())
    }
    #[func]
    fn sell_market(&mut self) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let mut next = self.live()?.clone();
            let quote = next
                .economy
                .market_quote("NaCl", &next.product)
                .map_err(econ_error)?;
            let (request, days) = transport_quote(&next, quote.mass_kg.value)?;
            let mut transport = LogisticsState::load_json(
                next.logistics_json.as_ref().ok_or("transport")?.as_bytes(),
            )
            .map_err(err)?;
            transport
                .deposit(request.from, &request.cargo, request.amount)
                .map_err(err)?;
            let shipment = transport.dispatch(&request).map_err(err)?;
            let cost = transport.shipments()[&shipment]
                .quote
                .cost_microcredits
                .div_ceil(1_000_000);
            if cost > 0 {
                next.economy
                    .expense(
                        chemifacta_economy::LedgerCategory::Transport,
                        cost,
                        crate::translation::saved::LEDGER_TRANSPORT,
                    )
                    .map_err(econ_error)?;
            }
            let sale = next
                .economy
                .sell_to_market_with_transport_days("NaCl", &next.product, days)
                .map_err(econ_error)?;
            next.market_receipts.push(MarketReceipt {
                component: sale.quote.component.clone(),
                mass_kg: sale.quote.mass_kg.value,
                amount: sale.quote.amount,
                arrival_day: sale.settlement_day,
                exported: false,
                region: HOME_REGION,
            });
            next.logistics_json =
                Some(String::from_utf8(transport.save_json().map_err(err)?).map_err(err)?);
            next.product.inventory.clear();
            let result =
                json!({"ok":true,"quote":sale.quote,"shipment":shipment,"state":next.view()?});
            self.state = Some(next);
            Ok(result)
        })())
    }
    #[func]
    fn bind_regional_world(&mut self, mut world: Gd<WorldSession>) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let mut snapshot = world.bind().world_snapshot()?;
            let mut regional = self.regional.clone();
            let mut planet = self.planet.clone();
            if regional.is_none() {
                let live = self.live()?;
                if let Some(restored) = restore_planet(live, &snapshot.region)? {
                    regional = Some(
                        restored
                            .region(HOME_REGION)
                            .map_err(planet_error)?
                            .industry()
                            .clone(),
                    );
                    planet = Some(restored);
                } else if snapshot.region.water_is_delegated() {
                    return Err(crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION").into());
                } else if self.live()?.version == 1 {
                    regional =
                        Some(RegionalIndustry::new(&mut snapshot.region).map_err(regional_error)?);
                }
            }
            if let Some(runtime) = &regional {
                runtime.validate(&snapshot.region).map_err(regional_error)?;
                if runtime.industrial_ore_extracted() != &snapshot.industrial_ore {
                    return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
                }
            }
            snapshot.validate_samples()?;
            if planet.is_none()
                && let Some(runtime) = &regional
            {
                planet = Some(single_region_planet(
                    snapshot.region.clone(),
                    runtime.clone(),
                    self.live()?.economy.clone(),
                )?);
            }
            // W3: planet saves from before W3 open their missing city markets,
            // and other regions' held samples must match their regions.
            let mut economy = None;
            if let Some(planet) = &mut planet {
                if planet.ensure_city_markets().map_err(planet_error)? {
                    economy = Some(planet.economy().clone());
                }
                for (&n, ledger) in &self.live()?.region_samples {
                    regions::region_world(planet, n, ledger.clone())?.validate_samples()?;
                }
            } else if !self.live()?.region_samples.is_empty() {
                return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
            }
            // RT1b-1: research stations of a save from before RT1 get their
            // laboratories now (none of their days is paid back).
            let mut research = self.live()?.clone();
            if let Some(planet) = &planet {
                research.sync_research_laboratories(planet)?;
            }
            self.regional_map = Some(crate::regional_view::RegionalMap::new(&snapshot.region));
            world.bind_mut().replace_world(snapshot);
            self.regional = regional;
            self.planet = planet;
            self.notices.clear();
            self.home_world = Some(world.clone());
            self.market_flows.clear();
            let live = self.live_mut()?;
            if let Some(economy) = economy {
                live.economy = economy;
            }
            live.version = 2;
            live.research_work = research.research_work;
            // The planet now lives in `planet`; drop the stale archive text.
            live.planet_json = None;
            self.player_view()
        })())
    }
    #[func]
    fn get_regional_state(&self) -> VarDictionary {
        response(crate::regional_view::industry_view(
            self.regional.as_ref(),
            &self
                .live()
                .map(|s| s.product.clone())
                .unwrap_or_else(|_| Vessel::empty(VesselSpec::beaker(1e6))),
            self.live()
                .ok()
                .and_then(|s| s.factory_days.get(&HOME_REGION)),
        ))
    }

    /// Actual UI projection: design capacity is public, planned consumption and
    /// operating costs are withheld until this factory has really produced.
    #[func]
    fn get_regional_state_known(&self) -> VarDictionary {
        response((|| {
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
            purification::add_actual(&mut view, &state.factory_purification_actual, HOME_REGION);
            Ok(view)
        })())
    }

    #[func]
    fn record_factory_recovery(&self, mut notebook: Gd<NotebookSession>) -> VarDictionary {
        response((|| {
            let mut note = notebook.bind().notebook().clone();
            let records =
                import_factory_measurements(&self.live()?.factory_recovery_history, &mut note)?;
            // R3c: 「工場の実績（石灰石）」 at the same time, by the same rule.
            let limestone_records = limestone::import_limestone_measurements(
                &self.live()?.factory_limestone_history,
                &mut note,
            )?;
            let history: Vec<_> = self
                .live()?
                .factory_recovery_history
                .iter()
                .map(FactoryRecoveryMeasurement::view)
                .collect();
            let limestone_history: Vec<_> = self
                .live()?
                .factory_limestone_history
                .iter()
                .map(limestone::FactoryLimestoneMeasurement::view)
                .collect();
            notebook.bind_mut().commit_recovery_notebook(note);
            Ok(
                json!({"ok":true,"imported_count":records.len(),"records":records,"recovery_history":history,
                    "limestone_imported_count":limestone_records.len(),"limestone_records":limestone_records,
                    "limestone_history":limestone_history}),
            )
        })())
    }
    #[func]
    fn quote_factory(
        &self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        recovery: f64,
    ) -> VarDictionary {
        self.quote_factory_scaled(world, candidate, method, recovery, 1.0)
    }
    #[func]
    fn quote_factory_scaled(
        &self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        recovery: f64,
        capacity_factor: f64,
    ) -> VarDictionary {
        response((|| {
            let mut snapshot = world.bind().world_snapshot()?;
            let runtime = match &self.regional {
                Some(runtime) => runtime.clone(),
                None => RegionalIndustry::new(&mut snapshot.region).map_err(regional_error)?,
            };
            let (route, settings) = factory_settings(&method.to_string(), recovery)?;
            let planet = single_region_planet(
                snapshot.region.clone(),
                runtime,
                self.live()?.economy.clone(),
            )?;
            let quote = planet
                .quote_factory_known(
                    chemifacta_planet::HOME_REGION,
                    NodeId(u32::try_from(candidate).map_err(err)?),
                    route,
                    settings,
                    chemifacta_economy::regional::FactorySize::Pilot,
                    capacity_factor,
                    None,
                    None,
                )
                .map_err(planet_error)?;
            Ok(crate::regional_view::known_quote_view(
                &quote,
                self.live()?.economy.player_view().day,
                &snapshot.region,
            ))
        })())
    }
    #[func]
    fn build_factory(
        &mut self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        recovery: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.build_factory_scaled(world, candidate, method, recovery, 1.0)
    }
    #[func]
    fn build_factory_scaled(
        &mut self,
        mut world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        recovery: f64,
        capacity_factor: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let mut snapshot = world.bind().world_snapshot()?;
            let mut next = self.live()?.clone();
            let runtime = match &self.regional {
                Some(runtime) => runtime.clone(),
                None => RegionalIndustry::new(&mut snapshot.region).map_err(regional_error)?,
            };
            let (route, settings) = factory_settings(&method.to_string(), recovery)?;
            let mut planet =
                self.planet_with(snapshot.region.clone(), runtime, next.economy.clone())?;
            let id = planet
                .build_factory(
                    chemifacta_planet::HOME_REGION,
                    NodeId(u32::try_from(candidate).map_err(err)?),
                    route,
                    settings,
                    chemifacta_economy::regional::FactorySize::Pilot,
                    capacity_factor,
                )
                .map_err(planet_error)?;
            let (region, runtime, economy) = home_parts(&planet)?;
            snapshot.region = region;
            next.economy = economy;
            let start_day = runtime.factories()[&id].start_day;
            snapshot.industrial_ore = runtime.industrial_ore_extracted().clone();
            snapshot.validate_samples()?;
            world.bind_mut().replace_world(snapshot);
            self.state = Some(next);
            self.regional = Some(runtime);
            self.planet = Some(planet);
            Ok(json!({"ok":true,"factory_id":id,"start_day":start_day,"state":self.player_view()?}))
        })())
    }
    #[func]
    fn quote_factory_conditions(
        &self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
    ) -> VarDictionary {
        response((|| {
            let mut snapshot = world.bind().world_snapshot()?;
            let runtime = match &self.regional {
                Some(runtime) => runtime.clone(),
                None => RegionalIndustry::new(&mut snapshot.region).map_err(regional_error)?,
            };
            let (route, settings) =
                factory_conditions(&method.to_string(), &conditions_json.to_string())?;
            let planet = single_region_planet(
                snapshot.region.clone(),
                runtime,
                self.live()?.economy.clone(),
            )?;
            let quote = planet
                .quote_factory_known(
                    chemifacta_planet::HOME_REGION,
                    NodeId(u32::try_from(candidate).map_err(err)?),
                    route,
                    settings,
                    chemifacta_economy::regional::FactorySize::Pilot,
                    capacity_factor,
                    None,
                    None,
                )
                .map_err(planet_error)?;
            Ok(crate::regional_view::known_quote_view(
                &quote,
                self.live()?.economy.player_view().day,
                &snapshot.region,
            ))
        })())
    }

    #[func]
    fn quote_factory_known(
        &self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
    ) -> VarDictionary {
        self.quote_known_intake(
            world,
            candidate,
            method,
            conditions_json,
            capacity_factor,
            notebook,
            None,
        )
    }
    /// `quote_factory_known` with the water intake (OPS1; None: default).
    #[allow(clippy::too_many_arguments)] // The quote inputs plus the intake.
    pub(crate) fn quote_known_intake(
        &self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
        intake: Option<NodeId>,
    ) -> VarDictionary {
        self.quote_known_with_purification(
            world,
            candidate,
            method,
            conditions_json,
            None,
            capacity_factor,
            notebook,
            intake,
        )
    }
    /// `quote_known_intake` with player-chosen `PurificationSettings` (PROC5c).
    #[allow(clippy::too_many_arguments)] // The quote inputs plus purification settings.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn quote_known_with_purification(
        &self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        purification: Option<chemifacta_core::brine_purification::PurificationSettings>,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
        intake: Option<NodeId>,
    ) -> VarDictionary {
        self.quote_known_with_purification_salt(
            world,
            candidate,
            method,
            conditions_json,
            purification,
            false,
            capacity_factor,
            notebook,
            intake,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn quote_known_with_purification_salt(
        &self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        purification: Option<chemifacta_core::brine_purification::PurificationSettings>,
        dissolved_salt: bool,
        capacity_factor: f64,
        notebook: Gd<NotebookSession>,
        intake: Option<NodeId>,
    ) -> VarDictionary {
        response(
            self.home_quote_job(
                &world,
                candidate,
                &method.to_string(),
                &conditions_json.to_string(),
                purification,
                dissolved_salt,
                capacity_factor,
                &notebook,
                intake,
            )
            .and_then(|job| job()),
        )
    }
    /// UI3: the home region's construction quote as a job: the inputs are
    /// read on the main thread, the quote is calculated by `job()` (here, or
    /// off the main thread by `start_quote_*`: the same function).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn home_quote_job(
        &self,
        world: &Gd<WorldSession>,
        candidate: i64,
        method: &str,
        conditions_json: &str,
        purification: Option<chemifacta_core::brine_purification::PurificationSettings>,
        dissolved_salt: bool,
        capacity_factor: f64,
        notebook: &Gd<NotebookSession>,
        intake: Option<NodeId>,
    ) -> Result<background::Job, String> {
        let mut snapshot = world.bind().world_snapshot()?;
        let runtime = match &self.regional {
            Some(runtime) => runtime.clone(),
            None => RegionalIndustry::new(&mut snapshot.region).map_err(regional_error)?,
        };
        let (route, settings) = factory_conditions(method, conditions_json)?;
        let conditions = settings
            .ammonia_recovery_conditions
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        let planet = self.planet_with(
            snapshot.region.clone(),
            runtime,
            self.live()?.economy.clone(),
        )?;
        let day = self.live()?.economy.player_view().day;
        let prediction = crate::industry_session::known_recovery_prediction(
            notebook.bind().notebook(),
            &conditions,
        );
        let region = snapshot.region;
        Ok(Box::new(move || {
            let quote = planet
                .quote_factory_known_with_salt(
                    chemifacta_planet::HOME_REGION,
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
            Ok(known_factory_quote(&quote, day, prediction, &region))
        }))
    }
    #[func]
    fn build_factory_conditions(
        &mut self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.build_conditions_intake(
            world,
            candidate,
            method,
            conditions_json,
            capacity_factor,
            None,
        )
    }
    /// `build_factory_conditions` with the water intake (OPS1).
    pub(crate) fn build_conditions_intake(
        &mut self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        capacity_factor: f64,
        intake: Option<NodeId>,
    ) -> VarDictionary {
        self.build_conditions_with_purification(
            world,
            candidate,
            method,
            conditions_json,
            None,
            capacity_factor,
            intake,
        )
    }
    /// `build_conditions_intake` with player-chosen `PurificationSettings` (PROC5c).
    #[allow(clippy::too_many_arguments)] // The build inputs plus purification settings.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_conditions_with_purification(
        &mut self,
        world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        purification: Option<chemifacta_core::brine_purification::PurificationSettings>,
        capacity_factor: f64,
        intake: Option<NodeId>,
    ) -> VarDictionary {
        self.build_conditions_with_purification_salt(
            world,
            candidate,
            method,
            conditions_json,
            purification,
            false,
            capacity_factor,
            intake,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_conditions_with_purification_salt(
        &mut self,
        mut world: Gd<WorldSession>,
        candidate: i64,
        method: GString,
        conditions_json: GString,
        purification: Option<chemifacta_core::brine_purification::PurificationSettings>,
        dissolved_salt: bool,
        capacity_factor: f64,
        intake: Option<NodeId>,
    ) -> VarDictionary {
        response((|| {
            let mut snapshot = world.bind().world_snapshot()?;
            let mut next = self.live()?.clone();
            let runtime = match &self.regional {
                Some(runtime) => runtime.clone(),
                None => RegionalIndustry::new(&mut snapshot.region).map_err(regional_error)?,
            };
            let (route, settings) =
                factory_conditions(&method.to_string(), &conditions_json.to_string())?;
            let mut planet =
                self.planet_with(snapshot.region.clone(), runtime, next.economy.clone())?;
            let id = planet
                .build_factory_purification_with_salt(
                    chemifacta_planet::HOME_REGION,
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
            let (region, runtime, economy) = home_parts(&planet)?;
            snapshot.region = region;
            next.economy = economy;
            let start_day = runtime.factories()[&id].start_day;
            snapshot.industrial_ore = runtime.industrial_ore_extracted().clone();
            snapshot.validate_samples()?;
            world.bind_mut().replace_world(snapshot);
            self.state = Some(next);
            self.regional = Some(runtime);
            self.planet = Some(planet);
            Ok(json!({"ok":true,"factory_id":id,"start_day":start_day,"state":self.player_view()?}))
        })())
    }
    #[func]
    fn request_regional_survey(
        &mut self,
        mut world: Gd<WorldSession>,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let mut snapshot = world.bind().world_snapshot()?;
            let mut next = self.live()?.clone();
            let mut runtime = self
                .regional
                .clone()
                .ok_or(crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION"))?;
            // RES3a: the exact solutes of a water sample.
            let mut solutes = None;
            snapshot.request_survey_with(x_m, z_m, true, |region, position, liters| {
                let (parcel, drawn) = runtime
                    .extract_surface_water_solutes(region, position, liters)
                    .map_err(regional_error)?;
                solutes = Some(drawn);
                region.surface_water_sample(position, parcel).map_err(err)
            })?;
            if let Some(solutes) = solutes {
                snapshot.set_last_sample_solutes(solutes)?;
            }
            if let Some(ore) = snapshot.last_sample_ore()? {
                runtime.record_ore_survey(&ore).map_err(regional_error)?;
            }
            next.economy.charge_survey().map_err(econ_error)?;
            runtime.validate(&snapshot.region).map_err(regional_error)?;
            snapshot.validate_samples()?;
            world.bind_mut().replace_world(snapshot);
            self.state = Some(next);
            self.regional = Some(runtime);
            world.bind().public_view()
        })())
    }
    #[func]
    fn advance_regional_day(
        &mut self,
        mut world: Gd<WorldSession>,
        process: Option<Gd<ProcessSession>>,
        equipment_count: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let inputs = self.day_inputs(&world, process, equipment_count)?;
            let outcome = background::compute_day(inputs)?;
            self.commit_day(&mut world, outcome, true)
        })())
    }
    #[func]
    fn environment_view(&self, mode: GString) -> VarDictionary {
        response((|| {
            let runtime = self
                .regional
                .as_ref()
                .ok_or(crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION"))?;
            crate::regional_view::environment_view(
                runtime,
                self.regional_map
                    .as_ref()
                    .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?,
                &mode.to_string(),
            )
        })())
    }
    #[func]
    fn market_quote_component(&self, component: GString) -> VarDictionary {
        response((|| {
            let runtime = self
                .regional
                .as_ref()
                .ok_or(crate::translation::source("RUST_ECONOMY_ERROR_DRY_PRODUCT"))?;
            regional_quote(
                self.live()?,
                runtime,
                &self.home_region()?,
                self.regional_map
                    .as_ref()
                    .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?,
                HOME_REGION,
                &component.to_string(),
                false,
            )
        })())
    }
    #[func]
    fn sell_market_component(&mut self, component: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.sell_regional_component(component, false)
    }

    #[func]
    fn export_quote_component(&self, component: GString) -> VarDictionary {
        response((|| {
            let runtime = self
                .regional
                .as_ref()
                .ok_or(crate::translation::source("RUST_ECONOMY_ERROR_DRY_PRODUCT"))?;
            regional_quote(
                self.live()?,
                runtime,
                &self.home_region()?,
                self.regional_map
                    .as_ref()
                    .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?,
                HOME_REGION,
                &component.to_string(),
                true,
            )
        })())
    }

    #[func]
    fn sell_export_component(&mut self, component: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        self.sell_regional_component(component, true)
    }

    fn sell_regional_component(&mut self, component: GString, exported: bool) -> VarDictionary {
        response((|| {
            let runtime = self
                .regional
                .clone()
                .ok_or(crate::translation::source("RUST_ECONOMY_ERROR_DRY_PRODUCT"))?;
            let mut next = self.live()?.clone();
            let (runtime, result) = regional_sale(
                &mut next,
                runtime,
                &self.home_region()?,
                self.regional_map
                    .as_ref()
                    .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?,
                HOME_REGION,
                &component.to_string(),
                exported,
            )?;
            self.state = Some(next);
            self.regional = Some(runtime);
            Ok(result)
        })())
    }

    /// The economy document without the region-1 world. Only a planet that
    /// still has only region 1 can be written this way (the pre-W2 document);
    /// a larger planet needs `export_workspace_json` with the WorldSession.
    #[func]
    fn export_json(&self) -> VarDictionary {
        response((|| {
            if self.planet.as_ref().is_some_and(|p| !single_region(p)) {
                return Err("planet export needs the region-1 world session".into());
            }
            let mut state = self.live()?.clone();
            state.validate()?;
            if let Some(runtime) = &self.regional {
                state.regional_json = Some(
                    String::from_utf8(runtime.save_json().map_err(regional_error)?).map_err(err)?,
                );
            }
            Ok(json!({"ok":true,"json":serde_json::to_string(&state).map_err(err)?}))
        })())
    }
    /// Workspace save (W2): the economy document with the whole planet once it
    /// holds more than region 1. Restore with `restore_json` and then
    /// `bind_regional_world` with the saved WorldSession.
    #[func]
    fn export_workspace_json(&self, world: Gd<WorldSession>) -> VarDictionary {
        response((|| {
            let mut state = self.live()?.clone();
            state.validate()?;
            let planet = match &self.planet {
                Some(planet) if !single_region(planet) => Some(planet),
                _ => None,
            };
            if planet.is_some() {
                let snapshot = world.bind().world_snapshot()?;
                let runtime = self
                    .regional
                    .clone()
                    .ok_or(crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION"))?;
                let planet = self.planet_with(snapshot.region, runtime, state.economy.clone())?;
                state.planet_json = Some(
                    String::from_utf8(planet.save_json().map_err(planet_error)?).map_err(err)?,
                );
                state.regional_json = None;
            } else if let Some(runtime) = &self.regional {
                state.regional_json = Some(
                    String::from_utf8(runtime.save_json().map_err(regional_error)?).map_err(err)?,
                );
            }
            Ok(json!({"ok":true,"json":serde_json::to_string(&state).map_err(err)?}))
        })())
    }
    #[func]
    fn restore_json(&mut self, input: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        response((|| {
            let input = input.to_string();
            if input.len() > 128 * 1024 * 1024 {
                return Err(crate::translation::source("RUST_COMMON_ERROR_SAVE_LIMIT").into());
            }
            let mut next: State = serde_json::from_str(&input).map_err(|_| {
                crate::translation::source("RUST_ECONOMY_ERROR_SAVE_FORMAT").to_string()
            })?;
            next.validate()?;
            next.ensure_research()?;
            // Specimens and running jobs replay from their fixed inputs.
            let mut finished = 0;
            if let Some(research) = &mut next.research_work {
                research.validate_deep(next.economy.day()).map_err(err)?;
                // RT2: the hand work an older save left running ends today.
                finished = research.finish_same_day().map_err(err)?;
            }
            let mut view = next.view()?;
            if finished > 0 {
                next.validate()?;
                view["research_finished"] = json!(finished);
            }
            self.state = Some(next);
            self.regional = None;
            self.regional_map = None;
            // The planet is read with the region-1 world in bind_regional_world.
            self.planet = None;
            self.notices.clear();
            self.home_world = None;
            self.market_flows.clear();
            Ok(view)
        })())
    }
}
fn player_view_from(state: &State, regional: Option<&RegionalIndustry>) -> Result<Value, String> {
    let mut view = state.view()?;
    let industry = crate::regional_view::industry_view(regional, &state.product, None)?;
    view["regional_enabled"] =
        json!(regional.is_some() || state.regional_json.is_some() || state.planet_json.is_some());
    view["warehouse"] = industry["warehouse"].clone();
    view["warehouse_available"] = json!(
        !state.product.inventory.is_empty()
            || !industry["warehouse"].as_array().is_none_or(Vec::is_empty)
    );
    Ok(view)
}

impl EconomySession {
    fn player_view(&self) -> Result<Value, String> {
        player_view_from(self.live()?, self.regional.as_ref())
    }
    fn live(&self) -> Result<&State, String> {
        self.state
            .as_ref()
            .ok_or(crate::translation::source("RUST_ECONOMY_ERROR_NOT_STARTED").into())
    }
    fn live_mut(&mut self) -> Result<&mut State, String> {
        self.state
            .as_mut()
            .ok_or(crate::translation::source("RUST_ECONOMY_ERROR_NOT_STARTED").into())
    }
}
/// W2 planet commands. Each runs on the planet assembled with region 1's
/// current parts and keeps the result only when the whole command succeeds.
#[godot_api(secondary)]
impl EconomySession {
    /// Planet map, region panels, routes and freight in transit (codes,
    /// numbers and names; the screen writes the sentences).
    #[func]
    fn planet_state(&self, world: Gd<WorldSession>) -> VarDictionary {
        planet_response((|| {
            let planet = self.assembled(&world)?;
            Ok(crate::planet_view::planet_view(&planet, &self.notices)?)
        })())
    }
    /// 踏査隊を送る: pays now; the coarse report arrives on the arrival day.
    #[func]
    fn send_expedition(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            let n = region_number(region)?;
            let e = planet
                .send_expedition(n)
                .map_err(crate::planet_view::refusal)?;
            Ok(json!({"region": n, "departure_day": e.departure_day,
                "arrival_day": e.arrival_day, "cost": e.cost_silver}))
        }))
    }
    /// 拠点を置く: generates the region on its first base (deterministic).
    #[func]
    fn establish_base(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            let n = region_number(region)?;
            let kind: chemifacta_planet::BaseKind =
                serde_json::from_value(json!(kind.to_string())).map_err(err)?;
            let cost = planet
                .quote_base(n, kind)
                .map_err(crate::planet_view::refusal)?;
            let base = planet
                .establish(n, kind)
                .map_err(crate::planet_view::refusal)?;
            Ok(json!({"region": n, "kind": kind, "day": base.day, "cost": cost}))
        }))
    }
    /// 「{日数} 日で届きます。輸送費 {費用} 銀。」 for a lot (not sent).
    #[func]
    fn quote_shipment(
        &self,
        world: Gd<WorldSession>,
        from: i64,
        to: i64,
        kind: GString,
        source: GString,
        kg: f64,
    ) -> VarDictionary {
        planet_response((|| {
            let planet = self.assembled(&world)?;
            let request = ShipmentRequest::new(&planet, from, to, &kind, &source, kg)?;
            request.quote(&planet)
        })())
    }
    /// 別の地域へ送る: the lot leaves the source warehouse today and enters
    /// the destination depot on its arrival day; freight is booked now.
    #[func]
    fn send_shipment(
        &mut self,
        world: Gd<WorldSession>,
        from: i64,
        to: i64,
        kind: GString,
        source: GString,
        kg: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            let request = ShipmentRequest::new(planet, from, to, &kind, &source, kg)?;
            let mut value = request.quote(planet)?;
            let id = planet
                .send(
                    request.from,
                    request.to,
                    request.kind,
                    request.source.clone(),
                    request.kg,
                )
                .map_err(crate::planet_view::refusal)?;
            let lot = &planet.network().shipments()[&id];
            value["shipment"] = json!(id);
            value["kg"] = json!(lot.micrograms().map_err(err)? as f64 / 1e9);
            Ok(value)
        }))
    }
    /// 「定期便にする」: the good of `source` goes from `from` to `to` every
    /// day by `rule` ("daily": send `kg` a day; "above": send what is over
    /// `kg`; "great_work": only what the chosen great work lacks, `kg` not
    /// read).
    #[func]
    #[allow(clippy::too_many_arguments)] // The screen's fields.
    fn add_standing_shipment(
        &mut self,
        world: Gd<WorldSession>,
        from: i64,
        to: i64,
        kind: GString,
        source: GString,
        rule: GString,
        kg: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            let from = region_number(from)?;
            let to = region_number(to)?;
            let kind = crate::planet_view::parse_route(&kind.to_string())?;
            let source: chemifacta_economy::regional::ShipmentSource =
                serde_json::from_str(&source.to_string()).map_err(err)?;
            if !(0.0..1e12).contains(&kg) {
                return Err(err("shipment amount").into());
            }
            let grams = (kg * 1000.0).round() as u64;
            let rule = match rule.to_string().as_str() {
                "daily" => chemifacta_planet::StandingRule::Daily { grams },
                "above" => chemifacta_planet::StandingRule::Above { grams },
                "great_work" => chemifacta_planet::StandingRule::GreatWork {
                    work: planet
                        .great_works()
                        .and_then(|g| g.selected.clone())
                        .ok_or_else(|| err("no great work chosen"))?,
                },
                _ => return Err(err("standing rule").into()),
            };
            let id = planet
                .add_standing_shipment(from, to, kind, &source, rule)
                .map_err(crate::planet_view::refusal)?;
            Ok(json!({"id": id}))
        }))
    }
    /// 「止める」「再開する」
    #[func]
    fn set_standing_paused(
        &mut self,
        world: Gd<WorldSession>,
        id: i64,
        paused: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            planet
                .set_standing_paused(u64::try_from(id).map_err(err)?, paused)
                .map_err(crate::planet_view::refusal)?;
            Ok(json!({"id": id}))
        }))
    }
    /// 「消す」
    #[func]
    fn remove_standing_shipment(&mut self, world: Gd<WorldSession>, id: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            planet
                .remove_standing_shipment(u64::try_from(id).map_err(err)?)
                .map_err(crate::planet_view::refusal)?;
            Ok(json!({"id": id}))
        }))
    }
    /// Screen state only (which region the player looks at); no simulation
    /// step reads it. Saved with the planet.
    #[func]
    fn set_displayed_region(&mut self, region: i64) -> VarDictionary {
        planet_response((|| {
            let n = region_number(region)?;
            let planet = self.planet.as_mut().ok_or_else(|| {
                crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION").to_string()
            })?;
            planet
                .set_displayed(Some(n))
                .map_err(crate::planet_view::refusal)?;
            Ok(json!({"ok": true, "displayed": n}))
        })())
    }
    /// Planet material balance (all regions and lots in transit).
    #[func]
    fn planet_audit(&self, world: Gd<WorldSession>) -> VarDictionary {
        planet_response((|| {
            let planet = self.assembled(&world)?;
            Ok(crate::planet_view::audit_view(&planet)?)
        })())
    }
}

impl EconomySession {
    /// The planet with region 1's current parts lent back in (see `planet`).
    fn planet_with(
        &self,
        region: chemifacta_world::Region,
        runtime: RegionalIndustry,
        economy: Economy,
    ) -> Result<World, String> {
        assemble_planet(self.planet.clone(), region, runtime, economy)
    }
    /// CH1c-2.1: the freight network of region `region` of today (its public
    /// map and the lines built there, less the links closed today): the
    /// network a quote or an old factory of that region routes over. Read
    /// only.
    pub(crate) fn region_freight_network(
        &self,
        world: &Gd<WorldSession>,
        region: i64,
    ) -> Result<chemifacta_logistics::Network, String> {
        let number = region_number(region)?;
        let planet = self.assembled(world)?;
        freight_network_of(&planet, number)
    }
    /// UI3: the planet the comparison's freight network and merchant salt
    /// are read from (`comparison_transport`, off the main thread).
    pub(crate) fn assembled_planet(&self, world: &Gd<WorldSession>) -> Result<World, String> {
        self.assembled(world)
    }
    /// SALT1b-3 / SALT1b-4: the city merchant's salt design of region `region`
    /// from the planet (the site study's sulfate route).
    pub(crate) fn region_merchant_salt_design(
        &self,
        world: &Gd<WorldSession>,
        region: i64,
    ) -> Result<Option<chemifacta_process::soda::SaltFeedDesign>, String> {
        let number = region_number(region)?;
        let planet = self.assembled(world)?;
        merchant_salt_of(&planet, number)
    }
    /// ECON2b-1: region `region`'s merchant chemical market of today (the
    /// site study's purchased acid).
    pub(crate) fn region_merchant_market(
        &self,
        world: &Gd<WorldSession>,
        region: i64,
    ) -> Result<Option<chemifacta_economy::MerchantBook>, String> {
        let number = region_number(region)?;
        let planet = self.assembled(world)?;
        merchant_market_of(&planet, number)
    }
    /// T1b: region 1 as its world session holds it now (the region's freight
    /// network of today is built from it).
    fn home_region(&self) -> Result<chemifacta_world::Region, String> {
        let world = self
            .home_world
            .as_ref()
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION"))?;
        Ok(world.bind().world_snapshot()?.region)
    }
    fn assembled(&self, world: &Gd<WorldSession>) -> Result<World, String> {
        let region = world.bind().region_snapshot()?;
        let runtime = self
            .regional
            .clone()
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION"))?;
        self.planet_with(region, runtime, self.live()?.economy.clone())
    }
    /// Run `f` on the assembled planet; commit region 1's parts, the planet
    /// and the WorldSession together only when `f` succeeds.
    fn planet_command(
        &mut self,
        mut world: Gd<WorldSession>,
        f: impl FnOnce(&mut World) -> Result<Value, crate::planet_view::Refusal>,
    ) -> Result<Value, crate::planet_view::Refusal> {
        let mut planet = self.assembled(&world)?;
        let mut value = f(&mut planet)?;
        let mut snapshot = world.bind().world_snapshot()?;
        let mut next = self.live()?.clone();
        let (region, runtime, economy) = home_parts(&planet)?;
        snapshot.region = region;
        snapshot.validate_samples()?;
        next.economy = economy;
        next.sync_research_laboratories(&planet)?;
        next.validate()?;
        world.bind_mut().replace_world(snapshot);
        self.state = Some(next);
        self.regional = Some(runtime);
        self.planet = Some(planet);
        value["ok"] = json!(true);
        value["state"] = self.player_view()?;
        Ok(value)
    }
}

/// A validated inter-region shipment request from the screen.
struct ShipmentRequest {
    from: chemifacta_planet::RegionNumber,
    to: chemifacta_planet::RegionNumber,
    kind: chemifacta_planet::RouteKind,
    source: chemifacta_economy::regional::ShipmentSource,
    kg: f64,
}

impl ShipmentRequest {
    fn new(
        planet: &World,
        from: i64,
        to: i64,
        kind: &GString,
        source: &GString,
        kg: f64,
    ) -> Result<Self, crate::planet_view::Refusal> {
        let from = region_number(from)?;
        let to = region_number(to)?;
        let kind = crate::planet_view::parse_route(&kind.to_string())?;
        let source: chemifacta_economy::regional::ShipmentSource =
            serde_json::from_str(&source.to_string()).map_err(err)?;
        if !kg.is_finite() || kg <= 0.0 || kg >= 1e15 {
            return Err(err("shipment amount").into());
        }
        let (_, available) = planet
            .region(from)
            .map_err(crate::planet_view::refusal)?
            .industry()
            .shipment_micrograms(&source)
            .map_err(|e| crate::planet_view::refusal(e.into()))?;
        // The screen shows stock to 1 g; more than half a gram over it is more
        // than the warehouse holds (the World itself would ship what is there).
        let requested = (kg * 1e9).floor() as u128;
        if requested > available + 500_000 {
            return Err(crate::planet_view::Refusal::Player(
                crate::translation::source("RUST_PLANET_ERROR_AMOUNT").into(),
            ));
        }
        Ok(Self {
            from,
            to,
            kind,
            source,
            kg,
        })
    }
    fn quote(&self, planet: &World) -> Result<Value, crate::planet_view::Refusal> {
        let q = planet
            .quote_shipment(self.from, self.to, self.kind, &self.source, self.kg)
            .map_err(crate::planet_view::refusal)?;
        Ok(
            json!({"ok": true, "from": q.from, "to": q.to, "kind": q.kind,
            "kind_label": crate::planet_view::route_label(q.kind), "cargo": q.cargo,
            "cargo_label": crate::planet_view::cargo_label(Some(planet), &q.cargo), "days": q.days,
            "cost": q.cost_silver, "departure_day": q.departure_day,
            "arrival_day": q.arrival_day, "distance_km": q.distance_km,
            "kg": self.kg.min(q.amount_grams as f64 / 1000.0)}),
        )
    }
}

fn region_number(region: i64) -> Result<chemifacta_planet::RegionNumber, String> {
    chemifacta_planet::RegionNumber::try_from(region).map_err(err)
}
/// The saved planet of an economy document with its region-1 world: the W2
/// planet document, or a pre-W2 document (region-1 runtime only) read through
/// the W1 migration as "a planet with only region 1". `None` without either.
fn restore_planet(
    live: &State,
    region: &chemifacta_world::Region,
) -> Result<Option<World>, String> {
    if let Some(saved) = &live.planet_json {
        let loaded = World::load_json(saved.as_bytes()).map_err(planet_error)?;
        // Region 1's world and the economy are also saved beside the planet
        // (Workspace world_json, this State): they must be the same state.
        let home = loaded.region(HOME_REGION).map_err(planet_error)?;
        if home.region() != region || loaded.economy() != &live.economy {
            return Err("planet document differs from the region-1 world or economy".into());
        }
        return Ok(Some(loaded));
    }
    let Some(saved) = &live.regional_json else {
        return Ok(None);
    };
    World::migrate_single_region_json(
        planet_config()?.clone(),
        &region.save_json().map_err(err)?,
        saved.as_bytes(),
        &serde_json::to_vec(&live.economy).map_err(err)?,
    )
    .map(Some)
    .map_err(planet_error)
}
/// A planet with only region 1 and no planet-level state beyond the initial
/// rumours: the pre-W2 game, saved without a planet document.
fn single_region(planet: &World) -> bool {
    planet.regions().len() == 1
        && planet.network().shipments().is_empty()
        && planet.great_works().is_none()
        && *planet.knowledge() == chemifacta_planet::PlanetKnowledge::new(planet.config())
}
/// Region 1's M10 world, M14 runtime and the economy of a planet.
fn home_parts(
    planet: &World,
) -> Result<(chemifacta_world::Region, RegionalIndustry, Economy), String> {
    let home = planet.region(HOME_REGION).map_err(planet_error)?;
    Ok((
        home.region().clone(),
        home.industry().clone(),
        planet.economy().clone(),
    ))
}
fn planet_response(r: Result<Value, crate::planet_view::Refusal>) -> VarDictionary {
    match r {
        Ok(v) => dictionary(v),
        Err(crate::planet_view::Refusal::Player(message)) => coded_failure("planet", &message),
        Err(crate::planet_view::Refusal::Internal(detail)) => {
            crate::translation::diagnostic("Planet diagnostic", &detail);
            failure(
                "planet",
                crate::translation::source("RUST_COMMON_ERROR_DATA"),
            )
        }
    }
}
fn known_factory_quote(
    quote: &chemifacta_economy::regional::KnownFactoryQuote,
    day: u64,
    prediction: Value,
    region: &chemifacta_world::Region,
) -> Value {
    let public = crate::regional_view::known_quote_view(quote, day, region);
    let sources: Vec<_> = public["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(
            |source| json!({"material":source["material"],"x_m":source["x_m"],"z_m":source["z_m"]}),
        )
        .collect();
    // Construct an allowlist rather than removing known confidential fields:
    // future quote extensions must not silently disclose process predictions.
    match quote {
        chemifacta_economy::regional::KnownFactoryQuote::Estimated {
            quote,
            brine_analysis_day,
        } => {
            let mut view = json!({"ok":true,"candidate_id":quote.candidate.0,
                "x_m":quote.position.x_m,"z_m":quote.position.z_m,
                "method":crate::regional_view::method_name(quote.method),
                "method_code":crate::regional_view::method_code(quote.method),
                "brine_estimated":true,"brine_analysis_day":brine_analysis_day,
                "dissolved_salt":quote.settings.brine_purification.as_ref().is_some_and(|p| p.dissolved_salt),
                "construction_cost":quote.construction_silver,"size":quote.size,
                "equipment_count":quote.equipment_count,"capacity_factor":quote.capacity_factor,
                "start_day":day+1,"product_kg_per_day":quote.product_kg_per_day,
                "sources":sources,"prediction":prediction,"economics_available":false});
            if let Some(ref sw) = quote.saltworks
                && let Ok((wet_kg_per_day, dry_nacl_fraction)) =
                    chemifacta_economy::regional::saltworks_quote_metrics(sw, quote.size)
            {
                view["pond_area_m2"] = json!(sw.installation.pond_area_m2);
                view["wet_product_kg_per_day"] = json!(wet_kg_per_day);
                view["dry_nacl_fraction"] = json!(dry_nacl_fraction);
            }
            // CH1c-2: where a sulfate works would take its acid (a code; the screen
            // writes 「硫酸：倉庫の硫酸を使います」 and so on).
            view["acid_supply"] = quote.acid_supply.map_or(Value::Null, |supply| {
                acid::acid_supply_code_with(supply, acid::acid_merchant_price(&quote.feeds))
            });
            // OPS1: the public water intake choices (mapped water bodies, natural
            // flow, the planned withdrawal and freight) and the upkeep.
            crate::regional_view::add_intakes(&mut view, quote);
            view
        }
        chemifacta_economy::regional::KnownFactoryQuote::UnanalysedBrine(u) => {
            let mut view = json!({"ok":true,"candidate_id":u.candidate.0,
                "x_m":u.position.x_m,"z_m":u.position.z_m,
                "method":crate::regional_view::method_name(u.method),
                "method_code":crate::regional_view::method_code(u.method),
                "brine_estimated":false,"brine_analysis_day":Value::Null,
                "dissolved_salt":false,
                "pond_area_m2":Value::Null,"wet_product_kg_per_day":Value::Null,"dry_nacl_fraction":Value::Null,
                "construction_cost":Value::Null,"size":u.size,
                "equipment_count":Value::Null,"capacity_factor":u.capacity_factor,
                "start_day":day+1,"product_kg_per_day":Value::Null,
                "sources":sources,"prediction":prediction,"economics_available":false,
                "intakes":[],"intake_index":Value::Null,"water_m3_per_day":Value::Null,
                "upkeep_per_day":Value::Null,
                "intake_default_flow_ratio":public["intake_default_flow_ratio"]});
            view["acid_supply"] = u.acid_supply.map_or(Value::Null, |supply| {
                acid::acid_supply_code_with(supply, acid::acid_merchant_price(&u.feeds))
            });
            view
        }
    }
}

/// `history` is the whole institution's; only `region`'s readouts are shown.
fn sanitize_factory_state(
    view: &mut Value,
    runtime: Option<&RegionalIndustry>,
    history: &[FactoryRecoveryMeasurement],
    region: u32,
) {
    let history: Vec<_> = history.iter().filter(|h| h.region == region).collect();
    for row in view["factories"].as_array_mut().into_iter().flatten() {
        let factory = row["id"]
            .as_u64()
            .and_then(|id| runtime?.factories().get(&id));
        let operated = factory.is_some_and(|f| f.produced_days > 0);
        if !operated {
            for key in [
                "operating_cost_per_day",
                "inputs",
                "emissions",
                "salt_kg_per_day",
                "bittern_kg_per_day",
                "gypsum_kg_per_day",
            ] {
                row.as_object_mut().unwrap().remove(key);
            }
        }
        row["has_actual_operation"] = json!(operated);
        let actual = history
            .iter()
            .rev()
            .find(|h| row["id"].as_u64() == Some(h.factory_id));
        row["actual_recovery"] = actual.map_or(Value::Null, |h| h.view());
    }
    view["recovery_history"] = json!(history.iter().map(|h| h.view()).collect::<Vec<_>>());
}

/// The day's recovery readouts, (R3c) limestone readouts, and (PROC5c) actual
/// purification usage of the ammonia-route works that produced.
#[cfg(test)]
fn measure_factory_recovery(
    runtime: &RegionalIndustry,
    produced: &[u64],
    region: u32,
) -> Result<
    (
        Vec<FactoryRecoveryMeasurement>,
        Vec<limestone::FactoryLimestoneMeasurement>,
    ),
    String,
> {
    let (recovery, limestone, _) = measure_factory_day(runtime, produced, region)?;
    Ok((recovery, limestone))
}

type FactoryDayMeasurements = (
    Vec<FactoryRecoveryMeasurement>,
    Vec<limestone::FactoryLimestoneMeasurement>,
    Vec<purification::FactoryPurificationUsage>,
);

fn measure_factory_day(
    runtime: &RegionalIndustry,
    produced: &[u64],
    region: u32,
) -> Result<FactoryDayMeasurements, String> {
    use chemifacta_core::species::Phase;
    use chemifacta_economy::regional::FactoryStatus;
    use chemifacta_process::{ProcessModel, soda::SodaRoute};
    let mut measurements = Vec::new();
    let mut limestone = Vec::new();
    let mut purification_usage = Vec::new();
    // Empty/stopped days never invoke the chemistry model for measurement.
    if produced.is_empty() {
        return Ok((measurements, limestone, purification_usage));
    }
    let model = ProcessModel::soda().map_err(err)?;
    for &id in produced {
        let factory = runtime
            .factories()
            .get(&id)
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        if factory.status != FactoryStatus::Running || factory.produced_days == 0 {
            return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
        }
        if factory.method.soda_route() != Some(SodaRoute::Solvay) {
            continue;
        }
        let settings = factory.soda_settings();
        let active_purification =
            chemifacta_industry::capital::purification_active(SodaRoute::Solvay, &settings);
        if factory.ammonia_recovery_conditions.is_none() && !active_purification {
            continue;
        }
        let (_, actual, metrics) = settings.solve(&model, SodaRoute::Solvay).map_err(err)?;
        if active_purification {
            let p = metrics
                .purification
                .as_ref()
                .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
            purification_usage.push(purification::record_usage(
                runtime.day(),
                region,
                factory,
                p,
            )?);
        }
        let Some(conditions) = factory.ammonia_recovery_conditions else {
            continue;
        };
        let feed = actual
            .streams
            .get("recovery-feed")
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        let water_rate = feed.water_kg_s(&model).map_err(err)?;
        let ammonia_rate = feed
            .rates
            .amount(&model.species("NH4+", Phase::Aqueous).map_err(err)?)
            .0
            + feed
                .rates
                .amount(&model.species("NH3", Phase::Aqueous).map_err(err)?)
                .0;
        // A deterministic calibrated flow-ratio readout: resolution 0.1
        // percentage point, rectangular quantization uncertainty. This is an
        // explicit game instrument assumption, not an experimental validation.
        let resolution = 0.001;
        let fraction = metrics
            .ammonia_recovery_fraction
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        let mut measurement = FactoryRecoveryMeasurement {
            factory_id: id,
            day: runtime.day(),
            region,
            conditions,
            feed_water_kg: (water_rate * factory.product_kg_per_day / metrics.product_kg_s * 1e6)
                .round()
                / 1e6,
            feed_ammonia_mol_per_kg_water: (ammonia_rate / water_rate * 1e6).round() / 1e6,
            recovery: chemifacta_lab::Measurement {
                vessel: String::new(),
                instrument: chemifacta_research::ammonia_recovery::FACTORY_RECOVERY.into(),
                time_s: 86400.0,
                value: (fraction / resolution).round() * resolution,
                unit: chemifacta_lab::Unit::Fraction,
                resolution,
                standard_uncertainty: resolution / 12.0_f64.sqrt(),
                maximum_error: resolution / 2.0,
                calibration: chemifacta_lab::Calibration::Calibrated,
            },
        };
        measurement.recovery.vessel = measurement.aliquot();
        measurement.validate(runtime.day() + 1)?;
        measurements.push(measurement);
        // R3c: the limestone the works charged per t of its product.
        let kg_per_t = metrics
            .raw_materials_kg_per_t
            .get("CaCO3")
            .copied()
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        limestone.push(limestone::FactoryLimestoneMeasurement::read(
            id,
            runtime.day(),
            region,
            conditions,
            kg_per_t,
        )?);
    }
    measurements.sort_by_key(|m| (m.day, m.region, m.factory_id));
    limestone.sort_by_key(|m| (m.region(), m.factory_id()));
    purification_usage.sort_by_key(|u| (u.region, u.factory_id));
    Ok((measurements, limestone, purification_usage))
}

fn import_factory_measurements(
    history: &[FactoryRecoveryMeasurement],
    notebook: &mut Notebook,
) -> Result<Vec<RecordId>, String> {
    let mut next = notebook.clone();
    let mut records = Vec::new();
    for measurement in history {
        let aliquot = measurement.aliquot();
        if let Some(existing) = next.records().find(|r| {
            r.metadata.aliquot == aliquot
                && r.steps.iter().any(|s| {
                    matches!(
                        s.operation,
                        chemifacta_research::PlayerOperation::RecordAmmoniaFactory { .. }
                    )
                })
        }) {
            if next.recovery_conditions(existing.metadata.id) != Some(&measurement.conditions)
                || existing.metadata.date.day != measurement.day
                || !existing
                    .steps
                    .iter()
                    .flat_map(|s| &s.report.measurements)
                    .any(|m| m == &measurement.recovery)
            {
                return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
            }
            continue;
        }
        let id = RecordId(
            next.records()
                .map(|r| r.metadata.id.0)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?,
        );
        next.insert_recovery_factory(
            measurement.conditions,
            measurement.feed_water_kg,
            measurement.feed_ammonia_mol_per_kg_water,
            measurement.recovery.clone(),
            RecordMetadata {
                id,
                date: GameDateTime {
                    day: measurement.day,
                    second_of_day: 0,
                },
                purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
                method: crate::translation::saved::RECOVERY_PURPOSE.into(),
                aliquot,
                conditions: Default::default(),
                notes: String::new(),
            },
        )
        .map_err(err)?;
        records.push(id);
    }
    *notebook = next;
    Ok(records)
}

fn transport_quote(s: &State, mass: f64) -> Result<(FreightRequest, u64), String> {
    let transport = LogisticsState::load_json(
        s.logistics_json
            .as_ref()
            .ok_or(crate::translation::source(
                "RUST_ECONOMY_ERROR_ROAD_CONNECTION",
            ))?
            .as_bytes(),
    )
    .map_err(err)?;
    if !mass.is_finite() || mass <= 0.0 || mass > 1e9 {
        return Err(crate::translation::source("RUST_ECONOMY_ERROR_SALE_QUANTITY").into());
    }
    let request = FreightRequest {
        from: s.from.ok_or("from")?,
        to: s.to.ok_or("to")?,
        cargo: "salt".into(),
        amount: Grams((mass * 1000.0).ceil() as u64),
        metric: RouteMetric::Cost,
    };
    let quote = transport
        .network()
        .route(transport.catalog(), &request)
        .map_err(|_| crate::translation::source("RUST_ECONOMY_ERROR_MARKET_ROAD").to_string())?;
    Ok((request, quote.duration_seconds.div_ceil(86400).max(1)))
}
fn merge(target: &mut Vessel, source: &Vessel) -> Result<(), String> {
    for amount in &source.inventory {
        if let Some(old) = target
            .inventory
            .iter_mut()
            .find(|old| old.formula == amount.formula && old.phase == amount.phase)
        {
            old.mol += amount.mol;
            if !old.mol.is_finite() {
                return Err(crate::translation::source("RUST_ECONOMY_ERROR_WAREHOUSE_FULL").into());
            }
        } else {
            target.inventory.push(amount.clone());
        }
    }
    Ok(())
}
fn charge_reagents(
    economy: &mut Economy,
    before: &Session,
    operation: &Operation,
) -> Result<(), String> {
    let source = match operation {
        Operation::Transfer { from, .. } | Operation::WeighAdd { from, .. } => from.as_str(),
        Operation::WashCrystals { wash, .. } => wash.as_str(),
        _ => return Ok(()),
    };
    let (formula, element, coefficient) = match source {
        "water" => ("H2O", "H", 2.0),
        "saturated-brine" => ("NaCl", "Na", 1.0),
        "sodium-carbonate" => ("Na2CO3", "Na", 2.0),
        "sodium-hydroxide" => ("NaOH", "Na", 1.0),
        "barium-chloride" => ("BaCl2", "Ba", 1.0),
        "silver-nitrate" => ("AgNO3", "Ag", 1.0),
        _ => return Ok(()),
    };
    let elements = ElementTable::builtin().map_err(err)?;
    let stock = before.vessel(source).ok_or(crate::translation::source(
        "RUST_ECONOMY_ERROR_REAGENT_EMPTY",
    ))?;
    let selection = match operation {
        Operation::Transfer { selection, .. } | Operation::WeighAdd { selection, .. } => *selection,
        _ => chemifacta_lab::Selection::Liquid,
    };
    let selected = |phase: chemifacta_lab::Phase| match selection {
        chemifacta_lab::Selection::Suspension => true,
        chemifacta_lab::Selection::Solid => phase == chemifacta_lab::Phase::Solid,
        chemifacta_lab::Selection::Liquid => matches!(
            phase,
            chemifacta_lab::Phase::Liquid | chemifacta_lab::Phase::Aqueous
        ),
    };
    let amounts = stock.inventory.iter().filter(|n| selected(n.phase));
    let mut equivalents = 0.0;
    let mut mass = 0.0;
    let mut solvent = 0.0;
    for n in amounts {
        let f = Formula::parse(&n.formula, &elements).map_err(err)?;
        let m = n.mol * f.molar_mass(&elements).map_err(err)?.0;
        mass += m;
        equivalents += n.mol * f64::from(*f.composition().get(element).unwrap_or(&0)) / coefficient;
        if n.phase == chemifacta_lab::Phase::Liquid
            && f.composition().get("H") == Some(&2)
            && f.composition().get("O") == Some(&1)
            && f.composition().len() == 2
        {
            solvent += m;
        }
    }
    let fraction = match operation {
        Operation::Transfer { fraction, .. } => *fraction,
        Operation::WeighAdd { mass_kg, .. } => *mass_kg / mass,
        Operation::WashCrystals { wash_water_kg, .. } => *wash_water_kg / solvent,
        _ => 0.0,
    };
    if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
        return Err(crate::translation::source("RUST_ECONOMY_ERROR_REAGENT_QUANTITY").into());
    }
    let mol = equivalents * fraction;
    if mol > 0.0 {
        economy.charge_reagent(formula, mol).map_err(econ_error)?;
    }
    Ok(())
}
fn equipment_change_cost(economy: &Economy, before: &str, after: &str) -> Result<u64, String> {
    let model = chemifacta_process::ProcessModel::builtin().map_err(err)?;
    let cost = |input: &str| -> Result<f64, String> {
        let values: Vec<[f64; 2]> = serde_json::from_str(input).map_err(err)?;
        if values.len() > 256 {
            return Err(crate::translation::source("RUST_ECONOMY_ERROR_EQUIPMENT_LIMIT").into());
        }
        values
            .into_iter()
            .try_fold(0.0, |sum, [diameter_m, height_m]| {
                Ok(sum
                    + chemifacta_process::Dimensions {
                        diameter_m,
                        height_m,
                        fill_fraction: 0.7,
                    }
                    .equipment_cost(&model)
                    .map_err(err)?)
            })
    };
    economy
        .construction_cost((cost(after)? - cost(before)?).max(0.0))
        .map_err(econ_error)
}
fn econ_error(e: EconomyError) -> String {
    match e {
        // BAL6 P9: the screen fills in the city and the product (code
        // `export_not_bought`, regional_inventory.gd).
        EconomyError::ExportNotBought { .. } => {
            crate::translation::source("RUST_ECONOMY_ERROR_EXPORT_NOT_BOUGHT").into()
        }
        EconomyError::ExportCapacity { monthly_cap_kg, .. } => crate::translation::format_source(
            "RUST_ECONOMY_ERROR_EXPORT_CAPACITY",
            &[(
                "{monthly_cap_kg}",
                crate::translation::mass_number(monthly_cap_kg),
            )],
        ),
        EconomyError::MerchantOutsideCap { chemical, .. } => {
            let label = match chemical.as_str() {
                "H2SO4" => crate::translation::source("RUST_REGIONAL_MATERIAL_ACID").into(),
                "NH3" => crate::translation::source("RUST_REGIONAL_MATERIAL_AMMONIA").into(),
                "HNO3" => crate::translation::lookup("works.item.nitric_acid"),
                other => other.to_owned(),
            };
            crate::translation::format_source(
                "RUST_ECONOMY_ERROR_CHEMICAL_OUTSIDE_CAP",
                &[("{s}", label)],
            )
        }
        EconomyError::InsufficientFunds {
            required,
            available,
        } => crate::translation::format_source(
            "RUST_ECONOMY_ERROR_FUNDS",
            &[
                ("{}", grouped_money(required).to_string()),
                ("{}", grouped_money(available).to_string()),
            ],
        ),
        _ => crate::translation::source("RUST_ECONOMY_ERROR_ORDER").into(),
    }
}
pub(crate) fn grouped_money(amount: impl std::fmt::Display) -> String {
    let value = amount.to_string();
    let (digits, fraction) = value.split_once('.').unwrap_or((&value, ""));
    let (sign, digits) = if digits.starts_with(['-', '+']) {
        digits.split_at(1)
    } else {
        ("", digits)
    };
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    grouped.push_str(sign);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if !fraction.is_empty() {
        grouped.push('.');
        grouped.push_str(fraction);
    }
    grouped
}
fn err(_e: impl std::fmt::Display) -> String {
    crate::translation::source("RUST_COMMON_ERROR_INPUT").into()
}
/// A player refusal; T1b.1: a site too close to the water also carries its
/// code (`error.code` = `site_too_low`) beside the catalog sentence.
fn coded_failure(kind: &str, message: &str) -> VarDictionary {
    if message == crate::translation::source("RUST_REGIONAL_ERROR_SITE_TOO_LOW") {
        dictionary(
            json!({"ok": false, "error": {"kind": kind, "code": "site_too_low", "message": message}}),
        )
    } else if message == crate::translation::source("RUST_ECONOMY_ERROR_EXPORT_NOT_BOUGHT") {
        dictionary(
            json!({"ok": false, "error": {"kind": kind, "code": "export_not_bought", "message": message}}),
        )
    } else if message == crate::translation::source("RUST_SULFURIC_ERROR_NO_ACID") {
        dictionary(
            json!({"ok": false, "error": {"kind": kind, "code": "no_acid", "message": message}}),
        )
    } else {
        failure(kind, message)
    }
}
fn response(r: Result<Value, String>) -> VarDictionary {
    match r {
        Ok(v) => dictionary(v),
        Err(e) => {
            let player_can_act = [
                crate::translation::source("RUST_WORLD_ERROR_SURVEY_POSITION"),
                crate::translation::source("RUST_RECOVERY_ERROR_ABSORBER_WATER"),
                crate::translation::source("RUST_ECONOMY_ERROR_NOT_STARTED"),
                crate::translation::source("RUST_ECONOMY_ERROR_CITY_MISSING"),
                crate::translation::source("RUST_ECONOMY_ERROR_MARKET_ROAD"),
                crate::translation::source("RUST_ECONOMY_ERROR_TRANSPORT_ROAD"),
                crate::translation::source("RUST_ECONOMY_ERROR_ROAD_CONNECTION"),
                crate::translation::source("RUST_ECONOMY_ERROR_FACILITY_MISSING"),
                crate::translation::source("RUST_PROCESS_ERROR_LAYOUT_CHANGED"),
                crate::translation::source("RUST_ECONOMY_ERROR_DELIVERY_VESSEL"),
                crate::translation::source("RUST_ECONOMY_ERROR_DRY_PRODUCT"),
                crate::translation::source("RUST_LAB_ERROR_ALREADY_DELIVERED"),
                crate::translation::source("RUST_ECONOMY_ERROR_REAGENT_EMPTY"),
                crate::translation::source("RUST_ECONOMY_ERROR_REAGENT_QUANTITY"),
                crate::translation::source("RUST_ECONOMY_ERROR_SALE_QUANTITY"),
                crate::translation::source("RUST_ECONOMY_ERROR_ORDER"),
                crate::translation::source("RUST_ECONOMY_ERROR_PROCEDURE"),
                crate::translation::source("RUST_ECONOMY_ERROR_OPERATION"),
                crate::translation::source("RUST_ECONOMY_ERROR_ORDER_LOAD"),
                crate::translation::source("RUST_COMMON_ERROR_SAVE_VERSION"),
                crate::translation::source("RUST_ECONOMY_ERROR_WAREHOUSE_FULL"),
                crate::translation::source("RUST_ECONOMY_ERROR_EQUIPMENT_LIMIT"),
                crate::translation::source("RUST_ECONOMY_ERROR_SCALE"),
                crate::translation::source("RUST_REGION_ERROR_NO_BASE"),
                crate::translation::source("RUST_REGION_ERROR_FACTORY_SITE"),
                crate::translation::source("RUST_REGIONAL_ERROR_SITE_TOO_LOW"),
                crate::translation::source("RUST_REGIONAL_ERROR_NO_SALT"),
                crate::translation::source("RUST_ECONOMY_ERROR_EXPORT_NOT_BOUGHT"),
                crate::translation::source("RUST_SULFURIC_ERROR_NO_ACID"),
            ]
            .contains(&e.as_str())
                || e.starts_with(crate::translation::lead("RUST_ECONOMY_ERROR_FUNDS"))
                || e.starts_with(crate::translation::lead(
                    "RUST_ECONOMY_ERROR_EXPORT_CAPACITY",
                ))
                || e.starts_with(crate::translation::lead(
                    "RUST_ECONOMY_ERROR_MISSING_SOURCE",
                ));
            if player_can_act {
                coded_failure("sandbox", &e)
            } else {
                godot_warn!("Sandbox data diagnostic: {e}");
                failure(
                    "sandbox",
                    crate::translation::source("RUST_COMMON_ERROR_DATA"),
                )
            }
        }
    }
}

/// Why a repayment was not made (`None` once paid): the funds it needed.
fn repayment_message(report: &chemifacta_economy::LoanRepaymentReport) -> Option<String> {
    (!report.paid).then(|| {
        crate::translation::format_source(
            "RUST_ECONOMY_LOAN_INSUFFICIENT_FUNDS",
            &[
                ("{}", chemifacta_economy::format_silver(report.required)),
                ("{}", chemifacta_economy::format_silver(report.available)),
            ],
        )
    })
}

/// Bundled planet configuration, validated once (immutable compiled input).
fn planet_config() -> Result<&'static chemifacta_planet::PlanetConfig, String> {
    static CONFIG: std::sync::OnceLock<chemifacta_planet::PlanetConfig> =
        std::sync::OnceLock::new();
    if let Some(config) = CONFIG.get() {
        return Ok(config);
    }
    let config = chemifacta_planet::PlanetConfig::bundled().map_err(planet_error)?;
    let _ = CONFIG.set(config);
    Ok(CONFIG.get().expect("initialized planet config"))
}
/// W1 bridge: the session's region, runtime and economy as a one-region
/// planet. The planet layer itself is not persisted by the screens until W2.
fn freight_network_of(
    planet: &World,
    number: chemifacta_planet::RegionNumber,
) -> Result<chemifacta_logistics::Network, String> {
    let state = planet.region(number).map_err(planet_error)?;
    state
        .industry()
        .freight_network(state.region())
        .map_err(regional_error)
}

fn merchant_salt_of(
    planet: &World,
    number: chemifacta_planet::RegionNumber,
) -> Result<Option<chemifacta_process::soda::SaltFeedDesign>, String> {
    let prices = planet.merchant_prices(number).map_err(planet_error)?;
    let state = planet.region(number).map_err(planet_error)?;
    state
        .industry()
        .merchant_salt_feed_design_with(state.region(), Some(prices))
        .map_err(regional_error)
}

fn merchant_market_of(
    planet: &World,
    number: chemifacta_planet::RegionNumber,
) -> Result<Option<chemifacta_economy::MerchantBook>, String> {
    Ok(planet.merchant_prices(number).map_err(planet_error)?.market)
}

/// UI3: what `IndustrySession.synchronize_transport` sets for region
/// `region`, from a planet assembled on the main thread
/// (`assembled_planet`): the freight network, the merchant's salt, then
/// (ECON2b-1) the merchant chemical market.
#[allow(clippy::type_complexity)] // The three synchronized inputs.
pub(crate) fn comparison_transport(
    planet: &World,
    region: i64,
) -> Result<
    (
        chemifacta_logistics::Network,
        Option<chemifacta_process::soda::SaltFeedDesign>,
        Option<chemifacta_economy::MerchantBook>,
    ),
    String,
> {
    let number = region_number(region)?;
    let network = freight_network_of(planet, number)?;
    Ok((
        network,
        merchant_salt_of(planet, number)?,
        merchant_market_of(planet, number)?,
    ))
}

/// `planet` (a copy of the session's) with region 1's current parts lent
/// back in, or a planet of region 1 alone.
pub(crate) fn assemble_planet(
    planet: Option<World>,
    region: chemifacta_world::Region,
    runtime: RegionalIndustry,
    economy: Economy,
) -> Result<World, String> {
    let Some(mut planet) = planet else {
        return single_region_planet(region, runtime, economy);
    };
    planet
        .with_region(HOME_REGION, |r, i, e| {
            *r = region;
            *i = runtime;
            *e = economy;
            Ok(())
        })
        .map_err(planet_error)?;
    Ok(planet)
}
/// Region 1's runtime of a new game: the rivers carry the bicarbonate hard
/// water of the planet configuration (RES3b), like every region the new game
/// establishes later. Games saved before RES3b never come through here: their
/// runtime is loaded from the document, without bicarbonates (FIX11).
fn new_game_runtime(region: &mut chemifacta_world::Region) -> Result<RegionalIndustry, String> {
    let config = planet_config()?;
    RegionalIndustry::new_with(
        region,
        config.hard_water.as_ref(),
        config.town_water.as_ref(),
    )
    .map_err(regional_error)
}
fn single_region_planet(
    region: chemifacta_world::Region,
    runtime: RegionalIndustry,
    economy: Economy,
) -> Result<chemifacta_planet::World, String> {
    chemifacta_planet::World::from_single_region(planet_config()?.clone(), region, runtime, economy)
        .map_err(planet_error)
}
fn planet_error(error: chemifacta_planet::PlanetError) -> String {
    match error {
        chemifacta_planet::PlanetError::Regional(e) => regional_error(e),
        chemifacta_planet::PlanetError::Economy(e) => econ_error(e),
        chemifacta_planet::PlanetError::InsufficientFunds {
            required,
            available,
        } => econ_error(EconomyError::InsufficientFunds {
            required,
            available,
        }),
        other => {
            crate::translation::diagnostic("Planet diagnostic", &other);
            crate::translation::source("RUST_COMMON_ERROR_DATA").into()
        }
    }
}
fn regional_error(error: chemifacta_economy::regional::RegionalError) -> String {
    match error {
        // Classified by the error kind: the upstream Display text is never
        // shown or compared, so the catalog wording can change freely.
        chemifacta_economy::regional::RegionalError::UnsupportedAbsorberWater => {
            crate::translation::source("RUST_RECOVERY_ERROR_ABSORBER_WATER").into()
        }
        chemifacta_economy::regional::RegionalError::MissingSource(s) => {
            crate::translation::format_source(
                "RUST_ECONOMY_ERROR_MISSING_SOURCE",
                &[("{s}", crate::regional_view::material_label(s).to_string())],
            )
        }
        chemifacta_economy::regional::RegionalError::NoWaterIntake => {
            crate::translation::source("RUST_REGIONAL_ERROR_NO_WATER_INTAKE").into()
        }
        chemifacta_economy::regional::RegionalError::SiteTooLow => {
            crate::translation::source("RUST_REGIONAL_ERROR_SITE_TOO_LOW").into()
        }
        // SALT1b-2 (coordinator decision 4d, msg_17cc7dc8592f).
        chemifacta_economy::regional::RegionalError::NoSalt => {
            crate::translation::source("RUST_REGIONAL_ERROR_NO_SALT").into()
        }
        chemifacta_economy::regional::RegionalError::Economy(e) => econ_error(e),
        other => {
            godot_warn!("Regional diagnostic: {other}");
            crate::translation::source("RUST_COMMON_ERROR_DATA").into()
        }
    }
}
fn factory_conditions(
    method: &str,
    input: &str,
) -> Result<
    (
        chemifacta_process::soda::SodaRoute,
        chemifacta_process::soda::SodaSettings,
    ),
    String,
> {
    let conditions = crate::recovery_session::parse_conditions(input)?;
    let (route, mut settings) = factory_settings(method, 0.0)?;
    settings.ammonia_recovery_conditions = Some(conditions);
    Ok((route, settings))
}
fn factory_settings(
    method: &str,
    recovery: f64,
) -> Result<
    (
        chemifacta_process::soda::SodaRoute,
        chemifacta_process::soda::SodaSettings,
    ),
    String,
> {
    use chemifacta_process::soda::{SodaRoute, SodaSettings};
    if !recovery.is_finite() || !(0.0..=1.0).contains(&recovery) {
        return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into());
    }
    let route = match method {
        "leblanc" | "sulfate" | "硫酸塩法" => SodaRoute::Leblanc,
        "solvay" | "ammonia" | "アンモニア法" => SodaRoute::Solvay,
        _ => return Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into()),
    };
    Ok((
        route,
        SodaSettings {
            ammonia_recovery: recovery,
            ..SodaSettings::default()
        },
    ))
}
fn charge_pilot(
    economy: &mut Economy,
    p: &crate::process_session::DailyProduction,
) -> Result<(), String> {
    if p.fuel_kg > 0.0 {
        economy
            .charge_operating("fuel", p.fuel_kg)
            .map_err(econ_error)?;
    }
    economy
        .charge_operating("brine", p.brine_kg)
        .map_err(econ_error)?;
    if p.water_kg > 0.0 {
        economy
            .charge_operating("water", p.water_kg)
            .map_err(econ_error)?;
    }
    Ok(())
}
/// Market or merchant quote of a region's warehouse product at its city
/// (region 1: the founding market and SX1 merchant, as before W3).
fn regional_quote(
    state: &State,
    runtime: &RegionalIndustry,
    world: &chemifacta_world::Region,
    map: &crate::regional_view::RegionalMap,
    region: u32,
    component: &str,
    exported: bool,
) -> Result<Value, String> {
    let product = crate::regional_view::product_of(component);
    let material = crate::regional_view::product_vessel(runtime, product)?;
    let quote = if exported {
        state.economy.export_quote_in(region, component, &material)
    } else {
        state.economy.market_quote_in(region, component, &material)
    }
    .map_err(econ_error)?;
    let (_, _, days, cost) = regional_transport(runtime, world, map, product)?;
    let mut value = serde_json::to_value(quote).map_err(err)?;
    value["transport_days"] = json!(days);
    value["transport_cost"] = json!(cost);
    value["region"] = json!(region);
    value["ok"] = json!(true);
    Ok(value)
}

/// Sell a region's whole warehouse product (factory warehouses and soda ash
/// received from other regions) at its city's market or merchant. The M11
/// trip to the city is charged now; payment arrives with the lot.
#[allow(clippy::too_many_arguments)] // The sale, its region and the market rule.
fn regional_sale(
    next: &mut State,
    mut runtime: RegionalIndustry,
    world: &chemifacta_world::Region,
    map: &crate::regional_view::RegionalMap,
    region: u32,
    component: &str,
    exported: bool,
) -> Result<(RegionalIndustry, Value), String> {
    let product = crate::regional_view::product_of(component);
    let material = crate::regional_view::product_vessel(&runtime, product)?;
    let (mut transport, requests, days, cost) = regional_transport(&runtime, world, map, product)?;
    if cost > 0 {
        next.economy
            .expense_in(
                chemifacta_economy::LedgerCategory::Transport,
                cost,
                crate::translation::saved::LEDGER_TRANSPORT,
                chemifacta_planet::ledger_region(region),
            )
            .map_err(econ_error)?;
    }
    let mut shipments = Vec::new();
    for request in requests {
        transport
            .deposit(request.from, &request.cargo, request.amount)
            .map_err(err)?;
        shipments.push(transport.dispatch(&request).map_err(err)?);
    }
    let sale = if exported {
        next.economy
            .sell_to_export_in(region, component, &material, days)
    } else {
        next.economy
            .sell_to_market_in(region, component, &material, days)
    }
    .map_err(econ_error)?;
    consume_product(&mut runtime, product)?;
    next.regional_market_freight.push(MarketFreight {
        logistics_json: String::from_utf8(transport.save_json().map_err(err)?).map_err(err)?,
        material,
        region,
    });
    next.market_receipts.push(MarketReceipt {
        component: sale.quote.component.clone(),
        mass_kg: sale.quote.mass_kg.value,
        amount: sale.quote.amount,
        arrival_day: sale.settlement_day,
        exported,
        region,
    });
    let result = json!({"ok":true,"quote":sale.quote,"shipments":shipments,"region":region,"state":next.view()?});
    Ok((runtime, result))
}

/// After a successful sale or delivery: the whole warehouse product leaves
/// (every factory warehouse, then soda ash received from other regions).
fn consume_product(
    runtime: &mut RegionalIndustry,
    product: chemifacta_economy::regional::FactoryProduct,
) -> Result<(), String> {
    let ids: Vec<u64> = crate::regional_view::product_warehouses(runtime, product)
        .filter(|(_, s)| !s.entries().is_empty())
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        runtime.consume_warehouse(id).map_err(regional_error)?;
    }
    if runtime
        .depot_vessel(product.cargo())
        .map_err(regional_error)?
        .is_some()
    {
        runtime
            .consume_depot(product.cargo())
            .map_err(regional_error)?;
    }
    Ok(())
}

/// The market lots' own freight state: T1b: on the region's freight network
/// of today (`RegionalIndustry::freight_network`: today's map and built
/// lines, without the land links under today's water).
fn regional_transport(
    runtime: &RegionalIndustry,
    world: &chemifacta_world::Region,
    map: &crate::regional_view::RegionalMap,
    product: chemifacta_economy::regional::FactoryProduct,
) -> Result<(LogisticsState, Vec<FreightRequest>, u64, u64), String> {
    let mut transport = LogisticsState::new(
        runtime.logistics().catalog().clone(),
        runtime.freight_network(world).map_err(regional_error)?,
    )
    .map_err(err)?;
    for _ in 0..runtime.day() {
        transport.advance_day().map_err(err)?;
    }
    let mut quoted = transport.clone();
    let mut requests = Vec::new();
    let mut days = 1;
    let mut cost = 0u64;
    let mut at_city = false;
    for (id, stock) in crate::regional_view::product_warehouses(runtime, product) {
        if stock.entries().is_empty() {
            continue;
        }
        // A factory on the city's own node delivers without an M11 trip (W3).
        if runtime.factories()[&id].site == map.market_node {
            at_city = true;
            continue;
        }
        let request = FreightRequest {
            from: runtime.factories()[&id].site,
            to: map.market_node,
            cargo: product.cargo().into(),
            amount: Grams(
                u64::try_from(stock.total().map_err(err)?.0.div_ceil(1_000_000)).map_err(err)?,
            ),
            metric: RouteMetric::Cost,
        };
        quoted
            .deposit(request.from, &request.cargo, request.amount)
            .map_err(err)?;
        let shipment = quoted.dispatch(&request).map_err(|e| match e {
            // T1b: every road from the site lies under today's water.
            chemifacta_logistics::LogisticsError::NoRoute => {
                crate::translation::source("RUST_ECONOMY_ERROR_MARKET_ROAD").to_string()
            }
            other => err(other),
        })?;
        let shipment = &quoted.shipments()[&shipment];
        days = days.max(shipment.arrival_day - quoted.day());
        cost = cost
            .checked_add(shipment.quote.cost_microcredits.div_ceil(1_000_000))
            .ok_or(crate::translation::source("RUST_COMMON_ERROR_INPUT"))?;
        requests.push(request);
    }
    // Soda ash received from other regions waits at the city (the base's
    // depot): no M11 trip, the usual one-day delivery.
    if requests.is_empty()
        && !at_city
        && runtime
            .depot_vessel(product.cargo())
            .map_err(regional_error)?
            .is_none()
    {
        return Err(crate::translation::source("RUST_ECONOMY_ERROR_DRY_PRODUCT").into());
    }
    Ok((transport, requests, days, cost))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name1_default_omission_legacy_and_rename_round_trip() {
        let mut state = State::new(123).unwrap();
        let original = serde_json::to_vec(&state).unwrap();
        let document: Value = serde_json::from_slice(&original).unwrap();
        assert!(document.get("institution_name").is_none());
        let old: State = serde_json::from_slice(&original).unwrap();
        assert!(old.institution_name.is_default());
        assert_eq!(serde_json::to_vec(&old).unwrap(), original);
        state.institution_name = InstitutionName::parse("  New Institute  ").unwrap();
        let bytes = serde_json::to_vec(&state).unwrap();
        let restored: State = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored.institution_name.as_str(), "New Institute");
        // Name changes only metadata, not the economy or its replay bytes.
        assert_eq!(
            serde_json::to_vec(&restored.economy).unwrap(),
            serde_json::to_vec(&old.economy).unwrap()
        );
        state.institution_name = InstitutionName::default();
        assert_eq!(serde_json::to_vec(&state).unwrap(), original);
        for invalid in ["", "x\ny", "abcdefghijklmnopqrstu"] {
            let mut document = document.clone();
            document["institution_name"] = json!(invalid);
            assert!(serde_json::from_value::<State>(document).is_err());
        }
    }

    /// OPS1: the reason codes the screen shows are the day report's codes,
    /// saved with the document; pausing and resuming show the live state.
    #[test]
    fn factory_reasons_on_screen_are_the_day_report_codes() {
        use chemifacta_economy::{
            LedgerCategory,
            regional::{FactoryReason, FactorySize},
        };
        use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
        use chemifacta_process::soda::{SodaRoute, SodaSettings};
        let mut region = chemifacta_world::Region::generate(0x4348454d).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
        let city = region.truth().cities()[0].position;
        let site = topology
            .network
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut state = State::new(9).unwrap();
        // Legacy component fixture advances only its regional domain. RT1
        // integration and migration are covered in research::tests.
        state.research_work = None;
        state
            .economy
            .credit(LedgerCategory::Sale, 100_000_000, "OPS1 test capital")
            .unwrap();
        let mut planet = single_region_planet(region, runtime, state.economy.clone()).unwrap();
        let id = planet
            .build_factory(
                HOME_REGION,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
            )
            .unwrap();
        // Drain the intake reach so that today's water is refused.
        let industry = planet.region(HOME_REGION).unwrap().industry();
        let (_, _, node) = industry.factory_intake(id).unwrap().unwrap();
        let p = industry.environment().water_nodes()[&node].position;
        let liters = industry.environment().water_nodes()[&node]
            .stock
            .water_mass()
            .0
            / 1_000_000_000;
        planet
            .with_region(HOME_REGION, |r, i, _| {
                i.extract_surface_water(
                    r,
                    chemifacta_world::Position {
                        x_m: u32::try_from(p.x_m).unwrap(),
                        z_m: u32::try_from(p.z_m).unwrap(),
                    },
                    chemifacta_world::WaterLiters(u64::try_from(liters).unwrap()),
                )?;
                Ok(())
            })
            .unwrap();
        let day = planet.advance_day().unwrap();
        let report = &day.regions[&HOME_REGION].factories[&id];
        let codes = report.reasons();
        assert!(codes.contains(&FactoryReason::Water {
            material: chemifacta_industry::Material::Water
        }));
        let industry = planet.region(HOME_REGION).unwrap().industry().clone();
        state.factory_days.insert(
            HOME_REGION,
            crate::regional_view::saved_factory_days(
                industry.day(),
                &day.regions[&HOME_REGION].factories,
            ),
        );
        state.economy = planet.economy().clone();
        // The document keeps the codes (and validates them).
        let restored: State =
            serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.factory_days, state.factory_days);
        let empty = Vessel::empty(VesselSpec::beaker(1e6));
        let view = crate::regional_view::industry_view(
            Some(&industry),
            &empty,
            restored.factory_days.get(&HOME_REGION),
        )
        .unwrap();
        let row = &view["factories"][0];
        assert_eq!(row["status"], "waiting");
        let shown: Vec<_> = row["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["kind"].as_str().unwrap().to_owned())
            .collect();
        let expected: Vec<_> = codes
            .iter()
            .map(|c| match c {
                FactoryReason::Water { .. } => "water",
                FactoryReason::Unavailable { .. } => "unavailable",
                FactoryReason::DepositInsufficient { .. } => "deposit",
                FactoryReason::FreightCapacity { .. } => "freight_capacity",
                FactoryReason::PurchaseFunds { .. } => "purchase_funds",
                FactoryReason::InTransit { .. } => "in_transit",
                FactoryReason::ArrivedToday { .. } => "arrived_today",
                FactoryReason::RoadFlooded { .. } => "road_flooded",
                FactoryReason::IntakeSalted { .. } => "intake_salted",
                FactoryReason::OutsideCap { .. } => "outside_cap",
                FactoryReason::OperatingFunds => "operating_funds",
                FactoryReason::NoWarehouseAmmonia => "no_warehouse_ammonia",
                FactoryReason::Damaged => "damaged",
                FactoryReason::Missing { .. } => "missing",
            })
            .collect();
        assert_eq!(shown, expected);
        // T1b: the feeds delivered by the end of the day come first in feed
        // order (「…は今日届きました。」), so the water refusal is looked up.
        let water = row["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["kind"] == "water")
            .unwrap();
        assert_eq!(
            water["material"],
            crate::regional_view::material_label(chemifacta_industry::Material::Water)
        );
        assert!(
            row["reasons"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["kind"] == "arrived_today")
        );
        // Codes of an older day are not shown.
        let mut stale = restored.factory_days.clone();
        stale
            .get_mut(&HOME_REGION)
            .unwrap()
            .get_mut(&id)
            .unwrap()
            .day -= 1;
        let view =
            crate::regional_view::industry_view(Some(&industry), &empty, stale.get(&HOME_REGION))
                .unwrap();
        assert!(
            view["factories"][0]["reasons"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        // 「休止」 and 「再開」 show the live state, not the day's codes.
        planet.pause_factory(HOME_REGION, id).unwrap();
        let paused = planet.region(HOME_REGION).unwrap().industry();
        let view =
            crate::regional_view::industry_view(Some(paused), &empty, state.factory_days.get(&1))
                .unwrap();
        assert_eq!(view["factories"][0]["status"], "paused");
        assert!(
            view["factories"][0]["reasons"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(view["factories"][0]["reassembly_days"], 3);
        let start = planet.resume_factory(HOME_REGION, id).unwrap();
        let resumed = planet.region(HOME_REGION).unwrap().industry();
        let view =
            crate::regional_view::industry_view(Some(resumed), &empty, state.factory_days.get(&1))
                .unwrap();
        assert_eq!(view["factories"][0]["status"], "reassembling");
        assert_eq!(view["factories"][0]["crew_ready_day"], start);
        assert_eq!(start, planet.economy().day() + 3);
    }

    #[test]
    fn factory_measurements_require_actual_production_and_survive_save_and_notebook_import() {
        use chemifacta_economy::{LedgerCategory, regional::FactorySize};
        use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
        use chemifacta_process::soda::{SodaRoute, SodaSettings};
        use chemifacta_research::ammonia_recovery::RecoveryPredictionScope;
        let mut region = chemifacta_world::Region::generate(0x4348454d).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
        let city = region.truth().cities()[0].position;
        let site = topology
            .network
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut state = State::new(9).unwrap();
        // Legacy component fixture advances only its regional domain. RT1
        // integration and migration are covered in research::tests.
        state.research_work = None;
        state
            .economy
            .credit(LedgerCategory::Sale, 100_000_000, "instrument test capital")
            .unwrap();
        let conditions = RecoveryConditions::default();
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(conditions),
            ..SodaSettings::default()
        };
        let quote = runtime
            .quote_build_scaled(
                &region,
                site,
                SodaRoute::Solvay,
                settings.clone(),
                FactorySize::Pilot,
                0.1,
            )
            .unwrap();
        let prediction =
            crate::industry_session::known_recovery_prediction(&Notebook::default(), &conditions);
        let known_quote = known_factory_quote(
            &chemifacta_economy::regional::KnownFactoryQuote::Estimated {
                quote: Box::new(quote.clone()),
                brine_analysis_day: None,
            },
            1,
            prediction,
            &region,
        );
        assert_eq!(known_quote["construction_cost"], quote.construction_silver);
        assert_eq!(known_quote["product_kg_per_day"], quote.product_kg_per_day);
        assert!(!known_quote["sources"].as_array().unwrap().is_empty());
        for source in known_quote["sources"].as_array().unwrap() {
            assert_eq!(source.as_object().unwrap().len(), 3);
            assert!(source.get("transport_cost").is_none());
            assert!(source.get("kg_per_day").is_none());
        }
        for key in [
            "operating_cost_per_day",
            "feeds",
            "outputs",
            "transport_cost",
            "ammonia_recovery_fraction",
        ] {
            assert!(known_quote.get(key).is_none(), "{key}");
        }
        assert!(known_quote["prediction"]["fraction"].is_null());
        let id = runtime
            .build_scaled(
                &mut region,
                site,
                SodaRoute::Solvay,
                settings,
                FactorySize::Pilot,
                0.1,
                &mut state.economy,
            )
            .unwrap();
        assert!(
            measure_factory_recovery(&runtime, &[], HOME_REGION)
                .unwrap()
                .0
                .is_empty()
        );
        assert!(measure_factory_recovery(&runtime, &[id], HOME_REGION).is_err());
        let mut view =
            crate::regional_view::industry_view(Some(&runtime), &state.product, None).unwrap();
        sanitize_factory_state(&mut view, Some(&runtime), &[], HOME_REGION);
        let row = &view["factories"][0];
        assert_eq!(row["has_actual_operation"], false);
        for key in ["operating_cost_per_day", "inputs", "emissions"] {
            assert!(row.get(key).is_none());
        }
        for _ in 0..12 {
            let report = runtime
                .advance_day(&mut region, &mut state.economy)
                .unwrap();
            let (measured, limestone) =
                measure_factory_recovery(&runtime, &report.produced, HOME_REGION).unwrap();
            assert_eq!(measured.len(), report.produced.len());
            // R3c: the limestone readout of the same days.
            assert_eq!(limestone.len(), report.produced.len());
            state.factory_recovery_history.extend(measured);
            state.factory_limestone_history.extend(limestone);
            if !state.factory_recovery_history.is_empty() {
                break;
            }
        }
        assert_eq!(state.factory_recovery_history.len(), 1);
        let actual = &state.factory_recovery_history[0];
        assert_eq!(actual.factory_id, id);
        assert_eq!(actual.day, runtime.day());
        assert!(actual.recovery.maximum_error > 0.0);
        assert!(
            (actual.recovery.value * 1000.0 - (actual.recovery.value * 1000.0).round()).abs()
                < 1e-10
        );
        assert!(
            actual.view()["display"]
                .as_str()
                .unwrap()
                .starts_with(crate::translation::lead("RUST_ECONOMY_RECOVERY_HISTORY"))
        );
        state.validate().unwrap();
        // R3c: the limestone of the same day, on the 0.1 kg/t scale, from
        // the works the factory runs (no pre-heater here: its own meter).
        assert_eq!(state.factory_limestone_history.len(), 1);
        let limestone = state.factory_limestone_history[0].view();
        let kg = limestone["limestone_kg_per_t"].as_f64().unwrap();
        let works = runtime.factories()[&id]
            .soda_settings()
            .solve(
                &chemifacta_process::ProcessModel::soda().unwrap(),
                SodaRoute::Solvay,
            )
            .unwrap()
            .2
            .raw_materials_kg_per_t["CaCO3"];
        assert!((kg - works).abs() <= 0.05 + 1e-9, "{kg} vs {works}");
        assert_eq!(limestone["start_day"], actual.day);
        assert!(
            limestone["display"]
                .as_str()
                .unwrap()
                .starts_with(crate::translation::lead("RUST_ECONOMY_LIMESTONE_HISTORY"))
        );
        let saved = serde_json::to_string(&state).unwrap();
        let restored: State = serde_json::from_str(&saved).unwrap();
        restored.validate().unwrap();
        assert_eq!(
            state.factory_recovery_history,
            restored.factory_recovery_history
        );
        assert_eq!(
            state.factory_limestone_history,
            restored.factory_limestone_history
        );
        // A save without the limestone readouts (before R3c) still loads.
        let mut older: Value = serde_json::from_str(&saved).unwrap();
        older
            .as_object_mut()
            .unwrap()
            .remove("factory_limestone_history");
        let older: State = serde_json::from_value(older).unwrap();
        older.validate().unwrap();
        assert!(older.factory_limestone_history.is_empty());
        assert!(
            !serde_json::to_string(&older)
                .unwrap()
                .contains("limestone_history")
        );
        // 「工場の実績（石灰石）」: imported once, a prediction basis.
        let mut limestone_note = Notebook::default();
        let records = limestone::import_limestone_measurements(
            &restored.factory_limestone_history,
            &mut limestone_note,
        )
        .unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(
            limestone_note.limestone_factory_conditions(records[0]),
            Some(&conditions)
        );
        assert!(
            limestone::import_limestone_measurements(
                &restored.factory_limestone_history,
                &mut limestone_note
            )
            .unwrap()
            .is_empty()
        );
        assert!(matches!(
            limestone_note.predict_works_limestone(
                &chemifacta_research::preheater::PreheaterQuery { conditions }
            ),
            chemifacta_research::preheater::LimestonePrediction::Estimate { limestone_kg_per_t, .. }
                if limestone_kg_per_t == kg
        ));
        let mut tampered = restored.clone();
        tampered.factory_limestone_history[0] = {
            let mut v = serde_json::to_value(&tampered.factory_limestone_history[0]).unwrap();
            v["limestone"]["value"] = json!(kg + 1.0);
            serde_json::from_value(v).unwrap()
        };
        assert!(
            limestone::import_limestone_measurements(
                &tampered.factory_limestone_history,
                &mut limestone_note
            )
            .is_err()
        );
        let mut notebook = Notebook::default();
        let imported =
            import_factory_measurements(&restored.factory_recovery_history, &mut notebook).unwrap();
        assert_eq!(imported.len(), 1);
        assert_eq!(
            notebook.record(imported[0]).unwrap().metadata.aliquot,
            actual.aliquot()
        );
        assert_eq!(
            notebook.record(imported[0]).unwrap().metadata.date.day,
            actual.day
        );
        let before = serde_json::to_string(&notebook).unwrap();
        assert!(
            import_factory_measurements(&restored.factory_recovery_history, &mut notebook)
                .unwrap()
                .is_empty()
        );
        assert_eq!(before, serde_json::to_string(&notebook).unwrap());
        let mut conflicting = restored.factory_recovery_history.clone();
        conflicting[0].recovery.value += 0.001;
        assert!(import_factory_measurements(&conflicting, &mut notebook).is_err());
        assert_eq!(before, serde_json::to_string(&notebook).unwrap());
        assert_eq!(
            notebook
                .recovery_prediction_queries(RecoveryPredictionScope::Total)
                .len(),
            1
        );
        let prediction = crate::industry_session::known_recovery_prediction(&notebook, &conditions);
        assert_eq!(prediction["fraction"], actual.recovery.value);
        let roundtrip: Notebook = serde_json::from_str(&before).unwrap();
        assert_eq!(
            crate::industry_session::known_recovery_prediction(&roundtrip, &conditions),
            prediction
        );
        // W3.1: a region-1 readout is saved without a region (old bytes).
        assert!(!saved.contains("\"region\":"));
        // The same factory number in region 2 is a different readout: its own
        // aliquot and notebook record, saved with its region, shown only on
        // region 2's factory and ordered by (day, region, factory).
        let mut remote = actual.clone();
        remote.region = 2;
        remote.recovery.vessel = remote.aliquot();
        assert_eq!(
            remote.aliquot(),
            format!("region-2-factory-{id}-day-{}", remote.day)
        );
        let mut both = state.clone();
        both.factory_recovery_history.push(remote.clone());
        both.validate().unwrap();
        let both_saved = serde_json::to_string(&both).unwrap();
        assert!(both_saved.contains("\"region\":2"));
        let both_restored: State = serde_json::from_str(&both_saved).unwrap();
        assert_eq!(
            both_restored.factory_recovery_history,
            both.factory_recovery_history
        );
        let mut reversed = both.clone();
        reversed.factory_recovery_history.reverse();
        assert!(reversed.validate().is_err());
        let mut wrong_vessel = both.clone();
        wrong_vessel.factory_recovery_history[1].recovery.vessel = actual.aliquot();
        assert!(wrong_vessel.validate().is_err());
        let mut shown =
            crate::regional_view::industry_view(Some(&runtime), &state.product, None).unwrap();
        sanitize_factory_state(
            &mut shown,
            Some(&runtime),
            &both.factory_recovery_history,
            2,
        );
        assert_eq!(shown["recovery_history"].as_array().unwrap().len(), 1);
        assert_eq!(shown["recovery_history"][0]["region"], 2);
        assert_eq!(shown["factories"][0]["actual_recovery"]["region"], 2);
        sanitize_factory_state(
            &mut shown,
            Some(&runtime),
            &both.factory_recovery_history,
            3,
        );
        assert!(shown["recovery_history"].as_array().unwrap().is_empty());
        let mut remote_notebook = roundtrip.clone();
        let added =
            import_factory_measurements(&both.factory_recovery_history, &mut remote_notebook)
                .unwrap();
        assert_eq!(added.len(), 1);
        assert_eq!(
            remote_notebook.record(added[0]).unwrap().metadata.aliquot,
            remote.aliquot()
        );
        let mut corrupt = restored;
        corrupt.factory_recovery_history[0].day = corrupt.economy.player_view().day;
        assert!(corrupt.validate().is_err());
    }

    #[test]
    fn finite_sandbox_samples_meet_order_quantity_and_delivery_replays() {
        use chemifacta_lab::{Operation::*, Selection};
        let mut lab = Session::new(crate::scenario::SANDBOX_LAB_ID, 123).unwrap();
        for sample in [
            "unknown-a",
            "unknown-b",
            "unknown-c",
            "unknown-d",
            "unknown-e",
            "unknown-f",
            "unknown-g",
        ] {
            for op in [
                Mix {
                    vessel: sample.into(),
                },
                Evaporate {
                    vessel: sample.into(),
                    water_kg: 0.905,
                },
                Filter {
                    from: sample.into(),
                    filtrate: "filtrate".into(),
                    paper: "gypsum-paper".into(),
                },
                Evaporate {
                    vessel: "filtrate".into(),
                    water_kg: 0.02,
                },
                FilterWet {
                    from: "filtrate".into(),
                    filtrate: "beaker".into(),
                    paper: "paper".into(),
                    retained_liquid_fraction: 0.05,
                },
                WashCrystals {
                    paper: "paper".into(),
                    wash: "saturated-brine".into(),
                    waste: "waste".into(),
                    wash_water_kg: 0.004,
                    displacement_fraction: 0.98,
                },
                Dry {
                    vessel: "paper".into(),
                },
                Mix {
                    vessel: "paper".into(),
                },
                Transfer {
                    from: "paper".into(),
                    to: "test-c".into(),
                    fraction: 1.0,
                    selection: Selection::Suspension,
                },
            ] {
                lab.execute(op).unwrap();
            }
        }
        let mut state = State::new(123).unwrap();
        let order = state
            .economy
            .player_view()
            .orders
            .into_iter()
            .find(|o| o.id == "salt")
            .unwrap();
        state.economy.accept_order("salt").unwrap();
        let report = state
            .economy
            .submit_order("salt", lab.vessel("test-c").unwrap())
            .unwrap();
        assert!(report.inspection.passed);
        assert!(report.inspection.mass_kg.value >= order.minimum_mass_kg);
        assert_eq!(report.credited_funds, order.reward);
        let consumed = lab.delivery_candidate("test-c").unwrap();
        assert!(
            consumed
                .vessel("test-c")
                .unwrap()
                .inventory
                .iter()
                .all(|n| n.mol == 0.0)
        );
        assert!(
            lab.vessel("test-c")
                .unwrap()
                .inventory
                .iter()
                .any(|n| n.mol > 0.0)
        );
        let archived = consumed.export().unwrap();
        assert_eq!(
            Session::from_json(&archived).unwrap().export().unwrap(),
            archived
        );
        for hidden in ["inventory", "analyte", "components", "__delivered__"] {
            assert!(!state.view().unwrap().to_string().contains(hidden));
        }
    }

    /// A one-region sandbox exactly as `configure_transport` makes it.
    fn one_region_game() -> (chemifacta_world::Region, RegionalIndustry, State) {
        let mut region = chemifacta_world::Region::generate(8141).unwrap();
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        (region, runtime, State::new(123).unwrap())
    }

    #[test]
    fn pre_w2_document_is_unchanged_and_migrates_to_a_one_region_planet() {
        let (region, runtime, mut state) = one_region_game();
        state.regional_json = Some(String::from_utf8(runtime.save_json().unwrap()).unwrap());
        // Without a planet document the economy JSON has exactly the pre-W2
        // fields: the new field is never written for a one-region game.
        let document = serde_json::to_string(&state).unwrap();
        assert!(!document.contains("planet_json"));
        let restored: State = serde_json::from_str(&document).unwrap();
        let planet = restore_planet(&restored, &region).unwrap().unwrap();
        assert!(single_region(&planet));
        // FIX11: a game from before RES3b has rivers without bicarbonates, in
        // region 1 (its runtime is loaded) and in regions founded later (its
        // configuration keeps no `hard_water`).
        let mut legacy_config = planet_config().unwrap().clone();
        legacy_config.hard_water = None;
        legacy_config.town_water = None;
        let expected = World::from_single_region(
            legacy_config,
            region.clone(),
            runtime.clone(),
            state.economy.clone(),
        )
        .unwrap();
        assert_eq!(planet.save_json().unwrap(), expected.save_json().unwrap());
        assert!(planet.config().hard_water.is_none());
        assert!(planet.config().town_water.is_none());
        assert!(!BICARBONATE_FORMULAS.iter().any(|f| {
            String::from_utf8(planet.save_json().unwrap())
                .unwrap()
                .contains(f)
        }));
        assert_eq!(planet.summaries().unwrap().len(), 6);
        assert!(planet.conservation_audit().unwrap().balanced);
        // A document with neither a runtime nor a planet has no planet.
        let (_, _, bare) = one_region_game();
        assert!(restore_planet(&bare, &region).unwrap().is_none());
    }

    /// Hill formulas of Ca(HCO3)2 and Mg(HCO3)2 in a saved runtime or planet.
    const BICARBONATE_FORMULAS: [&str; 2] = ["C2H2CaO6", "C2H2MgO6"];

    #[test]
    fn a_new_game_starts_with_hard_water_in_region_one() {
        // FIX11: the runtime `configure_transport` gives region 1 of a new
        // game has the bicarbonates of the planet configuration, and the
        // planet built around it saves them with `[hard_water]`.
        let mut region = chemifacta_world::Region::generate(8141).unwrap();
        let runtime = new_game_runtime(&mut region).unwrap();
        let state = State::new(123).unwrap();
        let planet = single_region_planet(region, runtime.clone(), state.economy).unwrap();
        assert!(planet.config().hard_water.is_some());
        let saved = String::from_utf8(runtime.save_json().unwrap()).unwrap();
        for formula in BICARBONATE_FORMULAS {
            assert!(saved.contains(formula), "{formula} in region 1's rivers");
        }
        // Region 1 of a pre-RES3b game (the runtime `RegionalIndustry::new`
        // makes) has none, so the two starts differ.
        let mut old_region = chemifacta_world::Region::generate(8141).unwrap();
        let old = RegionalIndustry::new(&mut old_region).unwrap();
        let old_saved = String::from_utf8(old.save_json().unwrap()).unwrap();
        for formula in BICARBONATE_FORMULAS {
            assert!(!old_saved.contains(formula));
        }
    }

    #[test]
    fn planet_document_restores_regions_knowledge_and_economy() {
        let (region, runtime, mut state) = one_region_game();
        let mut planet =
            single_region_planet(region.clone(), runtime, state.economy.clone()).unwrap();
        let expedition = planet.send_expedition(2).unwrap();
        assert!(!single_region(&planet));
        state.economy = planet.economy().clone();
        state.planet_json = Some(String::from_utf8(planet.save_json().unwrap()).unwrap());
        let document = serde_json::to_string(&state).unwrap();
        let restored: State = serde_json::from_str(&document).unwrap();
        restored.validate().unwrap();
        let loaded = restore_planet(&restored, &region).unwrap().unwrap();
        assert_eq!(loaded.save_json().unwrap(), planet.save_json().unwrap());
        assert_eq!(
            loaded.knowledge().region(2).unwrap().expedition,
            Some(expedition)
        );
        // The economy saved beside the planet must be the planet's economy.
        let mut stale = restored.clone();
        stale.economy = State::new(123).unwrap().economy;
        assert!(restore_planet(&stale, &region).is_err());
        // So must region 1's world.
        let other = chemifacta_world::Region::generate(8142).unwrap();
        assert!(restore_planet(&restored, &other).is_err());
    }

    #[test]
    fn planet_view_shows_the_public_summary_only() {
        let (region, runtime, state) = one_region_game();
        let mut planet = single_region_planet(region, runtime, state.economy).unwrap();
        planet.send_expedition(3).unwrap();
        let view = crate::planet_view::planet_view(&planet, &[]).unwrap();
        let regions = view["regions"].as_array().unwrap();
        assert_eq!(regions.len(), 6);
        assert_eq!(regions[0]["stage"], "established");
        assert_eq!(regions[0]["can_view"], true);
        assert_eq!(regions[1]["stage"], "rumor");
        assert_eq!(regions[1]["expedition_quote"]["cost"], 400 + 2 * 460);
        assert_eq!(regions[1]["expedition_quote"]["days"], 2 * 12 + 10);
        assert_eq!(regions[1]["name_key"], "planet.region.coastal_port");
        assert_eq!(regions[1]["population_ten_thousands"], 4);
        assert_eq!(regions[2]["expedition"]["outbound_days"], 10);
        assert!(regions[2]["expedition_quote"].is_null());
        assert!(regions[1]["report"].is_null());
        assert_eq!(view["routes"].as_array().unwrap().len(), 8);
        let sea = &view["routes"][5];
        assert_eq!(
            (sea["kind"].as_str(), sea["days"].as_u64()),
            (Some("sea"), Some(4))
        );
        let text = view.to_string();
        for hidden in ["deposit", "grade", "seed", "truth"] {
            assert!(!text.contains(hidden), "{hidden}");
        }
    }

    #[test]
    fn planet_refusals_use_the_design_wording() {
        use crate::planet_view::{Refusal, refusal};
        use chemifacta_planet::{PlanetError, RouteKind};
        let text = |r: Refusal| match r {
            Refusal::Player(t) => t,
            Refusal::Internal(t) => panic!("internal: {t}"),
        };
        assert_eq!(
            text(refusal(PlanetError::NoRoute {
                from: 1,
                to: 2,
                kind: RouteKind::Sea
            })),
            crate::translation::format_source(
                "RUST_PLANET_ERROR_NO_ROUTE",
                &[(
                    "{}",
                    crate::translation::source("RUST_PLANET_ROUTE_SEA").into()
                )]
            )
        );
        assert_eq!(
            text(refusal(PlanetError::InsufficientFunds {
                required: 20000,
                available: 5
            })),
            crate::translation::format_source(
                "RUST_PLANET_ERROR_FUNDS",
                &[("{}", "20,000".into())]
            )
        );
        let cargo = text(refusal(PlanetError::IncompatibleCargo {
            cargo: "recovered_hydrochloric_acid".into(),
            kind: RouteKind::Road,
            reason: chemifacta_logistics::Incompatibility::Corrosive,
        }));
        assert!(cargo.starts_with(crate::translation::source(
            "RUST_REGIONAL_MATERIAL_RECOVERED_ACID"
        )));
        assert!(matches!(
            refusal(PlanetError::Overflow),
            Refusal::Internal(_)
        ));
    }

    #[test]
    fn monetary_presenter_keeps_sign_fraction_and_integer_boundaries() {
        for (value, expected) in [
            ("0", "0"),
            ("999", "999"),
            ("1000", "1,000"),
            ("+1240000.005", "+1,240,000.005"),
            ("-9223372036854775808", "-9,223,372,036,854,775,808"),
            ("18446744073709551615", "18,446,744,073,709,551,615"),
        ] {
            assert_eq!(grouped_money(value), expected);
        }
        assert_eq!(
            econ_error(EconomyError::InsufficientFunds {
                required: 1240000,
                available: 1000
            }),
            crate::translation::format_source(
                "RUST_ECONOMY_ERROR_FUNDS",
                &[("{}", "1,240,000".into()), ("{}", "1,000".into())]
            )
        );
    }

    #[test]
    fn proc5c_purification_boundary_keeps_truth_hidden_and_tracks_ledger_actuals() {
        use chemifacta_core::brine_purification::PurificationMethod;
        use chemifacta_economy::{LedgerCategory, regional::FactorySize};
        use chemifacta_industry::scenario::fully_surveyed_knowledge;
        use chemifacta_process::soda::{SodaRoute, SodaSettings};

        let mut region = chemifacta_world::Region::generate(0x4348454d).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let city = region.truth().cities()[0].position;
        let site = runtime
            .logistics()
            .network()
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;

        let mut state = State::new(9).unwrap();
        // Legacy component fixture advances only its regional domain. RT1
        // integration and migration are covered in research::tests.
        state.research_work = None;
        state
            .economy
            .credit(LedgerCategory::Sale, 200_000_000, "PROC5c test capital")
            .unwrap();
        let legacy_json = serde_json::to_string(&state).unwrap();
        let legacy_doc: Value = serde_json::from_str(&legacy_json).unwrap();
        assert!(legacy_doc.get("factory_purification_actual").is_none());
        let restored_legacy: State = serde_json::from_str(&legacy_json).unwrap();
        assert!(restored_legacy.factory_purification_actual.is_empty());

        let mut planet = single_region_planet(region, runtime, state.economy.clone()).unwrap();
        let custom = purification::parse_settings(
            r#"{"method":"lime_soda","lime_stoichiometric_ratio":1.22,"soda_stoichiometric_ratio":1.12,"settling_time_s":36000}"#,
        )
        .unwrap()
        .unwrap();
        let bypass = purification::parse_settings(r#"{"method":"bypass"}"#)
            .unwrap()
            .unwrap();

        let default_recovery = RecoveryConditions::default();
        let soda_defaults = SodaSettings {
            ammonia_recovery_conditions: Some(default_recovery),
            ..SodaSettings::default()
        };
        let quote = planet
            .quote_factory_purification(
                HOME_REGION,
                site,
                SodaRoute::Solvay,
                soda_defaults,
                FactorySize::Pilot,
                1.0,
                None,
                Some(custom),
            )
            .unwrap();
        let quote_wrapped = chemifacta_economy::regional::KnownFactoryQuote::Estimated {
            quote: Box::new(quote),
            brine_analysis_day: None,
        };
        let quote_text = known_factory_quote(
            &quote_wrapped,
            state.economy.player_view().day,
            crate::industry_session::known_recovery_prediction(
                &chemifacta_research::Notebook::default(),
                &default_recovery,
            ),
            planet.region(HOME_REGION).unwrap().region(),
        )
        .to_string();
        for forbidden in [
            "impurities_kg_per_kg_nacl",
            "extra_components_kg_per_kg_nacl",
            "charge_uncertainty_c_per_mol_nacl",
            "lime_kg_per_t",
            "wet_sludge_kg_per_t",
            "brine_purification",
        ] {
            assert!(!quote_text.contains(forbidden), "{forbidden} in quote");
        }

        let custom_id = planet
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
        let bypass_id = planet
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

        let empty = Vessel::empty(VesselSpec::beaker(1e6));
        let build_view = |industry: &RegionalIndustry, s: &State| {
            let mut view = crate::regional_view::industry_view(
                Some(industry),
                &empty,
                s.factory_days.get(&HOME_REGION),
            )
            .unwrap();
            sanitize_factory_state(
                &mut view,
                Some(industry),
                &s.factory_recovery_history,
                HOME_REGION,
            );
            limestone::add_history(&mut view, &s.factory_limestone_history, HOME_REGION);
            purification::add_actual(&mut view, &s.factory_purification_actual, HOME_REGION);
            view
        };

        let pre_industry = planet.region(HOME_REGION).unwrap().industry().clone();
        state.economy = planet.economy().clone();
        let pre_view = build_view(&pre_industry, &state);
        let pre_text = pre_view.to_string();
        for forbidden in [
            "impurities_kg_per_kg_nacl",
            "extra_components_kg_per_kg_nacl",
            "charge_uncertainty_c_per_mol_nacl",
            "lime_kg_per_t",
            "wet_sludge_kg_per_t",
        ] {
            assert!(!pre_text.contains(forbidden), "{forbidden} in pre_view");
        }
        let rows = pre_view["factories"].as_array().unwrap();
        let pre_custom = rows.iter().find(|r| r["id"] == custom_id).unwrap();
        let pre_bypass = rows.iter().find(|r| r["id"] == bypass_id).unwrap();
        assert_eq!(pre_custom["purification_active"], true);
        assert_eq!(
            pre_custom["purification_settings"]["method"],
            json!(PurificationMethod::LimeSoda)
        );
        assert_eq!(
            pre_custom["purification_settings"]["lime_stoichiometric_ratio"],
            1.22
        );
        assert_eq!(
            pre_custom["purification_settings"]["soda_stoichiometric_ratio"],
            1.12
        );
        assert_eq!(
            pre_custom["purification_settings"]["settling_time_s"],
            36000.0
        );
        assert!(pre_custom["actual_purification"].is_null());
        assert_eq!(pre_bypass["purification_active"], false);
        assert_eq!(
            pre_bypass["purification_settings"]["method"],
            json!(PurificationMethod::Bypass)
        );
        assert!(pre_bypass["actual_purification"].is_null());

        let mut produced_custom = false;
        for _ in 0..20 {
            let day = planet.advance_day().unwrap();
            let report = &day.regions[&HOME_REGION];
            let industry = planet.region(HOME_REGION).unwrap().industry().clone();
            state.economy = planet.economy().clone();
            state.factory_days.insert(
                HOME_REGION,
                crate::regional_view::saved_factory_days(industry.day(), &report.factories),
            );
            let (recovery, limestone, usage) =
                measure_factory_day(&industry, &report.produced, HOME_REGION).unwrap();
            state.factory_recovery_history.extend(recovery);
            state.factory_limestone_history.extend(limestone);
            purification::upsert_usage(&mut state.factory_purification_actual, usage);
            if report.produced.contains(&custom_id) && report.produced.contains(&bypass_id) {
                produced_custom = true;
                break;
            }
        }
        assert!(
            produced_custom,
            "expected both factories to produce within 20 days"
        );

        let post_industry = planet.region(HOME_REGION).unwrap().industry().clone();
        let post_view = build_view(&post_industry, &state);
        let post_rows = post_view["factories"].as_array().unwrap();
        let post_custom = post_rows.iter().find(|r| r["id"] == custom_id).unwrap();
        let post_bypass = post_rows.iter().find(|r| r["id"] == bypass_id).unwrap();
        let actual = &post_custom["actual_purification"];
        assert!(
            actual.is_object(),
            "expected actual_purification after production"
        );
        assert!(actual["lime_kg_per_day"].as_f64().unwrap() > 0.0);
        assert!(actual["soda_recycled_kg_per_day"].as_f64().unwrap() > 0.0);
        assert!(actual["sludge_kg_per_day"].as_f64().unwrap() > 0.0);
        assert!(post_bypass["actual_purification"].is_null());

        // An idle day with no production preserves the last committed ledger record.
        let (_, _, idle_usage) = measure_factory_day(&post_industry, &[], HOME_REGION).unwrap();
        assert!(idle_usage.is_empty());
        purification::upsert_usage(&mut state.factory_purification_actual, idle_usage);
        let saved = serde_json::to_string(&state).unwrap();
        let reloaded: State = serde_json::from_str(&saved).unwrap();
        reloaded.validate().unwrap();
        let reloaded_view = build_view(&post_industry, &reloaded);
        let reloaded_custom = reloaded_view["factories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == custom_id)
            .unwrap();
        assert_eq!(&reloaded_custom["actual_purification"], actual);
    }

    #[test]
    fn loc2_known_factory_quote_uses_analysed_brine_never_true_stock() {
        use chemifacta_economy::LedgerCategory;
        use chemifacta_economy::regional::FactorySize;
        use chemifacta_industry::scenario::fully_surveyed_knowledge;
        use chemifacta_process::soda::{SodaRoute, SodaSettings};
        use chemifacta_world::{
            Estimate, LakeId, Measurement, Property, Substance, SurfaceObservation, SurveyArea,
            SurveyId, SurveyMethod, SurveyReport, SurveyTarget,
        };

        let mut region = chemifacta_world::Region::generate(0x4348454d).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let city = region.truth().cities()[0].position;
        let site = runtime
            .logistics()
            .network()
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;

        let mut economy = Economy::new(9).unwrap();
        economy
            .credit(LedgerCategory::Sale, 200_000_000, "LOC2 test capital")
            .unwrap();
        let mut planet = single_region_planet(region, runtime, economy).unwrap();

        let custom = purification::parse_settings(
            r#"{"method":"lime_soda","lime_stoichiometric_ratio":1.20,"soda_stoichiometric_ratio":1.10,"settling_time_s":36000}"#,
        )
        .unwrap()
        .unwrap();
        let bypass = purification::parse_settings(r#"{"method":"bypass"}"#)
            .unwrap()
            .unwrap();
        let default_recovery = RecoveryConditions::default();
        let soda_defaults = SodaSettings {
            ammonia_recovery_conditions: Some(default_recovery),
            ..SodaSettings::default()
        };
        let pred = crate::industry_session::known_recovery_prediction(
            &chemifacta_research::Notebook::default(),
            &default_recovery,
        );

        // Unanalysed brine (BulkSalt + NaCl ppm only): lime_soda AND bypass both
        // return unestimated quotes (null cost/capacity/water/intakes), while
        // building still succeeds from true composition.
        for pur in [Some(custom), Some(bypass)] {
            let unanalysed = planet
                .quote_factory_known(
                    HOME_REGION,
                    site,
                    SodaRoute::Solvay,
                    soda_defaults.clone(),
                    FactorySize::Pilot,
                    1.0,
                    None,
                    pur,
                )
                .unwrap();
            let view = known_factory_quote(
                &unanalysed,
                planet.economy().player_view().day,
                pred.clone(),
                planet.region(HOME_REGION).unwrap().region(),
            );
            assert_eq!(view["ok"], true);
            assert_eq!(view["brine_estimated"], false);
            assert!(view["brine_analysis_day"].is_null());
            assert!(view["construction_cost"].is_null());
            assert!(view["product_kg_per_day"].is_null());
            assert!(view["water_m3_per_day"].is_null());
            assert!(view["upkeep_per_day"].is_null());
            assert!(view["intake_index"].is_null());
            assert_eq!(view["intakes"], json!([]));
            assert!(!view["sources"].as_array().unwrap().is_empty());
        }

        // Advance past day 4 and apply water analysis reports on day 1 and day 4.
        for _ in 0..4 {
            planet.advance_day().unwrap();
        }
        let reg_ref = planet.region(HOME_REGION).unwrap().region();
        let lake_pos = reg_ref
            .truth()
            .terrain()
            .position(reg_ref.truth().lakes()[0].minimum)
            .unwrap();
        let base_id = reg_ref
            .knowledge()
            .reports()
            .iter()
            .map(|r| r.id.0)
            .max()
            .unwrap_or(0)
            + 1;
        let report_for = |id: u64, day: u64, mgcl2: u64| SurveyReport {
            id: SurveyId(id),
            target: SurveyTarget::Lake(LakeId(1)),
            area: SurveyArea {
                center: lake_pos,
                radius_m: 0,
            },
            day,
            method: SurveyMethod::SampleAnalysis,
            surface: Some(SurfaceObservation::Water),
            measurements: [
                (Substance::NaCl, 100_000),
                (Substance::MgCl2, mgcl2),
                (Substance::CaCl2, 800),
                (Substance::Na2SO4, 300),
            ]
            .into_iter()
            .map(|(s, value)| Measurement {
                property: Property::DissolvedComponentMgPerWaterLiter(s),
                estimate: Estimate {
                    value,
                    absolute_uncertainty: 50,
                },
            })
            .collect(),
        };

        let mut region_with_assay = planet.region(HOME_REGION).unwrap().region().clone();
        region_with_assay
            .apply_survey(report_for(base_id, 1, 1_500))
            .unwrap();
        region_with_assay
            .apply_survey(report_for(base_id + 1, 4, 4_200))
            .unwrap();
        let industry_same = planet.region(HOME_REGION).unwrap().industry().clone();

        let q1 = industry_same
            .quote_build_known(
                &region_with_assay,
                site,
                SodaRoute::Solvay,
                soda_defaults.clone(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(custom),
            )
            .unwrap();
        let v1 = known_factory_quote(&q1, 4, pred.clone(), &region_with_assay);
        assert_eq!(v1["brine_estimated"], true);
        assert_eq!(v1["brine_analysis_day"], 4);
        assert!(v1["construction_cost"].as_u64().unwrap() > 0);
        assert!(v1["product_kg_per_day"].as_f64().unwrap() > 0.0);

        // Mutating true lake stock does not change the quote while the analysis report matches.
        let fresh_mut = chemifacta_world::Region::generate(0x4348454d).unwrap();
        let mut raw: Value = serde_json::from_slice(&fresh_mut.save_json().unwrap()).unwrap();
        let old_mg = raw["region"]["truth"]["lakes"][0]["stock"]["salts"]["MgCl2"]
            .as_u64()
            .unwrap_or(0);
        let new_mg = old_mg.saturating_mul(4).max(80_000_000_000);
        raw["region"]["truth"]["lakes"][0]["stock"]["salts"]["MgCl2"] = json!(new_mg);
        let init_mg = raw["region"]["truth"]["lakes"][0]["initial_stock"]["salts"]["MgCl2"]
            .as_u64()
            .unwrap_or(0);
        raw["region"]["truth"]["lakes"][0]["initial_stock"]["salts"]["MgCl2"] =
            json!(init_mg + (new_mg - old_mg));
        let mut region_mut =
            chemifacta_world::Region::load_json(&serde_json::to_vec(&raw).unwrap()).unwrap();
        let mut industry_mut = RegionalIndustry::new(&mut region_mut).unwrap();
        let mut mut_econ = Economy::new(9).unwrap();
        for _ in 0..4 {
            industry_mut
                .advance_day(&mut region_mut, &mut mut_econ)
                .unwrap();
        }
        for report in region_with_assay.knowledge().reports() {
            region_mut.apply_survey(report.clone()).unwrap();
        }
        let q2 = industry_mut
            .quote_build_known(
                &region_mut,
                site,
                SodaRoute::Solvay,
                soda_defaults,
                FactorySize::Pilot,
                1.0,
                None,
                Some(custom),
            )
            .unwrap();
        assert_ne!(
            industry_same
                .source_brine_design_with(planet.region(HOME_REGION).unwrap().region(), custom)
                .unwrap(),
            industry_mut
                .source_brine_design_with(&region_mut, custom)
                .unwrap()
        );
        let v2 = known_factory_quote(&q2, 4, pred, &region_mut);
        assert_eq!(v1, v2);

        // Unanalysed state still builds from true lake stock.
        let built_id = planet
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
        assert!(
            planet
                .region(HOME_REGION)
                .unwrap()
                .industry()
                .factories()
                .contains_key(&built_id)
        );
    }

    #[test]
    fn salt1c_warehouse_market_and_saltworks_details_preserve_knowledge_boundaries() {
        use chemifacta_economy::regional::{FactoryDesign, FactorySize, SaltworksConditions};
        use chemifacta_industry::scenario::fully_surveyed_knowledge;

        let config = planet_config().unwrap().clone();
        let mut region = chemifacta_world::Region::generate(0x4348454d).unwrap();
        let city = region.truth().cities()[0].position;
        let lake_id = region.truth().lakes()[0].id;
        let lake_pos = region
            .truth()
            .terrain()
            .position(region.truth().lakes()[0].minimum)
            .unwrap();
        let full = fully_surveyed_knowledge(&region).unwrap();
        for r in full.reports() {
            region.apply_survey(r.clone()).unwrap();
        }
        region
            .apply_survey(chemifacta_world::SurveyReport {
                id: chemifacta_world::SurveyId(9902),
                day: 0,
                target: chemifacta_world::SurveyTarget::Lake(lake_id),
                area: chemifacta_world::SurveyArea {
                    center: lake_pos,
                    radius_m: 0,
                },
                method: chemifacta_world::SurveyMethod::SampleAnalysis,
                surface: Some(chemifacta_world::SurfaceObservation::Water),
                measurements: [
                    (chemifacta_world::Substance::NaCl, 180_000),
                    (chemifacta_world::Substance::MgCl2, 8_100),
                    (chemifacta_world::Substance::CaCl2, 900),
                    (chemifacta_world::Substance::Na2SO4, 1_800),
                ]
                .into_iter()
                .map(|(s, value)| chemifacta_world::Measurement {
                    property: chemifacta_world::Property::DissolvedComponentMgPerWaterLiter(s),
                    estimate: chemifacta_world::Estimate {
                        value,
                        absolute_uncertainty: 50,
                    },
                })
                .collect(),
            })
            .unwrap();
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = Economy::new(10).unwrap();
        economy.borrow("medium").unwrap();
        economy.borrow("large").unwrap();
        let mut planet =
            chemifacta_planet::World::from_single_region(config, region, runtime, economy).unwrap();
        let shore = planet
            .region(HOME_REGION)
            .unwrap()
            .industry()
            .logistics()
            .network()
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;

        // Put a legacy NaCl batch into State::product to verify it stays off regional warehouse.
        let mut legacy = chemifacta_lab::Vessel::empty(chemifacta_lab::VesselSpec::beaker(1000.0));
        legacy.inventory.push(chemifacta_lab::ChemicalAmount {
            formula: "NaCl".into(),
            phase: chemifacta_lab::Phase::Solid,
            mol: 10.0,
        });

        let conds = SaltworksConditions::traditional();
        let q_sw = planet
            .quote_factory_saltworks(HOME_REGION, shore, conds, FactorySize::Pilot, 1.0, None)
            .unwrap();
        let q_view = known_factory_quote(
            &q_sw,
            0,
            Value::Null,
            planet.region(HOME_REGION).unwrap().region(),
        );
        assert_eq!(q_view["method_code"], "saltworks");
        assert!(q_view["pond_area_m2"].is_number());
        assert!(q_view["wet_product_kg_per_day"].as_f64().unwrap() > 0.0);
        assert!(q_view["dry_nacl_fraction"].as_f64().unwrap() > 0.0);

        let sw_id = planet
            .build_factory_design(
                HOME_REGION,
                shore,
                FactoryDesign::Saltworks(conds),
                FactorySize::Pilot,
                0.25,
                None,
            )
            .unwrap();

        // Day 0 (pre-operation): pond_area_m2 present, daily quantities sanitized away,
        // emissions empty, and legacy lab product excluded from regional warehouse.
        let pre_industry = planet.region(HOME_REGION).unwrap().industry().clone();
        let mut pre_view =
            crate::regional_view::industry_view(Some(&pre_industry), &legacy, None).unwrap();
        sanitize_factory_state(&mut pre_view, Some(&pre_industry), &[], HOME_REGION);
        let pre_row = pre_view["factories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == sw_id)
            .unwrap();
        assert!(pre_row["pond_area_m2"].is_number());
        assert!(pre_row.get("salt_kg_per_day").is_none());
        assert!(pre_row.get("bittern_kg_per_day").is_none());
        assert!(pre_row.get("gypsum_kg_per_day").is_none());
        assert!(pre_row["emissions"].as_array().is_none());
        assert!(pre_view["warehouse"].as_array().unwrap().is_empty());

        // Legacy facility NaCl keeps player_view.warehouse_available true while staying off the
        // regional warehouse list, and clears warehouse_available once sold/emptied.
        let mut pv_state = State::new(10).unwrap();
        pv_state.product = legacy.clone();
        let pv_with_legacy = player_view_from(&pv_state, Some(&pre_industry)).unwrap();
        assert_eq!(pv_with_legacy["warehouse_available"], true);
        assert!(pv_with_legacy["warehouse"].as_array().unwrap().is_empty());
        pv_state.product.inventory.clear();
        let pv_cleared = player_view_from(&pv_state, Some(&pre_industry)).unwrap();
        assert_eq!(pv_cleared["warehouse_available"], false);

        // Advance until first production (~2 days).
        for _ in 0..4 {
            planet.advance_day().unwrap();
            if planet.region(HOME_REGION).unwrap().industry().factories()[&sw_id].produced_days > 0
            {
                break;
            }
        }
        assert!(
            planet.region(HOME_REGION).unwrap().industry().factories()[&sw_id].produced_days > 0
        );
        let post_industry = planet.region(HOME_REGION).unwrap().industry().clone();
        let mut post_view =
            crate::regional_view::industry_view(Some(&post_industry), &legacy, None).unwrap();
        sanitize_factory_state(&mut post_view, Some(&post_industry), &[], HOME_REGION);
        let post_row = post_view["factories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == sw_id)
            .unwrap();
        assert!(post_row["salt_kg_per_day"].as_f64().unwrap() > 0.0);
        assert!(post_row["bittern_kg_per_day"].is_number());
        assert!(post_row["gypsum_kg_per_day"].is_number());
        assert!(post_row["emissions"].as_array().unwrap().is_empty());
        let wh = post_view["warehouse"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["component"] == "NaCl")
            .unwrap();
        assert_eq!(
            wh["label"],
            crate::translation::source("RUST_REGIONAL_MATERIAL_SALT")
        );
        assert!(wh["mass_kg"].as_f64().unwrap() > 0.0);
        assert!(wh["purity"].is_null());

        // Remote region city market permits NaCl (city) while export remains disallowed.
        assert!(regions::check_remote_market_component("NaCl", false).is_ok());
        assert!(regions::check_remote_market_component("NaCl", true).is_err());

        // Verify FactoryProduct::Salt maps into product_vessel and quotes at the city market.
        let vessel = crate::regional_view::product_vessel(
            &post_industry,
            chemifacta_economy::regional::FactoryProduct::Salt,
        )
        .unwrap();
        let market_q = planet
            .economy()
            .market_quote_in(HOME_REGION, "NaCl", &vessel)
            .unwrap();
        assert!(market_q.mass_kg.value > 0.0 && market_q.amount > 0);
        let market_r2 = planet.economy().market_quote_in(2, "NaCl", &vessel);
        assert!(market_r2.is_err() || market_r2.unwrap().mass_kg.value > 0.0);
        let mut consumed_industry = post_industry.clone();
        consume_product(
            &mut consumed_industry,
            chemifacta_economy::regional::FactoryProduct::Salt,
        )
        .unwrap();
        let emptied_vessel = crate::regional_view::product_vessel(
            &consumed_industry,
            chemifacta_economy::regional::FactoryProduct::Salt,
        )
        .unwrap();
        assert!(emptied_vessel.inventory.is_empty());
    }
}

#[cfg(test)]
mod ledger_metadata_tests {
    use super::*;
    #[test]
    fn old_documents_receive_current_metadata_and_only_unsupported_schemas_are_rejected() {
        let file = State::new(1).unwrap();
        let mut json = serde_json::to_value(file).unwrap();
        json.as_object_mut().unwrap().remove("ledger");
        let restored: State = serde_json::from_value(json.clone()).unwrap();
        let saved = serde_json::to_value(restored).unwrap();
        assert_eq!(saved["ledger"]["version"], "ledger-1");
        json["ledger"] = serde_json::json!({"version":"ledger-1","content_hash":"wrong"});
        let restored: State = serde_json::from_value(json.clone()).unwrap();
        let upgraded = serde_json::to_value(restored).unwrap();
        assert_eq!(upgraded, saved);
        json["ledger"]["version"] = "ledger-2".into();
        assert!(serde_json::from_value::<State>(json).is_err());
    }
}
