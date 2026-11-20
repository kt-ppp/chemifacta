//! Two presets assembled from the same generic operations and chemistry.
//! Location-independent dry-equivalent demands AND complete wet boundary loads.
use crate::{
    Dimensions, Flowsheet, MolarFlow, Node, ProcessError, ProcessModel, Scale, SolveOptions,
    SteadyState, Stream, Unit,
    chemical_unit::{Auxiliary, ChemicalUnit as C, Drive, SteamEngine},
    model::{chemistry, fraction, nonnegative, require},
};
use chemifacta_core::{
    ammonia_recovery::{LimeChemistry, RecoveryConditions},
    reaction::{Reaction, Term},
    species::{Phase, Species},
    units::Temperature,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SodaRoute {
    Leblanc,
    Solvay,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SodaSettings {
    /// PROC5 explicit raw composition. None retains pure-salt analytical trains.
    pub brine_purification: Option<crate::brine_purification::BrinePurificationDesign>,
    /// SALT1b-3: the sulfate route's salt as delivered (its impurities and
    /// water per kg of NaCl). None keeps the pure-NaCl salt of earlier trains.
    pub salt_feed: Option<SaltFeedDesign>,
    /// All preset flow rates scale together. 1 is a small demonstration train.
    pub flow_scale: f64,
    pub hcl_capture_fraction: f64,
    pub leach_recovery: f64,
    pub black_ash_approach: f64,
    pub ammonia_recovery: f64,
    /// None preserves M12b fixture behavior; gameplay opts into Some(default).
    /// When present, the legacy ammonia_recovery scalar is ignored.
    pub ammonia_recovery_conditions: Option<RecoveryConditions>,
    pub carbonation_temperature_k: f64,
    pub bicarbonate_calcination_temperature_k: f64,
    pub limestone_calcination_temperature_k: f64,
    /// The fuel model of this train, saved with every factory.
    /// `0.0` (with `solvay_furnace_efficiency` also 0): **PROC1**, the
    /// per-apparatus rules of data/process/fuel.toml (docs/process/PROC1.md).
    /// Every newly built factory uses it (the default).
    /// Nonzero: **pre-PROC1 compatibility mode**, the single furnace
    /// efficiency of M12b (old saves and frozen fixtures store 0.45/0.65). It
    /// only keeps older, less faithful saves readable; it is not a game rule
    /// (same pattern as the R1 legacy recovery scalar, `ammonia_recovery`).
    pub leblanc_furnace_efficiency: f64,
    /// See `leblanc_furnace_efficiency` (pre-PROC1 0.65; PROC1 0.0).
    pub solvay_furnace_efficiency: f64,
    /// Revision of the fuel model, saved with every factory.
    /// `2`: **PROC2** (docs/process/PROC2.md): the ammonia route's limestone
    /// is metered from the lime/CO2 demand, the kiln leaves an unburnt core,
    /// the bicarbonate cake is wet and the engine house drives every machine
    /// with back-pressure engines. Both efficiencies must be 0. PROC2 saves.
    /// `3`: **PROC3** (docs/core/PROC3.md): PROC2's fuel model, and the
    /// ammonia still's lime first precipitates the liquor's carbonate as
    /// calcite (`LimeChemistry::CarbonateFirst`). Every newly built factory
    /// uses it (the default).
    /// `0`: the older saves: PROC1 (efficiencies 0) or pre-PROC1 (nonzero).
    /// Only keeps older, less faithful saves readable; not a game rule.
    pub fuel_model_revision: u8,
    /// R3c (docs/core/R3c.md): the pre-heater trays' efficiency of the
    /// *equivalent internals* that `chemifacta-industry`
    /// `ProcessPlan::solve_at_estimates` fits to the player's recorded
    /// limestone; None (always, for a built works, a quote or a save): the
    /// apparatus correlation. Needs a pre-heater. Not a player setting.
    pub equivalent_preheater_efficiency: Option<f64>,
}

/// Which fuel model a train uses (debug/read API; no gameplay branching).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FuelModel {
    /// PROC2 (revisions 2 and 3; the default): PROC1 plus metered limestone with an unburnt
    /// core, wet bicarbonate cake, back-pressure engines and auxiliary drives.
    Proc2,
    /// PROC1 compatibility mode for PROC1-era saves.
    Proc1,
    /// Pre-PROC1 compatibility mode for old saves: one efficiency per route,
    /// stoichiometric-plus-10 % mixing carbon, no motive power.
    PreProc1 { leblanc: f64, solvay: f64 },
}

/// PROC1 efficiencies, empirical mixing-coal excess and engine house
/// (data/process/fuel.toml, sources and derivations in docs/process/PROC1.md).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelData {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub leblanc: LeblancFuel,
    pub ammonia: AmmoniaFuel,
    pub engine: EngineData,
    pub proc2: Proc2Fuel,
}
/// PROC2 rules (docs/process/PROC2.md); PROC1 values above stay for PROC1 saves.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proc2Fuel {
    pub lime_kiln_decomposed_fraction: f64,
    pub bicarbonate_cake_water_kg_per_kg: f64,
    pub bicarbonate_kiln_efficiency: f64,
    pub steam_kg_per_metric_horsepower_hour: f64,
    pub auxiliary_metric_horsepower_hour_per_t_soda: f64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeblancFuel {
    pub salt_cake_furnace_efficiency: f64,
    pub black_ash_and_boil_down_efficiency: f64,
    pub mixing_carbon_kg_per_kg_sodium_sulfate: f64,
    pub black_ash_retained_carbon_mass_fraction: f64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniaFuel {
    pub lime_kiln_efficiency: f64,
    pub boiler_efficiency: f64,
    pub bicarbonate_kiln_efficiency: f64,
    pub compression_pressure_ratio: f64,
    pub kiln_gas_co2_mole_fraction: f64,
    pub calciner_gas_co2_mole_fraction: f64,
    pub blowing_engine_efficiency: f64,
    pub pump_efficiency: f64,
    pub tower_liquor_head_m: f64,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineData {
    pub steam_lb_per_indicated_horsepower_hour: f64,
}
/// Na2CO3, kg/mol (IUPAC 2021 standard atomic weights; checked against the
/// element data by tests/proc2.rs).
pub const SODA_MOLAR_MASS_KG: f64 = 0.105_988;
/// Avoirdupois pound, kg.
const POUND_KG: f64 = 0.453_592_37;
/// Imperial (mechanical) horse-power hour, J (550 ft lbf/s x 3600 s).
const HORSEPOWER_HOUR_J: f64 = 745.699_871_582_270_2 * 3600.0;
/// Metric horse-power (cheval-vapeur, 75 kgf m/s) hour, J.
pub const METRIC_HORSEPOWER_HOUR_J: f64 = 75.0 * 9.806_65 * 3600.0;
impl FuelData {
    pub fn builtin() -> Result<Self, ProcessError> {
        static BUILTIN: std::sync::OnceLock<FuelData> = std::sync::OnceLock::new();
        if let Some(d) = BUILTIN.get() {
            return Ok(d.clone());
        }
        let d: Self =
            toml::from_str(include_str!("../../../data/process/fuel.toml")).map_err(chemistry)?;
        require(
            d.schema_version == 2
                && d.classification == "historical_back_calculation"
                && !d.source.trim().is_empty(),
            "fuel data provenance",
        )?;
        d.validate()?;
        let _ = BUILTIN.set(d.clone());
        Ok(d)
    }
    pub fn validate(&self) -> Result<(), ProcessError> {
        let (l, a) = (&self.leblanc, &self.ammonia);
        let positive_fraction = |x: f64| fraction(x) && x > 0.0;
        require(
            [
                l.salt_cake_furnace_efficiency,
                l.black_ash_and_boil_down_efficiency,
                a.lime_kiln_efficiency,
                a.boiler_efficiency,
                a.bicarbonate_kiln_efficiency,
                a.kiln_gas_co2_mole_fraction,
                a.calciner_gas_co2_mole_fraction,
                a.blowing_engine_efficiency,
                a.pump_efficiency,
            ]
            .into_iter()
            .all(positive_fraction)
                && fraction(l.black_ash_retained_carbon_mass_fraction)
                && l.black_ash_retained_carbon_mass_fraction < 1.0
                && nonnegative(l.mixing_carbon_kg_per_kg_sodium_sulfate)
                && a.compression_pressure_ratio.is_finite()
                && a.compression_pressure_ratio >= 1.0
                && nonnegative(a.tower_liquor_head_m)
                && self
                    .engine
                    .steam_lb_per_indicated_horsepower_hour
                    .is_finite()
                && self.engine.steam_lb_per_indicated_horsepower_hour > 0.0
                && positive_fraction(self.proc2.lime_kiln_decomposed_fraction)
                && positive_fraction(self.proc2.bicarbonate_kiln_efficiency)
                && nonnegative(self.proc2.bicarbonate_cake_water_kg_per_kg)
                && nonnegative(self.proc2.auxiliary_metric_horsepower_hour_per_t_soda)
                && self.proc2.steam_kg_per_metric_horsepower_hour.is_finite()
                && self.proc2.steam_kg_per_metric_horsepower_hour > 0.0,
            "invalid fuel data",
        )
    }
    /// Boiler steam per joule of indicated work, kg/J.
    pub fn steam_kg_per_indicated_j(&self) -> f64 {
        self.engine.steam_lb_per_indicated_horsepower_hour * POUND_KG / HORSEPOWER_HOUR_J
    }
    /// PROC2: boiler steam of a back-pressure engine per joule of work, kg/J.
    pub fn proc2_steam_kg_per_indicated_j(&self) -> f64 {
        self.proc2.steam_kg_per_metric_horsepower_hour / METRIC_HORSEPOWER_HOUR_J
    }
    /// PROC2: auxiliary indicated work per mol of soda (= mol of calciner
    /// CO2, 2 NaHCO3 -> Na2CO3 + CO2 + H2O), J/mol.
    pub fn proc2_auxiliary_j_per_mol_soda(&self) -> f64 {
        self.proc2.auxiliary_metric_horsepower_hour_per_t_soda
            * METRIC_HORSEPOWER_HOUR_J
            * SODA_MOLAR_MASS_KG
            / 1000.0
    }
}
/// SALT1b-3: the sulfate route's salt, normalized to neutral anhydrous salts
/// and water (docs/process/SALT1b.md, SALT1b-3): kg of each impurity and of
/// water (free moisture and crystal water) per kg of NaCl (the dissolved
/// Na+/Cl- of the moisture counted as NaCl). The salt cake furnace dries the
/// salt (the water leaves with the HCl gas and condenses with it), the
/// chlorides of magnesium and calcium take sulfuric acid to their sulfates
/// and HCl (the works adds that acid), the salt's sodium sulfate joins the
/// salt cake (limestone and mixing coal follow the whole sulfate), and the
/// sulfates of calcium and magnesium and the potassium chloride stay inert
/// solids removed with the black-ash residue [simplification: no
/// CaSO4 + 2 C -> CaS, no KCl + H2SO4, no MgSO4 reduction]. The product
/// separation is unchanged: the soda ash stays Na2CO3.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaltFeedDesign {
    pub impurities_kg_per_kg_nacl: BTreeMap<String, f64>,
    pub water_kg_per_kg_nacl: f64,
}
/// The constituents a `SaltFeedDesign` may hold besides NaCl and water.
pub const SALT_FEED_IMPURITIES: [&str; 6] = ["KCl", "MgCl2", "CaCl2", "Na2SO4", "MgSO4", "CaSO4"];
impl SaltFeedDesign {
    pub fn validate(&self) -> Result<(), ProcessError> {
        require(
            self.water_kg_per_kg_nacl.is_finite()
                && (0.0..=10.0).contains(&self.water_kg_per_kg_nacl)
                && self.impurities_kg_per_kg_nacl.iter().all(|(f, v)| {
                    SALT_FEED_IMPURITIES.contains(&f.as_str())
                        && v.is_finite()
                        && (0.0..=10.0).contains(v)
                }),
            "invalid salt feed composition",
        )
    }
    /// mol of each impurity per mol of NaCl.
    fn mol_per_mol_nacl(&self, model: &ProcessModel, formula: &str) -> Result<f64, ProcessError> {
        Ok(self
            .impurities_kg_per_kg_nacl
            .get(formula)
            .copied()
            .unwrap_or(0.0)
            * model.molar_mass("NaCl")?
            / model.molar_mass(formula)?)
    }
}
impl Default for SodaSettings {
    fn default() -> Self {
        Self {
            brine_purification: None,
            salt_feed: None,
            flow_scale: 1.0,
            hcl_capture_fraction: 0.0,
            leach_recovery: 0.95,
            black_ash_approach: 0.98,
            ammonia_recovery: 0.98,
            ammonia_recovery_conditions: None,
            carbonation_temperature_k: 298.15,
            bicarbonate_calcination_temperature_k: 450.0,
            limestone_calcination_temperature_k: 1200.0,
            // PROC2 (0.0 = no single efficiency; fuel.toml applies).
            leblanc_furnace_efficiency: 0.0,
            solvay_furnace_efficiency: 0.0,
            fuel_model_revision: 3,
            equivalent_preheater_efficiency: None,
        }
    }
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SodaPrices {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub salt_price_per_kg: f64,
    pub limestone_price_per_kg: f64,
    pub sulfuric_acid_price_per_kg: f64,
    pub carbon_price_per_kg: f64,
    pub ammonia_price_per_kg: f64,
    pub water_price_per_kg: f64,
    pub co2_price_per_kg: f64,
    pub hcl_credit_per_kg: f64,
}
impl SodaPrices {
    pub fn builtin() -> Result<Self, ProcessError> {
        let p: Self =
            toml::from_str(include_str!("../../../data/process/soda.toml")).map_err(chemistry)?;
        require(
            p.schema_version == 1
                && p.classification == "game_simplification"
                && !p.source.is_empty(),
            "soda price provenance",
        )?;
        p.validate()?;
        Ok(p)
    }
    pub fn validate(&self) -> Result<(), ProcessError> {
        require(
            [
                self.salt_price_per_kg,
                self.limestone_price_per_kg,
                self.sulfuric_acid_price_per_kg,
                self.carbon_price_per_kg,
                self.ammonia_price_per_kg,
                self.water_price_per_kg,
                self.co2_price_per_kg,
                self.hcl_credit_per_kg,
            ]
            .into_iter()
            .all(nonnegative),
            "soda price must be nonnegative finite",
        )
    }
}

/// Complete boundary port, with dry/aqueous/gas phases retained for an M11
/// adapter. `mass_kg_per_t_product` includes water and entrained/residual solutes.
#[derive(Debug, Clone, PartialEq)]
pub struct LocationLoad {
    pub port: String,
    pub incoming: bool,
    /// False for atmosphere-derived O2 and vented gases/vapor. Retained in
    /// the full mass ledger, excluded from default transported cargo demands.
    pub transport_required: bool,
    pub mass_kg_per_t_product: f64,
    pub species_kg_per_t_product: BTreeMap<Species, f64>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SodaMetrics {
    /// Actual finite mother-liquor recovery; None for legacy scalar mode.
    pub ammonia_recovery_fraction: Option<f64>,
    /// Same feed basis as total recovery, before downstream absorber losses.
    pub ammonia_stripping_recovery_fraction: Option<f64>,
    pub product_kg_s: f64,
    /// Actual dry product composition, not an arbitrary quality penalty.
    pub product_mass_fraction: f64,
    pub purification: Option<PurificationMetrics>,
    pub raw_materials_kg_per_t: BTreeMap<String, f64>,
    /// Dry chemical equivalents, not total mass of dilute effluent.
    pub byproducts_kg_per_t: BTreeMap<String, f64>,
    /// R3: CO2 the still's pre-heater drives off and returns to the tower,
    /// kg per t product (None without a pre-heater).
    pub preheater_co2_kg_per_t: Option<f64>,
    pub fuel_energy_gj_per_t: f64,
    pub external_heating_gj_per_t: f64,
    pub cooling_and_rejected_heat_gj_per_t: f64,
    pub provisional_cost_per_t: f64,
    pub location_loads: Vec<LocationLoad>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PurificationMetrics {
    pub lime_kg_per_t: f64,
    pub soda_recycled_kg_per_t: f64,
    pub wet_sludge_kg_per_t: f64,
    pub dry_sludge_kg_per_t: f64,
    pub carried_solid_kg_per_t: f64,
    /// Dissolved sodium lost with mud, expressed as NaCl-equivalent mass.
    pub nacl_equivalent_lost_kg_per_t: f64,
    pub ammonia_equivalent_lost_kg_per_t: f64,
}

impl SodaSettings {
    fn validate(&self) -> Result<(), ProcessError> {
        if let Some(conditions) = self.ammonia_recovery_conditions {
            conditions.validate().map_err(chemistry)?;
            // R3: a pre-heater is a PROC3 still (carbonate-first lime, the
            // PROC2 limestone meter and engine house).
            require(
                conditions.preheater_stages == 0 || self.fuel_model_revision == 3,
                "an ammonia still with a pre-heater needs the PROC3 works (revision 3)",
            )?;
        }
        require(
            self.equivalent_preheater_efficiency.is_none_or(|e| {
                e.is_finite() && (0.0..=1.0).contains(&e) && self.preheater().is_some()
            }),
            "an equivalent pre-heater efficiency is 0..1 and needs a pre-heater",
        )?;
        require(
            self.flow_scale.is_finite() && self.flow_scale > 0.0,
            "soda flow scale must be positive finite",
        )?;
        require(
            [
                self.hcl_capture_fraction,
                self.leach_recovery,
                self.black_ash_approach,
                if self.ammonia_recovery_conditions.is_some() {
                    0.0
                } else {
                    self.ammonia_recovery
                },
                self.leblanc_furnace_efficiency,
                self.solvay_furnace_efficiency,
            ]
            .into_iter()
            .all(fraction)
                && self.leach_recovery > 0.0
                && self.black_ash_approach > 0.0
                // Both 0 (PROC1/PROC2) or both positive (pre-PROC1, revision 0).
                && ((self.leblanc_furnace_efficiency == 0.0
                    && self.solvay_furnace_efficiency == 0.0)
                    || (self.leblanc_furnace_efficiency > 0.0
                        && self.solvay_furnace_efficiency > 0.0
                        && self.fuel_model_revision == 0))
                && matches!(self.fuel_model_revision, 0 | 2 | 3),
            "invalid soda conversion/recovery/efficiency",
        )?;
        require(
            (288.15..=308.15).contains(&self.carbonation_temperature_k)
                && (298.15..=500.0).contains(&self.bicarbonate_calcination_temperature_k)
                && (298.15..=1200.0).contains(&self.limestone_calcination_temperature_k),
            "soda temperature outside explicitly supported data",
        )
    }
    /// The fuel model of this train (PROC1, or the pre-PROC1 compatibility
    /// mode of old saves). Read API for developers and tests.
    pub fn fuel_model(&self) -> FuelModel {
        if self.fuel_model_revision >= 2 {
            FuelModel::Proc2
        } else if self.leblanc_furnace_efficiency == 0.0 && self.solvay_furnace_efficiency == 0.0 {
            FuelModel::Proc1
        } else {
            FuelModel::PreProc1 {
                leblanc: self.leblanc_furnace_efficiency,
                solvay: self.solvay_furnace_efficiency,
            }
        }
    }
    /// R3: the still's conditions when it has a pre-heater.
    pub fn preheater(&self) -> Option<RecoveryConditions> {
        self.ammonia_recovery_conditions
            .filter(|c| c.preheater_stages > 0)
    }
    /// The still's lime chemistry: PROC3 carbonate-first liming for
    /// revision 3, the legacy rule for older saves (docs/core/PROC3.md).
    pub fn lime_chemistry(&self) -> LimeChemistry {
        if self.fuel_model_revision >= 3 {
            LimeChemistry::CarbonateFirst
        } else {
            LimeChemistry::Legacy
        }
    }
    pub fn flowsheet(
        &self,
        model: &ProcessModel,
        route: SodaRoute,
    ) -> Result<Flowsheet, ProcessError> {
        self.flowsheet_with(model, route, &FuelData::builtin()?)
    }
    /// The same flowsheet with explicit PROC1 fuel data (tests, comparisons).
    pub fn flowsheet_with(
        &self,
        model: &ProcessModel,
        route: SodaRoute,
        fuel: &FuelData,
    ) -> Result<Flowsheet, ProcessError> {
        self.validate()?;
        if let Some(p) = &self.brine_purification {
            p.validate()?;
        }
        if let Some(f) = &self.salt_feed {
            f.validate()?;
        }
        fuel.validate()?;
        require(
            model.thermochemistry.is_some(),
            "soda preset requires ProcessModel::soda()",
        )?;
        let prices = SodaPrices::builtin()?;
        let mut b = Builder {
            model,
            nodes: Vec::new(),
            scale: self.flow_scale,
        };
        let ref_t = Temperature(298.15);
        let reaction =
            |a: &[(&str, Phase, u32)], z: &[(&str, Phase, u32)]| make_reaction(model, a, z);
        let (s, aq, g, l) = (Phase::Solid, Phase::Aqueous, Phase::Gas, Phase::Liquid);
        let fired = |operation: C, efficiency| C::Fired {
            operation: Box::new(operation),
            efficiency,
            carbon_price_per_kg: prices.carbon_price_per_kg,
            charge_carbon_retained_mass_fraction: None,
        };
        let (lf, af) = (&fuel.leblanc, &fuel.ammonia);
        // Pre-PROC1 compatibility mode (old saves): exactly the M12b train.
        let compat = match self.fuel_model() {
            FuelModel::Proc1 | FuelModel::Proc2 => None,
            FuelModel::PreProc1 { leblanc, solvay } => Some((leblanc, solvay)),
        };
        let proc2 = (self.fuel_model() == FuelModel::Proc2).then_some(&fuel.proc2);
        let eta = |proc1: f64, legacy: fn((f64, f64)) -> f64| compat.map_or(proc1, legacy);
        let salt_cake_eta = eta(lf.salt_cake_furnace_efficiency, |c| c.0);
        let black_ash_eta = eta(lf.black_ash_and_boil_down_efficiency, |c| c.0);
        let bicarbonate_eta = proc2.map_or_else(
            || eta(af.bicarbonate_kiln_efficiency, |c| c.1),
            |p| p.bicarbonate_kiln_efficiency,
        );
        let lime_eta = eta(af.lime_kiln_efficiency, |c| c.1);
        // PROC1: boiler + steam engines whose exhaust heats the ammonia still,
        // driving the CO2 blowing engines and the liquor pump. The pumped
        // liquor is the still's feed (mother liquor and lime milk, the same
        // circulating liquor that came down the towers); the head is the
        // carbonating tower's (E: the still's height is not stated).
        let engine_house = |operation: C| C::EngineHouse {
            operation: Box::new(operation),
            boiler_efficiency: af.boiler_efficiency,
            carbon_price_per_kg: prices.carbon_price_per_kg,
            engine: SteamEngine {
                steam_kg_per_indicated_j: if proc2.is_some() {
                    fuel.proc2_steam_kg_per_indicated_j()
                } else {
                    fuel.steam_kg_per_indicated_j()
                },
            },
            drives: vec![
                Drive::Compress {
                    pressure_ratio: af.compression_pressure_ratio,
                    co2_mole_fraction: af.kiln_gas_co2_mole_fraction,
                    machine_efficiency: af.blowing_engine_efficiency,
                },
                Drive::Compress {
                    pressure_ratio: af.compression_pressure_ratio,
                    co2_mole_fraction: af.calciner_gas_co2_mole_fraction,
                    machine_efficiency: af.blowing_engine_efficiency,
                },
            ],
            feed_lift: Some(Drive::Lift {
                head_m: af.tower_liquor_head_m,
                machine_efficiency: af.pump_efficiency,
            }),
            // PROC2: the other machines, per mol of soda = calciner CO2.
            auxiliary: proc2.map(|_| Auxiliary {
                drive_index: 1,
                indicated_j_per_mol_co2: fuel.proc2_auxiliary_j_per_mol_soda(),
            }),
        };
        // Pass-through streams of the engine house, in drive order.
        let driven_in = if proc2.is_some() {
            ["lime-co2-cooled", "calciner-co2-metered"]
        } else {
            ["lime-co2-cooled", "calciner-co2"]
        };
        let driven_out = ["lime-co2-compressed", "calciner-co2-compressed"];
        match route {
            SodaRoute::Leblanc => {
                // SALT1b-3: the impure salt (None: pure NaCl, as before).
                let impure = self.salt_feed.as_ref();
                const NACL: f64 = 2.1;
                let per_nacl = |f: &str| -> Result<f64, ProcessError> {
                    impure.map_or(Ok(0.0), |d| d.mol_per_mol_nacl(model, f))
                };
                // Extra acid for the chlorides of Mg and Ca, so the NaCl reacts
                // as before; the salt's sulfate joins the salt cake.
                let chloride_acid = NACL * (per_nacl("MgCl2")? + per_nacl("CaCl2")?);
                let salt_sulfate = NACL * per_nacl("Na2SO4")?;
                match impure {
                    None => b.feed("salt", &[("NaCl", s, NACL)])?,
                    Some(d) => {
                        let mut terms = vec![("NaCl", s, NACL)];
                        for f in SALT_FEED_IMPURITIES {
                            let n = NACL * d.mol_per_mol_nacl(model, f)?;
                            if n > 0.0 {
                                terms.push((f, s, n));
                            }
                        }
                        let water = NACL * model.molar_mass("NaCl")? * d.water_kg_per_kg_nacl
                            / model.molar_mass("H2O")?;
                        if water > 0.0 {
                            terms.push(("H2O", l, water));
                        }
                        b.feed("salt", &terms)?;
                    }
                }
                b.feed("sulfuric-acid", &[("H2SO4", l, 1.0 + chloride_acid)])?;
                b.op(
                    "salt-cake-charge",
                    C::MixAt { temperature: ref_t },
                    &["salt", "sulfuric-acid"],
                    &["salt-cake-feed"],
                );
                let stage1 = reaction(
                    &[("NaCl", s, 1), ("H2SO4", l, 1)],
                    &[("NaHSO4", s, 1), ("HCl", g, 1)],
                )?;
                let stage2 = reaction(
                    &[("NaCl", s, 1), ("NaHSO4", s, 1)],
                    &[("Na2SO4", s, 1), ("HCl", g, 1)],
                )?;
                let mut furnace = Vec::new();
                if impure.is_some() {
                    // Applied in order (each to its full extent): the
                    // chlorides of Mg and Ca first, the salt's water dried off,
                    // then the two stages of the salt cake.
                    for (chloride, sulfate) in [("MgCl2", "MgSO4"), ("CaCl2", "CaSO4")] {
                        if per_nacl(chloride)? > 0.0 {
                            furnace.push(reaction(
                                &[(chloride, s, 1), ("H2SO4", l, 1)],
                                &[(sulfate, s, 1), ("HCl", g, 2)],
                            )?);
                        }
                    }
                    if impure.is_some_and(|d| d.water_kg_per_kg_nacl > 0.0) {
                        furnace.push(reaction(&[("H2O", l, 1)], &[("H2O", g, 1)])?);
                    }
                }
                furnace.push(stage1);
                furnace.push(stage2);
                b.op(
                    "salt-cake-furnace",
                    fired(
                        C::React {
                            reactions: furnace,
                            conversion: 1.0,
                            temperature: Temperature(800.0),
                        },
                        salt_cake_eta,
                    ),
                    &["salt-cake-feed"],
                    &["salt-cake-hot"],
                );
                if impure.is_some() {
                    // The salt's water leaves with the HCl gas.
                    b.op(
                        "hcl-offtake",
                        C::Select {
                            fractions: [
                                (model.species("HCl", g)?, 1.0),
                                (model.species("H2O", g)?, 1.0),
                            ]
                            .into_iter()
                            .collect(),
                            otherwise: 0.0,
                        },
                        &["salt-cake-hot"],
                        &["hot-hcl", "hot-salt-cake"],
                    );
                } else {
                    b.select(
                        "hcl-offtake",
                        "HCl",
                        g,
                        1.0,
                        &["salt-cake-hot"],
                        &["hot-hcl", "hot-salt-cake"],
                    )?;
                }
                b.op(
                    "hcl-cooler",
                    C::MixAt { temperature: ref_t },
                    &["hot-hcl"],
                    &["hcl-gas"],
                );
                if impure.is_some() {
                    // The water vapour goes with the HCl gas: the captured
                    // share condenses in the towers (it dilutes the acid),
                    // the rest leaves with the uncaptured HCl as vapour
                    // [simplification: no condensation in the cooler].
                    b.op(
                        "hcl-capture",
                        C::Select {
                            fractions: [
                                (model.species("HCl", g)?, self.hcl_capture_fraction),
                                (model.species("H2O", g)?, self.hcl_capture_fraction),
                            ]
                            .into_iter()
                            .collect(),
                            otherwise: 0.0,
                        },
                        &["hcl-gas"],
                        &["captured-hcl", "hcl-emission"],
                    );
                } else {
                    b.select(
                        "hcl-capture",
                        "HCl",
                        g,
                        self.hcl_capture_fraction,
                        &["hcl-gas"],
                        &["captured-hcl", "hcl-emission"],
                    )?;
                }
                b.feed(
                    "hcl-water",
                    &[(
                        "H2O",
                        l,
                        self.hcl_capture_fraction * 0.2 / model.molar_mass("H2O")?,
                    )],
                )?;
                b.op(
                    "hcl-wet-contact",
                    C::MixAt { temperature: ref_t },
                    &["captured-hcl", "hcl-water"],
                    &["hcl-contact"],
                );
                let mut absorber = vec![reaction(
                    &[("HCl", g, 1)],
                    &[("H+", aq, 1), ("Cl-", aq, 1)],
                )?];
                if impure.is_some_and(|d| d.water_kg_per_kg_nacl > 0.0) {
                    absorber.push(reaction(&[("H2O", g, 1)], &[("H2O", l, 1)])?);
                }
                b.op(
                    "hcl-absorber",
                    C::React {
                        reactions: absorber,
                        conversion: 1.0,
                        temperature: ref_t,
                    },
                    &["hcl-contact"],
                    &["hydrochloric-acid"],
                );
                // Limestone and mixing coal per mol of the salt cake's sulfate:
                // 1 from the acid's NaCl, plus the salt's own sodium sulfate.
                let sulfate = 1.0 + salt_sulfate;
                b.feed("limestone", &[("CaCO3", s, 1.1 * sulfate)])?;
                // Mixing coal per sulphate (1 mol Na2SO4 per mol acid fed):
                // the stoichiometric 2 C plus the empirical excess (PROC1).
                let mixing_carbon = match compat {
                    Some(_) => 2.2,
                    None => {
                        lf.mixing_carbon_kg_per_kg_sodium_sulfate * model.molar_mass("Na2SO4")?
                            / model.molar_mass("C")?
                    }
                };
                b.feed("reducing-carbon", &[("C", s, mixing_carbon * sulfate)])?;
                b.op(
                    "black-ash-charge",
                    C::MixAt { temperature: ref_t },
                    &["hot-salt-cake", "limestone", "reducing-carbon"],
                    &["black-ash-feed"],
                );
                b.op(
                    "black-ash-furnace",
                    C::Fired {
                        operation: Box::new(C::GasSolid {
                            reaction: reaction(
                                &[("Na2SO4", s, 1), ("CaCO3", s, 1), ("C", s, 2)],
                                &[("Na2CO3", s, 1), ("CaS", s, 1), ("CO2", g, 2)],
                            )?,
                            temperature: Temperature(1000.0),
                            approach: self.black_ash_approach,
                        }),
                        efficiency: black_ash_eta,
                        carbon_price_per_kg: prices.carbon_price_per_kg,
                        charge_carbon_retained_mass_fraction: compat
                            .is_none()
                            .then_some(lf.black_ash_retained_carbon_mass_fraction),
                    },
                    &["black-ash-feed"],
                    &["black-ash-hot"],
                );
                b.select(
                    "black-ash-offgas",
                    "CO2",
                    g,
                    1.0,
                    &["black-ash-hot"],
                    &["process-co2-hot", "ash-hot"],
                )?;
                b.op(
                    "co2-cooler",
                    C::MixAt { temperature: ref_t },
                    &["process-co2-hot"],
                    &["process-co2-emission"],
                );
                b.feed("leach-water", &[("H2O", l, 18.0)])?;
                b.op(
                    "leach-contact",
                    C::MixAt { temperature: ref_t },
                    &["ash-hot", "leach-water"],
                    &["leach-feed"],
                );
                b.op(
                    "leacher",
                    C::React {
                        reactions: vec![reaction(
                            &[("Na2CO3", s, 1)],
                            &[("Na+", aq, 2), ("CO3^2-", aq, 1)],
                        )?],
                        conversion: self.leach_recovery,
                        temperature: ref_t,
                    },
                    &["leach-feed"],
                    &["leached"],
                );
                // SALT1b-3: the salt's inert solids (and any chloride of Mg or
                // Ca left by the acid) leave with the black-ash residue.
                let impurity_solids: &[&str] = if impure.is_some() {
                    &["CaSO4", "MgSO4", "KCl", "MgCl2", "CaCl2"]
                } else {
                    &[]
                };
                let solids = ["CaS", "CaCO3", "C", "Na2SO4", "NaCl", "Na2CO3"]
                    .into_iter()
                    .chain(impurity_solids.iter().copied())
                    .map(|f| model.species(f, s).map(|sp| (sp, 1.0)))
                    .collect::<Result<BTreeMap<_, _>, _>>()?;
                b.op(
                    "residue-separator",
                    C::Select {
                        fractions: solids,
                        otherwise: 0.0,
                    },
                    &["leached"],
                    &["cas-residue", "soda-liquor"],
                );
                b.op(
                    "leach-liquor-equilibrium",
                    C::AqueousEquilibrium {
                        temperature: ref_t,
                        enabled_solids: vec!["natron".into(), "nahcolite".into()],
                    },
                    &["soda-liquor"],
                    &["equilibrated-soda-liquor"],
                );
                b.op(
                    "evaporative-crystallization",
                    C::React {
                        reactions: vec![
                            reaction(
                                &[("Na2CO3·10H2O", s, 1)],
                                &[("Na2CO3", s, 1), ("H2O", l, 10)],
                            )?,
                            reaction(&[("Na+", aq, 2), ("CO3^2-", aq, 1)], &[("Na2CO3", s, 1)])?,
                            reaction(
                                &[("Na+", aq, 2), ("HCO3-", aq, 2)],
                                &[("Na2CO3", s, 1), ("CO2", g, 1), ("H2O", l, 1)],
                            )?,
                        ],
                        conversion: 1.0,
                        temperature: ref_t,
                    },
                    &["equilibrated-soda-liquor"],
                    &["crystal-slurry"],
                );
                b.op(
                    "evaporator",
                    fired(
                        C::EvaporateWater {
                            removal_fraction: 1.0,
                            vapor_temperature: Temperature(373.15),
                        },
                        // Boiled down by the black-ash furnace's waste heat.
                        black_ash_eta,
                    ),
                    &["crystal-slurry"],
                    &["dried-soda", "evaporated-water"],
                );
                b.select(
                    "crystallizer-offgas",
                    "CO2",
                    g,
                    1.0,
                    &["dried-soda"],
                    &["crystallizer-co2-emission", "dried-solids"],
                )?;
                b.select(
                    "soda-product-separator",
                    "Na2CO3",
                    s,
                    1.0,
                    &["dried-solids"],
                    &["product", "crystallizer-residue"],
                )?;
            }
            SodaRoute::Solvay => {
                let purification = self.brine_purification.as_ref();
                let purification_charge = purification
                    .map(|p| p.charge(model, 6.0 * self.flow_scale))
                    .transpose()?;
                // Existing 5/6 gas allowance applied to all feed sodium,
                // including regenerated NaCl from the recycled soda charge.
                let raw_sodium = if let Some(p) = purification {
                    p.raw_salt(model, 6.0 * self.flow_scale)?
                        .rates
                        .element_amounts()
                        .map_err(chemistry)?
                        .get("Na")
                        .map_or(0.0, |n| n.0)
                } else {
                    6.0 * self.flow_scale
                };
                let total_sodium =
                    raw_sodium + 2.0 * purification_charge.map_or(0.0, |c| c.soda_mol);
                let ammonia_target = if purification.is_some() {
                    (5.0 / 6.0) * total_sodium
                } else {
                    5.0 * self.flow_scale
                };
                let co2_target = ammonia_target;
                // Same six mol feed sodium per kg fresh brine water as the
                // original demonstration; regenerated sodium also needs water.
                let brine_water_kg = if purification.is_some() {
                    total_sodium / 6.0
                } else {
                    self.flow_scale
                };
                // SALT1b-3: solid salt dissolved in fresh water, or the lake's
                // brine; the same streams and purification either way.
                let dissolved = purification.is_some_and(|p| p.dissolved_salt);
                if let Some(p) = purification {
                    b.stream_feed("salt", p.raw_salt(model, 6.0 * self.flow_scale)?);
                    b.nodes.last_mut().expect("raw feed").id = if dissolved {
                        "salt-dissolver"
                    } else {
                        "raw-brine-intake"
                    }
                    .into();
                } else {
                    b.feed("salt", &[("Na+", aq, 6.0), ("Cl-", aq, 6.0)])?;
                }
                b.feed(
                    "brine-water",
                    &[(
                        "H2O",
                        l,
                        brine_water_kg / self.flow_scale / model.molar_mass("H2O")?,
                    )],
                )?;
                if dissolved {
                    b.nodes.last_mut().expect("water feed").id = "dissolving-water-intake".into();
                }
                if let (Some(p), Some(charge)) = (purification, purification_charge) {
                    // The feed is fixed before the tear loop; wash is finite.
                    let mut wash = model.empty_stream();
                    wash.set_flow(
                        model.species("H2O", l)?,
                        MolarFlow(charge.wash_water_kg / model.molar_mass("H2O")?),
                    )?;
                    b.stream_feed("purification-wash-water", wash);
                    b.op(
                        "purified-brine",
                        C::BrinePurification {
                            conditions: Box::new(p.conditions),
                            input_charge_tolerance_c: p.charge_uncertainty_c_per_mol_nacl
                                * 6.0
                                * self.flow_scale,
                        },
                        &[
                            "salt",
                            "brine-water",
                            "purification-lime",
                            "purification-soda",
                            "purification-wash-water",
                        ],
                        &["brine", "purification-sludge"],
                    );
                } else {
                    b.op(
                        "purified-brine",
                        C::MixAt { temperature: ref_t },
                        &["salt", "brine-water"],
                        &["brine"],
                    );
                }
                b.op(
                    "ammonia-makeup",
                    C::Makeup {
                        species: model.species("NH3", g)?,
                        target_mol_s: ammonia_target,
                    },
                    &["ammonia-recycle"],
                    &["ammonia-supply", "ammonia-surplus"],
                );
                b.op(
                    "ammoniation-contact",
                    C::MixAt { temperature: ref_t },
                    &["brine", "ammonia-supply"],
                    &["ammoniation-feed"],
                );
                b.op(
                    "ammonia-absorber",
                    C::React {
                        reactions: vec![reaction(&[("NH3", g, 1)], &[("NH3", aq, 1)])?],
                        conversion: 1.0,
                        temperature: ref_t,
                    },
                    &["ammoniation-feed"],
                    &["ammoniated-brine"],
                );
                b.op(
                    "co2-makeup",
                    C::Makeup {
                        species: model.species("CO2", g)?,
                        target_mol_s: co2_target,
                    },
                    &["co2-recycle"],
                    &["co2-supply", "process-co2-emission"],
                );
                b.op(
                    "carbonation-contact",
                    C::MixAt { temperature: ref_t },
                    &["ammoniated-brine", "co2-supply"],
                    &["carbonation-feed"],
                );
                b.op(
                    "co2-absorber",
                    C::React {
                        reactions: vec![reaction(&[("CO2", g, 1)], &[("CO2", aq, 1)])?],
                        conversion: 1.0,
                        temperature: ref_t,
                    },
                    &["carbonation-feed"],
                    &["carbonated-input"],
                );
                b.op(
                    "carbonation-tower",
                    C::AqueousEquilibrium {
                        temperature: Temperature(self.carbonation_temperature_k),
                        enabled_solids: if purification.is_some() {
                            [
                                "nahcolite",
                                "halite",
                                "sylvite",
                                "brucite",
                                "portlandite",
                                "calcite",
                                "gypsum",
                                "anhydrite",
                            ]
                            .map(str::to_owned)
                            .to_vec()
                        } else {
                            vec!["nahcolite".into(), "halite".into()]
                        },
                    },
                    &["carbonated-input"],
                    &["carbonation-slurry"],
                );
                let calcination = reaction(
                    &[("NaHCO3", s, 2)],
                    &[("Na2CO3", s, 1), ("CO2", g, 1), ("H2O", g, 1)],
                )?;
                let calciner = if let Some(p) = proc2 {
                    // PROC2: the washed cake keeps its adhering water (Schreib
                    // 1906 pp.268-269); the calciner dries it, then decomposes
                    // the bicarbonate (complete at this temperature).
                    b.op(
                        "bicarbonate-filter",
                        C::FilterCake {
                            solid: model.species("NaHCO3", s)?,
                            water_kg_per_kg_solid: p.bicarbonate_cake_water_kg_per_kg,
                            mixed_solids: purification.is_some(),
                        },
                        &["carbonation-slurry"],
                        &["bicarbonate-cake", "mother-liquor"],
                    );
                    C::React {
                        reactions: vec![calcination, reaction(&[("H2O", l, 1)], &[("H2O", g, 1)])?],
                        conversion: 1.0,
                        temperature: Temperature(self.bicarbonate_calcination_temperature_k),
                    }
                } else {
                    b.select(
                        "bicarbonate-filter",
                        "NaHCO3",
                        s,
                        1.0,
                        &["carbonation-slurry"],
                        &["bicarbonate-cake", "mother-liquor"],
                    )?;
                    C::GasSolid {
                        reaction: calcination,
                        temperature: Temperature(self.bicarbonate_calcination_temperature_k),
                        approach: 1.0,
                    }
                };
                b.op(
                    "bicarbonate-kiln",
                    fired(calciner, bicarbonate_eta),
                    &["bicarbonate-cake"],
                    &["calcined-hot"],
                );
                if purification.is_some() {
                    b.op(
                        "product-separator",
                        C::PhaseSplit { phase: s },
                        &["calcined-hot"],
                        &["product-hot", "calciner-offgas"],
                    );
                } else {
                    b.select(
                        "product-separator",
                        "Na2CO3",
                        s,
                        1.0,
                        &["calcined-hot"],
                        &["product-hot", "calciner-offgas"],
                    )?;
                }
                b.op(
                    "product-cooler",
                    C::MixAt { temperature: ref_t },
                    &["product-hot"],
                    &[if purification.is_some() {
                        "gross-product"
                    } else {
                        "product"
                    }],
                );
                if let Some(charge) = purification_charge {
                    b.op(
                        "purification-soda-take",
                        C::ReagentSplit {
                            species: model.species("Na2CO3", s)?,
                            target_mol_s: charge.soda_mol,
                            homogeneous: true,
                        },
                        &["gross-product"],
                        &["product", "purification-soda"],
                    );
                }
                b.select(
                    "calciner-co2",
                    "CO2",
                    g,
                    1.0,
                    &["calciner-offgas"],
                    &["calciner-co2-hot", "calciner-water-hot"],
                )?;
                b.op(
                    "calciner-co2-cooler",
                    C::MixAt { temperature: ref_t },
                    &["calciner-co2-hot"],
                    &["calciner-co2"],
                );
                b.op(
                    "calciner-water-cooler",
                    C::React {
                        reactions: vec![reaction(&[("H2O", g, 1)], &[("H2O", l, 1)])?],
                        conversion: 1.0,
                        temperature: ref_t,
                    },
                    &["calciner-water-hot"],
                    &["calciner-water"],
                );
                let lime_charge = self
                    .ammonia_recovery_conditions
                    .map_or(1.0, |c| c.lime_stoichiometric_ratio);
                // Streams the PROC2 limestone meter passes through.
                let (mother_liquor, calciner_co2) = if let Some(p) = proc2 {
                    b.op(
                        "limestone-intake",
                        C::LimestoneCharge {
                            lime_ratio: lime_charge,
                            additional_lime_mol_s: purification_charge.map_or(0.0, |c| c.lime_mol),
                            decomposed_fraction: p.lime_kiln_decomposed_fraction,
                            co2_target_mol_s: co2_target,
                            preheater: self.preheater().map(Box::new),
                            preheater_efficiency: self.equivalent_preheater_efficiency,
                            lime_chemistry: self.lime_chemistry(),
                        },
                        &["mother-liquor", "calciner-co2"],
                        &["mother-liquor-metered", "calciner-co2-metered", "limestone"],
                    );
                    ("mother-liquor-metered", "calciner-co2-metered")
                } else {
                    // M12b's fixed charge (PROC1 and older saves).
                    b.feed("limestone", &[("CaCO3", s, 3.2 * lime_charge)])?;
                    ("mother-liquor", "calciner-co2")
                };
                b.op(
                    "lime-kiln",
                    fired(
                        C::GasSolid {
                            reaction: reaction(
                                &[("CaCO3", s, 1)],
                                &[("CaO", s, 1), ("CO2", g, 1)],
                            )?,
                            temperature: Temperature(self.limestone_calcination_temperature_k),
                            // PROC2: an unburnt core stays in the lime.
                            approach: proc2.map_or(1.0, |p| p.lime_kiln_decomposed_fraction),
                        },
                        lime_eta,
                    ),
                    &["limestone"],
                    &["lime-hot"],
                );
                b.select(
                    "lime-co2",
                    "CO2",
                    g,
                    1.0,
                    &["lime-hot"],
                    &["lime-co2-hot", "quicklime-hot"],
                )?;
                b.op(
                    "lime-co2-cooler",
                    C::MixAt { temperature: ref_t },
                    &["lime-co2-hot"],
                    &["lime-co2-cooled"],
                );
                let mut recycled = if compat.is_some() {
                    vec![calciner_co2, "lime-co2-cooled"]
                } else {
                    vec!["calciner-co2-compressed", "lime-co2-compressed"]
                };
                if self.preheater().is_some() {
                    // R3: the pre-heater's CO2 joins at the absorber's
                    // pressure (no compression).
                    recycled.push("still-co2");
                }
                b.op(
                    "co2-recycle-mixer",
                    C::MixAt { temperature: ref_t },
                    &recycled,
                    &["co2-recycle"],
                );
                let quicklime = if let Some(c) = self.ammonia_recovery_conditions {
                    b.op(
                        "slaking-water-intake",
                        C::LimeMilkWater {
                            solids_mass_fraction: c.lime_stage.solids_mass_fraction,
                        },
                        &["quicklime-hot"],
                        &["quicklime-metered", "slaking-water"],
                    );
                    "quicklime-metered"
                } else {
                    // The explicitly prescribed scalar-recovery compatibility
                    // flowsheet has no physical recovery conditions. Keep that
                    // existing analysis mode; all finite apparatus use w above.
                    b.feed(
                        "slaking-water",
                        &[(
                            "H2O",
                            l,
                            5.0 + purification_charge
                                .map_or(0.0, |c| c.lime_mol / self.flow_scale * 14.0),
                        )],
                    )?;
                    "quicklime-hot"
                };
                b.op(
                    "slaking-contact",
                    C::MixAt { temperature: ref_t },
                    &[quicklime, "slaking-water"],
                    &["slaking-feed"],
                );
                b.op(
                    "slaker",
                    C::React {
                        reactions: vec![reaction(
                            &[("CaO", s, 1), ("H2O", l, 1)],
                            &[("Ca(OH)2", s, 1)],
                        )?],
                        conversion: 1.0,
                        temperature: ref_t,
                    },
                    &["slaking-feed"],
                    &["slaked-lime"],
                );
                let still_lime = if let Some(charge) = purification_charge {
                    b.op(
                        "purification-lime-take",
                        C::ReagentSplit {
                            species: model.species("Ca(OH)2", s)?,
                            target_mol_s: charge.lime_mol,
                            homogeneous: false,
                        },
                        &["slaked-lime"],
                        &["still-lime", "purification-lime"],
                    );
                    "still-lime"
                } else {
                    "slaked-lime"
                };
                // R3: with a pre-heater the lime milk joins the liquor in the
                // still, after the pre-heater (the same contact node, liquor
                // only: the node count stays).
                let preheated = self.preheater().is_some();
                let contact = if preheated {
                    vec![mother_liquor]
                } else {
                    vec![still_lime, mother_liquor]
                };
                b.op(
                    "ammonia-recovery-contact",
                    C::MixAt { temperature: ref_t },
                    &contact,
                    &["recovery-feed"],
                );
                if let Some(conditions) = self.ammonia_recovery_conditions {
                    let outputs: &[&str] = if preheated {
                        &[
                            "ammonia-recycle",
                            "cacl2-effluent",
                            "ammonia-vent",
                            "still-co2",
                        ]
                    } else {
                        &["ammonia-recycle", "cacl2-effluent", "ammonia-vent"]
                    };
                    let feeds: &[&str] = if preheated {
                        &["recovery-feed", still_lime]
                    } else {
                        &["recovery-feed"]
                    };
                    let operation = C::AmmoniaRecovery {
                        conditions: Box::new(conditions),
                        lime_chemistry: self.lime_chemistry(),
                        preheater_efficiency: self.equivalent_preheater_efficiency,
                    };
                    if let Some((_, solvay)) = compat {
                        b.op("ammonia-stripper", fired(operation, solvay), feeds, outputs);
                    } else {
                        b.op(
                            "ammonia-stripper",
                            engine_house(operation),
                            &[feeds, &driven_in].concat(),
                            &[outputs, &driven_out].concat(),
                        );
                    }
                } else {
                    let mut reactions = Vec::new();
                    if self.lime_chemistry() == LimeChemistry::CarbonateFirst {
                        // PROC3: the lime first precipitates the liquor's
                        // carbonate as calcite (docs/core/PROC3.md).
                        reactions.extend([
                            reaction(
                                &[("CO2", aq, 1), ("Ca(OH)2", s, 1)],
                                &[("CaCO3", s, 1), ("H2O", l, 1)],
                            )?,
                            reaction(
                                &[("NH4+", aq, 1), ("HCO3-", aq, 1), ("Ca(OH)2", s, 1)],
                                &[("CaCO3", s, 1), ("NH3", aq, 1), ("H2O", l, 2)],
                            )?,
                            reaction(
                                &[("NH4+", aq, 2), ("CO3^2-", aq, 1), ("Ca(OH)2", s, 1)],
                                &[("CaCO3", s, 1), ("NH3", aq, 2), ("H2O", l, 2)],
                            )?,
                        ]);
                    }
                    reactions.push(reaction(
                        &[("NH4+", aq, 2), ("Ca(OH)2", s, 1)],
                        &[("NH3", aq, 2), ("Ca^2+", aq, 1), ("H2O", l, 2)],
                    )?);
                    b.op(
                        "ammonium-basification",
                        C::React {
                            reactions,
                            conversion: 1.0,
                            temperature: ref_t,
                        },
                        &["recovery-feed"],
                        &["basified-liquor"],
                    );
                    let operation = C::React {
                        reactions: vec![reaction(&[("NH3", aq, 1)], &[("NH3", g, 1)])?],
                        conversion: self.ammonia_recovery,
                        temperature: ref_t,
                    };
                    if let Some((_, solvay)) = compat {
                        b.op(
                            "ammonia-stripper",
                            fired(operation, solvay),
                            &["basified-liquor"],
                            &["stripped"],
                        );
                    } else {
                        b.op(
                            "ammonia-stripper",
                            engine_house(operation),
                            &[&["basified-liquor"][..], &driven_in].concat(),
                            &[&["stripped"][..], &driven_out].concat(),
                        );
                    }
                    b.select(
                        "ammonia-recycle-separator",
                        "NH3",
                        g,
                        1.0,
                        &["stripped"],
                        &["ammonia-recycle", "cacl2-effluent"],
                    )?;
                }
            }
        }
        Ok(Flowsheet { nodes: b.nodes })
    }
    pub fn solve(
        &self,
        model: &ProcessModel,
        route: SodaRoute,
    ) -> Result<(Flowsheet, SteadyState, SodaMetrics), ProcessError> {
        self.solve_with(model, route, &FuelData::builtin()?)
    }
    /// [`SodaSettings::solve`] with explicit PROC1 fuel data.
    pub fn solve_with(
        &self,
        model: &ProcessModel,
        route: SodaRoute,
        fuel: &FuelData,
    ) -> Result<(Flowsheet, SteadyState, SodaMetrics), ProcessError> {
        // Immutable exact-input cache only. A full model/data key prevents a
        // different parameter table from reusing a result. No rounded assay,
        // regional time or previous solver guess changes the chemistry.
        #[derive(Clone, PartialEq)]
        struct CacheKey {
            head: String,
            elements: chemifacta_core::element::ElementTable,
            pitzer: chemifacta_core::pitzer::PitzerDatabase,
            thermochemistry: Option<chemifacta_core::high_temperature::HighTemperatureDatabase>,
            sulfuric: Option<String>,
            equilibrium_data: chemifacta_core::brine_data::BrineDatabase,
        }
        type Entry = (CacheKey, (Flowsheet, SteadyState, SodaMetrics));
        static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::VecDeque<Entry>>> =
            std::sync::OnceLock::new();
        let cache = CACHE.get_or_init(Default::default);
        let key_settings = if self.ammonia_recovery_conditions.is_some() {
            Self {
                ammonia_recovery: 0.0,
                ..self.clone()
            }
        } else {
            self.clone()
        };
        let key = CacheKey {
            head: format!("{key_settings:?}|{route:?}|{fuel:?}|{:?}", model.parameters),
            elements: model.elements.clone(),
            pitzer: model.pitzer.clone(),
            thermochemistry: model.thermochemistry.clone(),
            sulfuric: model.sulfuric.as_ref().map(|s| format!("{s:?}")),
            equilibrium_data: model.equilibrium_data.clone(),
        };
        {
            let mut entries = cache
                .lock()
                .map_err(|_| ProcessError::Invalid("process cache poisoned".into()))?;
            if let Some(i) = entries.iter().position(|(k, _)| k == &key) {
                let hit = entries.remove(i).expect("cache entry");
                let out = hit.1.clone();
                entries.push_front(hit);
                return Ok(out);
            }
        }
        let graph = self.flowsheet_with(model, route, fuel)?;
        // The initial guess is a deterministic function of this input, never
        // the last region/day or cache order. Only the guess uses a coarse
        // neutral composition; EVERY evaluated unit uses the full true input.
        let mut anchor = self.clone();
        if let Some(p) = &mut anchor.brine_purification {
            if !p.extra_components_kg_per_kg_nacl.is_empty() {
                // A source with trace pollution may use ionic bookkeeping.
                // Build a nearby neutral-salt GUESS from its element totals;
                // never drop those trace constituents from the actual graph.
                let atoms = p
                    .raw_salt(model, 6.0 * self.flow_scale)?
                    .rates
                    .element_amounts()
                    .map_err(chemistry)?;
                let n = |k: &str| atoms.get(k).map_or(0.0, |x| x.0);
                let nacl = (n("Na") - 2.0 * n("S")).max(0.0);
                if nacl > 0.0 {
                    p.impurities_kg_per_kg_nacl = [
                        ("MgCl2", "Mg"),
                        ("CaCl2", "Ca"),
                        ("Na2SO4", "S"),
                        ("KCl", "K"),
                    ]
                    .into_iter()
                    .map(|(salt, atom)| {
                        Ok((
                            salt.to_owned(),
                            n(atom) * model.molar_mass(salt)?
                                / (nacl * model.molar_mass("NaCl")?),
                        ))
                    })
                    .collect::<Result<_, ProcessError>>()?;
                    anchor.flow_scale = (nacl / 6.0 * 10000.0).round() / 10000.0;
                    if anchor.flow_scale <= 0.0 {
                        anchor.flow_scale = self.flow_scale;
                    }
                }
            }
            for v in p.impurities_kg_per_kg_nacl.values_mut() {
                *v = (*v * 10000.0).round() / 10000.0;
            }
            p.extra_components_kg_per_kg_nacl.clear();
            p.charge_uncertainty_c_per_mol_nacl = 0.0;
        }
        // Only these fields can change in the anchor. The legacy scalar
        // may intentionally be NaN when physical recovery conditions replace
        // it; comparing the entire settings would then recurse forever.
        // Only use relaxed/damping=1.0 tear seeding when physical ammonia
        // recovery is present; scalar-recovery flowsheets keep the exact
        // default fixed-point trajectory required by byte-level fixtures.
        let fast_options = SolveOptions {
            damping: 1.0,
            max_iterations: 24,
            ..SolveOptions::default()
        };
        let physical = self.ammonia_recovery_conditions.is_some();
        let solve_with_options =
            |initial: Option<&BTreeMap<String, _>>| -> Result<_, ProcessError> {
                let solve = |opts| match initial {
                    Some(streams) => graph.solve_from(model, opts, streams),
                    None => graph.solve(model, opts),
                };
                if physical && route == SodaRoute::Solvay {
                    solve(fast_options).or_else(|_| solve(SolveOptions::default()))
                } else {
                    solve(SolveOptions::default())
                }
            };
        // PERF3c (g): a physical-recovery train starts from the purification
        // reagents' estimate (a function of these settings only) even when
        // its design differs from its rounded neutral anchor (trace
        // constituents); the anchor is solved only when that start fails.
        // Solving the anchor took as long as the plant itself.
        let reagent_start =
            |p: &crate::brine_purification::BrinePurificationDesign| -> Result<_, ProcessError> {
                let charge = p.charge(model, 6.0 * self.flow_scale)?;
                let mut soda = model.empty_stream();
                soda.set_flow(
                    model.species("Na2CO3", Phase::Solid)?,
                    MolarFlow(charge.soda_mol),
                )?;
                let mut lime = model.empty_stream();
                lime.set_flow(
                    model.species("Ca(OH)2", Phase::Solid)?,
                    MolarFlow(charge.lime_mol),
                )?;
                if let Some(c) = self.ammonia_recovery_conditions {
                    let w =
                        c.lime_stage.milk_water_kg(charge.lime_mol) / model.molar_mass("H2O")?;
                    lime.set_flow(model.species("H2O", Phase::Liquid)?, MolarFlow(w))?;
                }
                Ok(BTreeMap::from([
                    ("purification-soda".into(), soda),
                    ("purification-lime".into(), lime),
                ]))
            };
        let reagent_started = if physical && route == SodaRoute::Solvay {
            self.brine_purification
                .as_ref()
                .map(|p| reagent_start(p).and_then(|initial| solve_with_options(Some(&initial))))
        } else {
            None
        };
        let state = if let Some(Ok(state)) = reagent_started {
            state
        } else if anchor.brine_purification != self.brine_purification
            || anchor.flow_scale != self.flow_scale
        {
            if let Some(c) = &mut anchor.ammonia_recovery_conditions
                && c.stages > 8
            {
                c.stages = 8;
            }
            match anchor.solve_with(model, route, fuel) {
                Ok((_, seed, _)) => solve_with_options(Some(&seed.streams))
                    .or_else(|_| graph.solve(model, SolveOptions::default()))?,
                Err(_) => graph.solve(model, SolveOptions::default())?,
            }
        } else if let Some(Err(error)) = reagent_started {
            // A design that is its own anchor has nothing to fall back to:
            // the reagent start was its only start (as before).
            return Err(error);
        } else {
            solve_with_options(None)?
        };
        let metrics = metrics(model, &graph, &state, route, &SodaPrices::builtin()?)?;
        let result = (graph, state, metrics);
        let mut entries = cache
            .lock()
            .map_err(|_| ProcessError::Invalid("process cache poisoned".into()))?;
        entries.push_front((key, result.clone()));
        entries.truncate(64);
        Ok(result)
    }
}
struct Builder<'a> {
    model: &'a ProcessModel,
    nodes: Vec<Node>,
    scale: f64,
}
impl Builder<'_> {
    fn op(&mut self, id: &str, unit: C, inputs: &[&str], outputs: &[&str]) {
        self.nodes.push(Node {
            id: id.into(),
            unit: Unit::Chemical(unit),
            dimensions: Dimensions::preset(Scale::Pilot),
            inputs: inputs.iter().map(|s| s.to_string()).collect(),
            outputs: outputs.iter().map(|s| s.to_string()).collect(),
        });
    }
    fn feed(&mut self, id: &str, terms: &[(&str, Phase, f64)]) -> Result<(), ProcessError> {
        let mut stream = self.model.empty_stream();
        for (f, p, n) in terms {
            stream.set_flow(self.model.species(f, *p)?, MolarFlow(n * self.scale))?;
        }
        self.nodes.push(Node {
            id: format!("{id}-intake"),
            unit: Unit::Intake(stream),
            dimensions: Dimensions::preset(Scale::Pilot),
            inputs: vec![],
            outputs: vec![id.into()],
        });
        Ok(())
    }
    fn stream_feed(&mut self, id: &str, stream: Stream) {
        self.nodes.push(Node {
            id: format!("{id}-intake"),
            unit: Unit::Intake(stream),
            dimensions: Dimensions::preset(Scale::Pilot),
            inputs: vec![],
            outputs: vec![id.into()],
        });
    }
    fn select(
        &mut self,
        id: &str,
        f: &str,
        phase: Phase,
        capture: f64,
        inputs: &[&str],
        outputs: &[&str],
    ) -> Result<(), ProcessError> {
        self.op(
            id,
            C::Select {
                fractions: BTreeMap::from([(self.model.species(f, phase)?, capture)]),
                otherwise: 0.0,
            },
            inputs,
            outputs,
        );
        Ok(())
    }
}
pub fn make_reaction(
    model: &ProcessModel,
    reactants: &[(&str, Phase, u32)],
    products: &[(&str, Phase, u32)],
) -> Result<Reaction, ProcessError> {
    let terms = |rows: &[(&str, Phase, u32)]| {
        rows.iter()
            .map(|(f, p, c)| model.species(f, *p).map(|s| Term::new(s, *c)))
            .collect::<Result<Vec<_>, _>>()
    };
    let r = Reaction::new(terms(reactants)?, terms(products)?).map_err(chemistry)?;
    r.validate_balance().map_err(chemistry)?;
    Ok(r)
}

pub fn metrics(
    model: &ProcessModel,
    graph: &Flowsheet,
    state: &SteadyState,
    route: SodaRoute,
    prices: &SodaPrices,
) -> Result<SodaMetrics, ProcessError> {
    prices.validate()?;
    let sp = |f: &str, p: Phase| model.species(f, p);
    let product_species = sp("Na2CO3", Phase::Solid)?;
    let product = state
        .streams
        .get("product")
        .ok_or_else(|| ProcessError::Invalid("missing soda product".into()))?;
    let product_kg_s = product.rates.amount(&product_species).0 * model.molar_mass("Na2CO3")?;
    require(
        product_kg_s.is_finite() && product_kg_s > 0.0,
        "soda product is zero",
    )?;
    let per_t = 1000.0 / product_kg_s;
    let mass_in = |f: &str, p: Phase| -> Result<f64, ProcessError> {
        let species = sp(f, p)?;
        Ok(state
            .boundary_inputs
            .iter()
            .map(|s| s.rates.amount(&species).0)
            .sum::<f64>()
            * model.molar_mass(f)?
            * per_t)
    };
    let mut raw = BTreeMap::new();
    let salt = match route {
        SodaRoute::Leblanc => mass_in("NaCl", Phase::Solid)?,
        SodaRoute::Solvay => {
            let raw = &state.streams["salt"].rates;
            let na = raw.amount(&sp("Na+", Phase::Aqueous)?).0;
            let sulfate = raw.amount(&sp("SO4^2-", Phase::Aqueous)?).0;
            (na - 2.0 * sulfate).max(0.0) * model.molar_mass("NaCl")? * per_t
        }
    };
    raw.insert("NaCl".into(), salt);
    raw.insert("CaCO3".into(), mass_in("CaCO3", Phase::Solid)?);
    raw.insert("H2SO4".into(), mass_in("H2SO4", Phase::Liquid)?);
    raw.insert("NH3-makeup".into(), mass_in("NH3", Phase::Gas)?);
    raw.insert("CO2-makeup".into(), mass_in("CO2", Phase::Gas)?);
    raw.insert("water".into(), mass_in("H2O", Phase::Liquid)?);
    let carbon_species = sp("C", Phase::Solid)?;
    let fuel_carbon = state
        .units
        .values()
        .filter_map(|u| u.combustion.as_ref())
        .map(|u| u.reactants.rates.amount(&carbon_species).0)
        .sum::<f64>()
        * model.molar_mass("C")?
        * per_t;
    raw.insert("fuel-carbon".into(), fuel_carbon);
    raw.insert(
        "reducing-carbon".into(),
        (mass_in("C", Phase::Solid)? - fuel_carbon).max(0.0),
    );
    let amount_out = |port: &str, f: &str, phase: Phase| -> Result<f64, ProcessError> {
        let species = sp(f, phase)?;
        Ok(state
            .streams
            .get(port)
            .map_or(0.0, |s| s.rates.amount(&species).0))
    };
    let mut by = BTreeMap::new();
    by.insert(
        "HCl-emitted".into(),
        amount_out("hcl-emission", "HCl", Phase::Gas)? * model.molar_mass("HCl")? * per_t,
    );
    by.insert(
        "HCl-recovered".into(),
        amount_out("hydrochloric-acid", "Cl-", Phase::Aqueous)? * model.molar_mass("HCl")? * per_t,
    );
    by.insert(
        "CaS".into(),
        amount_out("cas-residue", "CaS", Phase::Solid)? * model.molar_mass("CaS")? * per_t,
    );
    by.insert(
        "CaCl2-equivalent".into(),
        amount_out("cacl2-effluent", "Ca^2+", Phase::Aqueous)? * model.molar_mass("CaCl2")? * per_t,
    );
    by.insert(
        "NH3-lost".into(),
        (amount_out("cacl2-effluent", "NH3", Phase::Aqueous)?
            + amount_out("cacl2-effluent", "NH4+", Phase::Aqueous)?
            + amount_out("ammonia-vent", "NH3", Phase::Gas)?)
            * model.molar_mass("NH3")?
            * per_t,
    );
    if state.streams.contains_key("ammonia-vent") {
        by.insert(
            "NH3-residual".into(),
            (amount_out("cacl2-effluent", "NH3", Phase::Aqueous)?
                + amount_out("cacl2-effluent", "NH4+", Phase::Aqueous)?)
                * model.molar_mass("NH3")?
                * per_t,
        );
        by.insert(
            "NH3-vent".into(),
            amount_out("ammonia-vent", "NH3", Phase::Gas)? * model.molar_mass("NH3")? * per_t,
        );
    }
    let co2_sp = sp("CO2", Phase::Gas)?;
    let co2 = state
        .boundary_outputs
        .iter()
        .map(|s| s.rates.amount(&co2_sp).0)
        .sum::<f64>()
        * model.molar_mass("CO2")?
        * per_t;
    by.insert("CO2-total".into(), co2);
    let fuel_energy_gj_per_t = state
        .units
        .values()
        .filter_map(|u| u.combustion.as_ref())
        .map(|u| u.lower_heating_power.0)
        .sum::<f64>()
        * per_t
        / 1e9;
    let external_heating_gj_per_t = state
        .units
        .values()
        .map(|u| u.external_heat.0.max(0.0))
        .sum::<f64>()
        * per_t
        / 1e9;
    let cooling_and_rejected_heat_gj_per_t = state
        .units
        .values()
        .map(|u| (-u.external_heat.0).max(0.0) + u.rejected_heat.0)
        .sum::<f64>()
        * per_t
        / 1e9;
    let value = |map: &BTreeMap<String, f64>, k: &str| map.get(k).copied().unwrap_or(0.0);
    let provisional_cost_per_t = value(&raw, "NaCl") * prices.salt_price_per_kg
        + value(&raw, "CaCO3") * prices.limestone_price_per_kg
        + value(&raw, "H2SO4") * prices.sulfuric_acid_price_per_kg
        + (value(&raw, "fuel-carbon") + value(&raw, "reducing-carbon"))
            * prices.carbon_price_per_kg
        + value(&raw, "NH3-makeup") * prices.ammonia_price_per_kg
        + value(&raw, "water") * prices.water_price_per_kg
        + value(&raw, "CO2-makeup") * prices.co2_price_per_kg
        - value(&by, "HCl-recovered") * prices.hcl_credit_per_kg;
    let consumed: std::collections::BTreeSet<_> =
        graph.nodes.iter().flat_map(|n| &n.inputs).collect();
    let mut location_loads = Vec::new();
    for node in &graph.nodes {
        let unit = state
            .units
            .get(&node.id)
            .ok_or_else(|| ProcessError::Invalid("missing soda unit".into()))?;
        if let Some(feed) = &unit.source_feed {
            location_loads.push(load(model, format!("{}:feed", node.id), true, feed, per_t)?);
        }
        if let Some(burn) = &unit.combustion {
            let mut fuel = burn.reactants.scaled(0.0)?;
            let mut air = fuel.clone();
            for (species, n) in burn.reactants.rates.amounts() {
                if species.phase() == Phase::Gas {
                    air.set_flow(species.clone(), MolarFlow(n.0))?;
                } else {
                    fuel.set_flow(species.clone(), MolarFlow(n.0))?;
                }
            }
            location_loads.push(load(
                model,
                format!("{}:fuel", node.id),
                true,
                &fuel,
                per_t,
            )?);
            location_loads.push(load(model, format!("{}:air", node.id), true, &air, per_t)?);
            location_loads.push(load(
                model,
                format!("{}:flue", node.id),
                false,
                &burn.flue,
                per_t,
            )?);
        }
        for id in &node.outputs {
            if !consumed.contains(id) {
                let stream = state
                    .streams
                    .get(id)
                    .ok_or_else(|| ProcessError::Invalid("missing soda boundary".into()))?;
                location_loads.push(load(model, id.clone(), false, stream, per_t)?);
            }
        }
    }
    require(provisional_cost_per_t.is_finite(), "soda metrics overflow")?;
    let purification = if let Some(sludge) = state.streams.get("purification-sludge") {
        let dry = |stream: &Stream| -> Result<f64, ProcessError> {
            chemifacta_core::brine_purification::solid_mass(&stream.rates, &model.elements)
                .map_err(chemistry)
        };
        let sodium = sludge.rates.amount(&sp("Na+", Phase::Aqueous)?).0;
        let n = sludge
            .rates
            .element_amounts()
            .map_err(chemistry)?
            .get("N")
            .map_or(0.0, |n| n.0);
        Some(PurificationMetrics {
            lime_kg_per_t: amount_out("purification-lime", "Ca(OH)2", Phase::Solid)?
                * model.molar_mass("Ca(OH)2")?
                * per_t,
            soda_recycled_kg_per_t: amount_out("purification-soda", "Na2CO3", Phase::Solid)?
                * model.molar_mass("Na2CO3")?
                * per_t,
            wet_sludge_kg_per_t: sludge.mass_flow(model)?.0 * per_t,
            dry_sludge_kg_per_t: dry(sludge)? * per_t,
            carried_solid_kg_per_t: dry(&state.streams["brine"])? * per_t,
            nacl_equivalent_lost_kg_per_t: sodium * model.molar_mass("NaCl")? * per_t,
            ammonia_equivalent_lost_kg_per_t: n * model.molar_mass("NH3")? * per_t,
        })
    } else {
        None
    };
    Ok(SodaMetrics {
        ammonia_stripping_recovery_fraction: if state.streams.contains_key("ammonia-vent") {
            let feed = amount_out("recovery-feed", "NH4+", Phase::Aqueous)?
                + amount_out("recovery-feed", "NH3", Phase::Aqueous)?;
            Some(if feed > 0.0 {
                (amount_out("ammonia-recycle", "NH3", Phase::Gas)?
                    + amount_out("ammonia-vent", "NH3", Phase::Gas)?)
                    / feed
            } else {
                0.0
            })
        } else {
            None
        },
        ammonia_recovery_fraction: if state.streams.contains_key("ammonia-vent") {
            let feed = amount_out("recovery-feed", "NH4+", Phase::Aqueous)?
                + amount_out("recovery-feed", "NH3", Phase::Aqueous)?;
            Some(if feed > 0.0 {
                amount_out("ammonia-recycle", "NH3", Phase::Gas)? / feed
            } else {
                0.0
            })
        } else {
            None
        },
        product_kg_s,
        product_mass_fraction: product_kg_s / product.mass_flow(model)?.0,
        purification,
        preheater_co2_kg_per_t: if state.streams.contains_key("still-co2") {
            Some(amount_out("still-co2", "CO2", Phase::Gas)? * model.molar_mass("CO2")? * per_t)
        } else {
            None
        },
        raw_materials_kg_per_t: raw,
        byproducts_kg_per_t: by,
        fuel_energy_gj_per_t,
        external_heating_gj_per_t,
        cooling_and_rejected_heat_gj_per_t,
        provisional_cost_per_t,
        location_loads,
    })
}
fn load(
    model: &ProcessModel,
    port: String,
    incoming: bool,
    stream: &Stream,
    per_t: f64,
) -> Result<LocationLoad, ProcessError> {
    let mut species_kg_per_t_product = BTreeMap::new();
    for (s, n) in stream.rates.amounts() {
        let mw = s
            .formula()
            .molar_mass(&model.elements)
            .map_err(chemistry)?
            .0;
        species_kg_per_t_product.insert(s.clone(), n.0 * mw * per_t);
    }
    Ok(LocationLoad {
        transport_required: !port.ends_with(":air")
            && !port.ends_with(":flue")
            && !port.ends_with("emission")
            && port != "evaporated-water"
            && port != "ammonia-vent",
        port,
        incoming,
        mass_kg_per_t_product: stream.mass_flow(model)?.0 * per_t,
        species_kg_per_t_product,
    })
}
