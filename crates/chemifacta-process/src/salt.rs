//! Source-backed scenario, not a locked recipe. Each operation is a normal Unit.
use crate::{
    Dimensions, Flowsheet, MassFlow, MolarFlow, Node, ProcessError, ProcessModel, Scale,
    SteadyState, Stream, Unit,
    assay::{SaltAssay, salt_assay},
    model::{chemistry, require},
    unit::Heater,
};
use chemifacta_core::{species::Phase, units::Temperature};
use serde::Deserialize;

#[path = "saltworks.rs"]
mod saltworks;
pub use saltworks::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeedData {
    source: String,
    classification: String,
    salt_mass_fraction: f64,
    reference_salt_molar_kg: f64,
    solutes: Vec<Solute>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Solute {
    formula: String,
    numerator: u32,
}

pub fn reference_brine(model: &ProcessModel, water: MassFlow) -> Result<Stream, ProcessError> {
    require(
        water.0.is_finite() && water.0 > 0.0,
        "positive fresh water basis required",
    )?;
    let d: FeedData =
        toml::from_str(include_str!("../../../data/process/feed.toml")).map_err(chemistry)?;
    require(
        !d.source.is_empty() && d.classification == "reduced_reference_composition",
        "feed provenance",
    )?;
    let salt_mol =
        water.0 * d.salt_mass_fraction / (1.0 - d.salt_mass_fraction) / d.reference_salt_molar_kg;
    let mut feed = model.empty_stream();
    feed.set_flow(
        model.species("H2O", Phase::Liquid)?,
        MolarFlow(water.0 / model.molar_mass("H2O")?),
    )?;
    let mut charge = 0.0;
    for solute in d.solutes {
        let s = model.species(&solute.formula, Phase::Aqueous)?;
        let n = salt_mol * f64::from(solute.numerator) * 1e-7;
        charge += n * f64::from(s.formula().charge_number());
        feed.set_flow(s, MolarFlow(n))?;
    }
    feed.set_flow(model.species("Cl-", Phase::Aqueous)?, MolarFlow(charge))?;
    Ok(feed)
}
#[derive(Debug, Clone, PartialEq)]
pub struct SaltSettings {
    pub scale: Scale,
    pub fresh_water_kg_s: f64,
    pub evaporated_water_fraction: f64,
    pub preconcentration_water_fraction: f64,
    pub purge_fraction: f64,
    pub retained_liquid_fraction: f64,
    pub wash_water_kg_s: f64,
    pub wash_contact_efficiency: f64,
    pub evaporator_heater: Heater,
    pub dryer_heater: Heater,
}
impl Default for SaltSettings {
    fn default() -> Self {
        Self {
            scale: Scale::Pilot,
            fresh_water_kg_s: 0.001,
            evaporated_water_fraction: 0.25,
            preconcentration_water_fraction: 0.90,
            purge_fraction: 0.5,
            retained_liquid_fraction: 0.10,
            wash_water_kg_s: 0.0,
            wash_contact_efficiency: 0.9,
            evaporator_heater: Heater {
                fuel_id: "wood".into(),
                fuel_kg_s: 0.0003,
                efficiency: 0.8,
                hot_side_k: 773.15,
            },
            dryer_heater: Heater {
                fuel_id: "wood".into(),
                fuel_kg_s: 0.00002,
                efficiency: 0.8,
                hot_side_k: 473.15,
            },
        }
    }
}
impl SaltSettings {
    pub fn flowsheet(&self, model: &ProcessModel) -> Result<Flowsheet, ProcessError> {
        let dim = Dimensions::preset(self.scale);
        let feed = reference_brine(model, MassFlow(self.fresh_water_kg_s))?;
        let mut wash = model.empty_stream();
        wash.set_flow(
            model.species("H2O", Phase::Liquid)?,
            MolarFlow(self.wash_water_kg_s / model.molar_mass("H2O")?),
        )?;
        let node = |id: &str, unit, inputs: &[&str], outputs: &[&str]| Node {
            id: id.into(),
            unit,
            dimensions: dim,
            inputs: inputs.iter().map(|s| s.to_string()).collect(),
            outputs: outputs.iter().map(|s| s.to_string()).collect(),
        };
        Ok(Flowsheet {
            nodes: vec![
                node("intake", Unit::Intake(feed), &[], &["fresh"]),
                node("wash-intake", Unit::Intake(wash), &[], &["wash-water"]),
                node(
                    "clarifier",
                    Unit::Clarify {
                        settling_velocity_m_s: model.parameters.settling_velocity_m_s,
                        sludge_liquid_fraction: 0.001,
                    },
                    &["fresh"],
                    &["clarified", "sludge"],
                ),
                node(
                    "preconcentrator",
                    Unit::Evaporate {
                        heater: self.evaporator_heater.clone(),
                        temperature: Temperature(298.15),
                        water_removal_fraction: self.preconcentration_water_fraction,
                    },
                    &["clarified"],
                    &["preconcentrate", "pre-evaporated-water"],
                ),
                node(
                    "precrystallizer",
                    Unit::Crystallize {
                        temperature: Temperature(298.15),
                    },
                    &["preconcentrate"],
                    &["pre-slurry"],
                ),
                node(
                    "gypsum-separator",
                    Unit::Separate {
                        retained_liquid_fraction: 0.001,
                    },
                    &["pre-slurry"],
                    &["early-solids", "pretreated"],
                ),
                node(
                    "recycle-mixer",
                    Unit::Mix,
                    &["pretreated", "recycle"],
                    &["mixed"],
                ),
                node(
                    "evaporator",
                    Unit::Evaporate {
                        heater: self.evaporator_heater.clone(),
                        temperature: Temperature(298.15),
                        water_removal_fraction: self.evaporated_water_fraction,
                    },
                    &["mixed"],
                    &["concentrate", "evaporated-water"],
                ),
                node(
                    "crystallizer",
                    Unit::Crystallize {
                        temperature: Temperature(298.15),
                    },
                    &["concentrate"],
                    &["slurry"],
                ),
                node(
                    "separator",
                    Unit::Separate {
                        retained_liquid_fraction: self.retained_liquid_fraction,
                    },
                    &["slurry"],
                    &["wet-cake", "mother-liquor"],
                ),
                node(
                    "wash",
                    Unit::Wash {
                        contact_efficiency: self.wash_contact_efficiency,
                    },
                    &["wet-cake", "wash-water"],
                    &["washed-cake", "wash-effluent"],
                ),
                node(
                    "dryer",
                    Unit::Dry {
                        heater: self.dryer_heater.clone(),
                    },
                    &["washed-cake"],
                    &["product", "dryer-vapor"],
                ),
                node(
                    "purge",
                    Unit::Split {
                        purge_fraction: self.purge_fraction,
                    },
                    &["mother-liquor"],
                    &["bittern", "recycle"],
                ),
            ],
        })
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Metrics {
    pub product: MassFlow,
    pub assay: SaltAssay,
    /// Convention NaCl-equivalent product / fresh sodium as NaCl.
    /// halite_crystal_recovery separately counts only identified NaCl(s).
    pub nacl_recovery: f64,
    pub halite_crystal_recovery: f64,
    pub fuel: MassFlow,
    pub lower_heating_power_w: f64,
    pub specific_energy_j_kg: Option<f64>,
    pub co2: MassFlow,
    pub bittern: MassFlow,
    pub wastewater: MassFlow,
    pub equipment_cost: f64,
    pub fuel_cost_per_s: f64,
    pub revenue_per_s: f64,
    pub operating_margin_per_s: f64,
}
pub fn metrics(
    model: &ProcessModel,
    graph: &Flowsheet,
    state: &SteadyState,
) -> Result<Metrics, ProcessError> {
    let get = |id: &str| {
        state
            .streams
            .get(id)
            .ok_or_else(|| ProcessError::Invalid(format!("missing salt stream {id}")))
    };
    let product = get("product")?;
    let assay = salt_assay(&product.rates, &model.elements).map_err(ProcessError::Invalid)?;
    let fresh = get("fresh")?;
    let sodium = fresh
        .rates
        .element_amounts()
        .map_err(chemistry)?
        .get("Na")
        .map_or(0.0, |n| n.0);
    let nacl = product
        .rates
        .amount(&model.species("NaCl", Phase::Solid)?)
        .0;
    let mut fuel = 0.0;
    let mut lhv = 0.0;
    let mut co2 = 0.0;
    let mut fuel_cost = 0.0;
    for node in &graph.nodes {
        let rate = match &node.unit {
            Unit::Evaporate { heater, .. } | Unit::Dry { heater } => heater.fuel_kg_s,
            _ => 0.0,
        };
        fuel += rate;
        if let Some(burn) = state
            .units
            .get(&node.id)
            .and_then(|r| r.combustion.as_ref())
        {
            lhv += burn.lower_heating_power.0;
            co2 += burn.co2.0;
            fuel_cost += burn.fuel_cost_per_s;
        }
    }
    let equipment_cost = graph.nodes.iter().try_fold(0.0, |cost, node| {
        Ok::<_, ProcessError>(cost + node.dimensions.equipment_cost(model)?)
    })?;
    let product_mass = product.mass_flow(model)?.0;
    let recovered_equivalent = assay.nacl_equivalent_kg;
    let feed_equivalent = sodium * model.molar_mass("NaCl")?;
    let revenue = assay.nacl_equivalent_kg * model.parameters.product_price_per_kg;
    Ok(Metrics {
        product: MassFlow(product_mass),
        assay,
        nacl_recovery: if feed_equivalent > 0.0 {
            recovered_equivalent / feed_equivalent
        } else {
            0.0
        },
        halite_crystal_recovery: if sodium > 0.0 { nacl / sodium } else { 0.0 },
        fuel: MassFlow(fuel),
        lower_heating_power_w: lhv,
        specific_energy_j_kg: if product_mass > 0.0 {
            Some(lhv / product_mass)
        } else {
            None
        },
        co2: MassFlow(co2),
        bittern: get("bittern")?.mass_flow(model)?,
        wastewater: MassFlow(
            get("wash-effluent")?.mass_flow(model)?.0
                + get("sludge")?.mass_flow(model)?.0
                + get("early-solids")?.mass_flow(model)?.0,
        ),
        equipment_cost,
        fuel_cost_per_s: fuel_cost,
        revenue_per_s: revenue,
        operating_margin_per_s: revenue - fuel_cost - model.parameters.operating_cost_per_s,
    })
}
