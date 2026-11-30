//! HP1e-2 (docs/design/hp1e-nitric.md, docs/process/HP1e-2.md): the nitric
//! acid works' chemistry, with HP1e's core. A [`NitricTemplate`] is solved
//! once for each method, tower count and tower water temperature, per kg of
//! the product's HNO3; a day's flows are the product times it (HP1e's steps
//! are linear in the amounts when the shares stay the same).
//!
//! - Retort: dried soda nitre as pure NaNO3 [simplification, as the lead
//!   chamber's nitre pot] and the warehouse's sulfuric acid boiled down to
//!   92 % ([`concentrate`]), distilled; the retort's fumes go to the water
//!   towers; the cake is kept; a share of the acid is lost on the ground.
//! - Oxidation: ammonia and room air over platinum gauze, preheated by the
//!   gas leaving it; the water that condenses on cooling goes into the first
//!   tower with the river water.
//!
//! The towers take just enough water for the strongest acid their water
//! allows. A soda tower for the whole tail gas is solved too; the works takes
//! as much of it as its soda allows. Water colder than the cooling water is
//! chilled: the heat taken below the cooling water is the machine's load.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    GasLot, Mixture, NitreCake, NitricAcidSolution, NitricError, REFERENCE_K, Refusal, SodaLiquor,
    SodaNitre, Species, SulfuricAcid,
    absorption::{
        SodaInput, TowerInput, TowerResult, absorb, soda_tower, strength_limit, tower_efficiency,
    },
    check_elements, data_error, element_totals, molar_mass_kg,
    oxidation::{Heating, OxidationInput, oxidize},
    params::params,
    refused,
    retort::{RetortInput, distil},
    thermo::nitric_thermo,
};

pub const NITRIC_PLANT_SOURCE: &str = include_str!("../../../../data/hp/nitric-plant.toml");

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Works {
    pub cooling_water_k: f64,
    pub cooling_water_rise_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Concentration {
    pub target_mass_fraction: f64,
    pub acid_end_k: f64,
    pub vapour_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortWorks {
    pub sulfuric_per_nitrate: f64,
    pub pot_k: f64,
    pub condenser_k: f64,
    pub furnace_efficiency: f64,
    pub loss_fraction: f64,
    pub secondary_air_per_oxide: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OxidationWorks {
    pub ammonia_fraction: f64,
    pub preheat_k: f64,
    pub cooled_k: f64,
    pub secondary_air_per_ammonia: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Towers {
    pub strength_margin: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Soda {
    pub water_per_carbonate: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chiller {
    pub coefficient_of_performance: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantParams {
    pub schema_version: u32,
    pub works: Works,
    pub concentration: Concentration,
    pub retort: RetortWorks,
    pub oxidation: OxidationWorks,
    pub towers: Towers,
    pub soda: Soda,
    pub chiller: Chiller,
}

pub fn plant_params() -> Result<&'static PlantParams, NitricError> {
    static P: OnceLock<Result<PlantParams, NitricError>> = OnceLock::new();
    P.get_or_init(|| {
        let p: PlantParams = toml::from_str(NITRIC_PLANT_SOURCE).map_err(data_error)?;
        if p.schema_version != 1 {
            return Err(NitricError::Data("nitric plant schema".into()));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// How the works makes its acid (「製法」).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NitricMethod {
    /// 「硝石のレトルト」
    Retort,
    /// 「アンモニアの酸化」
    Oxidation,
}

impl NitricMethod {
    pub const ALL: [Self; 2] = [Self::Retort, Self::Oxidation];

    pub fn code(self) -> &'static str {
        match self {
            Self::Retort => "retort",
            Self::Oxidation => "oxidation",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.code() == code)
    }
}

/// The water towers: how many, and their water's temperature (whole C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantConditions {
    pub method: NitricMethod,
    pub towers: u32,
    pub water_c: u32,
}

impl PlantConditions {
    /// Within the core's ranges (1-8 towers, water 1-40 C).
    pub fn check(&self) -> Result<Self, NitricError> {
        tower_efficiency(self.towers)?;
        let a = params()?.absorption;
        let water_k = self.water_k();
        if !(a.water_minimum_k - 1e-9..=a.water_maximum_k + 1e-9).contains(&water_k) {
            return Err(refused(Refusal::TemperatureRange));
        }
        Ok(*self)
    }

    pub fn water_k(&self) -> f64 {
        f64::from(self.water_c) + 273.15
    }
}

/// Acid boiled down to the works' strength.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Concentrated {
    pub acid: SulfuricAcid,
    pub evaporated_water_mol: f64,
    /// Heat into the pans, J.
    pub heat_j: f64,
}

/// Boils `feed` (at 25 C) down to the works' strength; stronger acid is left
/// as it is.
pub fn concentrate(
    feed: &SulfuricAcid,
    elements: &ElementTable,
) -> Result<Concentrated, NitricError> {
    feed.validate()?;
    if feed.sulfuric_acid <= 0.0 {
        return Err(refused(Refusal::Input));
    }
    let c = plant_params()?.concentration;
    let water =
        feed.sulfuric_acid * molar_mass_kg("H2SO4", elements)? * (1.0 - c.target_mass_fraction)
            / c.target_mass_fraction
            / molar_mass_kg("H2O", elements)?;
    if feed.water <= water {
        return Ok(Concentrated {
            acid: *feed,
            evaporated_water_mol: 0.0,
            heat_j: 0.0,
        });
    }
    let acid = SulfuricAcid {
        sulfuric_acid: feed.sulfuric_acid,
        water,
    };
    let evaporated = feed.water - water;
    let th = nitric_thermo()?;
    let heat_j = th.sulfuric_solution(&acid, c.acid_end_k)?
        + evaporated * th.gas_molar(Species::Water, c.vapour_k)?
        - th.sulfuric_solution(feed, REFERENCE_K)?;
    Ok(Concentrated {
        acid,
        evaporated_water_mol: evaporated,
        heat_j,
    })
}

/// A soda tower taking the whole tail gas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SodaStage {
    pub carbonate_mol: f64,
    pub water_mol: f64,
    /// The gas leaving it.
    pub gas: Mixture,
    pub liquor: SodaLiquor,
    pub heat_j: f64,
}

/// The works' flows per kg of HNO3 in its product acid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitricTemplate {
    pub conditions: PlantConditions,
    /// Retort: NaNO3 and H2SO4 charged (the acid at 92 %), mol.
    pub nitre_mol: f64,
    pub sulfuric_acid_mol: f64,
    /// Retort: water in the 92 % acid charged, mol.
    pub charged_water_mol: f64,
    /// Oxidation: NH3, mol.
    pub ammonia_mol: f64,
    /// Room air drawn in (oxidation air and the towers' air).
    pub air: Mixture,
    /// River water into the towers (beside the condensate), mol.
    pub tower_water_mol: f64,
    pub tower_efficiency: f64,
    /// The product acid.
    pub product: NitricAcidSolution,
    /// The acid lost on the ground.
    pub spill: NitricAcidSolution,
    /// Retort: the nitre cake.
    pub cake: NitreCake,
    /// The gas leaving the water towers.
    pub tail: Mixture,
    pub soda: Option<SodaStage>,
    /// Retort pot heat, J.
    pub pot_heat_j: f64,
    /// Oxidation: the gauze's temperature, K, and the preheat it gives back.
    pub gauze_k: Option<f64>,
    pub preheat_heat_j: f64,
    /// Heat the water towers give off, J.
    pub tower_heat_j: f64,
    /// Heat to the cooling water, J (the soda tower's apart).
    pub cooling_heat_j: f64,
    /// Heat a refrigerating machine takes below the cooling water, J.
    pub chiller_heat_j: f64,
}

impl NitricTemplate {
    /// Mass fraction of HNO3 in the product acid.
    pub fn product_strength(&self, elements: &ElementTable) -> Result<f64, NitricError> {
        self.product.mass_fraction(elements)
    }

    /// NO, NO2 and N2O4 in a gas, kg.
    pub fn oxides_kg(gas: &Mixture, elements: &ElementTable) -> Result<f64, NitricError> {
        Mixture::of(&[
            (Species::NitricOxide, gas.nitric_oxide),
            (Species::NitrogenDioxide, gas.nitrogen_dioxide),
            (Species::DinitrogenTetroxide, gas.dinitrogen_tetroxide),
        ])
        .mass_kg(elements)
    }
}

/// The least river water (beside `base`, which is there already) that keeps
/// the towers' acid within the strength the water allows.
fn water_for_towers(
    gas: &GasLot,
    air_mol: f64,
    conditions: &PlantConditions,
    base: f64,
    elements: &ElementTable,
) -> Result<(f64, TowerResult), NitricError> {
    let water_k = conditions.water_k();
    let limit = strength_limit(water_k)? - plant_params()?.towers.strength_margin;
    let attempt = |extra: f64| -> Result<Option<TowerResult>, NitricError> {
        match absorb(
            &TowerInput {
                gas: gas.clone(),
                secondary_air_mol: air_mol,
                towers: conditions.towers,
                absorbent: NitricAcidSolution {
                    nitric_acid: 0.0,
                    water: base + extra,
                },
                water_k,
            },
            elements,
        ) {
            Ok(r) if r.acid_mass_fraction <= limit => Ok(Some(r)),
            Ok(_) | Err(NitricError::Refused(Refusal::AcidTooStrong)) => Ok(None),
            Err(e) => Err(e),
        }
    };
    if base > 0.0
        && let Some(r) = attempt(0.0)?
    {
        return Ok((0.0, r));
    }
    let mut high = gas.amounts.total().max(1.0);
    let mut found = None;
    for _ in 0..60 {
        if let Some(r) = attempt(high)? {
            found = Some(r);
            break;
        }
        high *= 2.0;
    }
    let mut best = found.ok_or(refused(Refusal::NotConverged))?;
    let mut low = 0.0;
    for _ in 0..200 {
        let mid = 0.5 * (low + high);
        if high - low <= 1e-12 * high {
            break;
        }
        match attempt(mid)? {
            Some(r) => {
                high = mid;
                best = r;
            }
            None => low = mid,
        }
    }
    Ok((high, best))
}

/// A soda tower taking all that can pair of the tail gas; None when nothing
/// can.
fn soda_stage(
    tail: &Mixture,
    tail_k: f64,
    elements: &ElementTable,
) -> Result<Option<SodaStage>, NitricError> {
    let dioxide = tail.nitrogen_dioxide + 2.0 * tail.dinitrogen_tetroxide;
    if dioxide <= 1e-12 {
        return Ok(None);
    }
    let pairs = tail.nitric_oxide.min(dioxide);
    let carbonate = pairs + 0.5 * (dioxide - pairs);
    let water = carbonate * plant_params()?.soda.water_per_carbonate;
    let result = soda_tower(
        &SodaInput {
            gas: GasLot {
                amounts: *tail,
                temperature_k: tail_k,
            },
            liquor: SodaLiquor {
                sodium_carbonate: carbonate,
                water,
                ..SodaLiquor::default()
            },
            liquor_k: tail_k,
        },
        elements,
    )?;
    Ok(Some(SodaStage {
        carbonate_mol: carbonate,
        water_mol: water,
        gas: result.gas.amounts,
        liquor: result.liquor,
        heat_j: result.cooling_heat_j,
    }))
}

/// The share of the ammonia that becomes nitrogen oxides at the works'
/// oxidation conditions (a lead chamber's ammonia burner uses the same).
pub fn oxidation_yield() -> Result<f64, NitricError> {
    static Y: OnceLock<Result<f64, NitricError>> = OnceLock::new();
    Y.get_or_init(|| {
        let elements = ElementTable::builtin().map_err(data_error)?;
        let o = plant_params()?.oxidation;
        let burnt = oxidize(
            &OxidationInput {
                ammonia_mol: BASIS_MOL,
                air_mol: BASIS_MOL * (1.0 - o.ammonia_fraction) / o.ammonia_fraction,
                heating: Heating::Preheated {
                    feed_k: o.preheat_k,
                },
                cooled_k: o.cooled_k,
            },
            &elements,
        )?;
        Ok(burnt.yield_to_nitric_oxide)
    })
    .clone()
}

struct Basis {
    nitre_mol: f64,
    sulfuric_acid_mol: f64,
    charged_water_mol: f64,
    ammonia_mol: f64,
    air: Mixture,
    tower_water_mol: f64,
    /// The towers' feed water, the condensate included, mol.
    absorbent_mol: f64,
    towers: TowerResult,
    product: NitricAcidSolution,
    spill: NitricAcidSolution,
    cake: NitreCake,
    pot_heat_j: f64,
    gauze_k: Option<f64>,
    preheat_heat_j: f64,
    /// Heat to the cooling water before the towers, J.
    cooling_before_j: f64,
}

/// Mol of NaNO3 (retort) or NH3 (oxidation) the template is solved for.
const BASIS_MOL: f64 = 1000.0;

fn retort_basis(
    conditions: &PlantConditions,
    elements: &ElementTable,
) -> Result<Basis, NitricError> {
    let p = plant_params()?;
    let r = p.retort;
    let target = p.concentration.target_mass_fraction;
    let sulfuric = r.sulfuric_per_nitrate * BASIS_MOL;
    let charged_water = sulfuric * molar_mass_kg("H2SO4", elements)? * (1.0 - target)
        / target
        / molar_mass_kg("H2O", elements)?;
    let distilled = distil(
        &RetortInput {
            nitre: SodaNitre {
                sodium_nitrate: BASIS_MOL,
                ..SodaNitre::default()
            },
            acid: SulfuricAcid {
                sulfuric_acid: sulfuric,
                water: charged_water,
            },
            charge_k: REFERENCE_K,
            pot_k: r.pot_k,
            condenser_k: r.condenser_k,
        },
        elements,
    )?;
    let air_mol = r.secondary_air_per_oxide * distilled.off_gas.nitrogen_oxide_n();
    let (water, towers) = water_for_towers(
        &GasLot {
            amounts: distilled.off_gas,
            temperature_k: r.condenser_k,
        },
        air_mol,
        conditions,
        0.0,
        elements,
    )?;
    let made = distilled.distillate.plus(&towers.acid);
    Ok(Basis {
        nitre_mol: BASIS_MOL,
        sulfuric_acid_mol: sulfuric,
        charged_water_mol: charged_water,
        ammonia_mol: 0.0,
        air: super::oxidation::air(air_mol)?,
        tower_water_mol: water,
        absorbent_mol: water,
        towers,
        product: made.scaled(1.0 - r.loss_fraction),
        spill: made.scaled(r.loss_fraction),
        cake: distilled.cake,
        pot_heat_j: distilled.pot_heat_j,
        gauze_k: None,
        preheat_heat_j: 0.0,
        cooling_before_j: distilled.condenser_heat_j,
    })
}

fn oxidation_basis(
    conditions: &PlantConditions,
    elements: &ElementTable,
) -> Result<Basis, NitricError> {
    let o = plant_params()?.oxidation;
    let air_mol = BASIS_MOL * (1.0 - o.ammonia_fraction) / o.ammonia_fraction;
    let burnt = oxidize(
        &OxidationInput {
            ammonia_mol: BASIS_MOL,
            air_mol,
            heating: Heating::Preheated {
                feed_k: o.preheat_k,
            },
            cooled_k: o.cooled_k,
        },
        elements,
    )?;
    let secondary = o.secondary_air_per_ammonia * BASIS_MOL;
    let condensate = burnt.condensed_water_mol;
    let (water, towers) = water_for_towers(
        &GasLot {
            amounts: burnt.gas,
            temperature_k: o.cooled_k,
        },
        secondary,
        conditions,
        condensate,
        elements,
    )?;
    Ok(Basis {
        nitre_mol: 0.0,
        sulfuric_acid_mol: 0.0,
        charged_water_mol: 0.0,
        ammonia_mol: BASIS_MOL,
        air: super::oxidation::air(air_mol + secondary)?,
        tower_water_mol: water,
        absorbent_mol: water + condensate,
        product: towers.acid,
        towers,
        spill: NitricAcidSolution::default(),
        cake: NitreCake::default(),
        pot_heat_j: 0.0,
        gauze_k: Some(burnt.gauze_k),
        preheat_heat_j: burnt.preheat_heat_j,
        // The gas gives up its heat to the feed (the preheat) and then to
        // the cooling water.
        cooling_before_j: burnt.cooling_heat_j - burnt.preheat_heat_j,
    })
}

fn solve_template(conditions: PlantConditions) -> Result<NitricTemplate, NitricError> {
    let elements = ElementTable::builtin().map_err(data_error)?;
    let p = plant_params()?;
    let basis = match conditions.method {
        NitricMethod::Retort => retort_basis(&conditions, &elements)?,
        NitricMethod::Oxidation => oxidation_basis(&conditions, &elements)?,
    };
    let water_k = conditions.water_k();
    let tail = basis.towers.tail.amounts;
    let soda = soda_stage(&tail, water_k, &elements)?;
    // Colder than the cooling water: the towers' heat and the cooling of
    // their feed water below it fall on the refrigerating machine.
    let chilled = water_k < p.works.cooling_water_k - 1e-9;
    let chiller_heat_j = if chilled {
        let th = nitric_thermo()?;
        basis.towers.cooling_heat_j
            + basis.absorbent_mol
                * (th.liquid_water_molar(p.works.cooling_water_k)?
                    - th.liquid_water_molar(water_k)?)
    } else {
        0.0
    };
    let cooling_heat_j = basis.cooling_before_j
        + if chilled {
            0.0
        } else {
            basis.towers.cooling_heat_j
        };
    // The whole works keeps the elements, with and without the soda tower.
    let mut inputs = vec![
        element_totals(
            &[
                ("NaNO3", basis.nitre_mol),
                ("H2SO4", basis.sulfuric_acid_mol),
                ("H2O", basis.charged_water_mol + basis.tower_water_mol),
                ("NH3", basis.ammonia_mol),
            ],
            &elements,
        )?,
        basis.air.element_mol(&elements)?,
    ];
    let mut outputs = vec![
        basis.product.element_mol(&elements)?,
        basis.spill.element_mol(&elements)?,
        basis.cake.element_mol(&elements)?,
    ];
    match &soda {
        Some(s) => {
            inputs.push(element_totals(
                &[("Na2CO3", s.carbonate_mol), ("H2O", s.water_mol)],
                &elements,
            )?);
            outputs.push(s.gas.element_mol(&elements)?);
            outputs.push(s.liquor.element_mol(&elements)?);
        }
        None => outputs.push(tail.element_mol(&elements)?),
    }
    check_elements(&inputs, &outputs, "nitric acid works")?;
    let per_kg = 1.0 / (basis.product.nitric_acid * molar_mass_kg("HNO3", &elements)?);
    Ok(NitricTemplate {
        conditions,
        nitre_mol: basis.nitre_mol * per_kg,
        sulfuric_acid_mol: basis.sulfuric_acid_mol * per_kg,
        charged_water_mol: basis.charged_water_mol * per_kg,
        ammonia_mol: basis.ammonia_mol * per_kg,
        air: basis.air.scaled(per_kg),
        tower_water_mol: basis.tower_water_mol * per_kg,
        tower_efficiency: basis.towers.efficiency,
        product: basis.product.scaled(per_kg),
        spill: basis.spill.scaled(per_kg),
        cake: basis.cake.scaled(per_kg),
        tail: tail.scaled(per_kg),
        soda: soda.map(|s| SodaStage {
            carbonate_mol: s.carbonate_mol * per_kg,
            water_mol: s.water_mol * per_kg,
            gas: s.gas.scaled(per_kg),
            liquor: s.liquor.scaled(per_kg),
            heat_j: s.heat_j * per_kg,
        }),
        pot_heat_j: basis.pot_heat_j * per_kg,
        gauze_k: basis.gauze_k,
        preheat_heat_j: basis.preheat_heat_j * per_kg,
        tower_heat_j: basis.towers.cooling_heat_j * per_kg,
        cooling_heat_j: cooling_heat_j * per_kg,
        chiller_heat_j: chiller_heat_j * per_kg,
    })
}

/// The works' template, solved once for each set of conditions.
pub fn template(conditions: PlantConditions) -> Result<Arc<NitricTemplate>, NitricError> {
    type Cache = Mutex<BTreeMap<PlantConditions, Arc<NitricTemplate>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let conditions = conditions.check()?;
    let cache = CACHE.get_or_init(Cache::default);
    if let Some(found) = cache.lock().ok().and_then(|m| m.get(&conditions).cloned()) {
        return Ok(found);
    }
    let solved = Arc::new(solve_template(conditions)?);
    if let Ok(mut m) = cache.lock() {
        m.insert(conditions, solved.clone());
    }
    Ok(solved)
}
