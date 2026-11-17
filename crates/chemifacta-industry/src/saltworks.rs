//! SALT1b-2: the saltworks (SALT1b-1's `evaluate_saltworks`) at a factory
//! boundary (docs/process/SALT1b.md, SALT1b-2).
//!
//! * [`SaltworksPlan::solve`] runs the saltworks on a brine of the given
//!   composition at the works' feed rate and climate, and maps its streams
//!   to factory ports, per tonne of halite NaCl(s) in the product. The fuel
//!   is the pure-carbon surrogate of the soda routes (PROC1 F1: 393,509 J
//!   per mol C; the economy buys it at the coal-equivalent carbon price):
//!   the pans' and the dryer's heat / the pan efficiency, burnt with the
//!   air's oxygen to carbon dioxide. Mass-neutral.
//! * [`SaltworksCapital`] (`data/industry/saltworks.toml`, provisional): the
//!   rating, the pans sized by the historical evaporation rate and priced by
//!   the M7 0.6 power rule, the ponds by their area, the crew of the pans
//!   and of the brine lifted into the ponds.
use std::collections::BTreeMap;

use chemifacta_core::species::Phase;
use chemifacta_process::{
    Dimensions, MolarFlow, ProcessModel, Scale, Stream,
    salt::{
        DEFAULT_CRYSTALLIZATION_WATER_REMOVAL_FRACTION, DEFAULT_IMPROVED_RETAINED_LIQUOR_FRACTION,
        DEFAULT_IMPROVED_WASH_WATER_RATIO, DEFAULT_PAN_TEMPERATURE_K,
        DEFAULT_PAN_THERMAL_EFFICIENCY, DEFAULT_TRADITIONAL_RETAINED_LIQUOR_FRACTION,
        SaltworksClimate, SaltworksResult, SaltworksSettings, evaluate_saltworks,
        preconcentration_before_halite,
    },
    soda::LocationLoad,
};
use serde::{Deserialize, Serialize};

use crate::{Demand, IndustryError, Material, capital::CapitalSettings, require};

/// Factory ports of the saltworks.
pub const BRINE_PORT: &str = "saltworks-brine:feed";
pub const WASH_WATER_PORT: &str = "saltworks-wash:feed";
pub const FUEL_PORT: &str = "saltworks-pans:fuel";
pub const AIR_PORT: &str = "saltworks-pans:air";
pub const PRODUCT_PORT: &str = "product-salt";
pub const GYPSUM_PORT: &str = "gypsum-sludge";
pub const BITTERN_PORT: &str = "bittern";
pub const WASH_EFFLUENT_PORT: &str = "wash-effluent";
pub const VAPOR_PORT: &str = "saltworks-vapor";
pub const FLUE_PORT: &str = "saltworks-flue";

/// Standard enthalpy of combustion of carbon (J per mol), the soda routes'
/// pure-carbon fuel surrogate (PROC1 F1, data/industry/costs.toml).
const CARBON_COMBUSTION_J_PER_MOL: f64 = 393_509.0;

fn invalid(e: impl std::fmt::Display) -> IndustryError {
    IndustryError::Invalid(e.to_string())
}

/// The player's operating conditions of a saltworks, scale-free (SALT1b-1's
/// `SaltworksSettings` without the scale, the fuel and the derived
/// preconcentration; the pans keep the provisional apparatus defaults).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaltworksConditions {
    /// Share of the evaporation in open solar ponds (0..=1, dilute first).
    pub solar_fraction: f64,
    /// Water removed per pass in the crystallizer (0..=1).
    pub crystallization_water_removal_fraction: f64,
    /// Share of the separated mother liquor purged as bittern (0..=1).
    pub bittern_purge_fraction: f64,
    /// Mother liquor left on the crystals (0..=1).
    pub retained_liquor_fraction: f64,
    /// Wash water per kg of crystals (kg/kg, >= 0).
    pub wash_water_per_solid_mass: f64,
    /// Share of the remaining free water driven off by firing (0..=1).
    pub drying_fraction: f64,
}

impl SaltworksConditions {
    /// The traditional boiling (SALT1a 4.1: the merchant's salt): pans
    /// only, once-through bittern, drained crystals, no wash, no firing.
    pub fn traditional() -> Self {
        Self {
            solar_fraction: 0.0,
            crystallization_water_removal_fraction: DEFAULT_CRYSTALLIZATION_WATER_REMOVAL_FRACTION,
            bittern_purge_fraction: 1.0,
            retained_liquor_fraction: DEFAULT_TRADITIONAL_RETAINED_LIQUOR_FRACTION,
            wash_water_per_solid_mass: 0.0,
            drying_fraction: 0.0,
        }
    }
    /// SALT1b-1's washed and dried reference works with solar ponds.
    pub fn improved(solar_fraction: f64) -> Self {
        Self {
            solar_fraction,
            crystallization_water_removal_fraction: DEFAULT_CRYSTALLIZATION_WATER_REMOVAL_FRACTION,
            bittern_purge_fraction: 0.25,
            retained_liquor_fraction: DEFAULT_IMPROVED_RETAINED_LIQUOR_FRACTION,
            wash_water_per_solid_mass: DEFAULT_IMPROVED_WASH_WATER_RATIO,
            drying_fraction: 1.0,
        }
    }
    pub fn validate(&self) -> Result<(), IndustryError> {
        let fraction = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        require(
            fraction(self.solar_fraction)
                && fraction(self.crystallization_water_removal_fraction)
                && fraction(self.bittern_purge_fraction)
                && fraction(self.retained_liquor_fraction)
                && fraction(self.drying_fraction)
                && self.wash_water_per_solid_mass.is_finite()
                && (0.0..=100.0).contains(&self.wash_water_per_solid_mass),
            "saltworks conditions",
        )
    }
    /// SALT1b-1's settings for a feed (the preconcentration stops before
    /// halite at the first stage's temperature, as `improved_for`).
    pub fn settings(
        &self,
        model: &ProcessModel,
        feed: &Stream,
        climate: &SaltworksClimate,
        scale: Scale,
    ) -> Result<SaltworksSettings, IndustryError> {
        self.validate()?;
        climate.validate()?;
        let pan = DEFAULT_PAN_TEMPERATURE_K;
        let first_stage = if self.solar_fraction > 0.0 {
            climate.ambient_temperature_k.0.min(pan)
        } else {
            pan
        };
        let preconcentration = preconcentration_before_halite(
            model,
            feed,
            chemifacta_core::units::Temperature(first_stage),
        )?;
        Ok(SaltworksSettings {
            scale,
            fuel_id: "coal".into(),
            solar_fraction: self.solar_fraction,
            pan_temperature_k: chemifacta_core::units::Temperature(pan),
            pan_efficiency: DEFAULT_PAN_THERMAL_EFFICIENCY,
            preconcentration_water_removal_fraction: preconcentration,
            crystallization_water_removal_fraction: self.crystallization_water_removal_fraction,
            bittern_purge_fraction: self.bittern_purge_fraction,
            retained_liquor_fraction: self.retained_liquor_fraction,
            wash_water_per_solid_mass: self.wash_water_per_solid_mass,
            drying_fraction: self.drying_fraction,
        })
    }
}

/// What a solved saltworks does in a day.
#[derive(Debug, Clone, PartialEq)]
pub struct SaltworksMetrics {
    pub feed_water_kg_per_day: f64,
    /// Halite NaCl(s) in the product.
    pub halite_kg_per_day: f64,
    /// The whole (wet) product.
    pub product_kg_per_day: f64,
    /// Dry-basis NaCl mass fraction of the product (SALT1b-1 assay).
    pub dry_nacl_fraction: Option<f64>,
    pub moisture_fraction: Option<f64>,
    pub pond_area_m2: f64,
    /// Water evaporated by the pans (both stages) and by the dryer.
    pub pan_evaporation_kg_per_day: f64,
    pub dryer_evaporation_kg_per_day: f64,
    pub solar_evaporation_kg_per_day: f64,
    /// Brine lifted into the ponds (m3 of feed a day; 0 without ponds).
    pub pond_brine_m3_per_day: f64,
    pub fuel_carbon_kg_per_day: f64,
    pub hit_ionic_strength_limit: bool,
    pub solar_stalled: bool,
}

/// A saltworks at the factory boundary, per tonne of halite.
#[derive(Debug, Clone, PartialEq)]
pub struct SaltworksPlan {
    pub settings: SaltworksSettings,
    pub result: SaltworksResult,
    pub metrics: SaltworksMetrics,
    /// Process boundary closure residual (kg/s, in - out).
    pub mass_residual_kg_s: f64,
    pub loads: Vec<LocationLoad>,
    pub demands: Vec<Demand>,
}

/// Port -> material of the saltworks boundary.
pub fn classify(load: &LocationLoad) -> Result<Material, IndustryError> {
    Ok(match (load.incoming, load.port.as_str()) {
        (true, BRINE_PORT) => Material::Brine,
        (true, WASH_WATER_PORT) => Material::Water,
        (true, FUEL_PORT) => Material::FuelCarbon,
        (false, PRODUCT_PORT) => Material::Product,
        (false, GYPSUM_PORT) => Material::SolidWaste,
        (false, BITTERN_PORT | WASH_EFFLUENT_PORT) => Material::LiquidWaste,
        _ => {
            return Err(invalid(format!(
                "unmapped saltworks boundary: {}",
                load.port
            )));
        }
    })
}

fn load(
    model: &ProcessModel,
    port: &str,
    incoming: bool,
    transport_required: bool,
    streams: &[&Stream],
    per_t: f64,
) -> Result<Option<LocationLoad>, IndustryError> {
    let mut species = BTreeMap::new();
    for stream in streams {
        for (s, n) in stream.rates.amounts() {
            if n.0 <= 0.0 {
                continue;
            }
            let kg = n.0 * s.formula().molar_mass(&model.elements).map_err(invalid)?.0 * per_t;
            *species.entry(s.clone()).or_insert(0.0) += kg;
        }
    }
    if species.is_empty() {
        return Ok(None);
    }
    Ok(Some(LocationLoad {
        port: port.into(),
        incoming,
        transport_required,
        mass_kg_per_t_product: species.values().sum(),
        species_kg_per_t_product: species,
    }))
}

impl SaltworksPlan {
    /// The saltworks fed `feed` (a stream of the brine at the works' feed
    /// rate) under `conditions`. None when the works makes no halite (no
    /// product, no tonne: 「この水源と運転条件では、塩ができません。」).
    pub fn solve(
        model: &ProcessModel,
        conditions: &SaltworksConditions,
        feed: &Stream,
        climate: &SaltworksClimate,
        scale: Scale,
    ) -> Result<Option<Self>, IndustryError> {
        let settings = conditions.settings(model, feed, climate, scale)?;
        let result = evaluate_saltworks(model, feed, &settings, climate)?;
        require(
            result.balance(model)?.closes(1e-8, 1e-8),
            "saltworks boundary does not close",
        )?;
        let halite = model.species("NaCl", Phase::Solid)?;
        let nacl = model.molar_mass("NaCl")?;
        let halite_kg_s = result.product.rates.amount(&halite).0 * nacl;
        if !(halite_kg_s.is_finite() && halite_kg_s > 0.0) {
            return Ok(None);
        }
        let per_t = 1000.0 / halite_kg_s;
        // Fuel: the pans' and the dryer's heat at the pan efficiency, as
        // carbon burnt to CO2 with the air's oxygen.
        let carbon_mol_s = (result.pan_heat_w + result.dryer_heat_w).max(0.0)
            / settings.pan_efficiency
            / CARBON_COMBUSTION_J_PER_MOL;
        let mut fuel = model.empty_stream();
        let mut air = model.empty_stream();
        let mut flue = model.empty_stream();
        if carbon_mol_s > 0.0 {
            fuel.set_flow(model.species("C", Phase::Solid)?, MolarFlow(carbon_mol_s))?;
            air.set_flow(model.species("O2", Phase::Gas)?, MolarFlow(carbon_mol_s))?;
            flue.set_flow(model.species("CO2", Phase::Gas)?, MolarFlow(carbon_mol_s))?;
        }
        let mut loads = Vec::new();
        for (port, incoming, transport, streams) in [
            (BRINE_PORT, true, true, vec![feed]),
            (WASH_WATER_PORT, true, true, vec![&result.wash_water]),
            (FUEL_PORT, true, true, vec![&fuel]),
            (AIR_PORT, true, false, vec![&air]),
            (PRODUCT_PORT, false, true, vec![&result.product]),
            (GYPSUM_PORT, false, true, vec![&result.gypsum_sludge]),
            (BITTERN_PORT, false, true, vec![&result.bittern]),
            (WASH_EFFLUENT_PORT, false, true, vec![&result.wash_effluent]),
            (
                VAPOR_PORT,
                false,
                false,
                vec![
                    &result.preconcentrate_vapor,
                    &result.crystallization_vapor,
                    &result.dryer_vapor,
                ],
            ),
            (FLUE_PORT, false, false, vec![&flue]),
        ] {
            if let Some(l) = load(model, port, incoming, transport, &streams, per_t)? {
                loads.push(l);
            }
        }
        let mass = |s: &Stream| -> Result<f64, IndustryError> { Ok(s.mass_flow(model)?.0) };
        let inputs = mass(feed)? + mass(&result.wash_water)? + mass(&fuel)? + mass(&air)?;
        let outputs = [
            &result.product,
            &result.gypsum_sludge,
            &result.bittern,
            &result.wash_effluent,
            &result.preconcentrate_vapor,
            &result.crystallization_vapor,
            &result.dryer_vapor,
            &flue,
        ]
        .into_iter()
        .map(mass)
        .sum::<Result<f64, IndustryError>>()?;
        let mut grouped: BTreeMap<Material, Demand> = BTreeMap::new();
        for l in &loads {
            if !l.transport_required || l.mass_kg_per_t_product == 0.0 {
                continue;
            }
            let material = classify(l)?;
            let demand = grouped.entry(material).or_insert(Demand {
                material,
                mass_kg_per_t: 0.0,
                boundary_ports: Vec::new(),
            });
            demand.mass_kg_per_t += l.mass_kg_per_t_product;
            demand.boundary_ports.push(l.port.clone());
        }
        let day = 86_400.0;
        let feed_water = feed.water_kg_s(model)?;
        let density = model.parameters.water_density_kg_m3;
        let metrics = SaltworksMetrics {
            feed_water_kg_per_day: feed_water * day,
            halite_kg_per_day: halite_kg_s * day,
            product_kg_per_day: mass(&result.product)? * day,
            dry_nacl_fraction: result.assay.as_ref().map(|a| a.dry_basis.purity),
            moisture_fraction: result.assay.as_ref().map(|a| a.moisture_mass_fraction),
            pond_area_m2: result.pond_area_m2,
            pan_evaporation_kg_per_day: result.evaporated_water_pan_kg_s * day,
            dryer_evaporation_kg_per_day: result.evaporated_water_dryer_kg_s * day,
            solar_evaporation_kg_per_day: result.evaporated_water_solar_kg_s * day,
            pond_brine_m3_per_day: if result.evaporated_water_solar_kg_s > 0.0 {
                mass(feed)? * day / density
            } else {
                0.0
            },
            fuel_carbon_kg_per_day: carbon_mol_s * model.molar_mass("C")? * day,
            hit_ionic_strength_limit: result.hit_ionic_strength_limit,
            solar_stalled: result.solar_stalled,
        };
        Ok(Some(Self {
            settings,
            mass_residual_kg_s: inputs - outputs,
            demands: grouped.into_values().collect(),
            loads,
            metrics,
            result,
        }))
    }
    /// Product halite a second (kg/s).
    pub fn product_kg_s(&self) -> f64 {
        self.metrics.halite_kg_per_day / 86_400.0
    }
}

/// The installed units of a works (SALT1b-2, provisional).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaltworksInstallation {
    /// Pans (both stages) and the drying pan, by their heating area (m2).
    pub pan_area_m2: f64,
    pub dryer_area_m2: f64,
    /// Ponds (A_pond of the model, m2).
    pub pond_area_m2: f64,
    /// Settler, separator and washer: one standard cylinder each.
    pub vessels: u64,
    pub construction_silver: u64,
    pub crew: u64,
}

/// Rating, construction, upkeep and crew of a saltworks
/// (data/industry/saltworks.toml, provisional).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaltworksCapital {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    pub pilot_feed_water_kg_per_day: f64,
    pub industry_ratio: f64,
    pub pan_evaporation_m3_per_m2_day: f64,
    pub pond_silver_per_m2: f64,
    pub pond_upkeep_silver_per_m2_year: f64,
    pub pan_crew_per_m2: f64,
    pub pumping_m3_per_person_day: f64,
}

impl SaltworksCapital {
    pub fn bundled() -> Result<&'static Self, IndustryError> {
        static CAPITAL: std::sync::OnceLock<SaltworksCapital> = std::sync::OnceLock::new();
        if let Some(capital) = CAPITAL.get() {
            return Ok(capital);
        }
        let capital: Self = toml::from_str(include_str!("../../../data/industry/saltworks.toml"))
            .map_err(invalid)?;
        capital.validate()?;
        Ok(CAPITAL.get_or_init(|| capital))
    }
    pub fn validate(&self) -> Result<(), IndustryError> {
        require(
            self.schema_version == 1
                && self.classification == "estimate"
                && !self.source.trim().is_empty()
                && !self.limitations.trim().is_empty(),
            "saltworks capital provenance",
        )?;
        require(
            [
                self.pilot_feed_water_kg_per_day,
                self.industry_ratio,
                self.pan_evaporation_m3_per_m2_day,
                self.pond_silver_per_m2,
                self.pond_upkeep_silver_per_m2_year,
                self.pan_crew_per_m2,
                self.pumping_m3_per_person_day,
            ]
            .into_iter()
            .all(|v| v.is_finite() && v > 0.0),
            "saltworks capital values",
        )
    }
    /// The heating area (m2) of pans evaporating `kg_per_day` of water.
    pub fn pan_area_m2(&self, model: &ProcessModel, kg_per_day: f64) -> f64 {
        kg_per_day / model.parameters.water_density_kg_m3 / self.pan_evaporation_m3_per_m2_day
    }
    /// The installation of a solved works whose standard vessels are
    /// `vessel` (the size's cylinder at the design factor).
    pub fn installation(
        &self,
        model: &ProcessModel,
        plan: &SaltworksPlan,
        vessel: Dimensions,
    ) -> Result<SaltworksInstallation, IndustryError> {
        self.validate()?;
        let calibration = CapitalSettings::bundled()?;
        let m = &plan.metrics;
        let pan_area_m2 = self.pan_area_m2(model, m.pan_evaporation_kg_per_day);
        let dryer_area_m2 = self.pan_area_m2(model, m.dryer_evaporation_kg_per_day);
        // A pan is a cylinder of its heating area at the size's height and
        // fill, priced by the M7 0.6 power rule (PROC5b.1 A1's pricing).
        let pan_cost = |area: f64| -> Result<f64, IndustryError> {
            if area <= 0.0 {
                return Ok(0.0);
            }
            let d = Dimensions {
                diameter_m: (4.0 * area / std::f64::consts::PI).sqrt(),
                height_m: vessel.height_m,
                fill_fraction: vessel.fill_fraction,
            };
            calibration.cost(d.equipment_cost(model).map_err(invalid)?)
        };
        // Settler (gypsum) and separator always; the washer with a wash.
        let vessels = 2 + u64::from(plan.settings.wash_water_per_solid_mass > 0.0);
        let vessel_cost = calibration.cost(vessel.equipment_cost(model).map_err(invalid)?)?;
        let silver = pan_cost(pan_area_m2)?
            + pan_cost(dryer_area_m2)?
            + vessels as f64 * vessel_cost
            + m.pond_area_m2 * self.pond_silver_per_m2;
        require(
            silver.is_finite() && silver > 0.0 && silver < 1e15,
            "saltworks construction cost",
        )?;
        let people = (pan_area_m2 + dryer_area_m2) * self.pan_crew_per_m2
            + m.pond_brine_m3_per_day / self.pumping_m3_per_person_day;
        require(people.is_finite() && people < 1e9, "saltworks crew")?;
        Ok(SaltworksInstallation {
            pan_area_m2,
            dryer_area_m2,
            pond_area_m2: m.pond_area_m2,
            vessels,
            construction_silver: silver.ceil() as u64,
            crew: (people.ceil() as u64).max(1),
        })
    }
    /// The works' feed rating (kg of brine water a day) of a size ratio
    /// (1 PILOT, `industry_ratio` INDUSTRY) and design factor.
    pub fn feed_water_kg_per_day(&self, size_ratio: f64, factor: f64) -> f64 {
        self.pilot_feed_water_kg_per_day * size_ratio * factor
    }
    /// The ponds' floor upkeep (silver a year).
    pub fn pond_upkeep_per_year(&self, pond_area_m2: f64) -> f64 {
        pond_area_m2 * self.pond_upkeep_silver_per_m2_year
    }
}
