//! M12 UI boundary: explicit public cartography, measured supply points and
//! calculated engineering alternatives. Never serialize Region/RegionTruth.
//! The omniscient fixture is isolated behind the explicitly named start_demo.
use crate::economy_session::grouped_money;
use crate::notebook_session::NotebookSession;
use chemifacta_core::ammonia_recovery::RecoveryConditions;
use chemifacta_research::{
    Notebook,
    ammonia_recovery::{RecoveryPrediction, RecoveryPredictionScope},
    preheater::PreheaterQuery,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use chemifacta_industry::{
    AcidSupply, CandidateEvaluation, Costs, Evaluator, Material, Origin, ProcessPlan, Terminal,
    scenario::fully_surveyed_knowledge,
};
use chemifacta_logistics::{
    CargoDefinition, CargoState, Catalog, FlowDirection, LinkId, LinkPlan, LogisticsError, Network,
    Node, NodeId, RouteQuote, TransportMode,
};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
use chemifacta_world::{
    Cell, Geology, PlayerKnowledge, Position, Property, Region, Substance, SurveyTarget, Terrain,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const STRIDE: u32 = 40;
const PRODUCT_T_PER_DAY: f64 = 0.1;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Options {
    recovery_before: f64,
    recovery_after: f64,
    before_conditions: Option<chemifacta_core::ammonia_recovery::RecoveryConditions>,
    after_conditions: Option<chemifacta_core::ammonia_recovery::RecoveryConditions>,
    route: String,
    acid: String,
    disposal: String,
    ammonia_price: f64,
    known_limestone: bool,
    known_coal: bool,
    known_sulfur: bool,
    known_brine: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            recovery_before: 0.8,
            recovery_after: 0.995,
            before_conditions: None,
            after_conditions: None,
            route: "both".into(),
            acid: "auto".into(),
            disposal: "onsite".into(),
            ammonia_price: Costs::bundled().map_or(f64::NAN, |costs| costs.ammonia_per_kg),
            known_limestone: true,
            known_coal: true,
            known_sulfur: true,
            known_brine: true,
        }
    }
}

impl Options {
    fn validate(&self) -> Result<(), String> {
        ensure(
            [self.recovery_before, self.recovery_after]
                .into_iter()
                .all(|r| r.is_finite() && (0.0..=1.0).contains(&r)),
            crate::translation::source("RUST_INDUSTRY_ERROR_RECOVERY"),
        )?;
        ensure(
            ["both", "leblanc", "solvay"].contains(&self.route.as_str()),
            crate::translation::source("RUST_INDUSTRY_ERROR_ROUTE"),
        )?;
        ensure(
            ["auto", "purchased", "onsite"].contains(&self.acid.as_str()),
            crate::translation::source("RUST_INDUSTRY_ERROR_ACID"),
        )?;
        ensure(
            ["onsite", "city"].contains(&self.disposal.as_str()),
            crate::translation::source("RUST_INDUSTRY_ERROR_DISPOSAL"),
        )?;
        ensure(
            self.ammonia_price.is_finite() && (0.0..=1e9).contains(&self.ammonia_price),
            crate::translation::source("RUST_INDUSTRY_ERROR_AMMONIA_PRICE"),
        )
    }

    fn allows(&self, material: Material) -> bool {
        match material {
            Material::Limestone => self.known_limestone,
            Material::FuelCarbon | Material::ReducingCarbon => self.known_coal,
            Material::Sulfur => self.known_sulfur,
            Material::Salt | Material::Brine => self.known_brine,
            _ => true,
        }
    }
}

struct IndustryState {
    region: Region,
    // A separate, immutable fixture. Never applied to region.knowledge().
    demo_knowledge: Option<PlayerKnowledge>,
    model: ProcessModel,
    /// T1c: the region's M13 environment on its first day (river flows and
    /// lake salinity), for the OPS1 water-intake rule; built on first use.
    environment: std::sync::OnceLock<chemifacta_environment::Environment>,
    /// SALT1b-3: the city merchant's salt design (sulfate route), from that
    /// environment's lake; built on first use. Never saved.
    merchant_salt: std::sync::OnceLock<Option<chemifacta_process::soda::SaltFeedDesign>>,
    /// ECON2b-1: the region's merchant chemical market of today, which the
    /// sandbox study prices purchased acid from (None: the demo, or a game
    /// before the markets).
    merchant_market: Option<chemifacta_economy::MerchantBook>,
    /// CH1c-2.1: the region's own freight network of today (the public map
    /// and the lines the player built, as the construction quote routes over
    /// it). Set only on the sandbox screen; the demo compares on the public
    /// map.
    actual_network: Option<Network>,
}

fn demo_knowledge(region: &Region) -> Result<PlayerKnowledge, String> {
    // SALT1b-2 (decision 4b): region 6's lake is analysed like the others.
    let mut knowledge = fully_surveyed_knowledge(region).map_err(reason)?;
    let next_id = knowledge
        .reports()
        .iter()
        .map(|r| r.id.0)
        .max()
        .unwrap_or(0)
        + 1;
    let terrain = region.truth().terrain();
    let step: u64 = 100;
    for (offset, lake) in region.truth().lakes().iter().enumerate() {
        if lake.stock.water.0 == 0 || lake.stock.salts.amount(Substance::NaCl).0 == 0 {
            continue;
        }
        let Some(center) = terrain.position(lake.minimum) else {
            continue;
        };
        let water_l = u128::from(lake.stock.water.0);
        let mut measurements = Vec::new();
        for &salt in &[
            Substance::NaCl,
            Substance::MgCl2,
            Substance::CaCl2,
            Substance::Na2SO4,
            Substance::KCl,
        ] {
            let amount = lake.stock.salts.amount(salt).0;
            if salt == Substance::KCl && amount == 0 {
                continue;
            }
            let concentration = u64::try_from(u128::from(amount) * 1000 / water_l)
                .map_err(|_| "demo salinity overflow".to_string())?;
            let value = if concentration == 0 {
                0
            } else {
                (concentration / step) * step + step / 2
            };
            measurements.push(chemifacta_world::Measurement {
                property: Property::DissolvedComponentMgPerWaterLiter(salt),
                estimate: chemifacta_world::Estimate {
                    value,
                    absolute_uncertainty: step / 2,
                },
            });
        }
        knowledge
            .apply(chemifacta_world::SurveyReport {
                id: chemifacta_world::SurveyId(next_id + offset as u64),
                target: SurveyTarget::Lake(lake.id),
                area: chemifacta_world::SurveyArea {
                    center,
                    radius_m: 0,
                },
                day: region.truth().day(),
                method: chemifacta_world::SurveyMethod::SampleAnalysis,
                surface: Some(chemifacta_world::SurfaceObservation::Water),
                measurements,
            })
            .map_err(reason)?;
    }
    Ok(knowledge)
}

impl IndustryState {
    /// The comparison screens (the sandbox's and the demo's) use notebook
    /// measurements: the ammonia route is costed at the player's recorded
    /// estimate for the screen's conditions only (LOC1), never at the model's
    /// recovery. CH1c-2 (LOC1 6 章 1): the actual screen shows those costs,
    /// in the same form as the demo. Missing operating conditions stand for
    /// the default ones, so the legacy scalar recoveries (assumed values,
    /// not observations) never enter a cost or the view.
    fn evaluate_known(&self, options: &Options, notebook: &Notebook) -> Result<Value, String> {
        let options = Options {
            before_conditions: Some(options.before_conditions.unwrap_or_default()),
            after_conditions: Some(options.after_conditions.unwrap_or_default()),
            ..options.clone()
        };
        let mut view = self.evaluate_at(&options, PRODUCT_T_PER_DAY, notebook)?;
        if let Some(public) = view["options"].as_object_mut() {
            public.remove("recovery_before");
            public.remove("recovery_after");
        }
        view["schema_version"] = json!(2);
        view["scope"] = json!("notebook_measurements");
        view["economics_available"] = json!(true);
        Ok(view)
    }

    fn generate(seed: i64, demo: bool) -> Result<Self, String> {
        let region = Region::generate(u64::from_le_bytes(seed.to_le_bytes())).map_err(reason)?;
        let demo_knowledge = demo.then(|| demo_knowledge(&region)).transpose()?;
        Ok(Self {
            region,
            demo_knowledge,
            model: ProcessModel::soda().map_err(reason)?,
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        })
    }

    fn knowledge(&self, options: &Options) -> Result<PlayerKnowledge, String> {
        let source = self
            .demo_knowledge
            .as_ref()
            .unwrap_or_else(|| self.region.knowledge());
        let mut knowledge = PlayerKnowledge::default();
        for report in source.reports() {
            let mut report = report.clone();
            // Remove only observations whose source kind the caller disabled.
            // No filter can manufacture knowledge or mutate the source record.
            report
                .measurements
                .retain(|m| match (report.target, m.property) {
                    (SurveyTarget::Deposit(_), Property::MassFractionPpm(Substance::CaCO3)) => {
                        options.known_limestone
                    }
                    (SurveyTarget::Deposit(_), Property::MassFractionPpm(Substance::C)) => {
                        options.known_coal
                    }
                    (SurveyTarget::Deposit(_), Property::MassFractionPpm(Substance::S)) => {
                        options.known_sulfur
                    }
                    (SurveyTarget::Lake(_), _) => options.known_brine,
                    _ => true,
                });
            if !report.measurements.is_empty() {
                knowledge.apply(report).map_err(reason)?;
            }
        }
        Ok(knowledge)
    }

    /// T1c: the water-intake rule of this region on `scenario`'s map (with
    /// `network`: the scenario's, or one with lines added).
    fn intakes<'a>(
        &'a self,
        scenario: &'a PublicScenario,
        network: &'a Network,
    ) -> Result<Intakes<'a>, String> {
        Ok(Intakes {
            rule: chemifacta_economy::regional::IntakeRule {
                environment: self.environment()?,
            },
            region: &self.region,
            map: chemifacta_economy::regional::IntakeMap {
                network,
                catalog: &scenario.catalog,
                terminals: &scenario.terminals,
                shores: &scenario.shores,
            },
        })
    }

    /// SALT1b-3: the city merchant's salt design for the sulfate route: the
    /// one `synchronize_transport` read from the planet's live lake, else the
    /// region's own lake. A region whose lake belongs to the runtime
    /// (`Region::delegate_water`) has an empty lake here; until the screen
    /// synchronizes, its study takes no merchant design (pure NaCl), which
    /// only the opening view (whose options and map the screen keeps) uses.
    fn merchant_salt(&self) -> Result<Option<chemifacta_process::soda::SaltFeedDesign>, String> {
        if let Some(d) = self.merchant_salt.get() {
            return Ok(d.clone());
        }
        if self.region.water_is_delegated() {
            return Ok(None);
        }
        let built = chemifacta_economy::regional::merchant_salt_feed_design(
            self.environment()?,
            &self.region,
        )
        .map_err(reason)?;
        Ok(self.merchant_salt.get_or_init(|| built).clone())
    }

    /// T1c: the region's environment for the water-intake rule.
    fn environment(&self) -> Result<&chemifacta_environment::Environment, String> {
        if let Some(e) = self.environment.get() {
            return Ok(e);
        }
        let built = chemifacta_environment::Environment::from_region(self.region.truth())
            .map_err(reason)?;
        Ok(self.environment.get_or_init(|| built))
    }

    /// The surveyed comparison without research records: the summary shows
    /// no recovery (R2), only 「この条件の回収率は、まだ測っていません。」.
    fn evaluate(&self, options: &Options) -> Result<Value, String> {
        self.evaluate_recorded(options, &Notebook::default())
    }

    /// The surveyed comparison. The recovery in its before/after summary is
    /// the player's recorded estimate for the before/after operating
    /// conditions (P4b), never the model's value or the M12c fixed pair.
    fn evaluate_recorded(&self, options: &Options, notebook: &Notebook) -> Result<Value, String> {
        self.evaluate_at(options, PRODUCT_T_PER_DAY, notebook)
    }

    fn evaluate_at(
        &self,
        options: &Options,
        product_t_per_day: f64,
        notebook: &Notebook,
    ) -> Result<Value, String> {
        options.validate()?;
        for conditions in [options.before_conditions, options.after_conditions]
            .into_iter()
            .flatten()
        {
            conditions.validate().map_err(reason)?;
        }
        let knowledge = self.knowledge(options)?;
        let scenario = PublicScenario::build(&self.region, &knowledge, options)?;
        let mut costs = Costs::bundled().map_err(reason)?;
        costs.ammonia_per_kg = options.ammonia_price;
        let evaluator = Evaluator {
            network: &scenario.network,
            catalog: &scenario.catalog,
            knowledge: &knowledge,
            terminals: &scenario.terminals,
            costs: &costs,
            product_t_per_day,
        };
        // CH1c-2.1: the sandbox compares over the region's own network
        // (built lines included); the demo over the public map.
        let actual = self
            .actual_network
            .as_ref()
            .map(|actual| scenario.routed_over(actual))
            .transpose()?;
        let network = actual.as_ref().unwrap_or(&scenario.network);
        let evaluator = Evaluator {
            network,
            ..evaluator
        };
        let intakes = self.intakes(&scenario, network)?;
        // P4b: the summary's 研究前/研究後 are the screen's: the default
        // conditions and the selected ones, estimated from the records only.
        let predictions = [options.before_conditions, options.after_conditions]
            .map(|conditions| known_recovery_prediction(notebook, &conditions.unwrap_or_default()));
        // R3c: the limestone of a still with a pre-heater, from the records.
        let limestones = [options.before_conditions, options.after_conditions].map(|conditions| {
            known_limestone_prediction(notebook, &conditions.unwrap_or_default())
        });
        // LOC1: the ammonia route's costs use the same recorded estimate
        // (never the model's recovery for the conditions).
        let estimate = |p: &Value| p["fraction"].as_f64();
        let limestone = |p: &Value| {
            p["limestone_kg_per_t"].as_f64().map(|kg| {
                let basis = match p["basis"].as_str() {
                    Some("mother_liquor_pilot") => chemifacta_industry::LimestoneBasis::StillOnly,
                    _ => chemifacta_industry::LimestoneBasis::TotalPlant,
                };
                (kg, basis)
            })
        };
        // Only a study comparing the sulfate route reads the merchant's salt.
        let salt = if options.route == "solvay" {
            None
        } else {
            self.merchant_salt()?
        };
        let market = self.merchant_market.as_ref();
        let stage = |i: usize| {
            let (recovery, conditions) = if i == 0 {
                (options.recovery_before, options.before_conditions)
            } else {
                (options.recovery_after, options.after_conditions)
            };
            Stage::evaluate(
                &self.model,
                &evaluator,
                &intakes,
                &scenario.candidates,
                options,
                recovery,
                conditions,
                estimate(&predictions[i]),
                limestone(&limestones[i]),
                salt.as_ref(),
                market,
            )
        };
        // PERF3c (a): the two stages are independent (their caches are
        // exact-input memos); off wasm32 the after stage runs on its own
        // thread. The before stage's error still comes first.
        #[cfg(not(target_arch = "wasm32"))]
        let (before, after) = std::thread::scope(|scope| {
            let after = scope.spawn(|| stage(1));
            let before = stage(0);
            (
                before,
                after
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            )
        });
        #[cfg(target_arch = "wasm32")]
        let (before, after) = (stage(0), stage(1));
        let (before, after) = (before?, after?);
        let (explanation, changes) = explain(&before, &after, &predictions);
        // P4b: each row's recovery is the stage's recorded estimate, or none
        // (「回収率：まだ測っていません」 on the screen); the model's
        // `recovery` stays in the data for the calculation only.
        let break_even: Vec<_> = [&before, &after]
            .into_iter()
            .zip(&predictions)
            .filter_map(|(s, prediction)| {
                let mut row = s.break_even(&costs)?;
                row["recovery_estimate_text"] = json!(recorded_recovery_text(prediction));
                Some(row)
            })
            .collect();
        let [before_prediction, after_prediction] = predictions;
        let [before_limestone, after_limestone] = limestones;
        let mut before_view = before.view(network)?;
        before_view["recovery_estimate_text"] = json!(recorded_recovery_text(&before_prediction));
        before_view["prediction"] = before_prediction;
        before_view["limestone_prediction"] = before_limestone;
        let mut after_view = after.view(network)?;
        after_view["recovery_estimate_text"] = json!(recorded_recovery_text(&after_prediction));
        after_view["prediction"] = after_prediction;
        after_view["limestone_prediction"] = after_limestone;
        Ok(json!({
            "ok": true, "schema_version": 1,
            "scope": if self.demo_knowledge.is_some() {"demo_full_survey"} else {"player_knowledge"},
            "demo": self.demo_knowledge.is_some(), "options": options,
            "map": scenario.map_view(&self.region)?,
            "before": before_view, "after": after_view,
            "break_even": break_even, "explanation": explanation, "changes": changes,
            "product_t_per_day": product_t_per_day,
            "limitations": [
                crate::translation::source("RUST_INDUSTRY_NOTE_CANDIDATE_COMPARISON"),
                crate::translation::source("RUST_INDUSTRY_NOTE_PROVISIONAL_ECONOMY"),
                crate::translation::source("RUST_INDUSTRY_NOTE_REFINING_BOUNDARY"),
                crate::translation::source("RUST_INDUSTRY_NOTE_DISPOSAL_BOUNDARY"),
                crate::translation::source("RUST_INDUSTRY_NOTE_EMISSIONS_BOUNDARY"),
                crate::translation::source("RUST_INDUSTRY_NOTE_ACID_APPROXIMATION")
            ]
        }))
    }
}

/// Public road/candidate topology depends on terrain and mapped surface features
/// only. Extra resource spurs are built exclusively from retained survey areas.
/// Deliberately does not call omniscient_demo_scenario or read deposits().
struct PublicScenario {
    network: Network,
    catalog: Catalog,
    terminals: Vec<Terminal>,
    candidates: Vec<NodeId>,
    /// T1c: the shore point of every lake (OPS1: a fresh lake's is an
    /// intake).
    shores: BTreeMap<chemifacta_world::LakeId, NodeId>,
}

impl PublicScenario {
    fn build(
        region: &Region,
        knowledge: &PlayerKnowledge,
        options: &Options,
    ) -> Result<Self, String> {
        let world = region.truth();
        let terrain = world.terrain();
        let level = lake_level(region)?;
        let dry = |cell| terrain.elevation_mm(cell).is_some_and(|h| h >= level);
        // T1b.1: a factory site stands the freeboard above the day's water
        // (the same rule as `chemifacta_industry::public::PublicScenario`).
        let floor = chemifacta_industry::public::site_floor_mm(region)?;
        let site = |cell| terrain.elevation_mm(cell).is_some_and(|h| h >= floor);
        let node_id = |cell: Cell| NodeId(cell.z * terrain.side() + cell.x);
        let mut catalog = Catalog::bundled().map_err(reason)?;
        for (id, state, corrosive) in [
            (
                "recovered_hydrochloric_acid",
                CargoState::CorrosiveLiquid,
                true,
            ),
            ("soda_residue", CargoState::BulkSolid, false),
            ("soda_effluent", CargoState::CorrosiveLiquid, true),
        ] {
            catalog.cargo.push(CargoDefinition {
                id: id.into(),
                state,
                corrosive,
                temperature_mk: 298150,
                pressure_pa: 101325,
            });
        }
        let mut cells = BTreeMap::new();
        for z in (0..terrain.side()).step_by(STRIDE as usize) {
            for x in (0..terrain.side()).step_by(STRIDE as usize) {
                let cell = Cell { x, z };
                if dry(cell) {
                    cells.insert(node_id(cell), cell);
                }
            }
        }
        let grid = cells.clone();
        ensure(
            !grid.is_empty(),
            crate::translation::source("RUST_INDUSTRY_ERROR_CANDIDATES_MISSING"),
        )?;
        let mut candidates: BTreeSet<_> = grid
            .iter()
            .filter(|&(_, &cell)| site(cell))
            .map(|(&id, _)| id)
            .collect();
        let mut terminals = Vec::new();
        let mut shores = BTreeMap::new();
        let mut shore_sites = BTreeMap::new();
        // A mapped shoreline is public whether its NaCl composition is known.
        for lake in world.lakes() {
            let center = terrain
                .position(lake.minimum)
                .ok_or(crate::translation::source("RUST_WORLD_ERROR_LAKE_POSITION"))?;
            let shore = terrain
                .cells()
                .filter(|&c| dry(c))
                .min_by_key(|&c| (distance2(terrain.position(c).unwrap(), center), c))
                .ok_or(crate::translation::source(
                    "RUST_INDUSTRY_ERROR_SHORE_MISSING",
                ))?;
            cells.insert(node_id(shore), shore);
            shores.insert(lake.id, shore);
            // T1b.1: the intake stays at the water's edge; the factory site
            // moves to the nearest point high enough above the water.
            let at = terrain
                .position(shore)
                .ok_or(crate::translation::source("RUST_WORLD_ERROR_LAKE_POSITION"))?;
            let shore_site = terrain
                .cells()
                .filter(|&c| site(c))
                .min_by_key(|&c| (distance2(terrain.position(c).unwrap(), at), c))
                .ok_or(crate::translation::source(
                    "RUST_INDUSTRY_ERROR_SHORE_MISSING",
                ))?;
            cells.insert(node_id(shore_site), shore_site);
            candidates.insert(node_id(shore_site));
            shore_sites.insert(lake.id, shore_site);
        }
        for city in world.cities() {
            let cell = terrain
                .cell_at(city.position)
                .ok_or(crate::translation::source("RUST_WORLD_ERROR_CITY_POSITION"))?;
            if !dry(cell) {
                continue;
            }
            cells.insert(node_id(cell), cell);
            if site(cell) {
                candidates.insert(node_id(cell));
            }
            for material in [
                Material::Product,
                Material::Ammonia,
                Material::SulfuricAcid,
                Material::CarbonDioxide,
                Material::RecoveredAcid,
            ] {
                terminals.push(Terminal {
                    material,
                    node: node_id(cell),
                    origin: Origin::Public,
                });
            }
            if options.disposal == "city" {
                for material in [Material::SolidWaste, Material::LiquidWaste] {
                    terminals.push(Terminal {
                        material,
                        node: node_id(cell),
                        origin: Origin::Public,
                    });
                }
            }
        }
        let river_cells: BTreeSet<_> = world
            .rivers()
            .iter()
            .flat_map(|r| r.path.iter().copied())
            .filter(|&c| dry(c))
            .collect();
        let intakes: BTreeSet<_> = grid
            .values()
            .filter_map(|&cell| {
                river_cells
                    .iter()
                    .min_by_key(|&&c| {
                        (
                            distance2(
                                terrain.position(c).unwrap(),
                                terrain.position(cell).unwrap(),
                            ),
                            c,
                        )
                    })
                    .copied()
            })
            .collect();
        for cell in intakes {
            cells.insert(node_id(cell), cell);
            terminals.push(Terminal {
                material: Material::Water,
                node: node_id(cell),
                origin: Origin::Public,
            });
        }
        let public_cells = cells.clone();
        let mut pipes = BTreeSet::new();
        let mut latest = BTreeMap::new();
        for report in knowledge.reports() {
            latest.insert(report.target, report);
        }
        for (&target, report) in &latest {
            let cell = terrain
                .cell_at(report.area.center)
                .ok_or(crate::translation::source(
                    "RUST_WORLD_ERROR_SURVEY_OUTSIDE",
                ))?;
            match target {
                SurveyTarget::Deposit(id) if dry(cell) => {
                    for (substance, materials) in [
                        (Substance::CaCO3, &[Material::Limestone][..]),
                        (
                            Substance::C,
                            &[Material::FuelCarbon, Material::ReducingCarbon][..],
                        ),
                        (Substance::S, &[Material::Sulfur][..]),
                    ] {
                        if knowledge
                            .estimate(target, Property::MassFractionPpm(substance))
                            .is_some_and(|e| e.value > 0)
                        {
                            for &material in materials {
                                if options.allows(material) {
                                    cells.insert(node_id(cell), cell);
                                    terminals.push(Terminal {
                                        material,
                                        node: node_id(cell),
                                        origin: Origin::Deposit(id),
                                    });
                                }
                            }
                        }
                    }
                }
                SurveyTarget::Lake(id) if options.known_brine => {
                    let known = knowledge
                        .estimate(target, Property::MassFractionPpm(Substance::NaCl))
                        .is_some_and(|e| e.value > 0)
                        && knowledge
                            .estimate(target, Property::BulkSaltMgPerWaterLiter)
                            .is_some_and(|e| e.value > 0);
                    if !known {
                        continue;
                    }
                    if let Some(&shore) = shores.get(&id) {
                        cells.insert(node_id(cell), cell);
                        terminals.push(Terminal {
                            material: Material::Brine,
                            node: node_id(cell),
                            origin: Origin::Lake(id),
                        });
                        terminals.push(Terminal {
                            material: Material::Salt,
                            node: node_id(shore),
                            origin: Origin::Lake(id),
                        });
                        if cell != shore && !dry(cell) {
                            pipes.insert((cell, shore));
                        }
                    }
                }
                _ => {}
            }
        }
        if options.disposal == "onsite" {
            for &node in &candidates {
                for material in [Material::SolidWaste, Material::LiquidWaste] {
                    terminals.push(Terminal {
                        material,
                        node,
                        origin: Origin::Public,
                    });
                }
            }
        }
        let mut network = Network::default();
        for (&id, &cell) in &cells {
            network
                .add_node(Node {
                    id,
                    position: terrain.position(cell).ok_or(crate::translation::source(
                        "RUST_INDUSTRY_ERROR_PATH_POSITION",
                    ))?,
                })
                .map_err(reason)?;
        }
        let mut public_pairs = BTreeSet::new();
        for &cell in grid.values() {
            for other in [
                Cell {
                    x: cell.x + STRIDE,
                    z: cell.z,
                },
                Cell {
                    x: cell.x,
                    z: cell.z + STRIDE,
                },
            ] {
                if other.x < terrain.side()
                    && other.z < terrain.side()
                    && grid.contains_key(&node_id(other))
                {
                    public_pairs.insert((cell, other));
                }
            }
        }
        // T1b.1: a lake shore's factory site hangs off its shore point by one
        // cart road (the same rule as `chemifacta_industry::public`); only if
        // that road cannot be built does it join the grid.
        let leaves: BTreeMap<Cell, Cell> = shore_sites
            .iter()
            .filter(|&(lake, site)| {
                *site != shores[lake]
                    && !grid.contains_key(&node_id(*site))
                    && !terminals.iter().any(|t| {
                        t.node == node_id(*site)
                            && matches!(t.origin, Origin::Public)
                            && !matches!(t.material, Material::SolidWaste | Material::LiquidWaste)
                    })
            })
            .map(|(lake, &site)| (site, shores[lake]))
            .collect();
        for (&id, &cell) in &public_cells {
            if !grid.contains_key(&id) && !leaves.contains_key(&cell) {
                connect_to_grid(terrain, cell, &grid, &mut public_pairs);
            }
        }
        let mut next = 0;
        // Keep the public link IDs stable when observations change.
        add_roads(
            region,
            &catalog,
            &mut network,
            &public_pairs,
            level,
            &mut next,
        )?;
        for (&site, &shore) in &leaves {
            let before = network.links().len();
            add_roads(
                region,
                &catalog,
                &mut network,
                &BTreeSet::from([(site.min(shore), site.max(shore))]),
                level,
                &mut next,
            )?;
            if network.links().len() == before {
                let mut fallback = BTreeSet::new();
                connect_to_grid(terrain, site, &grid, &mut fallback);
                add_roads(region, &catalog, &mut network, &fallback, level, &mut next)?;
            }
        }
        let mut resource_pairs = BTreeSet::new();
        for (&id, &cell) in &cells {
            if !public_cells.contains_key(&id) && dry(cell) {
                connect_to_grid(terrain, cell, &grid, &mut resource_pairs);
            }
        }
        add_roads(
            region,
            &catalog,
            &mut network,
            &resource_pairs,
            level,
            &mut next,
        )?;
        for (a, b) in pipes {
            let path = land_path(terrain.side(), a, b, |_| true)
                .ok_or(crate::translation::source("RUST_INDUSTRY_ERROR_WATER_PATH"))?;
            network
                .add_link(
                    world,
                    &catalog,
                    LinkPlan {
                        id: LinkId(next),
                        a: node_id(a),
                        b: node_id(b),
                        mode: TransportMode::Pipeline,
                        path,
                    },
                )
                .map_err(reason)?;
            next += 1;
        }
        Ok(Self {
            network,
            catalog,
            terminals,
            candidates: candidates.into_iter().collect(),
            shores: shores
                .into_iter()
                .map(|(id, cell)| (id, node_id(cell)))
                .collect(),
        })
    }

    /// CH1c-2.1: `actual` (the region's freight network) with every node
    /// this comparison names (terminals, candidates, shores) present, so a
    /// point the region's network lacks stays on the map, unconnected.
    fn routed_over(&self, actual: &Network) -> Result<Network, String> {
        let mut network = actual.clone();
        let named = self
            .terminals
            .iter()
            .map(|t| t.node)
            .chain(self.candidates.iter().copied())
            .chain(self.shores.values().copied());
        for id in named {
            if !network.nodes().contains_key(&id) {
                let node = self
                    .network
                    .nodes()
                    .get(&id)
                    .ok_or(crate::translation::source(
                        "RUST_INDUSTRY_ERROR_SOURCE_MISSING",
                    ))?
                    .clone();
                network.add_node(node).map_err(reason)?;
            }
        }
        Ok(network)
    }

    fn map_view(&self, region: &Region) -> Result<Value, String> {
        let world = region.truth();
        let terrain = world.terrain();
        let point = |cell| -> Result<Value, String> {
            let p = terrain
                .position(cell)
                .ok_or(crate::translation::source("RUST_WORLD_ERROR_MAP_POSITION"))?;
            Ok(
                json!({"x_m":p.x_m,"z_m":p.z_m,"elevation_m":f64::from(terrain.elevation_mm(cell).ok_or(crate::translation::source("RUST_WORLD_ERROR_ELEVATION"))?)/1000.0}),
            )
        };
        let rivers = world.rivers().iter().map(|r| Ok(json!({"id":r.id,"path":r.path.iter().map(|&c| point(c)).collect::<Result<Vec<_>,String>>()?}))).collect::<Result<Vec<_>, String>>()?;
        let lakes = world.lakes().iter().map(|l| {
            let p = terrain.position(l.minimum).ok_or(crate::translation::source("RUST_WORLD_ERROR_LAKE_POSITION"))?;
            let g = terrain.lake_geometry(region.lake_water_projection()).map_err(reason)?;
            Ok(json!({"id":l.id.0,"x_m":p.x_m,"z_m":p.z_m,"surface_elevation_m":f64::from(g.surface_elevation_mm)/1000.0,"surface_area_m2":g.surface_area_m2}))
        }).collect::<Result<Vec<_>,String>>()?;
        let nodes: Vec<_> = self
            .network
            .nodes()
            .values()
            .map(|n| json!({"id":n.id.0,"x_m":n.position.x_m,"z_m":n.position.z_m}))
            .collect();
        let candidates: Vec<_> = self
            .candidates
            .iter()
            .map(|id| {
                let p = self.network.nodes()[id].position;
                json!({"id":id.0,"x_m":p.x_m,"z_m":p.z_m})
            })
            .collect();
        let roads: Vec<_> = self.network.links().values().map(|l| json!({"id":l.id.0,"from":l.a.0,"to":l.b.0,"mode":mode_name(l.mode),"length_km":l.length_mm as f64/1e6,"points":l.trace.iter().map(|p| json!({"x_m":p.position.x_m,"z_m":p.position.z_m,"elevation_m":f64::from(p.elevation_mm)/1000.0})).collect::<Vec<_>>()})).collect();
        let supplies: Vec<_> = self.terminals.iter().filter(|t| !matches!(t.material, Material::SolidWaste|Material::LiquidWaste)).map(|t| {
            let p = self.network.nodes()[&t.node].position;
            json!({"id":t.node.0,"material":material_name(t.material),"x_m":p.x_m,"z_m":p.z_m,"source_kind":match t.origin { Origin::Public=>"public",Origin::Deposit(_)=>"surveyed_deposit",Origin::Lake(_)=>"surveyed_lake" }})
        }).collect();
        Ok(json!({
            "side":terrain.side(),"spacing_m":terrain.spacing_m(),"extent_m":terrain.extent_m(),
            "elevations_m":terrain.elevations_mm().iter().map(|&h|f64::from(h)/1000.0).collect::<Vec<_>>(),
            "geology":terrain.geology_grid().iter().map(|&g|geology_name(g)).collect::<Vec<_>>(),
            "lakes":lakes,"lake_level_m":f64::from(lake_level(region)?)/1000.0,"rivers":rivers,
            "cities":world.cities().iter().map(|c|json!({"id":c.id,"x_m":c.position.x_m,"z_m":c.position.z_m,"population":c.population})).collect::<Vec<_>>(),
            "nodes":nodes,"roads":roads,"candidates":candidates,"supplies":supplies,
            "topology_source":crate::translation::source("RUST_INDUSTRY_TOPOLOGY_SOURCE")
        }))
    }
}

fn connect_to_grid(
    terrain: &Terrain,
    cell: Cell,
    grid: &BTreeMap<NodeId, Cell>,
    pairs: &mut BTreeSet<(Cell, Cell)>,
) {
    let mut nearest: Vec<_> = grid.values().copied().collect();
    nearest.sort_by_key(|&c| {
        (
            distance2(
                terrain.position(c).unwrap(),
                terrain.position(cell).unwrap(),
            ),
            c,
        )
    });
    for other in nearest.into_iter().take(2) {
        if cell != other {
            pairs.insert((cell.min(other), cell.max(other)));
        }
    }
}

fn add_roads(
    region: &Region,
    catalog: &Catalog,
    network: &mut Network,
    pairs: &BTreeSet<(Cell, Cell)>,
    level: u32,
    next: &mut u32,
) -> Result<(), String> {
    let world = region.truth();
    let terrain = world.terrain();
    for &(a, b) in pairs {
        if let Some(path) = land_path(terrain.side(), a, b, |c| {
            terrain.elevation_mm(c).is_some_and(|h| h >= level)
        }) {
            let id = |c: Cell| NodeId(c.z * terrain.side() + c.x);
            match network.add_link(
                world,
                catalog,
                LinkPlan {
                    id: LinkId(*next),
                    a: id(a),
                    b: id(b),
                    mode: TransportMode::Road,
                    path,
                },
            ) {
                Ok(()) => *next += 1,
                // A terrain grade outside the provisional road model leaves no
                // fabricated straight-line fallback. Evaluator may reject it.
                Err(LogisticsError::Invalid(_)) => {}
                Err(e) => return Err(reason(e)),
            }
        }
    }
    Ok(())
}

fn land_path(side: u32, from: Cell, to: Cell, allowed: impl Fn(Cell) -> bool) -> Option<Vec<Cell>> {
    if !allowed(from) || !allowed(to) {
        return None;
    }
    let index = |c: Cell| (c.z * side + c.x) as usize;
    let mut previous = vec![None; (side * side) as usize];
    previous[index(from)] = Some(from);
    let mut queue = VecDeque::from([from]);
    while let Some(c) = queue.pop_front() {
        if c == to {
            break;
        }
        for (dx, dz) in [(-1, 0), (0, -1), (0, 1), (1, 0)] {
            let (x, z) = (i64::from(c.x) + dx, i64::from(c.z) + dz);
            if x < 0 || z < 0 || x >= i64::from(side) || z >= i64::from(side) {
                continue;
            }
            let n = Cell {
                x: x as u32,
                z: z as u32,
            };
            if previous[index(n)].is_none() && allowed(n) {
                previous[index(n)] = Some(c);
                queue.push_back(n);
            }
        }
    }
    previous[index(to)]?;
    let mut path = vec![to];
    while *path.last()? != from {
        path.push(previous[index(*path.last()?)]?);
    }
    path.reverse();
    Some(path)
}

struct Stage {
    /// The recovery of the ammonia route's costs: the player's recorded
    /// estimate for operating conditions (LOC1), the caller's scalar without
    /// them; None when the conditions have no estimate.
    recovery: Option<f64>,
    /// LOC1: the ammonia route was asked for, but the conditions' recovery
    /// is not estimated from the records: it has no costs, and the sites
    /// where it would be compared are `unestimated_sites`.
    unestimated: bool,
    unestimated_sites: Vec<NodeId>,
    /// CH1c-2 (LOC1 6 章 3): the recorded estimate is above what the chosen
    /// operating conditions reach; the ammonia route is costed at that limit.
    above_operating_limit: bool,
    /// R3c: what the records lack for the ammonia route's costs
    /// ("recovery", "limestone" for a pre-heater still, and "brine" when
    /// the raw water lacks a 4-salt analysis).
    missing: Vec<&'static str>,
    /// R3c: the recorded limestone lies outside what the chosen pre-heater
    /// trays give; the ammonia route is costed at that end of the range.
    limestone_outside_range: bool,
    /// LOC2: analysis report day used for brine purification when the ammonia
    /// route is costed in a brine region; None otherwise.
    brine_analysis_day: Option<u64>,
    alternatives: Vec<CandidateEvaluation>,
    rejected: Vec<Value>,
}

/// The natural sources a route needs are among the known terminals: limestone,
/// fuel and one of `salt` (the salt or brine the route takes).
fn supplies_known(terminals: &[Terminal], salt: &[Material]) -> bool {
    [Material::Limestone, Material::FuelCarbon]
        .into_iter()
        .all(|material| terminals.iter().any(|t| t.material == material))
        && terminals.iter().any(|t| salt.contains(&t.material))
}

/// T1c: the water of a candidate comes from the intake a factory built
/// there would draw from: the OPS1 default intake (fresh sources whose flow
/// covers the day's withdrawal, the T1b.1 freeboard above the salt water,
/// nearest by road; the nearest with ten times the withdrawal, else the
/// largest flow), as the construction quote chooses it.
struct Intakes<'a> {
    rule: chemifacta_economy::regional::IntakeRule<'a>,
    region: &'a Region,
    map: chemifacta_economy::regional::IntakeMap<'a>,
}

impl Intakes<'_> {
    /// The water terminal of `candidate` drawing `grams` of water a day
    /// (None: no source qualifies).
    fn terminal(&self, candidate: NodeId, grams: f64) -> Result<Option<Terminal>, String> {
        use chemifacta_economy::regional::{WaterLot, WaterSourceKind};
        let lot = WaterLot {
            liters: (grams / 1000.0).ceil() as u64,
            grams: grams.ceil() as u64,
        };
        let Some(option) = self
            .rule
            .default_water_intake_on(self.region, &self.map, candidate, &[lot])
            .map_err(reason)?
        else {
            return Ok(None);
        };
        Ok(Some(Terminal {
            material: Material::Water,
            node: option.node,
            origin: match option.kind {
                WaterSourceKind::River => Origin::Public,
                WaterSourceKind::Lake => Origin::Lake(
                    *self
                        .map
                        .shores
                        .keys()
                        .next()
                        .ok_or("lake intake without a lake")?,
                ),
            },
        }))
    }

    /// `evaluator.evaluate` with each candidate's water from its intake.
    fn evaluate(
        &self,
        evaluator: &Evaluator<'_>,
        plan: &ProcessPlan,
        candidates: &[NodeId],
    ) -> Result<chemifacta_industry::EvaluationSet, String> {
        let Some(water) = plan.demands.iter().find(|d| d.material == Material::Water) else {
            return evaluator.evaluate(plan, candidates).map_err(reason);
        };
        let grams = water.mass_kg_per_t * 1000.0 * evaluator.product_t_per_day;
        let others: Vec<Terminal> = evaluator
            .terminals
            .iter()
            .filter(|t| t.material != Material::Water)
            .cloned()
            .collect();
        let mut set = chemifacta_industry::EvaluationSet {
            candidates: Vec::new(),
            rejected: Vec::new(),
        };
        for &candidate in candidates {
            let mut terminals = others.clone();
            terminals.extend(self.terminal(candidate, grams)?);
            let one = Evaluator {
                terminals: &terminals,
                ..*evaluator
            }
            .evaluate(plan, &[candidate])
            .map_err(reason)?;
            set.candidates.extend(one.candidates);
            set.rejected.extend(one.rejected);
        }
        set.candidates.sort_by(|a, b| {
            a.total_cost_per_t
                .total_cmp(&b.total_cost_per_t)
                .then(a.site.cmp(&b.site))
        });
        Ok(set)
    }
}

/// ECON2b-1: `evaluator`'s costs with the plan's purchased acid at the mean
/// price of its day's lot added to today's merchant market (unchanged
/// without a market or for a plan that buys no acid).
fn merchant_acid_costs(
    evaluator: &Evaluator<'_>,
    plan: &ProcessPlan,
    market: Option<&chemifacta_economy::MerchantBook>,
) -> Result<Costs, String> {
    let mut costs = evaluator.costs.clone();
    let Some(market) = market else {
        return Ok(costs);
    };
    let kg_per_day = plan
        .demands
        .iter()
        .filter(|d| d.material == Material::SulfuricAcid)
        .map(|d| d.mass_kg_per_t)
        .sum::<f64>()
        * evaluator.product_t_per_day;
    if kg_per_day > 0.0 {
        costs.sulfuric_acid_per_kg = market
            .quote(
                chemifacta_economy::MerchantChemical::SulfuricAcid,
                kg_per_day,
            )
            .map_err(reason)?
            .silver_per_kg;
    }
    Ok(costs)
}

impl Stage {
    #[allow(clippy::too_many_arguments)] // One stage's inputs and the intake rule.
    fn evaluate(
        model: &ProcessModel,
        evaluator: &Evaluator<'_>,
        intakes: &Intakes<'_>,
        candidates: &[NodeId],
        options: &Options,
        recovery: f64,
        conditions: Option<chemifacta_core::ammonia_recovery::RecoveryConditions>,
        estimate: Option<f64>,
        limestone: Option<(f64, chemifacta_industry::LimestoneBasis)>,
        salt_feed: Option<&chemifacta_process::soda::SaltFeedDesign>,
        market: Option<&chemifacta_economy::MerchantBook>,
    ) -> Result<Self, String> {
        let mut settings = SodaSettings {
            ammonia_recovery: recovery,
            ammonia_recovery_conditions: conditions,
            ..SodaSettings::default()
        };
        let mut plans = Vec::new();
        if options.route != "solvay" {
            // SALT1b-3 (decision 1 (A), [simplification]): the sulfate route
            // buys the city merchant's salt, whose grade is common knowledge.
            let leblanc = SodaSettings {
                salt_feed: salt_feed.cloned(),
                ..settings.clone()
            };
            let purchased =
                ProcessPlan::solve(model, SodaRoute::Leblanc, leblanc).map_err(reason)?;
            if options.acid != "onsite" {
                plans.push(purchased.clone());
            }
            if options.acid != "purchased" {
                plans.push(purchased.with_onsite_acid(model).map_err(reason)?);
            }
        }
        // LOC1: with operating conditions, the ammonia route is costed at the
        // recorded estimate (equivalent internals, chemifacta-industry
        // `solve_at_recovery`); without an estimate it has no costs. The
        // model's recovery for the conditions never enters a cost.
        // R3c: a still with a pre-heater also needs the recorded limestone
        // (`solve_at_estimates`: the pre-heater's performance is unmeasured
        // otherwise); without it the ammonia route has no costs.
        // LOC2: when a brine lake is known, Solvay requires its latest 4-salt
        // analysis (`DissolvedComponentMgPerWaterLiter`). SALT1b-2 (decision
        // 4b): region 6 too (its works purify the lake's liquor).
        let wanted = options.route != "leblanc";
        let preheater = conditions.is_some_and(|c| c.preheater_stages > 0);
        let mut missing = Vec::new();
        if wanted && conditions.is_some() {
            if estimate.is_none() {
                missing.push("recovery");
            }
            if preheater && limestone.is_none() {
                missing.push("limestone");
            }
        }
        let brine_lake = evaluator.terminals.iter().find_map(|t| match t.origin {
            Origin::Lake(id) if t.material == Material::Brine => Some(id),
            _ => None,
        });
        let analyzed_day = match brine_lake {
            Some(lake_id) if wanted => {
                let pur = chemifacta_core::brine_purification::PurificationSettings::bundled()
                    .map_err(reason)?;
                if let Some(analyzed) = chemifacta_economy::regional::design_from_knowledge(
                    evaluator.knowledge,
                    lake_id,
                    pur,
                )
                .map_err(reason)?
                {
                    settings.brine_purification = Some(analyzed.design);
                    Some(analyzed.day)
                } else {
                    missing.push("brine");
                    None
                }
            }
            _ => None,
        };
        let mut above_operating_limit = false;
        let mut limestone_outside_range = false;
        let (solvay, stage_recovery) = match (wanted, conditions, estimate) {
            (false, Some(_), _) => (None, estimate),
            (false, None, _) => (None, Some(recovery)),
            (true, Some(_), Some(estimate)) if missing.is_empty() => {
                let (plan, recorded) = match limestone.filter(|_| preheater) {
                    Some((limestone, basis)) => {
                        let (plan, recorded, lime) = ProcessPlan::solve_at_estimates_with_basis(
                            model, settings, estimate, limestone, basis,
                        )
                        .map_err(reason)?;
                        limestone_outside_range =
                            lime == chemifacta_industry::RecordedLimestone::OutsidePreheaterRange;
                        (plan, recorded)
                    }
                    None => {
                        ProcessPlan::solve_at_recovery(model, settings, estimate).map_err(reason)?
                    }
                };
                above_operating_limit =
                    recorded == chemifacta_industry::RecordedRecovery::AboveOperatingLimit;
                (Some(plan), Some(estimate))
            }
            (true, Some(_), _) => (None, estimate),
            (true, None, _) if missing.is_empty() => (
                Some(ProcessPlan::solve(model, SodaRoute::Solvay, settings).map_err(reason)?),
                Some(recovery),
            ),
            (true, None, _) => (None, Some(recovery)),
        };
        let unestimated = !missing.is_empty();
        let brine_analysis_day = solvay.as_ref().and(analyzed_day);
        if let Some(plan) = solvay {
            plans.push(plan);
        }
        let mut result = Self {
            recovery: stage_recovery,
            unestimated,
            unestimated_sites: if unestimated
                && supplies_known(evaluator.terminals, &[Material::Brine])
            {
                candidates.to_vec()
            } else {
                Vec::new()
            },
            above_operating_limit,
            missing,
            limestone_outside_range,
            brine_analysis_day,
            alternatives: Vec::new(),
            rejected: Vec::new(),
        };
        for plan in plans {
            let costs = merchant_acid_costs(evaluator, &plan, market)?;
            let evaluator = Evaluator {
                costs: &costs,
                ..*evaluator
            };
            let set = intakes.evaluate(&evaluator, &plan, candidates)?;
            let missing: Vec<_> = plan
                .demands
                .iter()
                .filter(|d| !evaluator.terminals.iter().any(|t| t.material == d.material))
                .map(|d| material_name(d.material))
                .collect();
            result.rejected.extend(set.rejected.iter().map(|r|json!({"id":r.site.0,"route":route_name(plan.route),"acid":acid_name(plan.acid_supply),"reason":r.reason,"missing_sources":missing})));
            result.alternatives.extend(set.candidates);
        }
        result.alternatives.sort_by(|a, b| {
            a.total_cost_per_t
                .total_cmp(&b.total_cost_per_t)
                .then(a.site.cmp(&b.site))
        });
        Ok(result)
    }

    fn best(&self) -> Option<&CandidateEvaluation> {
        self.alternatives.first()
    }

    fn view(&self, network: &Network) -> Result<Value, String> {
        let mut seen = BTreeSet::new();
        let mut candidates = self
            .alternatives
            .iter()
            .filter(|e| seen.insert(e.site))
            .map(|e| {
                let mut view = candidate_view(e, network)?;
                // LOC1: the cheaper of the known routes; the ammonia route
                // was not estimated here (「？」 beside the value).
                if self.unestimated_sites.contains(&e.site) {
                    view["unestimated_routes"] = json!([route_name(SodaRoute::Solvay)]);
                }
                Ok(view)
            })
            .collect::<Result<Vec<_>, String>>()?;
        // LOC1: sites with no known route but the unestimated ammonia route:
        // a place on the map, no value (「？」).
        for site in &self.unestimated_sites {
            if seen.insert(*site) {
                let position = network.nodes()[site].position;
                candidates.push(json!({"id":site.0,"x_m":position.x_m,"z_m":position.z_m,
                    "route":route_name(SodaRoute::Solvay),"unestimated":true,
                    "unestimated_routes":[route_name(SodaRoute::Solvay)]}));
            }
        }
        Ok(
            json!({"recovery":self.recovery,"unestimated":self.unestimated,
            "missing_estimates":self.missing,"limestone_outside_range":self.limestone_outside_range,
            "above_operating_limit":self.above_operating_limit,
            "brine_analysis_day":self.brine_analysis_day,"candidates":candidates,
            "best_id":self.best().map(|b|b.site.0),"best":self.best().map(|b|candidate_view(b,network)).transpose()?,
            // Alternatives retain every route/acid result, but omit the heavy
            // flow traces already available on the displayed site winners.
            "alternatives":self.alternatives.iter().map(candidate_summary).collect::<Vec<_>>(),"rejected":self.rejected}),
        )
    }

    fn break_even(&self, costs: &Costs) -> Option<Value> {
        let old = self
            .alternatives
            .iter()
            .find(|e| e.route == SodaRoute::Leblanc)?;
        if self.unestimated {
            // LOC1: no ammonia-route line without an estimate; the row says
            // 「回収率：まだ測っていません」.
            return Some(
                json!({"recovery":null,"ammonia_kg_per_t":null,"ammonia_price_per_kg":null,
                "solvay_cost_without_ammonia":null,"leblanc_cost_per_t":old.total_cost_per_t,"unestimated":true}),
            );
        }
        let new = self
            .alternatives
            .iter()
            .find(|e| e.route == SodaRoute::Solvay)?;
        let nh3 = new
            .transport
            .iter()
            .find(|t| t.demand.material == Material::Ammonia)
            .map_or(0.0, |t| t.demand.mass_kg_per_t);
        let intercept = new.total_cost_per_t - nh3 * costs.ammonia_per_kg;
        Some(
            json!({"recovery":self.recovery,"ammonia_kg_per_t":nh3,"ammonia_price_per_kg":(nh3>1e-8).then(||(old.total_cost_per_t-intercept)/nh3),"solvay_cost_without_ammonia":intercept,"leblanc_cost_per_t":old.total_cost_per_t}),
        )
    }
}

pub(crate) fn cost_groups(costs: &BTreeMap<String, f64>) -> BTreeMap<&'static str, f64> {
    let mut groups = BTreeMap::from([
        ("raw", 0.0),
        ("fuel", 0.0),
        ("makeup", 0.0),
        ("waste", 0.0),
        ("other", 0.0),
        ("transport", 0.0),
    ]);
    for (key, &value) in costs {
        let group = match key.split_once(':').map(|(g, _)| g) {
            Some("raw") => "raw",
            Some("fuel") => "fuel",
            Some("makeup") => "makeup",
            Some("waste") => "waste",
            Some("transport") => "transport",
            _ => "other",
        };
        *groups.get_mut(group).unwrap() += value;
    }
    groups
}

fn candidate_summary(e: &CandidateEvaluation) -> Value {
    json!({"id":e.site.0,"x_m":e.position.x_m,"z_m":e.position.z_m,"route":route_name(e.route),"acid":acid_name(e.acid_supply),
        "total_cost_per_t":e.total_cost_per_t,"cost_groups":cost_groups(&e.costs),"cost_ledger":e.costs,
        "energy_gj_per_t":e.total_energy_gj_per_t,"co2_kg_per_t":e.process_byproducts_kg_per_t.get("CO2-total").copied().unwrap_or(0.0),
        "energy":{"fuel_gj_per_t":e.fuel_energy_gj_per_t,"external_heat_gj_per_t":e.external_heating_gj_per_t,"transport_gj_per_t":e.transport_energy_gj_per_t,
            "acid_rejected_heat_upper_bound_gj_per_t":e.acid_rejected_heat_upper_bound_gj_per_t,
            "transport_by_source_gj_per_t":e.logistics.energy_by_source_joules_per_day.iter().map(|(k,&v)|(k.clone(),v as f64/1e9/e.product_t_per_day)).collect::<BTreeMap<_,_>>()},
        "byproducts":e.process_byproducts_kg_per_t,"product_t_per_day":e.product_t_per_day})
}

fn candidate_view(e: &CandidateEvaluation, network: &Network) -> Result<Value, String> {
    let mut row = candidate_summary(e);
    let flows=e.transport.iter().map(|t| {
        let quote=e.logistics.routes.get(&t.flow.id).ok_or(crate::translation::source("RUST_INDUSTRY_ERROR_QUOTE_MISSING"))?;
        let points=route_points(network,quote)?;
        Ok(json!({"material":material_name(t.demand.material),"cargo":t.flow.cargo,"kg_per_t":t.demand.mass_kg_per_t,"grams_per_day":t.flow.grams_per_day.0,
            "direction":match t.flow.direction{FlowDirection::Procurement=>"incoming",FlowDirection::Shipment=>"outgoing"},
            "from":quote.request.from.0,"to":quote.request.to.0,"distance_km":t.distance_km,"cost_per_t":t.cost_per_t,"energy_gj_per_t":t.energy_gj_per_t,
            "duration_seconds":quote.duration_seconds,"handling_residue_grams_per_day":quote.handling_residue_grams,
            "boundary_ports":t.demand.boundary_ports,"link_ids":quote.legs.iter().map(|l|l.link.0).collect::<Vec<_>>(),"points":points}))
    }).collect::<Result<Vec<_>,String>>()?;
    row["flows"] = json!(flows);
    Ok(row)
}

/// Polyline follows each *quoted* route leg, including reversed traces and the
/// full terrain profile. Never draw a straight chord to a resource instead.
pub(crate) fn route_points(network: &Network, quote: &RouteQuote) -> Result<Vec<Value>, String> {
    let mut points = Vec::new();
    for leg in &quote.legs {
        let link = network
            .links()
            .get(&leg.link)
            .ok_or(crate::translation::source(
                "RUST_INDUSTRY_ERROR_LINK_MISSING",
            ))?;
        ensure(
            link.other(leg.from) == Some(leg.to),
            crate::translation::source("RUST_INDUSTRY_ERROR_LINK_DIRECTION"),
        )?;
        let trace: Box<dyn Iterator<Item = _>> = if link.a == leg.from {
            Box::new(link.trace.iter())
        } else {
            Box::new(link.trace.iter().rev())
        };
        for p in trace {
            let value = json!({"x_m":p.position.x_m,"z_m":p.position.z_m,"elevation_m":f64::from(p.elevation_mm)/1000.0});
            if points.last() != Some(&value) {
                points.push(value);
            }
        }
    }
    if points.is_empty() {
        let p = network
            .nodes()
            .get(&quote.request.from)
            .ok_or(crate::translation::source(
                "RUST_INDUSTRY_ERROR_SOURCE_MISSING",
            ))?
            .position;
        points.push(json!({"x_m":p.x_m,"z_m":p.z_m}));
    }
    Ok(points)
}

/// The recovery of one stage in the player's records (R2): 「14.60%（±0.02%）」
/// from an estimate, or None (no records, or outside them). Never the
/// model's value.
fn recorded_recovery_text(prediction: &Value) -> Option<String> {
    let fraction = prediction["fraction"].as_f64()?;
    let uncertainty = prediction["standard_uncertainty"].as_f64()?;
    // CH1c-2 (LOC1 6 章 2): the precision of the screen's left column
    // (`RUST_RECOVERY_PREDICTION_ESTIMATE`, 「±0.02%」).
    Some(crate::translation::format_source(
        "RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE",
        &[
            ("{:.2}", format!("{:.2}", fraction * 100.0)),
            (
                "{:.2}",
                crate::translation::uncertainty_number(uncertainty * 100.0),
            ),
        ],
    ))
}

/// The recovery sentence of the summary (P4b): the before (default) and
/// after (selected) conditions, from the records only. A condition without
/// an estimate reads 「まだ測っていません」.
fn recovery_sentence(predictions: &[Value; 2]) -> String {
    let [before, after] = predictions.each_ref().map(|p| {
        recorded_recovery_text(p).unwrap_or_else(|| {
            crate::translation::source("RUST_INDUSTRY_RECOVERY_UNMEASURED").to_string()
        })
    });
    crate::translation::format_source(
        "RUST_INDUSTRY_COMPARISON_RECOVERY",
        &[("{}", before), ("{}", after)],
    )
}

/// LOC1/R3c: why the ammonia route has no costs: the unmeasured recovery,
/// then (a still with a pre-heater) the unmeasured limestone.
fn unestimated_sentences(stages: [&Stage; 2]) -> String {
    let mut text = String::new();
    for (missing, key) in [
        ("recovery", "RUST_INDUSTRY_SOLVAY_UNESTIMATED"),
        ("limestone", "RUST_INDUSTRY_SOLVAY_LIMESTONE_UNESTIMATED"),
        ("brine", "RUST_INDUSTRY_SOLVAY_BRINE_UNESTIMATED"),
    ] {
        if stages.iter().any(|s| s.missing.contains(&missing)) {
            text.push_str(crate::translation::source(key));
        }
    }
    text
}

/// UI1: each sentence of the explanation once, whichever stage or route said
/// it (the first one stays). Sentences end with 「。」; a tail without one is
/// kept as it is.
fn once_each_sentence(text: &str) -> String {
    let mut seen = BTreeSet::new();
    text.split_inclusive('。')
        .filter(|sentence| !sentence.ends_with('。') || seen.insert(*sentence))
        .collect()
}

fn explain(before: &Stage, after: &Stage, predictions: &[Value; 2]) -> (String, Value) {
    let (text, flows) = explain_all(before, after, predictions);
    (once_each_sentence(&text), flows)
}

fn explain_all(before: &Stage, after: &Stage, predictions: &[Value; 2]) -> (String, Value) {
    let unestimated = before.unestimated || after.unestimated;
    let Some((a, b)) = before.best().zip(after.best()) else {
        if (before.best().is_none() && before.unestimated)
            || (after.best().is_none() && after.unestimated)
        {
            // LOC1: no costs because the ammonia route's recovery (R3c: or a
            // pre-heater's limestone) is not measured, not because the
            // sources are missing.
            let mut text = recovery_sentence(predictions);
            text.push_str(&unestimated_sentences([before, after]));
            return (text, Value::Null);
        }
        return (
            crate::translation::source("RUST_INDUSTRY_COMPARISON_UNAVAILABLE").into(),
            Value::Null,
        );
    };
    let keys: BTreeSet<_> = a.costs.keys().chain(b.costs.keys()).collect();
    let changes: BTreeMap<_, _> = keys
        .into_iter()
        .map(|k| {
            (
                k.clone(),
                b.costs.get(k).copied().unwrap_or(0.0) - a.costs.get(k).copied().unwrap_or(0.0),
            )
        })
        .collect();
    let materials: BTreeSet<_> = a
        .transport
        .iter()
        .chain(&b.transport)
        .map(|t| t.demand.material)
        .collect();
    let flows:Vec<_>=materials.into_iter().map(|m| {
        let left=a.transport.iter().find(|t|t.demand.material==m);
        let right=b.transport.iter().find(|t|t.demand.material==m);
        json!({"material":material_name(m),"before_kg_per_t":left.map_or(0.0,|t|t.demand.mass_kg_per_t),"after_kg_per_t":right.map_or(0.0,|t|t.demand.mass_kg_per_t),
            "before_distance_km":left.map(|t|t.distance_km),"after_distance_km":right.map(|t|t.distance_km),"cost_change_per_t":right.map_or(0.0,|t|t.cost_per_t)-left.map_or(0.0,|t|t.cost_per_t)})
    }).collect();
    // P4b: the recovery sentence used to take the M12c fixed pair (80 % →
    // 99.5 %) whatever the conditions; it is now the recorded estimates (R2).
    let mut text = recovery_sentence(predictions);
    if unestimated {
        // LOC1: the cheapest of the known routes only.
        text.push_str(&unestimated_sentences([before, after]));
    }
    text.push_str(&crate::translation::format_source(
        "RUST_INDUSTRY_COMPARISON_SUMMARY",
        &[
            ("{}", route_label(a.route).to_string()),
            ("{}", acid_label(a.acid_supply).to_string()),
            ("{}", format!("{}", a.site.0)),
            ("{}", route_label(b.route).to_string()),
            ("{}", acid_label(b.acid_supply).to_string()),
            ("{}", format!("{}", b.site.0)),
            (
                "{}",
                grouped_money(format!("{:.0}", a.total_cost_per_t)).to_string(),
            ),
            (
                "{}",
                grouped_money(format!("{:.0}", b.total_cost_per_t)).to_string(),
            ),
            ("{:.3}", format!("{:.3}", a.fuel_energy_gj_per_t)),
            ("{:.3}", format!("{:.3}", b.fuel_energy_gj_per_t)),
            (
                "{}",
                grouped_money(format!("{:.0}", a.costs["makeup:ammonia"])).to_string(),
            ),
            (
                "{}",
                grouped_money(format!("{:.0}", b.costs["makeup:ammonia"])).to_string(),
            ),
            (
                "{}",
                (if a.site == b.site {
                    crate::translation::source("RUST_INDUSTRY_COMPARISON_NO_RELOCATION")
                } else {
                    crate::translation::source("RUST_INDUSTRY_COMPARISON_RELOCATION")
                })
                .to_string(),
            ),
        ],
    ));
    for material in [
        Material::Brine,
        Material::Limestone,
        Material::Sulfur,
        Material::Ammonia,
    ] {
        let describe = |e: &CandidateEvaluation| {
            e.transport
                .iter()
                .find(|t| t.demand.material == material)
                .map_or_else(
                    || crate::translation::source("RUST_INDUSTRY_FLOW_NONE").to_string(),
                    |t| {
                        crate::translation::format_source(
                            "RUST_INDUSTRY_FLOW_SUMMARY",
                            &[
                                ("{:.3}", format!("{:.3}", t.demand.mass_kg_per_t)),
                                ("{:.3}", format!("{:.3}", t.distance_km)),
                                (
                                    "{}",
                                    grouped_money(format!("{:.0}", t.cost_per_t)).to_string(),
                                ),
                            ],
                        )
                    },
                )
        };
        text.push_str(&crate::translation::format_source(
            "RUST_INDUSTRY_FLOW_COMPARISON",
            &[
                ("{}", material_label(material).to_string()),
                ("{}", describe(a).to_string()),
                ("{}", describe(b).to_string()),
            ],
        ));
    }
    let freight_before: f64 = a.transport.iter().map(|t| t.cost_per_t).sum();
    let freight_after: f64 = b.transport.iter().map(|t| t.cost_per_t).sum();
    let increased: Vec<_> = b
        .transport
        .iter()
        .filter(|right| {
            let old = a
                .transport
                .iter()
                .find(|left| left.demand.material == right.demand.material)
                .map_or(0.0, |left| left.cost_per_t);
            right.cost_per_t > old + 1e-8
        })
        .map(|t| material_label(t.demand.material))
        .collect();
    text.push_str(&crate::translation::format_source(
        "RUST_INDUSTRY_FREIGHT_TOTAL",
        &[
            (
                "{}",
                grouped_money(format!("{freight_before:.0}")).to_string(),
            ),
            (
                "{}",
                grouped_money(format!("{freight_after:.0}")).to_string(),
            ),
        ],
    ));
    if !increased.is_empty() {
        text.push_str(&crate::translation::format_source(
            "RUST_INDUSTRY_FREIGHT_TRADEOFF",
            &[(
                "{}",
                increased
                    .join(crate::translation::source("RUST_INDUSTRY_LIST_SEPARATOR"))
                    .to_string(),
            )],
        ));
    }
    text.push_str(crate::translation::source("RUST_INDUSTRY_COMPARISON_BASIS"));
    (
        text,
        json!({"from_id":a.site.0,"to_id":b.site.0,"cost_change_per_t":b.total_cost_per_t-a.total_cost_per_t,"cost_changes":changes,"cost_group_changes":cost_groups(&changes),"flows":flows}),
    )
}

fn lake_level(region: &Region) -> Result<u32, String> {
    region
        .truth()
        .terrain()
        .lake_geometry(region.lake_water_projection())
        .map(|geometry| geometry.surface_elevation_mm)
        .map_err(reason)
}

fn distance2(a: Position, b: Position) -> u64 {
    u64::from(a.x_m.abs_diff(b.x_m)).pow(2) + u64::from(a.z_m.abs_diff(b.z_m)).pow(2)
}
fn route_name(route: SodaRoute) -> &'static str {
    match route {
        SodaRoute::Leblanc => "leblanc",
        SodaRoute::Solvay => "solvay",
    }
}
fn acid_name(acid: AcidSupply) -> &'static str {
    match acid {
        AcidSupply::Purchased => "purchased",
        AcidSupply::OnsiteSulfur => "onsite",
        AcidSupply::NotRequired => "none",
    }
}
fn route_label(route: SodaRoute) -> &'static str {
    match route {
        SodaRoute::Leblanc => crate::translation::source("RUST_INDUSTRY_ROUTE_SULFATE"),
        SodaRoute::Solvay => crate::translation::source("RUST_INDUSTRY_ROUTE_AMMONIA"),
    }
}
fn acid_label(acid: AcidSupply) -> &'static str {
    match acid {
        AcidSupply::Purchased => crate::translation::source("RUST_INDUSTRY_ACID_PURCHASED"),
        AcidSupply::OnsiteSulfur => crate::translation::source("RUST_INDUSTRY_ACID_ONSITE"),
        AcidSupply::NotRequired => crate::translation::source("RUST_INDUSTRY_ACID_NONE"),
    }
}
fn mode_name(mode: TransportMode) -> &'static str {
    match mode {
        TransportMode::Road => "road",
        TransportMode::Rail => "rail",
        TransportMode::Waterway => "waterway",
        TransportMode::Pipeline => "pipeline",
        TransportMode::Wagonway => "wagonway",
    }
}
pub(crate) fn material_name(m: Material) -> &'static str {
    match m {
        Material::Salt => "salt",
        Material::Brine => "brine",
        Material::Limestone => "limestone",
        Material::ReducingCarbon => "reducing_carbon",
        Material::FuelCarbon => "fuel_carbon",
        Material::Water => "water",
        Material::SulfuricAcid => "sulfuric_acid",
        Material::Sulfur => "sulfur",
        Material::Ammonia => "ammonia",
        Material::CarbonDioxide => "carbon_dioxide",
        Material::Product => "product",
        Material::SolidWaste => "solid_waste",
        Material::LiquidWaste => "liquid_waste",
        Material::RecoveredAcid => "recovered_acid",
        Material::Pyrite => "pyrite",
        Material::Nitre => "nitre",
    }
}
fn material_label(material: Material) -> &'static str {
    match material {
        Material::Salt => crate::translation::source("RUST_INDUSTRY_MATERIAL_DRY_SALT"),
        Material::Brine => crate::translation::source("RUST_INDUSTRY_MATERIAL_WET_BRINE"),
        Material::Limestone => crate::translation::source("RUST_INDUSTRY_MATERIAL_LIMESTONE"),
        Material::ReducingCarbon => {
            crate::translation::source("RUST_INDUSTRY_MATERIAL_REDUCING_CARBON")
        }
        Material::FuelCarbon => crate::translation::source("RUST_INDUSTRY_MATERIAL_FUEL_CARBON"),
        Material::Water => crate::translation::source("RUST_INDUSTRY_MATERIAL_WATER"),
        Material::SulfuricAcid => crate::translation::source("RUST_INDUSTRY_ACID_PURCHASED"),
        Material::Sulfur => crate::translation::source("RUST_INDUSTRY_MATERIAL_SULFUR"),
        Material::Ammonia => crate::translation::source("RUST_INDUSTRY_MATERIAL_AMMONIA_MAKEUP"),
        Material::CarbonDioxide => crate::translation::source("RUST_INDUSTRY_MATERIAL_CO2_MAKEUP"),
        Material::Product => crate::translation::source("RUST_INDUSTRY_MATERIAL_PRODUCT"),
        Material::SolidWaste => crate::translation::source("RUST_INDUSTRY_MATERIAL_SOLID_WASTE"),
        Material::LiquidWaste => crate::translation::source("RUST_INDUSTRY_MATERIAL_LIQUID_WASTE"),
        Material::RecoveredAcid => {
            crate::translation::source("RUST_INDUSTRY_MATERIAL_RECOVERED_ACID")
        }
        // CH1b (phase4-sulfuric-acid.md 文言: 物質).
        Material::Pyrite => crate::translation::source("RUST_REGIONAL_MATERIAL_PYRITE"),
        Material::Nitre => crate::translation::source("RUST_REGIONAL_MATERIAL_NITRE"),
    }
}
fn geology_name(g: Geology) -> &'static str {
    match g {
        Geology::Evaporite => "Evaporite",
        Geology::Alluvium => "Alluvium",
        Geology::CarbonateHills => "CarbonateHills",
        Geology::CoalBearingSediments => "CoalBearingSediments",
        Geology::Sandstone => "Sandstone",
        Geology::Volcanic => "Volcanic",
        Geology::Granite => "Granite",
    }
}
/// Errors: upstream crates return English diagnostics only (no display text,
/// checked by tools/check-ui-text.py); those go to the developer log and the
/// screen gets the shared data-error text. Non-ASCII messages are the
/// adapter's own catalog wording and pass through.
fn reason(e: impl std::fmt::Display) -> String {
    let text = e.to_string();
    if text.is_ascii() {
        crate::translation::diagnostic("Industry diagnostic", &text);
        crate::translation::source("RUST_COMMON_ERROR_DATA").into()
    } else {
        text
    }
}
fn ensure(ok: bool, message: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(message.into()) }
}

/// UI3: a comparison's result, and the synchronized state it was made on.
type Comparison = Result<(Option<IndustryState>, Value), String>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct IndustrySession {
    /// Shared with a comparison running off the main thread (UI3); changed
    /// only while none runs.
    state: Option<std::sync::Arc<IndustryState>>,
    /// UI3: the comparison being calculated (`start_evaluate_known`), with
    /// the state it synchronized when it did (`start_evaluate_known_in`).
    comparison: Option<crate::background::Background<Comparison>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for IndustrySession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            state: None,
            comparison: None,
            base,
        }
    }
}

impl IndustrySession {
    fn started_comparison(
        &mut self,
        work: Result<crate::background::Background<Comparison>, String>,
    ) -> VarDictionary {
        match work {
            Ok(work) => {
                self.comparison = Some(work);
                response(Ok(json!({"ok": true})))
            }
            Err(e) => response(Err(e)),
        }
    }

    /// The state to change (synchronize): refused while a comparison runs.
    fn state_mut(&mut self) -> Result<&mut IndustryState, String> {
        if self.comparison.is_some() {
            return Err(crate::translation::source("RUST_PROCESS_ERROR_BUSY").into());
        }
        let state = self.state.as_mut().ok_or(crate::translation::source(
            "RUST_INDUSTRY_ERROR_NOT_STARTED",
        ))?;
        std::sync::Arc::get_mut(state)
            .ok_or_else(|| crate::translation::source("RUST_PROCESS_ERROR_BUSY").into())
    }

    fn started(&self) -> Result<&IndustryState, String> {
        self.state
            .as_deref()
            .ok_or_else(|| crate::translation::source("RUST_INDUSTRY_ERROR_NOT_STARTED").into())
    }

    /// The comparison screen's opening, without a comparison (UI3: the
    /// screen starts its own off the main thread). `options` are the
    /// defaults `start_comparison_known`'s view states (the price field).
    fn opened(&mut self, state: IndustryState) -> Value {
        self.state = Some(std::sync::Arc::new(state));
        self.comparison = None;
        let mut options = serde_json::to_value(Options::default()).unwrap_or(Value::Null);
        if let Some(public) = options.as_object_mut() {
            public.remove("recovery_before");
            public.remove("recovery_after");
        }
        json!({"ok": true, "options": options})
    }
}

#[godot_api]
impl IndustrySession {
    /// Refresh retained surveys while the comparison screen remains open.
    /// The immutable process model is reused; only the backend world snapshot
    /// changes, and evaluate_known still projects public observations only.
    #[func]
    fn synchronize_world(
        &mut self,
        world: Gd<crate::world_session::WorldSession>,
    ) -> VarDictionary {
        response((|| {
            let region = world.bind().region_snapshot()?;
            let state = self.state_mut()?;
            state.region = region;
            state.demo_knowledge = None;
            state.environment = Default::default();
            // The network and the merchant's salt of the previous world are
            // stale; the caller sets the region's own with
            // `synchronize_transport`.
            state.actual_network = None;
            state.merchant_salt = Default::default();
            state.merchant_market = None;
            Ok(json!({"ok":true}))
        })())
    }

    /// CH1c-2.1: compare over the freight network of region `region` of the
    /// planet (`economy`'s, with `world` as the home region): today's public
    /// map and the pipelines and wagonways the player built, exactly the
    /// network a construction quote routes over. Sandbox screens only.
    #[func]
    fn synchronize_transport(
        &mut self,
        economy: Gd<crate::economy_session::EconomySession>,
        world: Gd<crate::world_session::WorldSession>,
        region: i64,
    ) -> VarDictionary {
        response((|| {
            let network = economy.bind().region_freight_network(&world, region)?;
            // SALT1b-3: the merchant's salt from the planet's live lake.
            let salt = economy.bind().region_merchant_salt_design(&world, region)?;
            let market = economy.bind().region_merchant_market(&world, region)?;
            let state = self.state_mut()?;
            state.actual_network = Some(network);
            state.merchant_salt = std::sync::OnceLock::from(salt);
            state.merchant_market = market;
            Ok(json!({"ok":true}))
        })())
    }

    #[func]
    fn start_comparison_known(
        &mut self,
        world: Gd<crate::world_session::WorldSession>,
        notebook: Gd<NotebookSession>,
    ) -> VarDictionary {
        response((|| {
            let state = IndustryState {
                region: world.bind().region_snapshot()?,
                demo_knowledge: None,
                model: ProcessModel::soda().map_err(reason)?,
                environment: Default::default(),
                merchant_salt: Default::default(),
                merchant_market: None,
                actual_network: None,
            };
            let view = state.evaluate_known(&Options::default(), notebook.bind().notebook())?;
            self.state = Some(std::sync::Arc::new(state));
            self.comparison = None;
            Ok(view)
        })())
    }

    #[func]
    fn evaluate_known(&self, input: VarDictionary, notebook: Gd<NotebookSession>) -> VarDictionary {
        response((|| {
            self.started()?
                .evaluate_known(&parse_options(input)?, notebook.bind().notebook())
        })())
    }

    /// UI3: `start_comparison_known` without the comparison of the default
    /// options (the screen calculates its own with `start_evaluate_known`).
    #[func]
    fn open_comparison_known(
        &mut self,
        world: Gd<crate::world_session::WorldSession>,
    ) -> VarDictionary {
        if self.comparison.is_some() {
            return response(Err(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into()
            ));
        }
        response((|| {
            let state = IndustryState {
                region: world.bind().region_snapshot()?,
                demo_knowledge: None,
                model: ProcessModel::soda().map_err(reason)?,
                environment: Default::default(),
                merchant_salt: Default::default(),
                merchant_market: None,
                actual_network: None,
            };
            Ok(self.opened(state))
        })())
    }

    /// UI3: `start_demo` without its comparison (the demo screen's opening).
    #[func]
    fn open_demo(&mut self, seed: i64) -> VarDictionary {
        if self.comparison.is_some() {
            return response(Err(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into()
            ));
        }
        response((|| {
            let state = IndustryState::generate(seed, true)?;
            Ok(self.opened(state))
        })())
    }

    /// UI3: `evaluate_known` off the main thread. The options and a copy of
    /// the notebook are taken now; `poll_evaluate_known` returns exactly the
    /// dictionary `evaluate_known` would have returned for them (an input
    /// error too). One comparison at a time: the screen keeps the newest
    /// conditions and starts them when this one has finished.
    #[func]
    fn start_evaluate_known(
        &mut self,
        input: VarDictionary,
        notebook: Gd<NotebookSession>,
    ) -> VarDictionary {
        if self.comparison.is_some() {
            return response(Err(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into()
            ));
        }
        let prepared = (|| {
            let state = self.state.clone().ok_or(crate::translation::source(
                "RUST_INDUSTRY_ERROR_NOT_STARTED",
            ))?;
            Ok::<_, String>((
                state,
                parse_options(input)?,
                notebook.bind().notebook().clone(),
            ))
        })();
        let work = match prepared {
            Ok((state, options, notebook)) => {
                crate::background::Background::spawn("comparison", move || {
                    Ok((None, state.evaluate_known(&options, &notebook)?))
                })
            }
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        self.started_comparison(work)
    }

    /// UI3: the sandbox screen's `synchronize_world(view_world)`,
    /// `synchronize_transport(economy, home_world, region)` and
    /// `evaluate_known(input, notebook)`, with only the copies on the main
    /// thread: the region of `view_world` and the planet assembled from
    /// `economy` and `home_world`. The freight network, the merchant's salt
    /// and the comparison are made off the main thread (the same functions
    /// on the same inputs); the poll keeps the synchronized state.
    #[func]
    fn start_evaluate_known_in(
        &mut self,
        input: VarDictionary,
        notebook: Gd<NotebookSession>,
        economy: Gd<crate::economy_session::EconomySession>,
        view_world: Gd<crate::world_session::WorldSession>,
        home_world: Gd<crate::world_session::WorldSession>,
        region: i64,
    ) -> VarDictionary {
        if self.comparison.is_some() {
            return response(Err(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into()
            ));
        }
        let prepared = (|| {
            self.started()?;
            let snapshot = view_world.bind().region_snapshot()?;
            let planet = economy.bind().assembled_planet(&home_world)?;
            Ok::<_, String>((
                snapshot,
                planet,
                parse_options(input)?,
                notebook.bind().notebook().clone(),
            ))
        })();
        let work = match prepared {
            Ok((snapshot, planet, options, notebook)) => {
                crate::background::Background::spawn("comparison", move || {
                    let (network, salt, merchant_market) =
                        crate::economy_session::comparison_transport(&planet, region)?;
                    drop(planet);
                    let state = IndustryState {
                        region: snapshot,
                        demo_knowledge: None,
                        model: ProcessModel::soda().map_err(reason)?,
                        environment: Default::default(),
                        merchant_salt: std::sync::OnceLock::from(salt),
                        merchant_market,
                        actual_network: Some(network),
                    };
                    let view = state.evaluate_known(&options, &notebook)?;
                    Ok((Some(state), view))
                })
            }
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        self.started_comparison(work)
    }

    /// `{"ok": true, "pending": true}` while the comparison runs, then its
    /// result (once).
    #[func]
    fn poll_evaluate_known(&mut self) -> VarDictionary {
        let Some(work) = self.comparison.as_mut() else {
            return response(Err(crate::translation::source(
                "RUST_PROCESS_ERROR_WORKER_MISSING",
            )
            .into()));
        };
        match work.poll() {
            None => response(Ok(json!({"ok": true, "pending": true}))),
            Some(result) => {
                self.comparison = None;
                response(result.and_then(|r| r).map(|(state, view)| {
                    if let Some(state) = state {
                        self.state = Some(std::sync::Arc::new(state));
                    }
                    view
                }))
            }
        }
    }

    /// Whether a comparison is being calculated.
    #[func]
    fn evaluating(&self) -> bool {
        self.comparison.is_some()
    }

    /// Explicit, isolated fully surveyed comparison scenario, never player truth.
    #[func]
    fn start_demo(&mut self, seed: i64) -> VarDictionary {
        self.start(seed, true)
    }

    /// The comparison remains isolated, but uses the active region seed so a
    /// candidate always identifies the same map cell when construction is quoted.
    #[func]
    fn start_comparison(&mut self, world: Gd<crate::world_session::WorldSession>) -> VarDictionary {
        response((|| {
            let seed = world.bind().region_snapshot()?.truth().seed();
            let state = IndustryState::generate(i64::from_le_bytes(seed.to_le_bytes()), true)?;
            let view = state.evaluate(&Options::default())?;
            self.state = Some(std::sync::Arc::new(state));
            self.comparison = None;
            Ok(view)
        })())
    }

    /// Explicit, isolated fully surveyed comparison of the region in `world`
    /// (any planet region kind; `start_comparison` regenerates a salt-lake
    /// basin from the seed). For tests and captures, never player knowledge.
    #[func]
    fn start_comparison_surveyed(
        &mut self,
        world: Gd<crate::world_session::WorldSession>,
    ) -> VarDictionary {
        response((|| {
            let region = world.bind().region_snapshot()?;
            let demo_knowledge = Some(demo_knowledge(&region)?);
            let state = IndustryState {
                region,
                demo_knowledge,
                model: ProcessModel::soda().map_err(reason)?,
                environment: Default::default(),
                merchant_salt: Default::default(),
                merchant_market: None,
                actual_network: None,
            };
            let view = state.evaluate(&Options::default())?;
            self.state = Some(std::sync::Arc::new(state));
            self.comparison = None;
            Ok(view)
        })())
    }

    /// An uninformed player cannot use a resource merely because it exists.
    #[func]
    fn start_unsurveyed(&mut self, seed: i64) -> VarDictionary {
        self.start(seed, false)
    }

    #[func]
    fn evaluate(&self, options: VarDictionary) -> VarDictionary {
        response((|| {
            let options = parse_options(options)?;
            self.started()?.evaluate(&options)
        })())
    }

    /// `evaluate` with the summary's recovery estimated from `notebook`'s
    /// records (P4b). Without records it is the same as `evaluate`.
    #[func]
    fn evaluate_recorded(
        &self,
        options: VarDictionary,
        notebook: Gd<NotebookSession>,
    ) -> VarDictionary {
        response((|| {
            let options = parse_options(options)?;
            self.started()?
                .evaluate_recorded(&options, notebook.bind().notebook())
        })())
    }
}

/// Uses only publicly recorded feed/scale bases. This is an estimate on the
/// stated measurement basis, never an unmeasured factory's hidden feed state.
pub(crate) fn known_recovery_prediction(
    notebook: &Notebook,
    conditions: &RecoveryConditions,
) -> Value {
    let mut unsupported = false;
    for step in notebook.records().flat_map(|record| &record.steps) {
        let chemifacta_research::PlayerOperation::RecordAmmoniaFactory {
            feed_water_kg,
            feed_ammonia_mol_per_kg_water,
            ..
        } = step.operation
        else {
            continue;
        };
        let query = chemifacta_research::ammonia_recovery::RecoveryPredictionQuery {
            conditions: *conditions,
            scope: RecoveryPredictionScope::Total,
            feed_water_kg,
            feed_ammonia_mol_per_kg_water,
        };
        match notebook.predict_recovery(&query) {
            RecoveryPrediction::Estimate {
                fraction,
                standard_uncertainty,
                maximum_error,
                records,
            } => {
                return json!({"status":"estimate","fraction":fraction,
                    "standard_uncertainty":standard_uncertainty,"maximum_error":maximum_error,"records":records,
                    "feed_water_kg":query.feed_water_kg,
                    "feed_ammonia_mol_per_kg_water":query.feed_ammonia_mol_per_kg_water,
                    "basis":"recorded_feed_and_scale",
                    "message":crate::translation::format_source("RUST_RECOVERY_PREDICTION_ESTIMATE", &[("{:.2}", format!("{:.2}", fraction*100.0)), ("{:.2}", crate::translation::uncertainty_number(standard_uncertainty*100.0))])});
            }
            RecoveryPrediction::Unsupported => unsupported = true,
            RecoveryPrediction::Unmeasured => {}
        }
    }
    // R3c: a still with a pre-heater without an estimate from the works'
    // records: the mother-liquor pilots' (the works' own liquor; never the
    // ammonium chloride standard's records, never mixed with the works').
    if conditions.preheater_stages > 0 {
        match notebook.predict_liquor_recovery(&PreheaterQuery {
            conditions: *conditions,
        }) {
            RecoveryPrediction::Estimate {
                fraction,
                standard_uncertainty,
                maximum_error,
                records,
            } => {
                return json!({"status":"estimate","fraction":fraction,
                    "standard_uncertainty":standard_uncertainty,"maximum_error":maximum_error,"records":records,
                    "basis":"mother_liquor_pilot",
                    "message":crate::translation::format_source("RUST_RECOVERY_PREDICTION_ESTIMATE", &[("{:.2}", format!("{:.2}", fraction*100.0)), ("{:.2}", crate::translation::uncertainty_number(standard_uncertainty*100.0))])});
            }
            RecoveryPrediction::Unsupported => unsupported = true,
            RecoveryPrediction::Unmeasured => {}
        }
    }
    json!({"status":if unsupported {"unsupported"} else {"unmeasured"},
        "fraction":null,"standard_uncertainty":null,"maximum_error":null,"records":[],
        "message":if unsupported {crate::translation::source("RUST_RECOVERY_PREDICTION_UNSUPPORTED")}
            else {crate::translation::source("RUST_RECOVERY_PREDICTION_UNMEASURED")}})
}

/// R3c: the limestone (kg per t product) of a works whose still has a
/// pre-heater, from the records (the works' days, otherwise the pilots';
/// `predict_works_limestone`). Null for a still without a pre-heater: its
/// limestone follows the operating inputs alone (LOC1).
pub(crate) fn known_limestone_prediction(
    notebook: &Notebook,
    conditions: &RecoveryConditions,
) -> Value {
    if conditions.preheater_stages == 0 {
        return Value::Null;
    }
    let (prediction, basis) = notebook.predict_works_limestone_with_basis(&PreheaterQuery {
        conditions: *conditions,
    });
    let mut value = crate::preheater_session::prediction_value(prediction);
    if let Some(basis) = basis {
        value["basis"] = json!(match basis {
            chemifacta_research::preheater::LimestoneBasis::Works => "works",
            chemifacta_research::preheater::LimestoneBasis::MotherLiquorPilot => {
                "mother_liquor_pilot"
            }
        });
    }
    value
}

impl IndustrySession {
    fn start(&mut self, seed: i64, demo: bool) -> VarDictionary {
        response((|| {
            let state = IndustryState::generate(seed, demo)?;
            let view = state.evaluate(&Options::default())?;
            self.state = Some(std::sync::Arc::new(state));
            self.comparison = None;
            Ok(view)
        })())
    }
}

fn parse_options(input: VarDictionary) -> Result<Options, String> {
    let mut values = serde_json::Map::new();
    for (key, value) in input.iter_shared() {
        let key = key
            .try_to::<GString>()
            .map_err(|_| crate::translation::source("RUST_INDUSTRY_ERROR_OPTION_NAME"))?
            .to_string();
        if key == "before_conditions" || key == "after_conditions" {
            let source = value.try_to::<GString>().map_err(reason)?.to_string();
            values.insert(
                key,
                serde_json::to_value(crate::recovery_session::parse_conditions(&source)?)
                    .map_err(reason)?,
            );
            continue;
        }
        let value = match value.get_type() {
            VariantType::BOOL => json!(value.try_to::<bool>().map_err(reason)?),
            VariantType::INT => json!(value.try_to::<i64>().map_err(reason)?),
            VariantType::FLOAT => {
                let number = value.try_to::<f64>().map_err(reason)?;
                ensure(
                    number.is_finite(),
                    crate::translation::source("RUST_INDUSTRY_ERROR_OPTION_NUMBER"),
                )?;
                json!(number)
            }
            VariantType::STRING => json!(value.try_to::<GString>().map_err(reason)?.to_string()),
            _ => {
                return Err(crate::translation::format_source(
                    "RUST_INDUSTRY_ERROR_OPTION_TYPE",
                    &[("{key}", key.to_string())],
                ));
            }
        };
        values.insert(key, value);
    }
    let options: Options = serde_json::from_value(Value::Object(values)).map_err(reason)?;
    options.validate()?;
    Ok(options)
}

fn response(result: Result<Value, String>) -> VarDictionary {
    dictionary(result.unwrap_or_else(|message|json!({"ok":false,"reason":message,"error":{"kind":"industry","message":message}})))
}

// Convert only the explicitly assembled public DTO above. No serde reflection
// over a world, knowledge, network, process model or hidden sample is allowed.
fn dictionary(value: Value) -> VarDictionary {
    let mut result = VarDictionary::new();
    if let Value::Object(values) = value {
        for (key, value) in values {
            result.set(key.as_str(), &variant(value));
        }
    }
    result
}
fn variant(value: Value) -> Variant {
    match value {
        Value::Null => Variant::nil(),
        Value::Bool(v) => v.to_variant(),
        Value::String(v) => v.to_variant(),
        Value::Number(v) => v.as_i64().map_or_else(
            || v.as_f64().map_or_else(Variant::nil, |n| n.to_variant()),
            |n| n.to_variant(),
        ),
        Value::Array(values) => {
            let mut a = VarArray::new();
            for v in values {
                a.push(&variant(v));
            }
            a.to_variant()
        }
        Value::Object(_) => dictionary(value).to_variant(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pilot_assay_is_not_silently_rebased_to_an_unmeasured_factory() {
        use chemifacta_core::ammonia_recovery::ContactorDesign;
        use chemifacta_research::{GameDateTime, RecordId, RecordMetadata};
        let conditions = RecoveryConditions {
            contactor: Some(ContactorDesign::BubbleCapTray),
            absorber: chemifacta_core::ammonia_recovery::AbsorberConditions {
                contactor: Some(ContactorDesign::BubbleCapTray),
                ..Default::default()
            },
            ..Default::default()
        };
        let pilot = chemifacta_lab::ammonia_recovery::run_pilot(&conditions, 100.0, 123).unwrap();
        let mut notebook = Notebook::default();
        notebook
            .insert_recovery_pilot(
                &pilot,
                RecordMetadata {
                    id: RecordId(1),
                    date: GameDateTime {
                        day: 1,
                        second_of_day: 0,
                    },
                    purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
                    method: crate::translation::saved::RECOVERY_PURPOSE.into(),
                    aliquot: "measured-pilot".into(),
                    conditions: Default::default(),
                    notes: String::new(),
                },
            )
            .unwrap();
        let queries = notebook.recovery_prediction_queries(RecoveryPredictionScope::Total);
        assert!(!queries.is_empty());
        assert!(matches!(
            notebook.predict_recovery(&queries[0]),
            RecoveryPrediction::Estimate { .. }
        ));
        let factory = known_recovery_prediction(&notebook, &conditions);
        assert_eq!(factory["status"], "unmeasured");
        assert!(factory["fraction"].is_null());
    }

    /// CH1c-2 (LOC1 6 章 1): without records the actual screen costs the
    /// known (sulfate) route only; the ammonia route has no cost, no
    /// recovery and no break-even value, and the legacy scalars change
    /// nothing.
    #[test]
    fn public_unknown_estimates_retain_sites_without_hidden_performance() {
        let state = demo();
        let note = Notebook::default();
        let input = Options {
            before_conditions: Some(RecoveryConditions::default()),
            after_conditions: Some(RecoveryConditions::improved()),
            ..Options::default()
        };
        let view = state.evaluate_known(&input, &note).unwrap();
        assert_eq!(view["economics_available"], true);
        assert!(!view["before"]["candidates"].as_array().unwrap().is_empty());
        for stage in ["before", "after"] {
            assert!(view[stage]["recovery"].is_null());
            assert_eq!(view[stage]["unestimated"], true);
            assert_eq!(view[stage]["prediction"]["status"], "unmeasured");
            assert_eq!(view[stage]["best"]["route"], "leblanc");
            for alternative in view[stage]["alternatives"].as_array().unwrap() {
                assert_eq!(alternative["route"], "leblanc");
            }
            for candidate in view[stage]["candidates"].as_array().unwrap() {
                assert_ne!(candidate["route"], "solvay", "{candidate}");
                assert_eq!(candidate["unestimated_routes"], json!(["solvay"]));
            }
        }
        for row in view["break_even"].as_array().unwrap() {
            assert_eq!(row["unestimated"], true);
            assert!(row["ammonia_price_per_kg"].is_null());
            assert!(row["ammonia_kg_per_t"].is_null());
        }
        for secret in ["recovery_before", "recovery_after"] {
            assert!(!view.to_string().contains(secret), "{secret}");
        }
        let changed = Options {
            recovery_before: 0.01,
            recovery_after: 0.02,
            ..input.clone()
        };
        assert_eq!(view, state.evaluate_known(&changed, &note).unwrap());
        // Without conditions the default ones stand in (never the scalars).
        let bare = state
            .evaluate_known(
                &Options {
                    after_conditions: None,
                    ..changed.clone()
                },
                &note,
            )
            .unwrap();
        assert!(bare["after"]["recovery"].is_null());
        assert_eq!(bare["after"]["unestimated"], true);
        let missing = state
            .evaluate_known(
                &Options {
                    known_limestone: false,
                    ..input
                },
                &note,
            )
            .unwrap();
        assert!(missing["before"]["best"].is_null());
        for candidate in missing["before"]["candidates"].as_array().unwrap() {
            assert!(candidate.get("total_cost_per_t").is_none(), "{candidate}");
        }
    }

    #[test]
    fn public_known_recovery_uses_only_the_recorded_measurement_basis() {
        use chemifacta_lab::{Calibration, Measurement, Unit};
        use chemifacta_research::{GameDateTime, RecordId, RecordMetadata};
        let conditions = RecoveryConditions::default();
        let mut note = Notebook::default();
        note.insert_recovery_factory(
            conditions,
            10.0,
            0.1,
            Measurement {
                vessel: "factory-readout".into(),
                instrument: chemifacta_research::ammonia_recovery::FACTORY_RECOVERY.into(),
                time_s: 86400.0,
                value: 0.123,
                unit: Unit::Fraction,
                resolution: 0.001,
                standard_uncertainty: 0.0003,
                maximum_error: 0.0005,
                calibration: Calibration::Calibrated,
            },
            RecordMetadata {
                id: RecordId(1),
                date: GameDateTime {
                    day: 1,
                    second_of_day: 0,
                },
                purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
                method: crate::translation::saved::RECOVERY_PURPOSE.into(),
                aliquot: "actual-factory-campaign".into(),
                conditions: Default::default(),
                notes: String::new(),
            },
        )
        .unwrap();
        let prediction = known_recovery_prediction(&note, &conditions);
        assert_eq!(prediction["status"], "estimate");
        assert_eq!(prediction["fraction"], 0.123);
        assert_eq!(prediction["records"], json!([1]));
        assert_eq!(prediction["feed_water_kg"], 10.0);
        let view = demo()
            .evaluate_known(
                &Options {
                    before_conditions: Some(conditions),
                    after_conditions: Some(conditions),
                    ..Options::default()
                },
                &note,
            )
            .unwrap();
        assert_eq!(view["after"]["recovery"], 0.123);
        // CH1c-2: the actual screen costs the ammonia route at the record.
        assert_eq!(view["economics_available"], true);
        assert!(!view["after"]["best"].is_null());
        assert!(
            view["after"]["alternatives"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["route"] == "solvay")
        );
        assert_eq!(
            view["after"]["recovery_estimate_text"],
            json!(format!("12.30%（±{:.2}%）", 0.0003 * 100.0))
        );
        assert!(!view["break_even"].as_array().unwrap().is_empty());
        let unsupported = known_recovery_prediction(&note, &RecoveryConditions::improved());
        assert!(unsupported["fraction"].is_null());
    }
    use std::sync::OnceLock;

    const SEED: i64 = 0x4348454d;

    fn demo() -> &'static IndustryState {
        static DEMO: OnceLock<IndustryState> = OnceLock::new();
        DEMO.get_or_init(|| IndustryState::generate(SEED, true).unwrap())
    }

    fn scenario(options: &Options) -> (PublicScenario, PlayerKnowledge) {
        let knowledge = demo().knowledge(options).unwrap();
        let scenario = PublicScenario::build(&demo().region, &knowledge, options).unwrap();
        (scenario, knowledge)
    }

    fn assert_near(left: f64, right: f64) {
        assert!(
            (left - right).abs() <= 1e-8 * left.abs().max(right.abs()).max(1.0),
            "{left} != {right}"
        );
    }

    fn value_sum(value: &Value) -> f64 {
        value
            .as_object()
            .unwrap()
            .values()
            .map(|n| n.as_f64().unwrap())
            .sum()
    }

    #[test]
    fn process_and_acid_conserve_atoms_mass_charge_and_energy() {
        for recovery in [0.0, 0.8, 0.995, 1.0] {
            for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
                let plan = ProcessPlan::solve(
                    &demo().model,
                    route,
                    SodaSettings {
                        ammonia_recovery: recovery,
                        ..SodaSettings::default()
                    },
                )
                .unwrap();
                assert!(plan.balance.closes(1e-8, 1e-8));
                assert!(plan.all_unit_balances_close);
                if route == SodaRoute::Leblanc {
                    let local = plan.with_onsite_acid(&demo().model).unwrap();
                    assert!(local.acid_synthesis.as_ref().unwrap().closes());
                    assert!(
                        !local
                            .demands
                            .iter()
                            .any(|d| d.material == Material::SulfuricAcid)
                    );
                }
            }
        }
    }

    #[test]
    fn public_dto_preserves_cost_energy_and_actual_freight_accounting() {
        let value = demo().evaluate(&Options::default()).unwrap();
        assert_eq!(value["ok"], true);
        assert_eq!(value["scope"], "demo_full_survey");
        for stage in ["before", "after"] {
            let rows = value[stage]["candidates"].as_array().unwrap();
            assert!(!rows.is_empty());
            let mut ids = BTreeSet::new();
            for row in rows {
                assert!(ids.insert(row["id"].as_u64().unwrap()));
                let total = row["total_cost_per_t"].as_f64().unwrap();
                assert_near(total, value_sum(&row["cost_groups"]));
                assert_near(total, value_sum(&row["cost_ledger"]));
                let energy = &row["energy"];
                assert_near(
                    row["energy_gj_per_t"].as_f64().unwrap(),
                    energy["fuel_gj_per_t"].as_f64().unwrap()
                        + energy["external_heat_gj_per_t"].as_f64().unwrap()
                        + energy["transport_gj_per_t"].as_f64().unwrap(),
                );
                assert_near(
                    energy["transport_gj_per_t"].as_f64().unwrap(),
                    value_sum(&energy["transport_by_source_gj_per_t"]),
                );
                let flows = row["flows"].as_array().unwrap();
                assert_near(
                    row["cost_groups"]["transport"].as_f64().unwrap(),
                    flows
                        .iter()
                        .map(|f| f["cost_per_t"].as_f64().unwrap())
                        .sum(),
                );
                assert_near(
                    row["co2_kg_per_t"].as_f64().unwrap(),
                    row["byproducts"]["CO2-total"].as_f64().unwrap(),
                );
                for flow in flows {
                    let exact_g = flow["kg_per_t"].as_f64().unwrap() * 1000.0 * PRODUCT_T_PER_DAY;
                    let actual_g = flow["grams_per_day"].as_u64().unwrap() as f64;
                    assert!(actual_g >= exact_g && actual_g - exact_g < 1.0);
                    assert!(!flow["points"].as_array().unwrap().is_empty());
                }
            }
        }
        let delta = &value["changes"];
        assert_near(
            delta["cost_change_per_t"].as_f64().unwrap(),
            value_sum(&delta["cost_changes"]),
        );
        assert_near(
            delta["cost_change_per_t"].as_f64().unwrap(),
            value_sum(&delta["cost_group_changes"]),
        );
        assert_eq!(value["break_even"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn route_polylines_are_oriented_quoted_link_profiles() {
        let options = Options {
            route: "solvay".into(),
            ..Options::default()
        };
        let (scenario, knowledge) = scenario(&options);
        let costs = Costs::bundled().unwrap();
        let evaluator = Evaluator {
            network: &scenario.network,
            catalog: &scenario.catalog,
            knowledge: &knowledge,
            terminals: &scenario.terminals,
            costs: &costs,
            product_t_per_day: PRODUCT_T_PER_DAY,
        };
        let stage = Stage::evaluate(
            &demo().model,
            &evaluator,
            &demo().intakes(&scenario, &scenario.network).unwrap(),
            &scenario.candidates,
            &options,
            0.995,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let best = stage.best().unwrap();
        let mut saw_road = false;
        let mut saw_pipe = false;
        let mut saw_reversed = false;
        for quote in best.logistics.routes.values() {
            let points = route_points(&scenario.network, quote).unwrap();
            let mut expected = Vec::new();
            for leg in &quote.legs {
                let link = &scenario.network.links()[&leg.link];
                saw_road |= link.mode == TransportMode::Road;
                saw_pipe |= link.mode == TransportMode::Pipeline;
                saw_reversed |= link.a != leg.from;
                let indices: Vec<_> = if link.a == leg.from {
                    (0..link.trace.len()).collect()
                } else {
                    (0..link.trace.len()).rev().collect()
                };
                for i in indices {
                    let p = &link.trace[i];
                    let value = json!({"x_m":p.position.x_m,"z_m":p.position.z_m,"elevation_m":f64::from(p.elevation_mm)/1000.0});
                    if expected.last() != Some(&value) {
                        expected.push(value);
                    }
                }
            }
            if quote.legs.is_empty() {
                assert_eq!(points.len(), 1);
            } else {
                assert_eq!(points, expected);
            }
            assert_eq!(
                points.first().unwrap()["x_m"],
                scenario.network.nodes()[&quote.request.from].position.x_m
            );
            assert_eq!(
                points.last().unwrap()["z_m"],
                scenario.network.nodes()[&quote.request.to].position.z_m
            );
        }
        assert!(saw_road && saw_pipe && saw_reversed);
    }

    #[test]
    fn unsurveyed_and_disabled_sources_have_identical_public_topology() {
        let unknown = IndustryState::generate(SEED, false).unwrap();
        let options = Options {
            known_limestone: false,
            known_coal: false,
            known_sulfur: false,
            known_brine: false,
            ..Options::default()
        };
        let no_fixture = unknown.evaluate(&Options::default()).unwrap();
        let filtered = demo().evaluate(&options).unwrap();
        assert_eq!(no_fixture["scope"], "player_knowledge");
        assert_eq!(no_fixture["map"], filtered["map"]);
        for stage in ["before", "after"] {
            assert!(
                no_fixture[stage]["candidates"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
            assert!(no_fixture[stage]["best_id"].is_null());
            assert!(no_fixture[stage]["best"].is_null());
            assert!(!no_fixture[stage]["rejected"].as_array().unwrap().is_empty());
        }
        assert!(
            no_fixture["map"]["supplies"]
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s["source_kind"] == "public")
        );
        assert!(no_fixture["changes"].is_null());
        assert!(no_fixture["break_even"].as_array().unwrap().is_empty());
    }

    #[test]
    fn source_restrictions_never_modify_player_or_fixture_knowledge() {
        let state = demo();
        let saved = state.region.save_json().unwrap();
        let fixture = state.demo_knowledge.as_ref().unwrap().clone();
        let options = Options {
            known_limestone: false,
            ..Options::default()
        };
        let missing = state.evaluate(&options).unwrap();
        for stage in ["before", "after"] {
            assert!(missing[stage]["best"].is_null());
        }
        assert_eq!(saved, state.region.save_json().unwrap());
        assert_eq!(state.demo_knowledge.as_ref().unwrap(), &fixture);
        assert!(state.region.knowledge().reports().is_empty());
        let restored = state.evaluate(&Options::default()).unwrap();
        assert!(!restored["after"]["best"].is_null());
    }

    #[test]
    fn missing_sulfur_keeps_purchased_acid_viable_and_onsite_infeasible() {
        let options = Options {
            route: "leblanc".into(),
            known_sulfur: false,
            acid: "auto".into(),
            ..Options::default()
        };
        let value = demo().evaluate(&options).unwrap();
        for stage in ["before", "after"] {
            assert_eq!(value[stage]["best"]["acid"], "purchased");
            assert!(
                value[stage]["candidates"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|c| c["acid"] == "purchased")
            );
            assert!(
                value[stage]["rejected"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["acid"] == "onsite"
                        && r["missing_sources"]
                            .as_array()
                            .unwrap()
                            .contains(&json!("sulfur")))
            );
        }
        let onsite = demo()
            .evaluate(&Options {
                acid: "onsite".into(),
                ..options
            })
            .unwrap();
        assert!(onsite["before"]["best_id"].is_null());
    }

    #[test]
    fn salinity_without_nacl_identification_cannot_supply_salt_or_brine() {
        let mut knowledge = PlayerKnowledge::default();
        for report in demo().demo_knowledge.as_ref().unwrap().reports() {
            let mut report = report.clone();
            if matches!(report.target, SurveyTarget::Lake(_)) {
                report
                    .measurements
                    .retain(|m| m.property != Property::MassFractionPpm(Substance::NaCl));
            }
            knowledge.apply(report).unwrap();
        }
        let options = Options::default();
        let map = PublicScenario::build(&demo().region, &knowledge, &options).unwrap();
        assert!(
            !map.terminals
                .iter()
                .any(|t| matches!(t.material, Material::Salt | Material::Brine))
        );
        let costs = Costs::bundled().unwrap();
        let evaluator = Evaluator {
            network: &map.network,
            catalog: &map.catalog,
            knowledge: &knowledge,
            terminals: &map.terminals,
            costs: &costs,
            product_t_per_day: PRODUCT_T_PER_DAY,
        };
        let stage = Stage::evaluate(
            &demo().model,
            &evaluator,
            &demo().intakes(&map, &map.network).unwrap(),
            &map.candidates,
            &options,
            0.995,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        assert!(stage.best().is_none());
    }

    #[test]
    fn before_after_filters_prices_and_disposal_are_honored() {
        let options = Options {
            route: "solvay".into(),
            disposal: "city".into(),
            ammonia_price: 0.5,
            recovery_before: 0.9,
            recovery_after: 0.99,
            ..Options::default()
        };
        let value = demo().evaluate(&options).unwrap();
        let cities: BTreeSet<_> = value["map"]["cities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c["x_m"].as_u64().unwrap(), c["z_m"].as_u64().unwrap()))
            .collect();
        for stage in ["before", "after"] {
            for row in value[stage]["candidates"].as_array().unwrap() {
                assert_eq!(row["route"], "solvay");
                let mut ammonia_kg = 0.0;
                for flow in row["flows"].as_array().unwrap() {
                    if flow["material"] == "ammonia" {
                        ammonia_kg = flow["kg_per_t"].as_f64().unwrap();
                    }
                    if matches!(
                        flow["material"].as_str(),
                        Some("solid_waste" | "liquid_waste")
                    ) {
                        let end = flow["points"].as_array().unwrap().last().unwrap();
                        assert!(cities.contains(&(
                            end["x_m"].as_u64().unwrap(),
                            end["z_m"].as_u64().unwrap()
                        )));
                    }
                }
                assert_near(
                    row["cost_ledger"]["makeup:ammonia"].as_f64().unwrap(),
                    ammonia_kg * options.ammonia_price,
                );
            }
        }
        assert_eq!(value["before"]["recovery"], 0.9);
        assert_eq!(value["after"]["recovery"], 0.99);
        assert!(
            value["after"]["best"]["cost_ledger"]["makeup:ammonia"]
                .as_f64()
                .unwrap()
                < value["before"]["best"]["cost_ledger"]["makeup:ammonia"]
                    .as_f64()
                    .unwrap()
        );
    }

    #[test]
    fn invalid_options_are_rejected_before_evaluation() {
        for invalid in [
            json!({"unknown":1}),
            json!({"known_coal":1}),
            json!({"route":17}),
        ] {
            assert!(serde_json::from_value::<Options>(invalid).is_err());
        }
        for invalid in [
            Options {
                recovery_before: f64::NAN,
                ..Options::default()
            },
            Options {
                recovery_after: 1.01,
                ..Options::default()
            },
            Options {
                recovery_before: -0.1,
                ..Options::default()
            },
            Options {
                ammonia_price: f64::INFINITY,
                ..Options::default()
            },
            Options {
                ammonia_price: -1.0,
                ..Options::default()
            },
            Options {
                route: "recipe_unlock".into(),
                ..Options::default()
            },
            Options {
                acid: "free".into(),
                ..Options::default()
            },
            Options {
                disposal: "vanish".into(),
                ..Options::default()
            },
        ] {
            assert!(demo().evaluate(&invalid).is_err());
        }
    }

    fn demo_brine_design() -> chemifacta_process::brine_purification::BrinePurificationDesign {
        let knowledge = demo().knowledge(&Options::default()).unwrap();
        let lake = demo().region.truth().lakes()[0].id;
        let settings =
            chemifacta_core::brine_purification::PurificationSettings::bundled().unwrap();
        chemifacta_economy::regional::design_from_knowledge(&knowledge, lake, settings)
            .unwrap()
            .expect("demo brine should be analysed")
            .design
    }

    #[test]
    fn explanation_break_even_and_grouping_follow_the_same_evaluations() {
        let options = Options::default();
        let value = demo().evaluate(&options).unwrap();
        // Diagnostic evidence for the comparison UI, without pinning the
        // evolving public terrain or resource coordinates in assertions.
        println!(
            "current industry demo: candidates={}, before={} / {} / id={} / cost={}, after={} / {} / id={} / cost={}, break_even={}",
            value["map"]["candidates"].as_array().unwrap().len(),
            value["before"]["best"]["route"],
            value["before"]["best"]["acid"],
            value["before"]["best_id"],
            value["before"]["best"]["total_cost_per_t"],
            value["after"]["best"]["route"],
            value["after"]["best"]["acid"],
            value["after"]["best_id"],
            value["after"]["best"]["total_cost_per_t"],
            value["break_even"]
        );
        for row in value["break_even"].as_array().unwrap() {
            let nh3 = row["ammonia_kg_per_t"].as_f64().unwrap();
            let threshold = row["ammonia_price_per_kg"].as_f64().unwrap();
            assert_near(
                row["solvay_cost_without_ammonia"].as_f64().unwrap() + nh3 * threshold,
                row["leblanc_cost_per_t"].as_f64().unwrap(),
            );
        }
        let delta = &value["changes"];
        assert_near(
            delta["cost_change_per_t"].as_f64().unwrap(),
            value["after"]["best"]["total_cost_per_t"].as_f64().unwrap()
                - value["before"]["best"]["total_cost_per_t"]
                    .as_f64()
                    .unwrap(),
        );
        // On impure Region 1 brine, Solvay-only comparison lowers cost.
        let solvay = demo()
            .evaluate(&Options {
                route: "solvay".into(),
                ..Options::default()
            })
            .unwrap();
        assert!(
            solvay["after"]["best"]["total_cost_per_t"]
                .as_f64()
                .unwrap()
                < solvay["before"]["best"]["total_cost_per_t"]
                    .as_f64()
                    .unwrap(),
            "before={}, after={}",
            solvay["before"]["best"]["total_cost_per_t"],
            solvay["after"]["best"]["total_cost_per_t"]
        );
        // On low-impurity CoastalPort seawater (Region 2), research reverses best route from Leblanc to Solvay.
        let config = chemifacta_planet::PlanetConfig::bundled().unwrap();
        let region2 = config
            .generate_region(u64::from_le_bytes(SEED.to_le_bytes()), 2)
            .unwrap();
        let coastal = IndustryState {
            demo_knowledge: Some(demo_knowledge(&region2).unwrap()),
            region: region2,
            model: ProcessModel::soda().unwrap(),
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        };
        let coastal_value = coastal
            .evaluate(&Options {
                recovery_before: 0.5,
                ..options
            })
            .unwrap();
        assert_eq!(
            coastal_value["before"]["best"]["route"], "leblanc",
            "coastal before={}",
            coastal_value["before"]["best"]
        );
        assert_eq!(
            coastal_value["after"]["best"]["route"], "solvay",
            "coastal after={}",
            coastal_value["after"]["best"]
        );
        assert_ne!(
            coastal_value["before"]["best_id"],
            coastal_value["after"]["best_id"]
        );

        let explanation = coastal_value["explanation"].as_str().unwrap();
        assert!(explanation.contains(summary_rest_lead()));
        let flow = crate::translation::segments("RUST_INDUSTRY_FLOW_SUMMARY");
        for label in [
            crate::translation::source("RUST_INDUSTRY_MATERIAL_WET_BRINE"),
            crate::translation::source("RUST_INDUSTRY_MATERIAL_LIMESTONE"),
            crate::translation::source("RUST_INDUSTRY_MATERIAL_SULFUR"),
            flow[0],
            flow[1],
            crate::translation::source("RUST_INDUSTRY_ROUTE_SULFATE"),
            crate::translation::source("RUST_INDUSTRY_ROUTE_AMMONIA"),
        ] {
            assert!(explanation.contains(label));
        }
        assert!(!explanation.contains("leblanc") && !explanation.contains("onsite"));
        for material in ["brine", "limestone", "sulfur"] {
            for stage in ["before", "after"] {
                if let Some(flow) = coastal_value[stage]["best"]["flows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|f| f["material"] == material)
                {
                    for number in ["kg_per_t", "distance_km", "cost_per_t"] {
                        assert!(explanation.contains(&if number == "cost_per_t" {
                            grouped_money(format!("{:.0}", flow[number].as_f64().unwrap()))
                        } else {
                            format!("{:.3}", flow[number].as_f64().unwrap())
                        }));
                    }
                }
            }
        }
        let groups = cost_groups(&BTreeMap::from([
            ("future:cost".into(), 2.0),
            ("heat:external".into(), 3.0),
            ("emission:HCl".into(), 4.0),
        ]));
        assert_eq!(groups["other"], 9.0);
    }

    /// The fixed wording that follows the recovery sentence: the start of
    /// RUST_INDUSTRY_COMPARISON_SUMMARY (「最安案は 」).
    /// The model's recovery for `conditions` (what a factory would measure).
    fn model_recovery(conditions: RecoveryConditions) -> f64 {
        ProcessPlan::solve(
            &demo().model,
            SodaRoute::Solvay,
            SodaSettings {
                ammonia_recovery_conditions: Some(conditions),
                ..SodaSettings::default()
            },
        )
        .unwrap()
        .metrics
        .ammonia_recovery_fraction
        .unwrap()
    }

    fn summary_rest_lead() -> &'static str {
        crate::translation::segments("RUST_INDUSTRY_COMPARISON_SUMMARY")[0]
    }

    /// The recovery sentence of the summary (before 「最安案は」).
    /// LOC1: up to its 「。」 (the unestimated sentence may follow it).
    #[test]
    fn a_sentence_of_the_explanation_is_said_once() {
        let unestimated = crate::translation::source("RUST_INDUSTRY_SOLVAY_UNESTIMATED");
        let limestone = crate::translation::source("RUST_INDUSTRY_SOLVAY_LIMESTONE_UNESTIMATED");
        assert_eq!(
            once_each_sentence(&format!(
                "{unestimated}{limestone}{unestimated}{unestimated}"
            )),
            format!("{unestimated}{limestone}")
        );
        assert_eq!(
            once_each_sentence("A\u{3002}B\u{3002}C"),
            "A\u{3002}B\u{3002}C"
        );
        assert_eq!(once_each_sentence("A\u{3002}A\u{3002}B"), "A\u{3002}B");
        assert_eq!(once_each_sentence(""), "");
    }

    fn recovery_part(explanation: &str) -> &str {
        let head = explanation
            .split_once(summary_rest_lead())
            .map_or(explanation, |(h, _)| h);
        head.find('。')
            .map_or(head, |end| &head[..end + '。'.len_utf8()])
    }

    fn factory_record(conditions: RecoveryConditions, fraction: f64) -> Notebook {
        factory_records(&[(conditions, fraction)])
    }

    /// Factory recovery records (R2), one per conditions, ids from 1.
    fn factory_records(records: &[(RecoveryConditions, f64)]) -> Notebook {
        use chemifacta_lab::{Calibration, Measurement, Unit};
        use chemifacta_research::{GameDateTime, RecordId, RecordMetadata};
        let mut note = Notebook::default();
        for (index, (conditions, fraction)) in records.iter().enumerate() {
            note.insert_recovery_factory(
                *conditions,
                10.0,
                0.1,
                Measurement {
                    vessel: "factory-readout".into(),
                    instrument: chemifacta_research::ammonia_recovery::FACTORY_RECOVERY.into(),
                    time_s: 86400.0,
                    value: *fraction,
                    unit: Unit::Fraction,
                    resolution: 0.001,
                    standard_uncertainty: 0.0003,
                    maximum_error: 0.0005,
                    calibration: Calibration::Calibrated,
                },
                RecordMetadata {
                    id: RecordId(index as u64 + 1),
                    date: GameDateTime {
                        day: 1,
                        second_of_day: 0,
                    },
                    purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
                    method: crate::translation::saved::RECOVERY_PURPOSE.into(),
                    aliquot: "actual-factory-campaign".into(),
                    conditions: Default::default(),
                    notes: String::new(),
                },
            )
            .unwrap();
        }
        note
    }

    /// P4b: the summary's 研究前/研究後 recovery follows the screen's
    /// conditions (default / selected) and comes only from the records. No
    /// record: 「この条件の回収率は、まだ測っていません。」, no number, neither
    /// the M12c fixed pair (80.0 % → 99.5 %) nor the model's recovery.
    #[test]
    fn summary_recovery_is_the_recorded_estimate_of_the_screen_conditions() {
        let options = Options {
            before_conditions: Some(RecoveryConditions::default()),
            after_conditions: Some(RecoveryConditions::improved()),
            ..Options::default()
        };
        let sentence = |before: &str, after: &str| {
            crate::translation::format_source(
                "RUST_INDUSTRY_COMPARISON_RECOVERY",
                &[("{}", before.to_string()), ("{}", after.to_string())],
            )
        };
        let unmeasured = crate::translation::source("RUST_INDUSTRY_RECOVERY_UNMEASURED");
        for value in [
            demo().evaluate(&options).unwrap(),
            demo().evaluate(&Options::default()).unwrap(),
        ] {
            let explanation = value["explanation"].as_str().unwrap();
            let part = recovery_part(explanation);
            assert_eq!(part, sentence(unmeasured, unmeasured));
            assert!(!part.chars().any(|c| c.is_ascii_digit()), "{part}");
            for (stage, conditions) in [
                ("before", RecoveryConditions::default()),
                ("after", RecoveryConditions::improved()),
            ] {
                assert_eq!(value[stage]["prediction"]["status"], "unmeasured");
                assert!(value[stage]["prediction"]["fraction"].is_null());
                // The model's recovery is not shown (LOC1: nor used).
                let model = model_recovery(conditions) * 100.0;
                for shown in [format!("{model:.1}"), format!("{model:.2}")] {
                    assert!(!explanation.contains(&format!("{shown}%")), "{explanation}");
                }
            }
            assert!(!explanation.contains("80.0%") && !explanation.contains("99.5%"));
            // Break-even rows: no recovery without records.
            let rows = value["break_even"].as_array().unwrap();
            assert!(!rows.is_empty());
            assert!(rows.iter().all(|r| r["recovery_estimate_text"].is_null()));
        }
        // A factory record of the default conditions: 研究前 is its estimate;
        // the improved conditions (研究後) are outside the records.
        let note = factory_record(RecoveryConditions::default(), 0.123);
        let value = demo().evaluate_recorded(&options, &note).unwrap();
        let part = recovery_part(value["explanation"].as_str().unwrap()).to_string();
        let estimate = crate::translation::format_source(
            "RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE",
            &[
                ("{:.2}", "12.30".into()),
                (
                    "{:.2}",
                    crate::translation::uncertainty_number(
                        value["before"]["prediction"]["standard_uncertainty"]
                            .as_f64()
                            .unwrap()
                            * 100.0,
                    ),
                ),
            ],
        );
        assert_eq!(value["before"]["prediction"]["fraction"], 0.123);
        assert!(value["after"]["prediction"]["fraction"].is_null());
        assert_eq!(part, sentence(&estimate, unmeasured));
        let rows = value["break_even"].as_array().unwrap();
        for row in rows {
            let text = &row["recovery_estimate_text"];
            assert!(text.is_null() || text == &json!(estimate), "{row}");
        }
        // The same records with both stages on the recorded conditions.
        let same = Options {
            before_conditions: Some(RecoveryConditions::default()),
            after_conditions: Some(RecoveryConditions::default()),
            ..Options::default()
        };
        let value = demo().evaluate_recorded(&same, &note).unwrap();
        assert_eq!(
            recovery_part(value["explanation"].as_str().unwrap()),
            sentence(&estimate, &estimate)
        );
        for row in value["break_even"].as_array().unwrap() {
            assert_eq!(row["recovery_estimate_text"], json!(estimate));
        }
    }

    /// T1b.1 (coordinator decision): the M12UI demo comparison (default ->
    /// improved recovery conditions) with research only, and with research
    /// plus a short brine pipeline from the lake's shore point down to the
    /// shore site (13281, 0.9 km). The outcome with the pipe is recorded as
    /// measured, whichever it is (docs/logistics/T1b.md 11, BAL4.md 4.2b).
    fn scenario_without_pipe(options: &Options) -> Network {
        scenario(options).0.network
    }
    #[test]
    fn research_and_a_short_brine_pipe_at_the_shore_site() {
        let options = Options {
            before_conditions: Some(RecoveryConditions::default()),
            after_conditions: Some(RecoveryConditions::improved()),
            ..Options::default()
        };
        let (mut scenario, knowledge) = scenario(&options);
        let mut costs = Costs::bundled().unwrap();
        costs.ammonia_per_kg = options.ammonia_price;
        let stages = |network: &Network, terminals: &[Terminal], candidates: &[NodeId]| {
            let evaluator = Evaluator {
                network,
                catalog: &scenario.catalog,
                knowledge: &knowledge,
                terminals,
                costs: &costs,
                product_t_per_day: PRODUCT_T_PER_DAY,
            };
            let intakes = Intakes {
                rule: chemifacta_economy::regional::IntakeRule {
                    environment: demo().environment().unwrap(),
                },
                region: &demo().region,
                map: chemifacta_economy::regional::IntakeMap {
                    network,
                    catalog: &scenario.catalog,
                    terminals,
                    shores: &scenario.shores,
                },
            };
            // LOC1: records that measured exactly the model's recovery for
            // each conditions (the costs then equal the model's).
            [options.before_conditions, options.after_conditions].map(|c| {
                Stage::evaluate(
                    &demo().model,
                    &evaluator,
                    &intakes,
                    candidates,
                    &options,
                    0.0,
                    c,
                    c.map(model_recovery),
                    None,
                    None,
                    None,
                )
                .unwrap()
            })
        };
        let site = NodeId(13281);
        let shore = scenario
            .terminals
            .iter()
            .find(|t| t.material == Material::Salt)
            .unwrap()
            .node;
        assert_eq!(shore, NodeId(12800));
        let best = |s: &Stage| s.best().unwrap().clone();
        let at = |s: &Stage, route| {
            s.alternatives
                .iter()
                .filter(|e| e.site == site && e.route == route)
                .map(|e| e.total_cost_per_t)
                .fold(f64::INFINITY, f64::min)
        };
        // 1) Research only (no lines): the city's Leblanc stays the best, and
        // research lowers the shore site's cost and its gap to the best.
        // (Facts that do not hang on the exact data; no ranks. T1c: the shore
        // site's water comes from the construction intake, docs/logistics/T1c.md.)
        let [before, after] = stages(&scenario.network, &scenario.terminals, &scenario.candidates);
        let (b0, b1) = (best(&before), best(&after));
        assert_eq!((b0.site, b0.route), (NodeId(19400), SodaRoute::Leblanc));
        assert_eq!((b1.site, b1.route), (NodeId(19400), SodaRoute::Leblanc));
        let gap_before = at(&before, SodaRoute::Solvay) - b0.total_cost_per_t;
        let gap_after = at(&after, SodaRoute::Solvay) - b1.total_cost_per_t;
        assert!(at(&after, SodaRoute::Solvay) < at(&before, SodaRoute::Solvay));
        assert!(gap_after > 0.0 && gap_after < gap_before);
        let brine = |e: &CandidateEvaluation| {
            e.transport
                .iter()
                .filter(|c| c.demand.material == Material::Brine)
                .map(|c| {
                    (
                        c.flow.grams_per_day.0 as f64 / 1000.0 / PRODUCT_T_PER_DAY,
                        c.cost_per_t,
                        c.distance_km,
                    )
                })
                .fold((0.0, 0.0, 0.0_f64), |a, x| {
                    (a.0 + x.0, a.1 + x.1, a.2.max(x.2))
                })
        };
        let shore_solvay = |s: &Stage| {
            s.alternatives
                .iter()
                .filter(|e| e.site == site && e.route == SodaRoute::Solvay)
                .min_by(|a, b| a.total_cost_per_t.total_cmp(&b.total_cost_per_t))
                .unwrap()
                .clone()
        };
        let no_pipe = shore_solvay(&after);
        // 2) Research and a brine pipeline from the shore point to the site.
        let world = demo().region.truth();
        let planned = chemifacta_logistics::plan_line_with_water(
            world,
            &chemifacta_logistics::WaterSurface::of(world).unwrap(),
            &scenario.catalog,
            &scenario.network,
            TransportMode::Pipeline,
            Some("brine"),
            shore,
            site,
            3_000_000_000,
            3_000_000_000,
        )
        .unwrap();
        for node in &planned.nodes {
            scenario.network.add_node(node.clone()).unwrap();
        }
        for plan in &planned.links {
            scenario
                .network
                .add_dedicated_link(world, &scenario.catalog, plan.clone(), Some("brine".into()))
                .unwrap();
        }
        let [_, piped] = stages(&scenario.network, &scenario.terminals, &scenario.candidates);
        let with_pipe = shore_solvay(&piped);
        let best_piped = best(&piped);
        // The comparison routes over the network with the line: the brine
        // takes the pipe and its freight falls.
        assert!(brine(&with_pipe).1 < brine(&no_pipe).1);
        assert!(with_pipe.total_cost_per_t < no_pipe.total_cost_per_t);
        // Either outcome is a measured fact: the best moves to the shore site,
        // or it stays and the remaining gap is positive.
        let moved = best_piped.site == site;
        let remaining = with_pipe.total_cost_per_t - best_piped.total_cost_per_t;
        // 3) The pipe shrinks the gap further.
        assert!(remaining < gap_after);
        assert!(if moved {
            remaining == 0.0
        } else {
            remaining > 0.0
        });
        let construction = planned.construction_microcredits as f64 / 1e6;
        // Reference only: the water's-edge point (the shore point, a candidate
        // before T1b.1) on the network without the pipe.
        let mut edge = scenario.candidates.clone();
        edge.push(shore);
        let (unpiped, _) = (scenario_without_pipe(&options), ());
        // With the on-site disposal every candidate has (onsite option).
        let mut edge_terminals = scenario.terminals.clone();
        for material in [Material::SolidWaste, Material::LiquidWaste] {
            edge_terminals.push(Terminal {
                material,
                node: shore,
                origin: Origin::Public,
            });
        }
        let [_, edge_after] = stages(&unpiped, &edge_terminals, &edge);
        let edge_best = edge_after
            .alternatives
            .iter()
            .filter(|e| e.site == shore && e.route == SodaRoute::Solvay)
            .min_by(|a, b| a.total_cost_per_t.total_cmp(&b.total_cost_per_t))
            .unwrap();
        let edge_cost = edge_best.total_cost_per_t;
        eprintln!("T1B1 water's-edge costs {:?}", edge_best.costs);
        eprintln!(
            "T1B1 before best {} {:?} {:.1}; shore site best {:.1}\n\
             T1B1 after (research) best {} {:?} {:.1}; shore site ammonia {:.1} (gap {:.1}, before {:.1})\n\
             T1B1 brine without pipe {:.1} kg/t, freight {:.1}/t over {:.2} km\n\
             T1B1 with pipe {:.2} km, construction {:.0}: shore site ammonia {:.1} (brine freight {:.1}/t); best {} {:?} {:.1}; moved {moved}, gap {:.1}\n\
             T1B1 water's-edge point {} ammonia after research (no pipe) {:.1}\n\
             T1B1 costs without pipe {:?}\nT1B1 costs with pipe {:?}",
            b0.site.0,
            b0.route,
            b0.total_cost_per_t,
            at(&before, SodaRoute::Solvay).min(at(&before, SodaRoute::Leblanc)),
            b1.site.0,
            b1.route,
            b1.total_cost_per_t,
            no_pipe.total_cost_per_t,
            gap_after,
            gap_before,
            brine(&no_pipe).0,
            brine(&no_pipe).1,
            brine(&no_pipe).2,
            planned.length_mm as f64 / 1e6,
            construction,
            with_pipe.total_cost_per_t,
            brine(&with_pipe).1,
            best_piped.site.0,
            best_piped.route,
            best_piped.total_cost_per_t,
            remaining,
            shore.0,
            edge_cost,
            no_pipe.costs,
            with_pipe.costs,
        );
    }

    /// T1c: the location study's water comes from the intake the
    /// construction quote of the same site would choose (OPS1 design 3:
    /// fresh, the T1b.1 freeboard, the default choice) and costs the same
    /// freight for the same daily water. The study prices one daily water
    /// lot and the quote one lot per water port, so the two sums differ only
    /// by gram quantization at each port and per-leg money rounding.
    #[test]
    fn the_location_study_carries_water_from_the_construction_intake() {
        use chemifacta_economy::regional::{FactorySize, RegionalIndustry};
        for seed in [SEED as u64, 8141] {
            let mut region = Region::generate(seed).unwrap();
            for report in fully_surveyed_knowledge(&region).unwrap().reports() {
                region.apply_survey(report.clone()).unwrap();
            }
            let state = IndustryState {
                region: region.clone(),
                demo_knowledge: None,
                model: ProcessModel::soda().unwrap(),
                environment: Default::default(),
                merchant_salt: Default::default(),
                merchant_market: None,
                actual_network: None,
            };
            let mut runtime_region = region.clone();
            let runtime = RegionalIndustry::new(&mut runtime_region).unwrap();
            let options = Options::default();
            let knowledge = state.knowledge(&options).unwrap();
            let scenario = PublicScenario::build(&state.region, &knowledge, &options).unwrap();
            let shore_site =
                *chemifacta_industry::public::PublicScenario::build(&region, region.knowledge())
                    .unwrap()
                    .shore_sites
                    .values()
                    .next()
                    .unwrap();
            let city = scenario
                .network
                .nodes()
                .values()
                .find(|n| n.position == region.truth().cities()[0].position)
                .unwrap()
                .id;
            let costs = Costs::bundled().unwrap();
            let mut compared = 0;
            for site in [city, shore_site] {
                for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
                    let settings = SodaSettings::default();
                    let quote = runtime
                        .quote_build_intake(
                            &runtime_region,
                            site,
                            route,
                            settings.clone(),
                            FactorySize::Pilot,
                            1.0,
                            None,
                        )
                        .unwrap();
                    let intake = &quote.intakes[quote.intake.unwrap()];
                    let quoted: u64 = quote
                        .feeds
                        .iter()
                        .filter(|f| f.material == Material::Water)
                        .map(|f| f.route.cost_microcredits)
                        .sum();
                    let ports = quote
                        .feeds
                        .iter()
                        .filter(|f| f.material == Material::Water)
                        .count() as u64;
                    let evaluator = Evaluator {
                        network: &scenario.network,
                        catalog: &scenario.catalog,
                        knowledge: &knowledge,
                        terminals: &scenario.terminals,
                        costs: &costs,
                        product_t_per_day: quote.product_kg_per_day / 1000.0,
                    };
                    // Compare freight for the same actual source mixture and
                    // finite purification-water demands as the factory quote.
                    let plan =
                        ProcessPlan::solve(&state.model, route, quote.settings.clone()).unwrap();
                    let set = state
                        .intakes(&scenario, &scenario.network)
                        .unwrap()
                        .evaluate(&evaluator, &plan, &[site])
                        .unwrap();
                    let evaluation = &set.candidates[0];
                    let water = evaluation
                        .transport
                        .iter()
                        .find(|c| c.demand.material == Material::Water)
                        .unwrap();
                    assert_eq!(water.counterparty, intake.node, "{seed} {site:?} {route:?}");
                    let study = evaluation.logistics.routes[&water.flow.id].clone();
                    let legs = study.legs.len() as u64;
                    let quoted_grams: u64 = quote
                        .feeds
                        .iter()
                        .filter(|f| f.material == Material::Water)
                        .map(|f| f.route.request.amount.0)
                        .sum();
                    assert!(quoted_grams.abs_diff(study.request.amount.0) <= ports);
                    // Each port rounds its finite ug lot up to whole grams;
                    // the study rounds the aggregate once. Bound that mass
                    // discrepancy using the actual route's cost for `ports`
                    // grams, in addition to money rounding at each leg.
                    let mut rounding_request = study.request.clone();
                    rounding_request.amount = chemifacta_logistics::Grams(ports);
                    let rounding_cost = scenario
                        .network
                        .quote_legs(
                            &scenario.catalog,
                            &rounding_request,
                            &study
                                .legs
                                .iter()
                                .map(|l| (l.link, l.from, l.to, l.container))
                                .collect::<Vec<_>>(),
                        )
                        .unwrap()
                        .cost_microcredits;
                    assert!(
                        quoted.abs_diff(study.cost_microcredits) <= rounding_cost + legs * ports,
                        "{seed} {site:?} {route:?}: {quoted} {}",
                        study.cost_microcredits
                    );
                    // The same silver per day as the quote's intake.
                    assert!(
                        study
                            .cost_microcredits
                            .div_ceil(1_000_000)
                            .abs_diff(intake.transport_silver_per_day)
                            <= ports
                    );
                    compared += 1;
                }
            }
            assert_eq!(compared, 4);
        }
    }

    /// SALT1b-3 (decision 1 (A)): the sulfate route's merchant salt. Once
    /// the lake belongs to the runtime (the sandbox after a base), the
    /// region's own lake is empty: the study still evaluates both routes,
    /// and after `synchronize_transport` it holds the live lake's design,
    /// the same as the region's own lake gave before the base.
    #[test]
    fn a_delegated_region_takes_the_merchants_salt_from_the_runtime() {
        let mut region = Region::generate(SEED as u64).unwrap();
        for report in demo_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let state = |region: &Region| IndustryState {
            region: region.clone(),
            demo_knowledge: None,
            model: ProcessModel::soda().unwrap(),
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        };
        let own = state(&region).merchant_salt().unwrap();
        assert!(own.is_some());
        let runtime = chemifacta_economy::regional::RegionalIndustry::new(&mut region).unwrap();
        assert!(region.water_is_delegated());
        let mut delegated = state(&region);
        assert_eq!(delegated.merchant_salt().unwrap(), None);
        let conditions = RecoveryConditions::default();
        let note = factory_record(conditions, 0.9);
        let both = with_conditions("both", conditions, conditions);
        delegated.evaluate_known(&both, &note).unwrap();
        delegated.merchant_salt =
            std::sync::OnceLock::from(runtime.merchant_salt_feed_design_now(&region).unwrap());
        assert_eq!(delegated.merchant_salt().unwrap(), own);
        delegated.evaluate_known(&both, &note).unwrap();
    }

    /// CH1c-2.1: the sandbox's soda comparison routes over the region's own
    /// network (built lines included), as the note 「輸送費は、いまの交通（建設済みの
    /// パイプライン・馬車軌道を含む）で計算しています。」 says: building a brine
    /// pipeline changes the site's freight, and the comparison's brine route
    /// costs what the construction quote's does.
    #[test]
    fn the_soda_comparison_routes_over_the_regions_network_with_its_lines() {
        use chemifacta_economy::{
            Economy, LedgerCategory, LedgerRegion,
            regional::{FactorySize, LineKind, RegionalIndustry},
        };
        let mut region = Region::generate(SEED as u64).unwrap();
        for report in demo_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = Economy::new(9).unwrap();
        economy
            .credit(LedgerCategory::Sale, 100_000_000_000, "test capital")
            .unwrap();
        let mut state = IndustryState {
            region: region.clone(),
            demo_knowledge: None,
            model: ProcessModel::soda().unwrap(),
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        };
        let conditions = RecoveryConditions::default();
        let options = with_conditions("solvay", conditions, conditions);
        let note = factory_record(conditions, 0.123);
        let known = chemifacta_industry::public::PublicScenario::build(&region, region.knowledge())
            .unwrap();
        let site = *known.shore_sites.values().next().unwrap();
        let transport_at = |view: &Value| {
            view["after"]["alternatives"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["id"] == json!(site.0) && row["route"] == json!("solvay"))
                .map(|row| row["cost_groups"]["transport"].as_f64().unwrap())
                .unwrap()
        };
        // The public map, and the region's network without lines: the same.
        let public = state.evaluate_known(&options, &note).unwrap();
        state.actual_network = Some(runtime.freight_network(&region).unwrap());
        let unlined = state.evaluate_known(&options, &note).unwrap();
        assert_eq!(transport_at(&public), transport_at(&unlined));
        assert_eq!(public["after"]["best_id"], unlined["after"]["best_id"]);
        // A brine pipeline from the lake's shore to the shore site.
        let knowledge = state.knowledge(&options).unwrap();
        let scenario = PublicScenario::build(&state.region, &knowledge, &options).unwrap();
        let shore = scenario
            .terminals
            .iter()
            .find(|t| t.material == Material::Salt)
            .unwrap()
            .node;
        runtime
            .build_line(
                &region,
                LineKind::Pipeline,
                Some("brine"),
                shore,
                site,
                &mut economy,
                LedgerRegion::HOME,
            )
            .unwrap();
        state.actual_network = Some(runtime.freight_network(&region).unwrap());
        let lined = state.evaluate_known(&options, &note).unwrap();
        assert!(
            transport_at(&lined) < transport_at(&unlined),
            "{} vs {}",
            transport_at(&lined),
            transport_at(&unlined)
        );
        // The comparison's brine freight is the quote's.
        let network = scenario
            .routed_over(state.actual_network.as_ref().unwrap())
            .unwrap();
        let settings = SodaSettings::default();
        let quote = runtime
            .quote_build_intake(
                &region,
                site,
                SodaRoute::Solvay,
                settings.clone(),
                FactorySize::Pilot,
                1.0,
                None,
            )
            .unwrap();
        let costs = Costs::bundled().unwrap();
        let evaluator = Evaluator {
            network: &network,
            catalog: &scenario.catalog,
            knowledge: &knowledge,
            terminals: &scenario.terminals,
            costs: &costs,
            product_t_per_day: quote.product_kg_per_day / 1000.0,
        };
        let plan =
            ProcessPlan::solve(&state.model, SodaRoute::Solvay, quote.settings.clone()).unwrap();
        let set = state
            .intakes(&scenario, &network)
            .unwrap()
            .evaluate(&evaluator, &plan, &[site])
            .unwrap();
        let evaluation = &set.candidates[0];
        let brine = evaluation
            .transport
            .iter()
            .find(|c| c.demand.material == Material::Brine)
            .unwrap();
        let study = evaluation.logistics.routes[&brine.flow.id].clone();
        let feeds: Vec<_> = quote
            .feeds
            .iter()
            .filter(|f| f.material == Material::Brine)
            .collect();
        let quoted: u64 = feeds.iter().map(|f| f.route.cost_microcredits).sum();
        let legs = study.legs.len() as u64;
        assert!(
            quoted.abs_diff(study.cost_microcredits) <= legs * feeds.len() as u64,
            "{quoted} vs {}",
            study.cost_microcredits
        );
    }

    fn with_conditions(
        route: &str,
        before: RecoveryConditions,
        after: RecoveryConditions,
    ) -> Options {
        Options {
            route: route.into(),
            before_conditions: Some(before),
            after_conditions: Some(after),
            ..Options::default()
        }
    }

    /// LOC1: without records of the chosen conditions there is no
    /// ammonia-route cost anywhere: no value at the sites (「？」), no
    /// break-even price, no optimum of that route; the sulfate route's
    /// costs stay.
    #[test]
    fn unrecorded_conditions_have_no_ammonia_route_costs() {
        let unestimated = crate::translation::source("RUST_INDUSTRY_SOLVAY_UNESTIMATED");
        let both = demo()
            .evaluate(&with_conditions(
                "both",
                RecoveryConditions::default(),
                RecoveryConditions::improved(),
            ))
            .unwrap();
        for stage in ["before", "after"] {
            let view = &both[stage];
            assert_eq!(view["unestimated"], true);
            assert!(view["recovery"].is_null());
            assert!(view["recovery_estimate_text"].is_null());
            let candidates = view["candidates"].as_array().unwrap();
            assert!(!candidates.is_empty());
            for c in candidates {
                assert_eq!(c["unestimated_routes"], json!(["solvay"]), "{c}");
                if c.get("total_cost_per_t").is_some() {
                    assert_eq!(c["route"], "leblanc");
                    assert_eq!(c["cost_ledger"]["makeup:ammonia"], 0.0);
                } else {
                    assert_eq!(c["unestimated"], true);
                }
            }
            assert!(
                view["alternatives"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|a| a["route"] == "leblanc")
            );
            assert_eq!(view["best"]["route"], "leblanc");
        }
        let rows = both["break_even"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        for row in rows {
            assert_eq!(row["unestimated"], true);
            for key in [
                "recovery",
                "ammonia_kg_per_t",
                "ammonia_price_per_kg",
                "solvay_cost_without_ammonia",
                "recovery_estimate_text",
            ] {
                assert!(row[key].is_null(), "{key}: {row}");
            }
            assert!(row["leblanc_cost_per_t"].as_f64().unwrap() > 0.0);
        }
        let explanation = both["explanation"].as_str().unwrap();
        assert!(explanation.contains(unestimated) && explanation.contains(summary_rest_lead()));
        // The ammonia process alone: every site 「？」, no optimum, no rows.
        let solvay = demo()
            .evaluate(&with_conditions(
                "solvay",
                RecoveryConditions::default(),
                RecoveryConditions::improved(),
            ))
            .unwrap();
        for stage in ["before", "after"] {
            let view = &solvay[stage];
            assert!(view["best"].is_null() && view["best_id"].is_null());
            let candidates = view["candidates"].as_array().unwrap();
            assert_eq!(
                candidates.len(),
                both["map"]["candidates"].as_array().unwrap().len()
            );
            for c in candidates {
                assert_eq!(c["unestimated"], true);
                assert!(c.get("total_cost_per_t").is_none() && c.get("cost_ledger").is_none());
            }
        }
        assert!(solvay["break_even"].as_array().unwrap().is_empty());
        let unmeasured = crate::translation::source("RUST_INDUSTRY_RECOVERY_UNMEASURED");
        assert_eq!(
            solvay["explanation"].as_str().unwrap(),
            format!(
                "{}{unestimated}",
                crate::translation::format_source(
                    "RUST_INDUSTRY_COMPARISON_RECOVERY",
                    &[
                        ("{}", unmeasured.to_string()),
                        ("{}", unmeasured.to_string())
                    ],
                )
            )
        );
        // The sulfate process alone does not depend on a recovery.
        let leblanc = demo()
            .evaluate(&with_conditions(
                "leblanc",
                RecoveryConditions::default(),
                RecoveryConditions::improved(),
            ))
            .unwrap();
        assert_eq!(leblanc["after"]["unestimated"], false);
        assert!(
            leblanc["after"]["best"]["total_cost_per_t"]
                .as_f64()
                .unwrap()
                > 0.0
        );
        assert!(
            !leblanc["explanation"]
                .as_str()
                .unwrap()
                .contains(unestimated)
        );
    }

    /// LOC1: with a record, the ammonia route's costs are those at the
    /// recorded estimate. A record far from the model gives the costs of the
    /// record, not of the model; internals with another model recovery give
    /// the same costs at the same record.
    #[test]
    fn recorded_costs_follow_the_estimate_not_the_model() {
        let default = RecoveryConditions::default();
        let truth = model_recovery(default);
        let recorded = 0.123;
        assert!((truth - recorded).abs() > 0.01, "model {truth}");
        let options = with_conditions("solvay", default, default);
        let value = demo()
            .evaluate_recorded(&options, &factory_record(default, recorded))
            .unwrap();
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(default),
            brine_purification: Some(demo_brine_design()),
            ..SodaSettings::default()
        };
        let at = |r: f64| {
            ProcessPlan::solve_at_recovery(&demo().model, settings.clone(), r)
                .unwrap()
                .0
                .metrics
                .raw_materials_kg_per_t["NH3-makeup"]
        };
        let (expected, model) = (at(recorded), at(truth));
        assert!((expected - model).abs() > 1.0);
        for stage in ["before", "after"] {
            let view = &value[stage];
            assert_eq!(view["recovery"], recorded);
            assert_eq!(view["unestimated"], false);
            assert!(view["best"].is_object());
            for c in view["candidates"].as_array().unwrap() {
                assert!(c.get("unestimated_routes").is_none());
                let makeup = c["cost_ledger"]["makeup:ammonia"].as_f64().unwrap();
                assert_near(makeup, expected * options.ammonia_price);
                assert!((makeup - model * options.ammonia_price).abs() > 1e-3);
                let flow = c["flows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|f| f["material"] == "ammonia")
                    .unwrap();
                assert_near(flow["kg_per_t"].as_f64().unwrap(), expected);
            }
        }
        let estimate = crate::translation::format_source(
            "RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE",
            &[
                ("{:.2}", "12.30".into()),
                (
                    "{:.2}",
                    crate::translation::uncertainty_number(
                        value["after"]["prediction"]["standard_uncertainty"]
                            .as_f64()
                            .unwrap()
                            * 100.0,
                    ),
                ),
            ],
        );
        assert_eq!(value["after"]["recovery_estimate_text"], json!(estimate));
        // Other internals (four trays: another model recovery), the same
        // lime, steam, temperature and absorber, the same record: the same
        // costs at every site.
        let four = RecoveryConditions {
            stages: 4,
            ..default
        };
        assert!((model_recovery(four) - truth).abs() > 1e-3);
        let other = demo()
            .evaluate_recorded(
                &with_conditions("solvay", four, four),
                &factory_record(four, recorded),
            )
            .unwrap();
        let costs = |v: &Value| {
            v["after"]["candidates"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| {
                    (
                        c["id"].as_u64().unwrap(),
                        c["total_cost_per_t"].as_f64().unwrap(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let (a, b) = (costs(&value), costs(&other));
        assert_eq!(a.len(), b.len());
        for ((ia, ca), (ib, cb)) in a.iter().zip(&b) {
            assert_eq!(ia, ib);
            assert!((ca - cb).abs() < 1e-6, "{ia}: {ca} vs {cb}");
        }
        // Both processes: the break-even row is at the recorded estimate.
        let both = demo()
            .evaluate_recorded(
                &with_conditions("both", default, default),
                &factory_record(default, recorded),
            )
            .unwrap();
        for row in both["break_even"].as_array().unwrap() {
            assert_eq!(row["recovery"], recorded);
            assert_near(row["ammonia_kg_per_t"].as_f64().unwrap(), expected);
            assert_eq!(row["recovery_estimate_text"], json!(estimate));
        }
    }

    /// LOC1: the actual screen (evaluate_known) states the same recovery
    /// sentence as the comparison with costs. CH1c-2 (LOC1 6 章 1): it also
    /// shows the same costs.
    #[test]
    fn the_actual_screen_states_the_same_recovery_sentence() {
        let options = with_conditions(
            "both",
            RecoveryConditions::default(),
            RecoveryConditions::improved(),
        );
        for note in [
            Notebook::default(),
            factory_record(RecoveryConditions::default(), 0.123),
        ] {
            let known = demo().evaluate_known(&options, &note).unwrap();
            let costed = demo().evaluate_recorded(&options, &note).unwrap();
            assert_eq!(known["explanation"], costed["explanation"]);
            assert!(
                known["explanation"]
                    .as_str()
                    .unwrap()
                    .starts_with(recovery_part(costed["explanation"].as_str().unwrap()))
            );
            assert_eq!(known["economics_available"], true);
            for key in ["before", "after", "break_even", "map"] {
                assert_eq!(known[key], costed[key], "{key}");
            }
        }
    }

    /// CH1c-2 (LOC1 6 章 3): a recorded recovery above what the chosen
    /// conditions reach is flagged (the costs use the limit); one within it
    /// is not.
    #[test]
    fn a_recovery_above_the_operating_limit_is_flagged() {
        let conditions = RecoveryConditions::default();
        let options = with_conditions("solvay", conditions, conditions);
        let within = demo()
            .evaluate_known(&options, &factory_record(conditions, 0.123))
            .unwrap();
        assert_eq!(within["after"]["above_operating_limit"], false);
        assert!(!within["after"]["best"].is_null());
        let above = demo()
            .evaluate_known(&options, &factory_record(conditions, 1.0))
            .unwrap();
        assert_eq!(above["after"]["above_operating_limit"], true);
        assert_eq!(above["before"]["above_operating_limit"], true);
        assert!(!above["after"]["best"].is_null());
        assert_eq!(
            above["after"]["recovery_estimate_text"],
            json!(crate::translation::format_source(
                "RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE",
                &[
                    ("{:.2}", "100.00".into()),
                    (
                        "{:.2}",
                        crate::translation::uncertainty_number(
                            above["after"]["prediction"]["standard_uncertainty"]
                                .as_f64()
                                .unwrap()
                                * 100.0
                        )
                    ),
                ],
            ))
        );
    }

    /// R3c: a still with a pre-heater (lime 1.0, R1's improved still, 3
    /// trays), the conditions of the tests below.
    fn preheated() -> RecoveryConditions {
        RecoveryConditions {
            lime_stoichiometric_ratio: 1.0,
            preheater_stages: 3,
            ..RecoveryConditions::improved()
        }
    }

    /// R3c: a works' limestone day (「工場の実績（石灰石）」) in `note`.
    fn add_factory_limestone(note: &mut Notebook, conditions: RecoveryConditions, kg: f64) {
        use chemifacta_lab::{Calibration, Measurement, Unit};
        use chemifacta_research::{GameDateTime, RecordId, RecordMetadata};
        let id = note.records().map(|r| r.metadata.id.0).max().unwrap_or(0) + 1;
        note.insert_limestone_factory(
            conditions,
            Measurement {
                vessel: format!("limestone-factory-1-day-{id}"),
                instrument: chemifacta_research::preheater::FACTORY_LIMESTONE.into(),
                time_s: 86400.0,
                value: kg,
                unit: Unit::KilogramPerTonne,
                resolution: 0.1,
                standard_uncertainty: 0.1 / 12.0_f64.sqrt(),
                maximum_error: 0.05,
                calibration: Calibration::Calibrated,
            },
            RecordMetadata {
                id: RecordId(id),
                date: GameDateTime {
                    day: id,
                    second_of_day: 0,
                },
                purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
                method: crate::translation::saved::RECOVERY_PURPOSE.into(),
                aliquot: format!("limestone-factory-1-day-{id}"),
                conditions: Default::default(),
                notes: String::new(),
            },
        )
        .unwrap();
    }

    /// R3c: a mother-liquor pilot batch recorded in `note` (its recovery
    /// and limestone readings).
    fn add_liquor_pilot(
        note: &mut Notebook,
        conditions: RecoveryConditions,
        seed: u64,
    ) -> (f64, f64) {
        use chemifacta_research::{GameDateTime, RecordId, RecordMetadata};
        let pilot =
            chemifacta_lab::preheater::run_preheater_pilot(&conditions, 100.0, seed).unwrap();
        let id = note.records().map(|r| r.metadata.id.0).max().unwrap_or(0) + 1;
        chemifacta_research::preheater::PreheaterStudy::default()
            .record_pilot_run(
                note,
                pilot.record(),
                RecordMetadata {
                    id: RecordId(id),
                    date: GameDateTime {
                        day: id,
                        second_of_day: 0,
                    },
                    purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
                    method: crate::translation::saved::RECOVERY_PURPOSE.into(),
                    aliquot: format!("pilot-{id}"),
                    conditions: Default::default(),
                    notes: String::new(),
                },
            )
            .unwrap();
        let read = |id: &str| {
            pilot
                .readings()
                .iter()
                .find(|m| m.instrument == id)
                .unwrap()
                .value
        };
        (
            read(chemifacta_lab::ammonia_recovery::PILOT_TOTAL_RECOVERY),
            read(chemifacta_lab::preheater::PILOT_LIMESTONE),
        )
    }

    fn limestone_flow(candidate: &Value) -> f64 {
        candidate["flows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["material"] == "limestone")
            .map(|f| f["kg_per_t"].as_f64().unwrap())
            .sum()
    }

    /// R3c: a still with a pre-heater is costed only with both records (the
    /// recovery and the limestone); each missing one has its sentence.
    #[test]
    fn a_pre_heater_needs_the_recovery_and_the_limestone() {
        let c = preheated();
        let options = with_conditions("solvay", RecoveryConditions::default(), c);
        let recovery_unestimated = crate::translation::source("RUST_INDUSTRY_SOLVAY_UNESTIMATED");
        let limestone_unestimated =
            crate::translation::source("RUST_INDUSTRY_SOLVAY_LIMESTONE_UNESTIMATED");
        // Nothing recorded: both sentences.
        let none = demo()
            .evaluate_recorded(&options, &Notebook::default())
            .unwrap();
        assert_eq!(none["after"]["unestimated"], true);
        assert_eq!(
            none["after"]["missing_estimates"],
            json!(["recovery", "limestone"])
        );
        assert_eq!(
            none["after"]["limestone_prediction"]["status"],
            "unmeasured"
        );
        let text = none["explanation"].as_str().unwrap();
        assert!(
            text.ends_with(&format!("{recovery_unestimated}{limestone_unestimated}")),
            "{text}"
        );
        // The works' recoveries only (both stages): the limestone sentence
        // alone.
        let mut note = factory_records(&[(RecoveryConditions::default(), 0.2), (c, 0.9)]);
        let recovery_only = demo().evaluate_recorded(&options, &note).unwrap();
        assert_eq!(recovery_only["after"]["recovery"], 0.9);
        assert_eq!(
            recovery_only["after"]["missing_estimates"],
            json!(["limestone"])
        );
        assert!(recovery_only["after"]["best"].is_null());
        let text = recovery_only["explanation"].as_str().unwrap();
        assert!(text.contains(limestone_unestimated) && !text.contains(recovery_unestimated));
        // The works' limestone too: costs at both records.
        let purified_works = ProcessPlan::solve(
            &demo().model,
            SodaRoute::Solvay,
            SodaSettings {
                ammonia_recovery_conditions: Some(c),
                brine_purification: Some(demo_brine_design()),
                ..SodaSettings::default()
            },
        )
        .unwrap();
        let works_limestone =
            (purified_works.metrics.raw_materials_kg_per_t["CaCO3"] + 20.0).round();
        add_factory_limestone(&mut note, c, works_limestone);
        let both = demo().evaluate_recorded(&options, &note).unwrap();
        assert_eq!(both["after"]["unestimated"], false);
        assert_eq!(both["after"]["missing_estimates"], json!([]));
        assert_eq!(
            both["after"]["limestone_prediction"]["limestone_kg_per_t"],
            works_limestone
        );
        assert_eq!(both["after"]["limestone_outside_range"], false);
        for candidate in both["after"]["candidates"].as_array().unwrap() {
            assert!(
                (limestone_flow(candidate) - works_limestone).abs() < 1e-6,
                "{candidate}"
            );
        }
        assert!(
            !both["explanation"]
                .as_str()
                .unwrap()
                .contains(limestone_unestimated)
        );
        // A still without a pre-heater does not look at a limestone record.
        assert!(both["before"]["limestone_prediction"].is_null());
        assert_eq!(both["before"]["missing_estimates"], json!([]));
        assert_eq!(both["before"]["recovery"], 0.2);
    }

    /// R3c: the costs follow the records, not the model's pre-heater; the
    /// mother-liquor pilot stands in until the works has its own records,
    /// which then take its place (never mixed).
    #[test]
    fn pre_heater_costs_follow_the_records_not_the_model() {
        let c = preheated();
        let options = with_conditions("solvay", RecoveryConditions::default(), c);
        let truth = ProcessPlan::solve(
            &demo().model,
            SodaRoute::Solvay,
            SodaSettings {
                ammonia_recovery_conditions: Some(c),
                brine_purification: Some(demo_brine_design()),
                ..SodaSettings::default()
            },
        )
        .unwrap();
        let true_limestone = truth.metrics.raw_materials_kg_per_t["CaCO3"];
        // The mother-liquor pilot's readings.
        let mut note = Notebook::default();
        let (recovery, limestone) = add_liquor_pilot(&mut note, c, 3);
        let piloted = demo().evaluate_recorded(&options, &note).unwrap();
        let after = &piloted["after"];
        assert_eq!(after["recovery"], recovery);
        assert_eq!(after["prediction"]["basis"], "mother_liquor_pilot");
        assert_eq!(
            after["limestone_prediction"]["limestone_kg_per_t"],
            limestone
        );
        assert_eq!(after["limestone_outside_range"], false);
        let pilot_plan = ProcessPlan::solve_at_estimates_with_basis(
            &demo().model,
            SodaSettings {
                ammonia_recovery_conditions: Some(c),
                brine_purification: Some(demo_brine_design()),
                ..SodaSettings::default()
            },
            recovery,
            limestone,
            chemifacta_industry::LimestoneBasis::StillOnly,
        )
        .unwrap()
        .0;
        let expected_pilot_limestone = pilot_plan.metrics.raw_materials_kg_per_t["CaCO3"];
        assert!(expected_pilot_limestone > limestone);
        for candidate in after["candidates"].as_array().unwrap() {
            assert!((limestone_flow(candidate) - expected_pilot_limestone).abs() < 1e-6);
        }
        // The works' records replace the pilot's, far from the model.
        let (works_recovery, works_limestone) = (recovery - 0.05, true_limestone + 40.0);
        let mut works = note.clone();
        let recovery_note = factory_record(c, works_recovery);
        let record = recovery_note.records().next().unwrap().clone();
        works
            .insert_recovery_factory(
                c,
                10.0,
                0.1,
                record.steps[0].report.measurements[0].clone(),
                chemifacta_research::RecordMetadata {
                    id: chemifacta_research::RecordId(10),
                    ..record.metadata.clone()
                },
            )
            .unwrap();
        add_factory_limestone(&mut works, c, works_limestone);
        let recorded = demo().evaluate_recorded(&options, &works).unwrap();
        let after = &recorded["after"];
        assert_eq!(after["recovery"], works_recovery);
        assert_eq!(after["prediction"]["basis"], "recorded_feed_and_scale");
        assert_eq!(
            after["limestone_prediction"]["limestone_kg_per_t"],
            works_limestone
        );
        let plan = ProcessPlan::solve_at_estimates(
            &demo().model,
            SodaSettings {
                ammonia_recovery_conditions: Some(c),
                brine_purification: Some(demo_brine_design()),
                ..SodaSettings::default()
            },
            works_recovery,
            works_limestone,
        )
        .unwrap()
        .0;
        for candidate in after["candidates"].as_array().unwrap() {
            assert!((limestone_flow(candidate) - works_limestone).abs() < 1e-6);
            assert!((limestone_flow(candidate) - true_limestone).abs() > 30.0);
            let makeup = candidate["cost_ledger"]["makeup:ammonia"].as_f64().unwrap();
            assert_near(
                makeup,
                plan.metrics.raw_materials_kg_per_t["NH3-makeup"] * options.ammonia_price,
            );
        }
        // Other internals (the model's pre-heater differs): the same costs.
        let bubble = RecoveryConditions {
            contactor: Some(chemifacta_core::ammonia_recovery::ContactorDesign::BubbleCapTray),
            ..c
        };
        let mut other = Notebook::default();
        let template = factory_record(bubble, works_recovery);
        let record = template.records().next().unwrap().clone();
        other
            .insert_recovery_factory(
                bubble,
                10.0,
                0.1,
                record.steps[0].report.measurements[0].clone(),
                record.metadata.clone(),
            )
            .unwrap();
        add_factory_limestone(&mut other, bubble, works_limestone);
        let swapped = demo()
            .evaluate_recorded(
                &with_conditions("solvay", RecoveryConditions::default(), bubble),
                &other,
            )
            .unwrap();
        let totals = |v: &Value| -> Vec<f64> {
            v["after"]["candidates"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["total_cost_per_t"].as_f64().unwrap())
                .collect()
        };
        assert_eq!(totals(&swapped).len(), totals(&recorded).len());
        for (a, b) in totals(&swapped).iter().zip(totals(&recorded)) {
            assert!((a - b).abs() < 1e-6, "{a} vs {b}");
        }
    }

    /// R3c: a recorded limestone outside the trays' range is costed at the
    /// end of the range, and the stage says so.
    #[test]
    fn a_limestone_outside_the_pre_heater_range_is_flagged() {
        let c = preheated();
        let mut note = factory_record(c, 0.9);
        add_factory_limestone(&mut note, c, 100.0);
        let value = demo()
            .evaluate_recorded(
                &with_conditions("solvay", RecoveryConditions::default(), c),
                &note,
            )
            .unwrap();
        assert_eq!(value["after"]["limestone_outside_range"], true);
        assert!(value["after"]["best"].is_object());
    }

    /// LOC1 fixture of `game/scripts/location_test.gd` (M12UI): factory
    /// records of the default and the improved conditions at the model's
    /// recoveries, as a notebook file `NotebookSession.restore_json` reads.
    /// `LOC1_WRITE_FIXTURE=1` rewrites it.
    #[test]
    fn m12ui_notebook_fixture_is_current() {
        // The screen's default conditions (RecoverySession's
        // `default_conditions`: sieve trays on both columns).
        let screen_default = RecoveryConditions {
            contactor: Some(chemifacta_core::ammonia_recovery::ContactorDesign::SieveTray),
            absorber: chemifacta_core::ammonia_recovery::AbsorberConditions {
                contactor: Some(chemifacta_core::ammonia_recovery::ContactorDesign::SieveTray),
                ..Default::default()
            },
            ..RecoveryConditions::default()
        };
        let note = factory_records(&[
            (screen_default, model_recovery(screen_default)),
            (
                RecoveryConditions::improved(),
                model_recovery(RecoveryConditions::improved()),
            ),
        ]);
        // The format of notebook_session.rs (`FORMAT`).
        let file = json!({"format":"chemifacta-m52-notebook-v1","notebook":note,"associations":{}});
        let text = serde_json::to_string(&file).unwrap() + "\n";
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../game/tests/fixtures/loc1_m12ui_notebook.json"
        );
        if std::env::var_os("LOC1_WRITE_FIXTURE").is_some() {
            std::fs::write(path, &text).unwrap();
        }
        assert_eq!(std::fs::read_to_string(path).unwrap(), text);
    }

    #[test]
    fn loc2_comparison_uses_latest_analysed_brine_and_never_reads_truth() {
        use chemifacta_economy::regional::RegionalIndustry;
        use chemifacta_world::{
            Estimate, LakeId, Measurement, RegionKind, SurfaceObservation, SurveyArea, SurveyId,
            SurveyMethod, SurveyReport,
        };

        let mut region = Region::generate(SEED as u64).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let unanalysed = IndustryState {
            region: region.clone(),
            demo_knowledge: None,
            model: ProcessModel::soda().unwrap(),
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        };
        let conditions = RecoveryConditions::default();
        let note = factory_record(conditions, 0.90);
        let solvay_only = with_conditions("solvay", conditions, conditions);
        let view_unanalysed = unanalysed.evaluate_known(&solvay_only, &note).unwrap();
        let brine_sentence = crate::translation::source("RUST_INDUSTRY_SOLVAY_BRINE_UNESTIMATED");
        for stage in ["before", "after"] {
            assert_eq!(view_unanalysed[stage]["unestimated"], true);
            assert_eq!(
                view_unanalysed[stage]["missing_estimates"],
                json!(["brine"])
            );
            assert!(view_unanalysed[stage]["best"].is_null());
            assert!(view_unanalysed[stage]["brine_analysis_day"].is_null());
            for c in view_unanalysed[stage]["candidates"].as_array().unwrap() {
                assert_eq!(c["unestimated"], true);
                assert!(c.get("total_cost_per_t").is_none());
            }
        }
        assert!(
            view_unanalysed["explanation"]
                .as_str()
                .unwrap()
                .contains(brine_sentence)
        );

        // Leblanc remains fully estimated even when brine lacks component analysis.
        let both_view = unanalysed
            .evaluate_known(&with_conditions("both", conditions, conditions), &note)
            .unwrap();
        assert_eq!(both_view["before"]["best"]["route"], "leblanc");
        assert!(
            !both_view["before"]["alternatives"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["route"] == "solvay")
        );

        // Apply day 2 and day 5 water sample analyses -> comparison uses day 5
        // and is invariant under mutations of true lake stock.
        let mut economy = chemifacta_economy::Economy::new(9).unwrap();
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        for _ in 0..5 {
            runtime.advance_day(&mut region, &mut economy).unwrap();
        }
        let center = region
            .truth()
            .terrain()
            .position(region.truth().lakes()[0].minimum)
            .unwrap();
        let next_id = region
            .knowledge()
            .reports()
            .iter()
            .map(|r| r.id.0)
            .max()
            .unwrap_or(0)
            + 1;
        let water_report = |id: u64, day: u64, mgcl2: u64| SurveyReport {
            id: SurveyId(id),
            target: SurveyTarget::Lake(LakeId(1)),
            area: SurveyArea {
                center,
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
        region
            .apply_survey(water_report(next_id, 2, 1_500))
            .unwrap();
        let day2_state = IndustryState {
            region: region.clone(),
            demo_knowledge: None,
            model: ProcessModel::soda().unwrap(),
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        };
        let v_day2 = day2_state.evaluate_known(&solvay_only, &note).unwrap();
        assert_eq!(v_day2["after"]["brine_analysis_day"], 2);

        region
            .apply_survey(water_report(next_id + 1, 5, 12_000))
            .unwrap();
        let day5_state = IndustryState {
            region: region.clone(),
            demo_knowledge: None,
            model: ProcessModel::soda().unwrap(),
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        };
        let v_day5 = day5_state.evaluate_known(&solvay_only, &note).unwrap();
        assert_eq!(v_day5["after"]["brine_analysis_day"], 5);
        assert_ne!(
            v_day2["after"]["best"]["total_cost_per_t"],
            v_day5["after"]["best"]["total_cost_per_t"]
        );

        let fresh_mut = Region::generate(SEED as u64).unwrap();
        let mut raw: Value = serde_json::from_slice(&fresh_mut.save_json().unwrap()).unwrap();
        let old_mg = raw["region"]["truth"]["lakes"][0]["stock"]["salts"]["MgCl2"]
            .as_u64()
            .unwrap_or(0);
        let new_mg = old_mg.saturating_mul(5).max(90_000_000_000);
        raw["region"]["truth"]["lakes"][0]["stock"]["salts"]["MgCl2"] = json!(new_mg);
        let init_mg = raw["region"]["truth"]["lakes"][0]["initial_stock"]["salts"]["MgCl2"]
            .as_u64()
            .unwrap_or(0);
        raw["region"]["truth"]["lakes"][0]["initial_stock"]["salts"]["MgCl2"] =
            json!(init_mg + (new_mg - old_mg));
        let mut mut_region = Region::load_json(&serde_json::to_vec(&raw).unwrap()).unwrap();
        let mut mut_runtime = RegionalIndustry::new(&mut mut_region).unwrap();
        let mut mut_econ = chemifacta_economy::Economy::new(9).unwrap();
        for _ in 0..5 {
            mut_runtime
                .advance_day(&mut mut_region, &mut mut_econ)
                .unwrap();
        }
        for report in region.knowledge().reports() {
            mut_region.apply_survey(report.clone()).unwrap();
        }
        let mut_state = IndustryState {
            region: mut_region,
            demo_knowledge: None,
            model: ProcessModel::soda().unwrap(),
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        };
        let v_mut = mut_state.evaluate_known(&solvay_only, &note).unwrap();
        assert_eq!(v_day5, v_mut);

        // SALT1b-2 (decision 4b): region 6 (AridPlateau) purifies its lake's
        // liquor like the other regions: without a 4-salt analysis the
        // ammonia route has no estimate.
        let plateau_cfg = chemifacta_world::GenerationConfig {
            kind: RegionKind::AridPlateau,
            ..chemifacta_world::GenerationConfig::bundled().unwrap()
        };
        let mut plateau = Region::generate_with(0x504c4154, &plateau_cfg).unwrap();
        for report in fully_surveyed_knowledge(&plateau).unwrap().reports() {
            plateau.apply_survey(report.clone()).unwrap();
        }
        let plateau_state = IndustryState {
            region: plateau,
            demo_knowledge: None,
            model: ProcessModel::soda().unwrap(),
            environment: Default::default(),
            merchant_salt: Default::default(),
            merchant_market: None,
            actual_network: None,
        };
        let plateau_view = plateau_state.evaluate_known(&solvay_only, &note).unwrap();
        assert!(plateau_view["after"]["brine_analysis_day"].is_null());
        assert_eq!(plateau_view["after"]["missing_estimates"], json!(["brine"]));
    }

    /// UI3: the comparison calculated off the main thread (the screen's
    /// `start_evaluate_known`: the session's state shared, the notebook
    /// copied) is the synchronous one, bit for bit (serde_json writes every
    /// f64 exactly), whichever runs first.
    #[test]
    fn ui3_a_comparison_off_the_main_thread_is_the_synchronous_one() {
        let after = RecoveryConditions::improved();
        let note = factory_records(&[(RecoveryConditions::default(), 0.2), (after, 0.9)]);
        let options = with_conditions("both", RecoveryConditions::default(), after);
        let state = std::sync::Arc::new(IndustryState::generate(SEED, true).unwrap());
        let (shared, o, n) = (state.clone(), options.clone(), note.clone());
        let there =
            crate::background::Background::spawn("test", move || shared.evaluate_known(&o, &n))
                .unwrap()
                .wait()
                .unwrap()
                .unwrap();
        let here = state.evaluate_known(&options, &note).unwrap();
        assert_eq!(
            serde_json::to_string(&here).unwrap(),
            serde_json::to_string(&there).unwrap()
        );
        assert!(!here["after"]["best"].is_null());
    }

    /// PERF3 (decision 4): the time to make one comparison of the location
    /// screen (`evaluate_known`, the screen's boundary) at research conditions
    /// with physical recovery: R1's improved still with 4 pre-heater trays,
    /// costed at the works' records (recovery of both stages, limestone).
    /// Measurement only, each case in its own process (shared caches):
    /// `cargo test -p chemifacta-godot --release --lib perf3_ -- --ignored --nocapture --exact <name>`.
    fn perf3_time_comparison(name: &str, after: RecoveryConditions, note: &Notebook) {
        let state = demo();
        let options = with_conditions("both", RecoveryConditions::default(), after);
        let started = std::time::Instant::now();
        let first = state.evaluate_known(&options, note).unwrap();
        let first_s = started.elapsed().as_secs_f64();
        let started = std::time::Instant::now();
        let again = state.evaluate_known(&options, note).unwrap();
        let again_s = started.elapsed().as_secs_f64();
        assert_eq!(first, again);
        assert!(!first["after"]["best"].is_null(), "{}", first["after"]);
        // PERF3c: the view, for comparing versions (`PERF3_VIEW_OUT=<dir>`).
        if let Some(dir) = std::env::var_os("PERF3_VIEW_OUT") {
            let path = std::path::Path::new(&dir).join(format!("{}.json", name.replace(' ', "_")));
            std::fs::write(path, serde_json::to_vec_pretty(&first).unwrap()).unwrap();
        }
        println!("PERF3_LOCATION {name}: first {first_s:.3} s, again {again_s:.3} s");
    }

    fn perf3_after() -> RecoveryConditions {
        RecoveryConditions {
            preheater_stages: 4,
            ..RecoveryConditions::improved()
        }
    }

    #[test]
    #[ignore]
    fn perf3_location_comparison_works_records() {
        let after = perf3_after();
        let mut note = factory_records(&[(RecoveryConditions::default(), 0.2), (after, 0.9)]);
        add_factory_limestone(&mut note, after, 1080.0);
        perf3_time_comparison("works records (improved, 4 trays)", after, &note);
    }

    #[test]
    #[ignore]
    fn perf3_location_comparison_pilot_record() {
        let after = perf3_after();
        let mut note = factory_records(&[(RecoveryConditions::default(), 0.2)]);
        add_liquor_pilot(&mut note, after, 3);
        perf3_time_comparison("mother-liquor pilot (improved, 4 trays)", after, &note);
    }

    #[test]
    #[ignore]
    fn perf3_location_comparison_no_preheater() {
        let after = RecoveryConditions::improved();
        let note = factory_records(&[(RecoveryConditions::default(), 0.2), (after, 0.9)]);
        perf3_time_comparison("works records (improved, no pre-heater)", after, &note);
    }

    /// PERF3 (decision 4): the time of the build confirmation's estimate
    /// (`World::quote_factory_known_with_salt`, which the economy session's
    /// confirmation calls) at the lake shore of a fully surveyed region 1.
    #[test]
    #[ignore]
    fn perf3_build_confirmation_quote() {
        use chemifacta_economy::{Economy, regional::FactorySize};
        use chemifacta_planet::{PlanetConfig, World};
        let seed = 8141;
        let mut world = World::new(
            PlanetConfig::bundled().unwrap(),
            seed,
            Economy::new(seed).unwrap(),
        )
        .unwrap();
        let fresh = world.config().generate_region(seed, 1).unwrap();
        // The demo's knowledge: the full survey and the lake's analysis.
        let knowledge = demo_knowledge(&fresh).unwrap();
        world
            .with_region(1, |r, industry, _| {
                for report in knowledge.reports() {
                    industry.apply_survey(r, report.clone())?;
                }
                Ok(())
            })
            .unwrap();
        let state = world.region(1).unwrap();
        let scenario = chemifacta_industry::public::PublicScenario::build(
            state.region(),
            state.region().knowledge(),
        )
        .unwrap();
        let shore = scenario
            .terminals
            .iter()
            .find(|t| t.material == Material::Brine && t.known(state.region().knowledge()))
            .map(|t| t.node)
            .unwrap();
        let shore = *scenario
            .candidates
            .iter()
            .min_by_key(|c| {
                let (p, at) = (
                    scenario.network.nodes()[c].position,
                    scenario.network.nodes()[&shore].position,
                );
                (
                    u64::from(p.x_m.abs_diff(at.x_m)).pow(2)
                        + u64::from(p.z_m.abs_diff(at.z_m)).pow(2),
                    c.0,
                )
            })
            .unwrap();
        for (name, conditions) in [
            ("improved", RecoveryConditions::improved()),
            ("improved, 4 trays", perf3_after()),
        ] {
            let settings = SodaSettings {
                ammonia_recovery_conditions: Some(conditions),
                ..SodaSettings::default()
            };
            let started = std::time::Instant::now();
            let quote = world
                .quote_factory_known_with_salt(
                    1,
                    shore,
                    SodaRoute::Solvay,
                    settings,
                    FactorySize::Pilot,
                    1.0,
                    None,
                    None,
                    false,
                )
                .unwrap();
            let s = started.elapsed().as_secs_f64();
            let chemifacta_economy::regional::KnownFactoryQuote::Estimated { quote, .. } = quote
            else {
                panic!("the surveyed shore's brine is analysed");
            };
            assert!(quote.construction_silver > 0);
            println!("PERF3_QUOTE {name}: {s:.3} s");
        }
    }
}
