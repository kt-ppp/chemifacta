//! CH1b: the lead-chamber (sulfuric acid) process at a factory boundary.
//!
//! * [`LeadChamberPlan::solve`] runs CH1a's `LeadChamberSettings` and maps its
//!   process boundaries to factory ports. Two mappings, both mass-neutral:
//!   the sulfur source and the nitre of the process feed are separate ports
//!   (separate sources), and the nitre-pot acid is taken by its H2SO4 only:
//!   the water that the process gives the pot acid moves to the chamber's
//!   steam water (it evaporates into the same gas in CH1a's model).
//! * [`LeadChamberPlan::solve_at_conversion`] (LOC1's rule): the plan at a
//!   conversion the caller supplies (the player's recorded estimate), with
//!   the player's other operating inputs and an *equivalent* chamber volume
//!   that reproduces it. It carries no information about the conversion the
//!   true model gives for the chosen chamber.
//! * [`LeadChamberCapital`]: construction cost from Sorel's itemised costs of
//!   the La Roseraie works (1885, Lunge 1891 I pp.770-771).
//! * [`crate::Evaluator::evaluate_lead_chamber`]: the same freight and
//!   quantity costs as the soda routes, per tonne of H2SO4 (100 %).
use std::collections::BTreeMap;

use chemifacta_core::{species::Phase, sulfuric_acid::SulfurSource};
use chemifacta_process::{
    ProcessModel,
    lead_chamber::{LeadChamberMetrics, LeadChamberSettings},
    soda::LocationLoad,
    unit::Balance,
};
use serde::Deserialize;

use crate::{Demand, IndustryError, Material, require};

/// Factory ports of the lead-chamber process.
pub const SULFUR_PORT: &str = "sulfur-feed:feed";
pub const NITRE_PORT: &str = "sulfur-feed:nitre";
pub const POT_ACID_PORT: &str = "nitre-pot-acid:feed";
pub const STEAM_WATER_PORT: &str = "chamber:steam-water";
pub const AIR_PORT: &str = "roaster:air";
pub const PRODUCT_PORT: &str = "product-acid";
pub const RESIDUE_PORT: &str = "residue";
pub const EXIT_GAS_PORT: &str = "exit-gas";
/// The process's always-empty second take-off port (merged into the product).
const UNUSED_ACID_PORT: &str = "unused-acid";

fn invalid(e: impl std::fmt::Display) -> IndustryError {
    IndustryError::Invalid(e.to_string())
}

/// The lead-chamber process at the factory boundary, per tonne of H2SO4
/// (100 % basis) in the product acid.
#[derive(Debug, Clone, PartialEq)]
pub struct LeadChamberPlan {
    pub settings: LeadChamberSettings,
    pub metrics: LeadChamberMetrics,
    pub balance: Balance,
    pub all_unit_balances_close: bool,
    /// Factory boundaries (module docs): every species of the process
    /// boundary exactly once.
    pub loads: Vec<LocationLoad>,
    /// Transported boundaries grouped by material.
    pub demands: Vec<Demand>,
}

/// How a supplied conversion was reproduced (`solve_at_conversion`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RecordedConversion {
    /// The plan's conversion equals the supplied one (bisection tolerance).
    Reproduced,
    /// Above what the chosen nitre, steam, air and towers give even with the
    /// largest equivalent chamber: the plan is at that limit.
    AboveOperatingLimit,
}

/// Port -> material of the lead-chamber factory boundary.
pub fn classify(source: SulfurSource, load: &LocationLoad) -> Result<Material, IndustryError> {
    let material = match (load.incoming, load.port.as_str()) {
        (true, SULFUR_PORT) => match source {
            SulfurSource::Sulfur => Material::Sulfur,
            SulfurSource::Pyrite => Material::Pyrite,
        },
        (true, NITRE_PORT) => Material::Nitre,
        (true, POT_ACID_PORT) => Material::SulfuricAcid,
        (true, STEAM_WATER_PORT) => Material::Water,
        (false, PRODUCT_PORT) => Material::Product,
        (false, RESIDUE_PORT) => Material::SolidWaste,
        _ => {
            return Err(invalid(format!(
                "unmapped lead-chamber boundary: {}",
                load.port
            )));
        }
    };
    Ok(material)
}

fn add_species(
    loads: &mut Vec<LocationLoad>,
    template: &LocationLoad,
    port: &str,
    species: BTreeMap<chemifacta_core::species::Species, f64>,
) {
    if species.is_empty() {
        return;
    }
    match loads.iter_mut().find(|l| l.port == port) {
        Some(load) => {
            for (s, kg) in species {
                *load.species_kg_per_t_product.entry(s).or_insert(0.0) += kg;
            }
            load.mass_kg_per_t_product = load.species_kg_per_t_product.values().sum();
        }
        None => loads.push(LocationLoad {
            port: port.into(),
            incoming: template.incoming,
            transport_required: template.transport_required,
            mass_kg_per_t_product: species.values().sum(),
            species_kg_per_t_product: species,
        }),
    }
}

/// The factory boundaries of a solved lead chamber (module docs).
pub fn factory_loads(
    model: &ProcessModel,
    metrics: &LeadChamberMetrics,
) -> Result<Vec<LocationLoad>, IndustryError> {
    let nitre = model.species("NaNO3", Phase::Solid)?;
    let water = model.species("H2O", Phase::Liquid)?;
    let mut loads: Vec<LocationLoad> = Vec::new();
    let mut pot_water = BTreeMap::new();
    let mut unused = BTreeMap::new();
    let mut steam_template = None;
    let mut product_template = None;
    for load in &metrics.location_loads {
        match (load.incoming, load.port.as_str()) {
            (true, SULFUR_PORT) => {
                let (n, s): (BTreeMap<_, _>, BTreeMap<_, _>) = load
                    .species_kg_per_t_product
                    .iter()
                    .filter(|(_, kg)| **kg > 0.0)
                    .map(|(s, kg)| (s.clone(), *kg))
                    .partition(|(s, _)| *s == nitre);
                add_species(&mut loads, load, SULFUR_PORT, s);
                add_species(&mut loads, load, NITRE_PORT, n);
            }
            (true, POT_ACID_PORT) => {
                let (w, a): (BTreeMap<_, _>, BTreeMap<_, _>) = load
                    .species_kg_per_t_product
                    .iter()
                    .filter(|(_, kg)| **kg > 0.0)
                    .map(|(s, kg)| (s.clone(), *kg))
                    .partition(|(s, _)| *s == water);
                add_species(&mut loads, load, POT_ACID_PORT, a);
                pot_water = w;
            }
            (true, STEAM_WATER_PORT) => {
                steam_template = Some(load.clone());
                add_species(
                    &mut loads,
                    load,
                    STEAM_WATER_PORT,
                    load.species_kg_per_t_product.clone(),
                );
            }
            (false, UNUSED_ACID_PORT) => {
                unused = load.species_kg_per_t_product.clone();
            }
            (false, PRODUCT_PORT) => {
                product_template = Some(load.clone());
                add_species(
                    &mut loads,
                    load,
                    PRODUCT_PORT,
                    load.species_kg_per_t_product.clone(),
                );
            }
            _ => loads.push(load.clone()),
        }
    }
    let steam = steam_template.ok_or_else(|| invalid("lead chamber without steam water"))?;
    add_species(&mut loads, &steam, STEAM_WATER_PORT, pot_water);
    let product = product_template.ok_or_else(|| invalid("lead chamber without product"))?;
    unused.retain(|_, kg| *kg > 0.0);
    add_species(&mut loads, &product, PRODUCT_PORT, unused);
    Ok(loads)
}

impl LeadChamberPlan {
    pub fn solve(
        model: &ProcessModel,
        settings: LeadChamberSettings,
    ) -> Result<Self, IndustryError> {
        let (graph, state, metrics) = settings.solve(model)?;
        require(
            state.balance.closes(1e-8, 1e-8),
            "lead-chamber boundary does not close",
        )?;
        let mut all_unit_balances_close = true;
        for node in &graph.nodes {
            let inputs: Vec<_> = node
                .inputs
                .iter()
                .map(|p| state.streams[p].clone())
                .collect();
            all_unit_balances_close &= state.units[&node.id]
                .balance(model, &inputs)?
                .closes(1e-8, 1e-8);
        }
        require(
            all_unit_balances_close,
            "lead-chamber unit balance does not close",
        )?;
        // No acid, no tonne: every per-tonne quantity would be infinite.
        require(
            metrics.product_h2so4_kg_per_day > 0.0,
            "the lead chamber makes no sulfuric acid under these conditions",
        )?;
        let loads = factory_loads(model, &metrics)?;
        let mut grouped: BTreeMap<Material, Demand> = BTreeMap::new();
        for load in &loads {
            if !load.transport_required || load.mass_kg_per_t_product == 0.0 {
                continue;
            }
            let material = classify(settings.source, load)?;
            let demand = grouped.entry(material).or_insert(Demand {
                material,
                mass_kg_per_t: 0.0,
                boundary_ports: Vec::new(),
            });
            demand.mass_kg_per_t += load.mass_kg_per_t_product;
            demand.boundary_ports.push(load.port.clone());
        }
        Ok(Self {
            settings,
            balance: state.balance,
            all_unit_balances_close,
            demands: grouped.into_values().collect(),
            loads,
            metrics,
        })
    }

    /// LOC1 for the lead chamber: the plan of `settings` at `conversion`
    /// (0 < conversion <= 1, "硫酸になった割合" of the player's records),
    /// solved with an equivalent chamber volume found by bisection on its
    /// logarithm (the conversion rises with the chamber, CH1a). The returned
    /// plan keeps `settings` as given; its metrics, loads and balance are
    /// those of the equivalent chamber.
    pub fn solve_at_conversion(
        model: &ProcessModel,
        settings: LeadChamberSettings,
        conversion: f64,
    ) -> Result<(Self, RecordedConversion), IndustryError> {
        require(
            conversion.is_finite() && conversion > 0.0 && conversion <= 1.0,
            "recorded conversion must be in (0, 1]",
        )?;
        const SPAN: f64 = 1.0e4;
        const STEPS: usize = 48;
        let volume = settings.chamber.volume_m3;
        require(
            volume.is_finite() && volume > 0.0,
            "chamber volume must be positive",
        )?;
        let at = |log_volume: f64| -> Result<LeadChamberSettings, IndustryError> {
            let mut s = settings.clone();
            s.chamber.volume_m3 = log_volume.exp();
            Ok(s)
        };
        let converted = |log_volume: f64| -> Result<f64, IndustryError> {
            let (_, _, m) = at(log_volume)?.solve(model)?;
            Ok(m.sulfur_to_acid_fraction)
        };
        let (mut low, mut high) = ((volume / SPAN).ln(), (volume * SPAN).ln());
        let (chosen, outcome) = if converted(high)? < conversion {
            (high, RecordedConversion::AboveOperatingLimit)
        } else {
            for _ in 0..STEPS {
                let middle = 0.5 * (low + high);
                if converted(middle)? < conversion {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            (high, RecordedConversion::Reproduced)
        };
        let mut plan = Self::solve(model, at(chosen)?)?;
        plan.settings = settings;
        Ok((plan, outcome))
    }

    /// External heat (boiler steam for the chambers), GJ per tonne H2SO4.
    pub fn external_heating_gj_per_t(&self) -> f64 {
        self.metrics.steam_raising_kw * 86.4 / self.metrics.product_h2so4_kg_per_day
    }
    /// Product H2SO4 (100 %) per second, kg/s.
    pub fn product_kg_s(&self) -> f64 {
        self.metrics.product_h2so4_kg_per_day / 86_400.0
    }
}

/// Construction cost of a lead-chamber works (data/industry/lead_chamber.toml).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadChamberCapital {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    pub silver_per_franc: f64,
    pub reference_sulfur_kg_per_day: f64,
    pub reference_chamber_m3: f64,
    pub scale_exponent: f64,
    pub chambers_francs: f64,
    pub burners_francs: f64,
    pub glover_francs: f64,
    pub gay_lussac_francs: f64,
    pub common_francs: f64,
}

impl LeadChamberCapital {
    pub fn bundled() -> Result<&'static Self, IndustryError> {
        static CAPITAL: std::sync::OnceLock<LeadChamberCapital> = std::sync::OnceLock::new();
        if let Some(capital) = CAPITAL.get() {
            return Ok(capital);
        }
        let capital: Self =
            toml::from_str(include_str!("../../../data/industry/lead_chamber.toml"))
                .map_err(invalid)?;
        capital.validate()?;
        Ok(CAPITAL.get_or_init(|| capital))
    }
    pub fn validate(&self) -> Result<(), IndustryError> {
        require(
            self.schema_version == 1
                && self.classification == "historical_estimate"
                && !self.source.trim().is_empty()
                && !self.limitations.trim().is_empty(),
            "lead-chamber capital provenance",
        )?;
        require(
            [
                self.silver_per_franc,
                self.reference_sulfur_kg_per_day,
                self.reference_chamber_m3,
                self.scale_exponent,
                self.chambers_francs,
                self.burners_francs,
                self.glover_francs,
                self.gay_lussac_francs,
                self.common_francs,
            ]
            .into_iter()
            .all(|v| v.is_finite() && v > 0.0)
                && self.scale_exponent <= 1.0,
            "lead-chamber capital values",
        )
    }
    /// Silver: the chambers in proportion to their volume (lead and sheds),
    /// the burners, the towers and the common plant (boilers, pumps, tanks,
    /// flue, chimney) by the sulfur rate to `scale_exponent`.
    pub fn cost(&self, settings: &LeadChamberSettings) -> Result<f64, IndustryError> {
        self.validate()?;
        require(
            settings.sulfur_kg_per_day.is_finite()
                && settings.sulfur_kg_per_day > 0.0
                && settings.chamber.volume_m3.is_finite()
                && settings.chamber.volume_m3 > 0.0,
            "lead-chamber size",
        )?;
        let scale = (settings.sulfur_kg_per_day / self.reference_sulfur_kg_per_day)
            .powf(self.scale_exponent);
        let mut francs = self.chambers_francs * settings.chamber.volume_m3
            / self.reference_chamber_m3
            + (self.burners_francs + self.common_francs) * scale;
        if settings.glover.is_some() {
            francs += self.glover_francs * scale;
        }
        if settings.absorber.is_some() {
            francs += self.gay_lussac_francs * scale;
        }
        let silver = francs * self.silver_per_franc;
        require(silver.is_finite() && silver > 0.0, "lead-chamber capital")?;
        Ok(silver)
    }
}
