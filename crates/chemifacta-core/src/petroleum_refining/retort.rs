//! Retorting oil shale or cannel coal as the Scottish works did (Redwood II
//! pp.100 and 105): one passage of a day, the oil driven off near 900 F and
//! steam blown through the hotter foot. There is no temperature to choose.
//!
//! What the rock can give is its own (PET1b): the oil a retort wins, with the
//! set composition of retort oil, and the ammonia, counted from the sulfate
//! it would make. Of the organic matter left, part of the oxygen leaves as
//! water and part of the carbon stays in the spent shale [provisional]; the
//! rest is permanent gas and loss. A rock too poor in an element for its
//! stated yields is refused. Cannel coal is retorted the same way
//! [analogy].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    Class, Cut, Heat, OilOrigin, Part, PetroleumLot, REFERENCE_K, RefineError, audit, data,
    refused, require, stock, totals,
};
use crate::{
    element::ElementTable,
    metallurgy::lot::{Component, Lot, species_molar_mass_formula},
};

pub const LIQUOR_RECORD: &str = "material.retort_liquor";
pub const GAS_RECORD: &str = "material.shale_retort_gas";
pub const SPENT_SHALE_RECORD: &str = "material.spent_shale";
pub const MINERAL_RECORD: &str = "material.organic_bed_mineral_matter";
pub const OIL_SHALE_RECORD: &str = "material.oil_shale";
pub const CANNEL_RECORD: &str = "material.cannel_coal";

/// An imperial gallon of water, kg, and a long ton, kg.
const IMPERIAL_GALLON_WATER_KG: f64 = 4.546_09;
const LONG_TON_KG: f64 = 1_016.046_908_8;

/// What a retort can win from the rock of one bed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RockGround {
    pub kind: OilOrigin,
    pub oil_l_per_t: u32,
    pub ammonium_sulfate_g_per_t: u32,
}

/// A parcel of oil shale or cannel coal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RockSample {
    pub lot: Lot,
    pub ground: RockGround,
}

/// The ledger record of the rock of an organic bed.
pub fn rock_record(kind: OilOrigin) -> Result<&'static str, RefineError> {
    match kind {
        OilOrigin::Shale => Ok(OIL_SHALE_RECORD),
        OilOrigin::Cannel => Ok(CANNEL_RECORD),
        _ => refused("not_rock"),
    }
}

fn elements() -> Result<ElementTable, RefineError> {
    ElementTable::builtin().map_err(|e| RefineError::Data(e.to_string()))
}

fn data_error(e: crate::metallurgy::Error) -> RefineError {
    RefineError::Data(e.to_string())
}

impl RockSample {
    /// A rock of `kg` with these mineral and organic mass fractions.
    pub fn new(
        ground: RockGround,
        origin: &str,
        kg: f64,
        mineral_fraction: f64,
        organic: &BTreeMap<String, f64>,
    ) -> Result<Self, RefineError> {
        let record = rock_record(ground.kind)?;
        let sample = Self {
            lot: Lot::new(
                record,
                origin,
                vec![
                    Component::Matrix {
                        record: record.into(),
                        mass_kg: kg * (1.0 - mineral_fraction),
                        mass_fractions: organic.clone(),
                    },
                    Component::Unresolved {
                        record: MINERAL_RECORD.into(),
                        mass_kg: kg * mineral_fraction,
                    },
                ],
            ),
            ground,
        };
        sample.validate(&elements()?)?;
        Ok(sample)
    }

    pub fn mass_kg(&self, table: &ElementTable) -> Result<f64, RefineError> {
        self.lot.mass_kg(table).map_err(data_error)
    }

    /// `(organic matter, its mass fractions, mineral matter)`.
    fn make_up(&self) -> Result<(f64, &BTreeMap<String, f64>, f64), RefineError> {
        let record = rock_record(self.ground.kind)?;
        match self.lot.components.as_slice() {
            [
                Component::Matrix {
                    record: organic_record,
                    mass_kg,
                    mass_fractions,
                },
                Component::Unresolved {
                    record: mineral_record,
                    mass_kg: mineral_kg,
                },
            ] if organic_record == record && mineral_record == MINERAL_RECORD => {
                Ok((*mass_kg, mass_fractions, *mineral_kg))
            }
            _ => refused("not_rock"),
        }
    }

    pub fn validate(&self, table: &ElementTable) -> Result<(), RefineError> {
        self.lot.validate(table).map_err(data_error)?;
        require(
            self.lot.material == rock_record(self.ground.kind)?,
            "not_rock",
        )?;
        self.make_up().map(|_| ())
    }

    /// Cut off `kg` for a charge: `(charge, the rest)`.
    pub fn take_kg(&self, kg: f64, table: &ElementTable) -> Result<(Self, Self), RefineError> {
        let mass = self.mass_kg(table)?;
        require(kg.is_finite() && kg > 0.0 && kg <= mass + 1e-6, "short")?;
        let fraction = (kg / mass).min(1.0);
        let (taken, rest) = self.lot.split(fraction).map_err(data_error)?;
        Ok((
            Self {
                lot: taken,
                ground: self.ground,
            },
            Self {
                lot: rest,
                ground: self.ground,
            },
        ))
    }
}

/// A sample brought to the bench: crude oil of one of PET1b's families, the
/// rock of an organic bed, or the refiner's own sulphuric acid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PetroleumSample {
    Crude {
        origin: OilOrigin,
        mass_kg: f64,
        fractions: BTreeMap<String, f64>,
    },
    Rock(Box<RockSample>),
    Acid {
        h2so4_kg: f64,
        water_kg: f64,
    },
}

/// Steam water per kg of rock: the middle of the Scottish figures
/// (imperial gallons a long ton).
pub fn steam_kg_per_kg_rock() -> Result<f64, RefineError> {
    let [low, high] = data::sourced()?.retort.steam_gallons_per_ton;
    Ok((low + high) / 2.0 * IMPERIAL_GALLON_WATER_KG / LONG_TON_KG)
}

fn fahrenheit_k(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0 + 273.15
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortRun {
    /// The rock that went in.
    pub charge: RockSample,
    pub oil: PetroleumLot,
    /// Ammonia liquor: the condensed steam, the water of the rock and the
    /// ammonia.
    pub liquor: PetroleumLot,
    pub spent: Lot,
    pub vent: PetroleumLot,
    pub water_used: PetroleumLot,
    pub water_left: PetroleumLot,
    pub heat: Heat,
}

/// Retort `charge`, blowing in steam from `water`.
pub fn retort(charge: &RockSample, water: &PetroleumLot) -> Result<RetortRun, RefineError> {
    let table = elements()?;
    let s = data::settings()?;
    let source = &data::sourced()?.retort;
    charge.validate(&table)?;
    let (organic_kg, fractions, mineral_kg) = charge.make_up()?;
    let charge_kg = organic_kg + mineral_kg;
    let [low, high] = s.retort.charge_range_kg;
    require(
        charge_kg >= low - 1e-9 && charge_kg <= high + 1e-9,
        "charge_range",
    )?;
    require(
        water.parts.is_empty() && water.chemicals_kg.keys().all(|f| f == "H2O"),
        "not_water",
    )?;
    let steam_kg = steam_kg_per_kg_rock()? * charge_kg;
    require(water.mass_kg() >= steam_kg - 1e-9, "water_short")?;
    let (water_used, water_left) = water.take_kg(steam_kg)?;

    let atom = |symbol: &str| species_molar_mass_formula(symbol, &table).map_err(data_error);
    let mut left: BTreeMap<String, f64> = fractions
        .iter()
        .map(|(e, x)| (e.clone(), x * organic_kg))
        .collect();
    let take = |left: &mut BTreeMap<String, f64>, e: &str, kg: f64| {
        let have = left.entry(e.to_owned()).or_default();
        if kg > *have + 1e-12 * organic_kg {
            return refused("rock_yield");
        }
        *have = (*have - kg).max(0.0);
        Ok(())
    };

    // The oil: litres a tonne of rock.
    let charge_t = charge_kg / 1000.0;
    let oil_kg = f64::from(charge.ground.oil_l_per_t) * charge_t * s.retort_oil_volume.kg_per_l;
    require(oil_kg > 0.0, "rock_yield")?;
    let mut oil_elements = BTreeMap::new();
    for (e, x) in &s.composition.retort_oil {
        take(&mut left, e, x * oil_kg)?;
        oil_elements.insert(e.clone(), x * oil_kg);
    }

    // The ammonia, from the sulfate it would make: (NH4)2SO4 -> 2 NH3.
    let sulfate_kg = f64::from(charge.ground.ammonium_sulfate_g_per_t) * charge_t / 1000.0;
    let nh3_mol = 2.0 * sulfate_kg / atom("N2H8SO4")?;
    let nh3_kg = nh3_mol * atom("NH3")?;
    take(&mut left, "N", nh3_mol * atom("N")?)?;
    take(&mut left, "H", 3.0 * nh3_mol * atom("H")?)?;

    // Water out of the rock's own oxygen, held down by its hydrogen.
    let have = |left: &BTreeMap<String, f64>, e: &str| left.get(e).copied().unwrap_or(0.0);
    let from_oxygen = s.retort.water_oxygen_share * have(&left, "O") / atom("O")?;
    let from_hydrogen = have(&left, "H") / (2.0 * atom("H")?);
    let water_mol = from_oxygen.min(from_hydrogen);
    take(&mut left, "O", water_mol * atom("O")?)?;
    take(&mut left, "H", 2.0 * water_mol * atom("H")?)?;
    let rock_water_kg = water_mol * atom("H2O")?;

    let fixed_carbon_kg = s.retort.fixed_carbon_share * have(&left, "C");
    take(&mut left, "C", fixed_carbon_kg)?;

    let origin = charge.ground.kind;
    let mut oil = PetroleumLot::new(stock::RETORT_OIL_RECORD);
    oil.parts = stock::decompose(origin, &oil_elements)?;
    let mut liquor = PetroleumLot::new(LIQUOR_RECORD);
    liquor.add_chemical("H2O", water_used.chemical_kg("H2O") + rock_water_kg);
    liquor.add_chemical("NH3", nh3_kg);
    let mut vent = PetroleumLot::new(GAS_RECORD);
    left.retain(|_, kg| *kg > 0.0);
    vent.add_part(Part {
        origin,
        cut: Cut::Gas,
        class: Class::Oil,
        cracked: false,
        elements_kg: left,
    });
    let mut components = Vec::new();
    if fixed_carbon_kg > 0.0 {
        components.push(Component::Matrix {
            record: SPENT_SHALE_RECORD.into(),
            mass_kg: fixed_carbon_kg,
            mass_fractions: [("C".to_owned(), 1.0)].into(),
        });
    }
    components.push(Component::Unresolved {
        record: MINERAL_RECORD.into(),
        mass_kg: mineral_kg,
    });
    let spent = Lot::new(SPENT_SHALE_RECORD, &charge.lot.origin, components);

    // Heat: the vapours leave near the oil temperature and are condensed to
    // 298.15 K; the spent shale leaves the steam stage hot.
    let h = &s.heat;
    let oil_k = fahrenheit_k(source.oil_temperature_f);
    let foot_k = fahrenheit_k(source.steam_temperature_f);
    let steam_total = liquor.chemical_kg("H2O");
    let condenser = 1000.0
        * (oil_kg
            * (h.oil_heat_capacity_kj_per_kg_k * (oil_k - REFERENCE_K)
                + h.retort_oil_latent_kj_per_kg)
            + steam_total
                * (h.water_heat_capacity_kj_per_kg_k * (373.15 - REFERENCE_K)
                    + h.water_latent_kj_per_kg
                    + h.steam_heat_capacity_kj_per_kg_k * (oil_k - 373.15)));
    let spent_kg = fixed_carbon_kg + mineral_kg;
    let held = 1000.0
        * (spent_kg * h.rock_heat_capacity_kj_per_kg_k * (foot_k - REFERENCE_K)
            + (vent.mass_kg() + nh3_kg) * h.gas_heat_capacity_kj_per_kg_k * (oil_k - REFERENCE_K));

    audit(
        &totals(&[&water_used], &[&charge.lot], &table)?,
        &totals(&[&oil, &liquor, &vent], &[&spent], &table)?,
    )?;
    Ok(RetortRun {
        charge: charge.clone(),
        oil,
        liquor,
        spent,
        vent,
        water_used,
        water_left,
        heat: Heat::of(condenser, held),
    })
}

/// Bench time of a retort run, s: the sourced passage and setting up.
pub fn retort_seconds() -> Result<f64, RefineError> {
    Ok(data::sourced()?.retort.passage_hours * 3600.0 + data::settings()?.time.still_setup_s)
}
