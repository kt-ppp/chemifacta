//! HP1f-1: synthesis gas from coke for the ammonia synthesis
//! (docs/process/HP1f-1.md):
//! - water gas and producer gas from blow-and-run generators, with the gas
//!   composition of the sources and the steam, air and coke from the element
//!   balance ([`generate`]);
//! - the carbon monoxide shift on one adiabatic iron-chromium bed reaching
//!   equilibrium at its exit temperature ([`shift`]);
//! - carbon dioxide washed out with water under pressure, countercurrent, the
//!   other gases dissolving by Henry's law ([`scrub`]);
//! - the last carbon monoxide taken up by ammoniacal cuprous formate liquor
//!   under pressure and given off again by warming it ([`copper_wash`],
//!   [`regenerate`]).
//!
//! The last carbon dioxide and the water go to the high-pressure bench's
//! caustic soda dryer. Source values are ledger properties (IDs starting
//! "coalgas."); model constants are `data/hp/hp1f.toml`. Outside a range the
//! step is refused. Every step conserves elements.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    ledger::Ledger,
    metallurgy::{
        lot::{Component, Lot},
        thermo::Species,
    },
};

use super::{
    ATM_PA, GAS_CONSTANT, Gas, GasCharge, Gases, HpError, Refusal, STP_MOLAR_VOLUME_M3,
    add_elements, check_elements, data_error, molar_mass_kg,
    params::params as hp_params,
    positive,
    purification::{dry_air, saturated_water_mol},
    refused,
    thermo::{nasa_slug, property, thermo},
};

pub const HP1F_SOURCE: &str = include_str!("../../../../data/hp/hp1f.toml");

const FOOT3_M3: f64 = 0.028_316_846_592;
const POUND_KG: f64 = 0.453_592_37;
const MMHG_PA: f64 = 133.322_387_415;
/// Zero of the Celsius scale.
const CELSIUS_ZERO_K: f64 = 273.15;
/// [simplification] water density in the wash, kg/m^3.
const WATER_KG_PER_M3: f64 = 1000.0;

/// Ledger records of the bench's lots.
pub const COKE_RECORD: &str = "material.coke";
pub const LIQUOR_RECORD: &str = "material.ammoniacal_copper_liquor";
pub const COAL_ASH_RECORD: &str = "material.coal_ash";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalParams {
    pub schema_version: u32,
    pub generator: GeneratorParams,
    pub shift: ShiftParams,
    pub scrub: ScrubParams,
    pub copper: CopperParams,
    pub synthesis: SynthesisLimits,
    pub bench: CoalBench,
    pub trace_analysis: TraceAnalysisParams,
    pub timing: CoalTiming,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratorParams {
    pub steam_per_decomposed: f64,
    pub table_gas_temperature_k: f64,
    pub table_gas_pressure_pa: f64,
    pub table_coke_carbon_fraction: f64,
    pub producer_hydrogen: f64,
    pub producer_carbon_monoxide: f64,
    pub producer_carbon_dioxide: f64,
    pub producer_ash_carbon_loss: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShiftParams {
    pub minimum_inlet_k: f64,
    pub maximum_inlet_k: f64,
    pub maximum_outlet_k: f64,
    pub minimum_steam_per_dry_gas: f64,
    pub maximum_steam_per_dry_gas: f64,
    pub steam_recovery: f64,
    pub catalyst_life_years: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScrubParams {
    pub stages: u32,
    pub minimum_pressure_pa: f64,
    pub maximum_pressure_pa: f64,
    pub minimum_water_k: f64,
    pub maximum_water_k: f64,
    pub hydrogen_nitrogen_loss_factor: f64,
    pub compressor_isothermal_efficiency: f64,
    pub pump_efficiency: f64,
    pub turbine_recovery: f64,
    pub works_residual_carbon_dioxide: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopperParams {
    pub ln_k_a: f64,
    pub ln_k_b_k: f64,
    pub minimum_wash_k: f64,
    pub maximum_wash_k: f64,
    pub minimum_wash_pressure_pa: f64,
    pub minimum_regeneration_k: f64,
    pub maximum_regeneration_k: f64,
    pub regeneration_pressure_pa: f64,
    pub heat_recovery: f64,
    pub gas_loss_fraction: f64,
    pub ammonia_loss_kg_per_t_ammonia: f64,
    pub water_mol_per_litre: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SynthesisLimits {
    pub maximum_carbon_monoxide_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalBench {
    pub coke_kg: f64,
    pub coke_carbon: f64,
    pub coke_hydrogen: f64,
    pub coke_oxygen: f64,
    pub coke_nitrogen: f64,
    pub coke_sulfur: f64,
    pub coke_ash: f64,
    pub copper_liquor_l: f64,
    pub water_kg: f64,
    pub caustic_soda_kg: f64,
    pub maximum_coke_kg: f64,
}

/// The analyses of carbon monoxide (Greenwood 1919 pp.254-255).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceAnalysisParams {
    /// The standard barium hydroxide that takes up the CO2, m^3 and mol/m^3.
    pub baryta_m3: f64,
    pub baryta_mol_per_m3: f64,
    /// The standard hydrochloric acid of the back titration, mol/m^3.
    pub acid_mol_per_m3: f64,
    /// The iodine pentoxide method's accuracy, mole fraction.
    pub accuracy_fraction: f64,
    /// The cuprous chloride absorption's useful lower limit, mole fraction.
    pub cuprous_lower_limit_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalTiming {
    pub water_gas_s: f64,
    pub producer_gas_s: f64,
    pub shift_s: f64,
    pub scrub_s: f64,
    pub copper_wash_s: f64,
    pub regenerate_s: f64,
    pub coal_analysis_s: f64,
    pub carbon_monoxide_s: f64,
}

pub fn params() -> Result<&'static CoalParams, HpError> {
    static P: OnceLock<Result<CoalParams, HpError>> = OnceLock::new();
    P.get_or_init(|| {
        let p: CoalParams = toml::from_str(HP1F_SOURCE).map_err(data_error)?;
        if p.schema_version != 1 || p.scrub.stages == 0 {
            return Err(data_error("hp1f.toml"));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The ledger tables the module reads.
#[derive(Debug)]
struct Tables {
    /// Dry water gas, mole fractions (H2, CO, CO2, N2 with Ar, CH4).
    water_gas: [f64; 5],
    /// Mol of coke carbon (of the table's coke) per mol of water gas.
    water_gas_carbon: f64,
    /// (t K, K Pa per mole fraction) rows per dissolving gas.
    henry: BTreeMap<Gas, Vec<(f64, f64)>>,
    /// CO2 solubility over Henry's law: (t K, [(p_CO2 Pa, ratio)]).
    co2_ratio: Vec<(f64, Vec<(f64, f64)>)>,
    /// Mol per litre of Cu, HCOOH and NH3 in the copper liquor.
    liquor: [f64; 3],
}

pub(crate) fn rows<const N: usize>(ledger: &Ledger, id: &str) -> Result<Vec<[f64; N]>, HpError> {
    let v = property(ledger, id)?;
    if v.is_empty() || !v.len().is_multiple_of(N) {
        return Err(HpError::Data(format!("{id}: row length")));
    }
    Ok(v.as_chunks::<N>().0.to_vec())
}

fn load_tables() -> Result<Tables, HpError> {
    let ledger = Ledger::builtin().map_err(data_error)?;
    let elements = ElementTable::builtin().map_err(data_error)?;
    let g = &params()?.generator;
    let w = property(&ledger, "coalgas.greenwood1919.water_gas.composition")?;
    if w.len() != 5 {
        return Err(data_error("water gas composition"));
    }
    let sum: f64 = w.iter().sum();
    let water_gas = [w[0] / sum, w[1] / sum, w[2] / sum, w[3] / sum, w[4] / sum];
    // The largest plant of Greenwood's Table 22.
    let coke = rows::<2>(&ledger, "coalgas.greenwood1919.water_gas.coke")?;
    let [gas_ft3, coke_lb] = coke[coke.len() - 1];
    let gas_stp_m3 = gas_ft3
        * FOOT3_M3
        * (CELSIUS_ZERO_K / g.table_gas_temperature_k)
        * (g.table_gas_pressure_pa / ATM_PA);
    let carbon_kg_per_stp_m3 = coke_lb * POUND_KG * g.table_coke_carbon_fraction / gas_stp_m3;
    let water_gas_carbon =
        carbon_kg_per_stp_m3 / molar_mass_kg("C", &elements)? * STP_MOLAR_VOLUME_M3;
    let mut henry = BTreeMap::new();
    for (gas, slug) in [
        (Gas::CarbonDioxide, "carbon_dioxide"),
        (Gas::Hydrogen, "hydrogen"),
        (Gas::Nitrogen, "nitrogen"),
        (Gas::CarbonMonoxide, "carbon_monoxide"),
        (Gas::Methane, "methane"),
    ] {
        let list: Vec<(f64, f64)> = rows::<2>(&ledger, &format!("coalgas.ict3.henry.{slug}"))?
            .into_iter()
            .map(|[t, k]| (t + CELSIUS_ZERO_K, k * MMHG_PA))
            .collect();
        henry.insert(gas, list);
    }
    // The Ordnance table: cubic feet of CO2 at 60 F and 30 inHg per cubic
    // foot of water, at the CO2 partial pressure.
    let table = rows::<3>(&ledger, "coalgas.ordnance1922.carbon_dioxide.solubility")?;
    let water_mol_per_m3 = WATER_KG_PER_M3 / molar_mass_kg("H2O", &elements)?;
    let gas_mol_per_m3 = g.table_gas_pressure_pa / (GAS_CONSTANT * g.table_gas_temperature_k);
    let mut co2_ratio: Vec<(f64, Vec<(f64, f64)>)> = Vec::new();
    for [t_c, p_atm, volumes] in table {
        let t = t_c + CELSIUS_ZERO_K;
        let dissolved = volumes * gas_mol_per_m3;
        let x = dissolved / (dissolved + water_mol_per_m3);
        let pressure = p_atm * ATM_PA;
        let henry_x = pressure / interpolate_ln(&henry[&Gas::CarbonDioxide], t)?;
        match co2_ratio.last_mut() {
            Some((at, list)) if (*at - t).abs() < 1e-9 => list.push((pressure, x / henry_x)),
            _ => co2_ratio.push((t, vec![(pressure, x / henry_x)])),
        }
    }
    let c = property(&ledger, "coalgas.ict3.copper_liquor.composition")?;
    if c.len() != 3 {
        return Err(data_error("liquor composition"));
    }
    Ok(Tables {
        water_gas,
        water_gas_carbon,
        henry,
        co2_ratio,
        liquor: [c[0], c[1], c[2]],
    })
}

fn tables() -> Result<&'static Tables, HpError> {
    static T: OnceLock<Result<Tables, HpError>> = OnceLock::new();
    T.get_or_init(load_tables).as_ref().map_err(Clone::clone)
}

/// ln of the value linear in T between rows (t, value), within the rows.
pub(crate) fn interpolate_ln(rows: &[(f64, f64)], t: f64) -> Result<f64, HpError> {
    let inside = rows
        .first()
        .zip(rows.last())
        .is_some_and(|(a, b)| t >= a.0 - 1e-9 && t <= b.0 + 1e-9);
    if !inside {
        return Err(refused(Refusal::TemperatureRange));
    }
    let pair = rows
        .windows(2)
        .find(|w| t <= w[1].0 + 1e-9)
        .ok_or_else(|| data_error("table rows"))?;
    let ((t0, v0), (t1, v1)) = (pair[0], pair[1]);
    let u = (t - t0) / (t1 - t0);
    Ok((v0.ln() + u * (v1.ln() - v0.ln())).exp())
}

/// The element table, parsed once (the works solve their templates often).
pub(crate) fn element_table() -> Result<&'static ElementTable, HpError> {
    static E: OnceLock<Result<ElementTable, HpError>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(data_error))
        .as_ref()
        .map_err(Clone::clone)
}

fn total_dry(gas: &Gases) -> f64 {
    gas.total() - gas.water
}

/// Mol of dry water gas per mol of coke carbon, and mol of that carbon
/// going into the gas, for the checks and the works.
pub fn water_gas_carbon_per_mol() -> Result<f64, HpError> {
    Ok(tables()?.water_gas_carbon)
}

// ---- Coke ----

/// A coke charge as the generators see it: what burns and what is left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CokeCharge {
    pub carbon_mol: f64,
    pub hydrogen_mol: f64,
    pub oxygen_mol: f64,
    pub nitrogen_mol: f64,
    pub sulfur_mol: f64,
    /// Ash and other matter that stays in the generator.
    pub ash: Vec<Component>,
}

impl CokeCharge {
    /// From a coke lot (a retort or carbonization coke of the works, or the
    /// bench stock): carbon, hydrogen, oxygen, nitrogen and sulphur (and
    /// moisture) react; everything else stays as ash.
    pub fn from_lot(lot: &Lot, elements: &ElementTable) -> Result<Self, HpError> {
        let mut out = Self {
            carbon_mol: 0.0,
            hydrogen_mol: 0.0,
            oxygen_mol: 0.0,
            nitrogen_mol: 0.0,
            sulfur_mol: 0.0,
            ash: Vec::new(),
        };
        for component in &lot.components {
            match component {
                Component::Phase {
                    species: Species::Carbon,
                    mol,
                } => out.carbon_mol += mol,
                Component::Chemical { formula, mol, .. } if formula == "H2O" => {
                    out.hydrogen_mol += 2.0 * mol;
                    out.oxygen_mol += mol;
                }
                Component::Chemical { formula, mol, .. } if formula == "C" => {
                    out.carbon_mol += mol;
                }
                Component::Matrix {
                    record,
                    mass_kg,
                    mass_fractions,
                } => {
                    let mut rest = BTreeMap::new();
                    for (element, share) in mass_fractions {
                        let burns = match element.as_str() {
                            "C" => &mut out.carbon_mol,
                            "H" => &mut out.hydrogen_mol,
                            "O" => &mut out.oxygen_mol,
                            "N" => &mut out.nitrogen_mol,
                            "S" => &mut out.sulfur_mol,
                            _ => {
                                rest.insert(element.clone(), *share);
                                continue;
                            }
                        };
                        *burns += mass_kg * share / molar_mass_kg(element, elements)?;
                    }
                    let left: f64 = rest.values().sum();
                    if left > 0.0 {
                        for share in rest.values_mut() {
                            *share /= left;
                        }
                        out.ash.push(Component::Matrix {
                            record: record.clone(),
                            mass_kg: mass_kg * left,
                            mass_fractions: rest,
                        });
                    }
                }
                other => out.ash.push(other.clone()),
            }
        }
        if !positive(out.carbon_mol) {
            return Err(refused(Refusal::Input));
        }
        Ok(out)
    }

    /// `k` times the charge.
    pub fn scaled(&self, k: f64) -> Self {
        Self {
            carbon_mol: self.carbon_mol * k,
            hydrogen_mol: self.hydrogen_mol * k,
            oxygen_mol: self.oxygen_mol * k,
            nitrogen_mol: self.nitrogen_mol * k,
            sulfur_mol: self.sulfur_mol * k,
            ash: self.ash.iter().map(|c| scaled_component(c, k)).collect(),
        }
    }

    fn ash_lot(&self) -> Lot {
        Lot::new(COAL_ASH_RECORD, "", self.ash.clone())
    }

    fn element_mol(&self, elements: &ElementTable) -> Result<BTreeMap<String, f64>, HpError> {
        let mut out = self.ash_lot().element_mol(elements).map_err(data_error)?;
        for (element, n) in [
            ("C", self.carbon_mol),
            ("H", self.hydrogen_mol),
            ("O", self.oxygen_mol),
            ("N", self.nitrogen_mol),
            ("S", self.sulfur_mol),
        ] {
            if n != 0.0 {
                *out.entry(element.to_owned()).or_insert(0.0) += n;
            }
        }
        Ok(out)
    }
}

fn scaled_component(c: &Component, k: f64) -> Component {
    let mut out = c.clone();
    match &mut out {
        Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol *= k,
        Component::Matrix { mass_kg, .. } | Component::Unresolved { mass_kg, .. } => {
            *mass_kg *= k;
        }
    }
    out
}

// ---- Generators ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Generator {
    /// Blow (air, the gas to the stack) and run (steam, the gas kept).
    WaterGas,
    /// Air and a little steam together.
    ProducerGas,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Generated {
    /// The washed gas at 1 atm, saturated with water at the wash.
    pub gas: GasCharge,
    /// The air drawn in (the water gas's blow and its nitrogen).
    pub air: Gases,
    /// The water gas's blow gas, to the atmosphere.
    pub blow_gas: Gases,
    pub steam_fed_mol: f64,
    pub steam_decomposed_mol: f64,
    /// Steam condensed in the gas washer.
    pub condensate_water_mol: f64,
    /// [simplification] The coke's sulphur as hydrogen sulphide, taken up by
    /// the washer's water.
    pub hydrogen_sulfide_mol: f64,
    pub coke_carbon_mol: f64,
    /// Coke carbon lost in the ash (producer).
    pub ash_carbon_mol: f64,
    /// What is left in the generator.
    pub ash: Vec<Component>,
}

impl Generated {
    pub fn ash_lot(&self) -> Lot {
        Lot::new(COAL_ASH_RECORD, "", self.ash.clone())
    }
}

/// Runs a generator on the coke, the gas washed and cooled to `cool_k` at
/// 1 atm. The gas composition is the source's; the coke fixes its amount and
/// the element balance the steam and air.
pub fn generate(kind: Generator, coke: &CokeCharge, cool_k: f64) -> Result<Generated, HpError> {
    let p = &params()?.generator;
    let t = tables()?;
    if !(cool_k.is_finite() && cool_k > 273.15 && cool_k < 373.15) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let air = dry_air()?;
    let sulfur = coke.sulfur_mol;
    let (mut gas, ash_carbon, blow_carbon) = match kind {
        Generator::WaterGas => {
            let [h2, co, co2, inert, ch4] = t.water_gas;
            let n = coke.carbon_mol / t.water_gas_carbon;
            let argon = air.argon / (air.argon + air.nitrogen);
            let gas = Gases {
                hydrogen: n * h2,
                carbon_monoxide: n * co,
                carbon_dioxide: n * co2,
                nitrogen: n * inert * (1.0 - argon),
                argon: n * inert * argon,
                methane: n * ch4,
                ..Gases::default()
            };
            let blow_carbon = coke.carbon_mol - n * (co + co2 + ch4);
            (gas, 0.0, blow_carbon)
        }
        Generator::ProducerGas => {
            let lost = coke.carbon_mol * p.producer_ash_carbon_loss;
            let part = p.producer_carbon_monoxide + p.producer_carbon_dioxide;
            let carbon = coke.carbon_mol - lost;
            let gas = Gases {
                hydrogen: carbon * p.producer_hydrogen / part,
                carbon_monoxide: carbon * p.producer_carbon_monoxide / part,
                carbon_dioxide: carbon * p.producer_carbon_dioxide / part,
                ..Gases::default()
            };
            (gas, lost, 0.0)
        }
    };
    // Steam decomposed: the hydrogen of the gas (and H2S) less the coke's.
    let decomposed =
        (2.0 * gas.hydrogen + 4.0 * gas.methane + 2.0 * sulfur - coke.hydrogen_mol) / 2.0;
    // Air: the oxygen not from the steam or the coke. Its own CO2 passes
    // through.
    let oxygen = gas.carbon_monoxide + 2.0 * gas.carbon_dioxide + 2.0 * blow_carbon
        - decomposed
        - coke.oxygen_mol;
    let air_mol = oxygen / (2.0 * air.oxygen);
    if !(blow_carbon >= 0.0 && decomposed > 0.0 && air_mol >= 0.0) {
        return Err(refused(Refusal::CompositionRange));
    }
    let air = air.scaled(air_mol);
    let mut blow = Gases::default();
    match kind {
        Generator::WaterGas => {
            blow.carbon_dioxide = blow_carbon + air.carbon_dioxide;
            blow.nitrogen = air.nitrogen + coke.nitrogen_mol / 2.0 - gas.nitrogen;
            blow.argon = air.argon - gas.argon;
            if !(blow.nitrogen >= 0.0 && blow.argon >= 0.0) {
                return Err(refused(Refusal::CompositionRange));
            }
        }
        Generator::ProducerGas => {
            gas.carbon_dioxide += air.carbon_dioxide;
            gas.nitrogen = air.nitrogen + coke.nitrogen_mol / 2.0;
            gas.argon = air.argon;
        }
    }
    let fed = decomposed * p.steam_per_decomposed;
    let left = fed - decomposed;
    let held = saturated_water_mol(total_dry(&gas), cool_k, ATM_PA)?.min(left);
    gas.water = held;
    let condensate = left - held;
    let mut ash = coke.ash.clone();
    if ash_carbon > 0.0 {
        ash.push(Component::Phase {
            species: Species::Carbon,
            mol: ash_carbon,
        });
    }
    let out = Generated {
        gas: GasCharge::new(gas, ATM_PA, cool_k)?,
        air,
        blow_gas: blow,
        steam_fed_mol: fed,
        steam_decomposed_mol: decomposed,
        condensate_water_mol: condensate,
        hydrogen_sulfide_mol: sulfur,
        coke_carbon_mol: coke.carbon_mol,
        ash_carbon_mol: ash_carbon,
        ash,
    };
    let elements = element_table()?;
    let mut before = coke.element_mol(elements)?;
    add_elements(&mut before, &out.air.element_mol(elements)?);
    add_elements(&mut before, &water(fed).element_mol(elements)?);
    let mut after = out.gas.amounts.element_mol(elements)?;
    add_elements(&mut after, &out.blow_gas.element_mol(elements)?);
    add_elements(&mut after, &water(condensate).element_mol(elements)?);
    add_elements(
        &mut after,
        &out.ash_lot().element_mol(elements).map_err(data_error)?,
    );
    for (element, n) in [("H", 2.0 * sulfur), ("S", sulfur)] {
        *after.entry(element.to_owned()).or_insert(0.0) += n;
    }
    check_elements(&before, &after, 1e-9, "generator")?;
    Ok(out)
}

fn water(mol: f64) -> Gases {
    Gases {
        water: mol,
        ..Gases::default()
    }
}

// ---- Carbon monoxide shift ----

/// Enthalpy (with formation) of ideal gas at `t`, J, from the NASA fits.
fn ideal_enthalpy(gas: &Gases, t: f64) -> Result<f64, HpError> {
    let thermo = thermo()?;
    let mut h = 0.0;
    for (g, n) in gas.iter() {
        if n > 0.0 {
            h += n * thermo.nasa_point(nasa_slug(g), t)?.h;
        }
    }
    Ok(h)
}

/// ln K of CO + H2O = CO2 + H2.
pub fn ln_shift_constant(t: f64) -> Result<f64, HpError> {
    let thermo = thermo()?;
    let g = |gas: Gas| -> Result<f64, HpError> {
        let p = thermo.nasa_point(nasa_slug(gas), t)?;
        Ok(p.h - t * p.s)
    };
    let delta =
        g(Gas::CarbonDioxide)? + g(Gas::Hydrogen)? - g(Gas::CarbonMonoxide)? - g(Gas::Water)?;
    Ok(-delta / (GAS_CONSTANT * t))
}

fn shifted_by(gas: &Gases, x: f64) -> Gases {
    let mut out = *gas;
    out.carbon_monoxide = (gas.carbon_monoxide - x).max(0.0);
    out.water = (gas.water - x).max(0.0);
    out.carbon_dioxide = (gas.carbon_dioxide + x).max(0.0);
    out.hydrogen = (gas.hydrogen + x).max(0.0);
    out
}

/// Mol of CO turned to equilibrium at `t` (negative: back to CO).
pub fn shift_extent(gas: &Gases, t: f64) -> Result<f64, HpError> {
    let low = -gas.carbon_dioxide.min(gas.hydrogen);
    let high = gas.carbon_monoxide.min(gas.water);
    if !positive(high - low) {
        return Ok(0.0);
    }
    let ln_k = ln_shift_constant(t)?;
    let (mut a, mut b) = (low, high);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if m <= a || m >= b {
            break;
        }
        let s = shifted_by(gas, m);
        let f =
            s.carbon_dioxide.ln() + s.hydrogen.ln() - s.carbon_monoxide.ln() - s.water.ln() - ln_k;
        if f > 0.0 {
            b = m;
        } else {
            a = m;
        }
    }
    Ok(0.5 * (a + b))
}

/// The adiabatic bed: the exit temperature and the CO turned, for the gas
/// (with its steam) coming in at `inlet_k`.
pub fn adiabatic_shift(gas: &Gases, inlet_k: f64) -> Result<(f64, f64), HpError> {
    let h_in = ideal_enthalpy(gas, inlet_k)?;
    // The exit's enthalpy at equilibrium rises with its temperature.
    let excess = |t: f64| -> Result<f64, HpError> {
        Ok(ideal_enthalpy(&shifted_by(gas, shift_extent(gas, t)?), t)? - h_in)
    };
    let (mut a, mut b) = (300.0, 1800.0);
    if excess(a)? > 0.0 || excess(b)? < 0.0 {
        return Err(refused(Refusal::TemperatureRange));
    }
    for _ in 0..60 {
        let m = 0.5 * (a + b);
        if excess(m)? > 0.0 {
            b = m;
        } else {
            a = m;
        }
    }
    let outlet = 0.5 * (a + b);
    Ok((outlet, shift_extent(gas, outlet)?))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shifted {
    pub inlet_k: f64,
    pub outlet_k: f64,
    /// The gas leaving the bed, at its exit temperature.
    pub hot_outlet: Gases,
    /// Mol CO turned.
    pub converted_mol: f64,
    pub steam_fed_mol: f64,
    /// The gas cooled and its water condensed to saturation.
    pub gas: GasCharge,
    pub condensate_water_mol: f64,
}

impl Shifted {
    /// Works (HP1f-1.1): fresh steam to raise, what reacts and the part of
    /// the rest the exchangers do not return, mol.
    pub fn works_steam_mol(&self) -> Result<f64, HpError> {
        let recovery = params()?.shift.steam_recovery;
        let reacted = self.converted_mol.max(0.0);
        Ok(reacted + (1.0 - recovery) * (self.steam_fed_mol - reacted).max(0.0))
    }
}

/// Passes the gas with `steam_per_dry_gas` of steam over the catalyst bed,
/// in at `inlet_k`, then cools it to `cool_k` at the same pressure.
pub fn shift(
    feed: &GasCharge,
    steam_per_dry_gas: f64,
    inlet_k: f64,
    cool_k: f64,
) -> Result<Shifted, HpError> {
    let p = &params()?.shift;
    if !(p.minimum_inlet_k - 1e-9..=p.maximum_inlet_k + 1e-9).contains(&inlet_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(p.minimum_steam_per_dry_gas..=p.maximum_steam_per_dry_gas).contains(&steam_per_dry_gas) {
        return Err(refused(Refusal::SteamRange));
    }
    if !(cool_k.is_finite() && cool_k > 273.15 && cool_k < 373.15) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let g = feed.amounts;
    if g.oxygen > 0.0 {
        return Err(refused(Refusal::OxygenLeft));
    }
    if g.ammonia > 0.0 {
        return Err(refused(Refusal::CompositionRange));
    }
    if !positive(total_dry(&g)) {
        return Err(refused(Refusal::NoGas));
    }
    let steam = steam_per_dry_gas * total_dry(&g);
    let mut entering = g;
    entering.water += steam;
    let (outlet_k, extent) = adiabatic_shift(&entering, inlet_k)?;
    if outlet_k > p.maximum_outlet_k {
        return Err(refused(Refusal::ShiftOverheats));
    }
    let hot = shifted_by(&entering, extent);
    let mut cooled = hot;
    let held = saturated_water_mol(total_dry(&hot), cool_k, feed.pressure_pa)?.min(hot.water);
    cooled.water = held;
    let condensate = hot.water - held;
    let elements = element_table()?;
    let mut before = g.element_mol(elements)?;
    add_elements(&mut before, &water(steam).element_mol(elements)?);
    let mut after = cooled.element_mol(elements)?;
    add_elements(&mut after, &water(condensate).element_mol(elements)?);
    check_elements(&before, &after, 1e-10, "shift")?;
    Ok(Shifted {
        inlet_k,
        outlet_k,
        hot_outlet: hot,
        converted_mol: extent,
        steam_fed_mol: steam,
        gas: GasCharge::new(cooled, feed.pressure_pa, cool_k)?,
        condensate_water_mol: condensate,
    })
}

// ---- Water wash ----

/// Henry's constant of the gas in water at `t`, Pa per mole fraction.
/// [simplification] argon and oxygen as nitrogen.
pub fn henry_pa(gas: Gas, t: f64) -> Result<f64, HpError> {
    let key = match gas {
        Gas::Argon | Gas::Oxygen => Gas::Nitrogen,
        other => other,
    };
    let rows = tables()?
        .henry
        .get(&key)
        .ok_or_else(|| HpError::Data(format!("no Henry constant for {}", gas.formula())))?;
    interpolate_ln(rows, t)
}

/// CO2 dissolved over Henry's law at the CO2 partial pressure `p`, Pa, and
/// water temperature `t`: 1 at no pressure, the Ordnance table's rows at
/// 0 and 12 C (linear between, held at 12 C above).
pub fn co2_solubility_ratio(p: f64, t: f64) -> Result<f64, HpError> {
    let table = &tables()?.co2_ratio;
    let at = |list: &[(f64, f64)]| -> Result<f64, HpError> {
        let mut previous = (0.0, 1.0);
        for &(pressure, ratio) in list {
            if p <= pressure {
                let u = (p - previous.0) / (pressure - previous.0);
                return Ok(previous.1 + u * (ratio - previous.1));
            }
            previous = (pressure, ratio);
        }
        if p <= previous.0 * (1.0 + 1e-9) {
            Ok(previous.1)
        } else {
            Err(refused(Refusal::PressureRange))
        }
    };
    let (Some((t0, low)), Some((t1, high))) = (table.first(), table.last()) else {
        return Err(data_error("CO2 table"));
    };
    let u = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
    let (a, b) = (at(low)?, at(high)?);
    Ok(a + u * (b - a))
}

/// Share of a solute taken up by a countercurrent tower of `stages`
/// theoretical stages with absorption factor `a` and clean solvent
/// (Kremser).
pub fn kremser(a: f64, stages: u32) -> f64 {
    let n = f64::from(stages);
    if (a - 1.0).abs() < 1e-9 {
        return n / (n + 1.0);
    }
    let top = a.powf(n + 1.0);
    if !top.is_finite() {
        return 1.0;
    }
    (top - a) / (top - 1.0)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scrubbed {
    /// The washed gas at the wash pressure and water temperature.
    pub gas: GasCharge,
    /// Gas carried away dissolved, let off at 1 atm.
    pub released: Gases,
    /// Water condensed out of the gas.
    pub condensate_water_mol: f64,
    /// Wash water leaving (what went in, less what the gas carries off).
    pub water_out_mol: f64,
    pub co2_ratio: f64,
    pub co2_absorption_factor: f64,
    /// The gas compressor ahead of the tower, the water pump and what the
    /// water wheel gives back, J.
    pub compression_j: f64,
    pub pump_j: f64,
    pub turbine_j: f64,
}

impl Scrubbed {
    /// Compressor and pump less the water wheel, J.
    pub fn net_work_j(&self) -> f64 {
        self.compression_j + self.pump_j - self.turbine_j
    }
}

/// Compresses the gas to `pressure` and washes it with `water_mol` of water
/// at `water_k` in the countercurrent tower.
pub fn scrub(
    feed: &GasCharge,
    pressure: f64,
    water_k: f64,
    water_mol: f64,
) -> Result<Scrubbed, HpError> {
    let p = &params()?.scrub;
    if !(pressure >= p.minimum_pressure_pa * (1.0 - 1e-9)
        && pressure <= p.maximum_pressure_pa * (1.0 + 1e-9)
        && feed.pressure_pa <= pressure * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::PressureRange));
    }
    if !(p.minimum_water_k - 1e-9..=p.maximum_water_k + 1e-9).contains(&water_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !positive(water_mol) {
        return Err(refused(Refusal::Input));
    }
    let g = feed.amounts;
    if g.ammonia > 0.0 {
        return Err(refused(Refusal::CompositionRange));
    }
    let dry = total_dry(&g);
    if !positive(dry) {
        return Err(refused(Refusal::NoGas));
    }
    let co2_pressure = g.carbon_dioxide / dry * pressure;
    let ratio = co2_solubility_ratio(co2_pressure, water_k)?;
    let mut released = Gases::default();
    let mut co2_factor = 0.0;
    for (gas, n) in g.iter() {
        if gas == Gas::Water || n <= 0.0 {
            continue;
        }
        let r = if gas == Gas::CarbonDioxide {
            ratio
        } else {
            1.0
        };
        // y = m x at equilibrium; absorption factor L / (m G).
        let m = henry_pa(gas, water_k)? / (pressure * r);
        let a = water_mol / (m * dry);
        let mut share = kremser(a, p.stages);
        if gas == Gas::CarbonDioxide {
            co2_factor = a;
        }
        if matches!(gas, Gas::Hydrogen | Gas::Nitrogen) {
            share = (share * p.hydrogen_nitrogen_loss_factor).min(1.0);
        }
        *released.get_mut(gas) = n * share;
    }
    let mut washed = g.minus(&released);
    washed.water = 0.0;
    let held = saturated_water_mol(washed.total(), water_k, pressure)?;
    let from_water = (held - g.water).max(0.0);
    if from_water > water_mol {
        return Err(refused(Refusal::WashWaterShort));
    }
    washed.water = held;
    let condensate = (g.water - held).max(0.0);
    let water_out = water_mol - from_water;
    let compression = if pressure > feed.pressure_pa {
        (g.total() - condensate)
            * GAS_CONSTANT
            * feed.temperature_k
            * (pressure / feed.pressure_pa).ln()
            / p.compressor_isothermal_efficiency
    } else {
        0.0
    };
    let elements = element_table()?;
    let hydraulic = water_mol * molar_mass_kg("H2O", elements)? / WATER_KG_PER_M3
        * (pressure - ATM_PA).max(0.0);
    let mut before = g.element_mol(elements)?;
    add_elements(&mut before, &water(water_mol).element_mol(elements)?);
    let mut after = washed.element_mol(elements)?;
    add_elements(&mut after, &released.element_mol(elements)?);
    add_elements(
        &mut after,
        &water(water_out + condensate).element_mol(elements)?,
    );
    check_elements(&before, &after, 1e-10, "water wash")?;
    Ok(Scrubbed {
        gas: GasCharge::new(washed, pressure, water_k)?,
        released,
        condensate_water_mol: condensate,
        water_out_mol: water_out,
        co2_ratio: ratio,
        co2_absorption_factor: co2_factor,
        compression_j: compression,
        pump_j: hydraulic / p.pump_efficiency,
        turbine_j: hydraulic * p.turbine_recovery,
    })
}

/// Works (HP1f-1.1): the wash water that leaves `residual` CO2 (dry mole
/// fraction) in the gas, mol.
pub fn water_for_residual(
    feed: &GasCharge,
    pressure: f64,
    water_k: f64,
    residual: f64,
) -> Result<f64, HpError> {
    let left = |water: f64| -> Result<f64, HpError> {
        let s = scrub(feed, pressure, water_k, water)?;
        Ok(s.gas.amounts.carbon_dioxide / total_dry(&s.gas.amounts))
    };
    let dry = total_dry(&feed.amounts);
    if !(positive(dry) && residual > 0.0 && residual < 1.0) {
        return Err(refused(Refusal::Input));
    }
    // From a little water upward (very little cannot saturate the gas).
    let mut high = dry;
    let mut tries = 0;
    while left(high)? > residual {
        high *= 2.0;
        tries += 1;
        if tries > 40 {
            return Err(refused(Refusal::NotConverged));
        }
    }
    if tries == 0 {
        return Err(refused(Refusal::CompositionRange));
    }
    // Regula falsi (Illinois) in the bracket, on the log of the residual.
    let excess = |water: f64| -> Result<f64, HpError> { Ok((left(water)? / residual).ln()) };
    let (mut a, mut b) = (high / 2.0, high);
    let (mut fa, mut fb) = (excess(a)?, excess(b)?);
    for _ in 0..80 {
        if (b - a) <= 1e-13 * b {
            break;
        }
        let mut m = (a * fb - b * fa) / (fb - fa);
        if !(m > a && m < b) {
            m = 0.5 * (a + b);
        }
        let fm = excess(m)?;
        if fm.abs() < 1e-12 {
            return Ok(m);
        }
        if fm > 0.0 {
            a = m;
            fa = fm;
            fb *= 0.5;
        } else {
            b = m;
            fb = fm;
            fa *= 0.5;
        }
    }
    Ok(b)
}

// ---- Copper liquor ----

/// ln-linear equilibrium constant of Cu(I) + CO, per mmHg.
fn copper_constant_per_mmhg(t: f64) -> Result<f64, HpError> {
    let p = &params()?.copper;
    Ok((p.ln_k_a + p.ln_k_b_k / t).exp())
}

/// CO per copper in equilibrium with CO at `p_co`, Pa, at `t`.
pub fn copper_loading(p_co: f64, t: f64) -> Result<f64, HpError> {
    let k = copper_constant_per_mmhg(t)? * p_co.max(0.0) / MMHG_PA;
    Ok(k / (1.0 + k))
}

/// CO pressure over liquor of `loading` at `t`, Pa.
pub fn copper_pressure_pa(loading: f64, t: f64) -> Result<f64, HpError> {
    if !(0.0..1.0).contains(&loading) {
        return Err(refused(Refusal::CopperLiquorShort));
    }
    Ok(loading / (copper_constant_per_mmhg(t)? * (1.0 - loading)) * MMHG_PA)
}

/// The lean loading regeneration at `t` leaves.
pub fn lean_loading(t: f64) -> Result<f64, HpError> {
    copper_loading(params()?.copper.regeneration_pressure_pa, t)
}

/// The ammoniacal cuprous formate liquor: its copper and the gases it holds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CopperLiquor {
    pub copper_mol: f64,
    pub carbon_monoxide_mol: f64,
    pub hydrogen_mol: f64,
    pub nitrogen_mol: f64,
}

impl CopperLiquor {
    /// `litres` of liquor as regenerated at `regenerated_k`.
    pub fn lean(litres: f64, regenerated_k: f64) -> Result<Self, HpError> {
        let copper = litres * tables()?.liquor[0];
        Ok(Self {
            copper_mol: copper,
            carbon_monoxide_mol: copper * lean_loading(regenerated_k)?,
            hydrogen_mol: 0.0,
            nitrogen_mol: 0.0,
        })
    }

    pub fn loading(&self) -> f64 {
        if self.copper_mol > 0.0 {
            self.carbon_monoxide_mol / self.copper_mol
        } else {
            0.0
        }
    }

    /// Volume of the liquor, L.
    pub fn litres(&self) -> Result<f64, HpError> {
        Ok(self.copper_mol / tables()?.liquor[0])
    }

    /// Mass of the liquor and what it holds, kg.
    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, HpError> {
        self.lot()?.mass_kg(elements).map_err(data_error)
    }

    pub fn lot(&self) -> Result<Lot, HpError> {
        let [copper, formic, ammonia] = tables()?.liquor;
        let litres = self.copper_mol / copper;
        let water = params()?.copper.water_mol_per_litre;
        let components = [
            ("element.cu", "Cu", "aq", self.copper_mol),
            ("substance.formic_acid", "HCOOH", "aq", litres * formic),
            ("species.legacy_032", "NH3", "aq", litres * ammonia),
            ("species.legacy_001", "H2O", "l", litres * water),
            ("species.legacy_052", "CO", "aq", self.carbon_monoxide_mol),
            ("substance.hydrogen", "H2", "aq", self.hydrogen_mol),
            ("species.legacy_054", "N2", "aq", self.nitrogen_mol),
        ]
        .into_iter()
        .filter(|(_, _, _, n)| *n > 0.0)
        .map(|(record, formula, phase, mol)| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        })
        .collect();
        Ok(Lot::new(LIQUOR_RECORD, "", components))
    }

    pub fn from_lot(lot: &Lot) -> Result<Self, HpError> {
        if lot.material != LIQUOR_RECORD {
            return Err(refused(Refusal::Input));
        }
        let held = |wanted: &str| -> f64 {
            lot.components
                .iter()
                .filter_map(|c| match c {
                    Component::Chemical { formula, mol, .. } if formula == wanted => Some(*mol),
                    _ => None,
                })
                .sum()
        };
        let out = Self {
            copper_mol: held("Cu"),
            carbon_monoxide_mol: held("CO"),
            hydrogen_mol: held("H2"),
            nitrogen_mol: held("N2"),
        };
        if !positive(out.copper_mol) {
            return Err(refused(Refusal::Input));
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CopperWashed {
    /// The washed gas at its pressure and the washing temperature.
    pub gas: GasCharge,
    pub liquor: CopperLiquor,
    /// CO, H2 and N2 taken into the liquor, mol.
    pub absorbed: Gases,
    /// CO per copper the liquor could reach against the gas coming in.
    pub rich_loading_limit: f64,
    /// The least copper that carries the CO off, mol.
    pub least_copper_mol: f64,
}

/// Washes the gas countercurrent with the liquor at `t`: the gas leaves in
/// equilibrium with the liquor coming in [simplification]. Refused when the
/// liquor cannot carry the carbon monoxide.
pub fn copper_wash(
    feed: &GasCharge,
    liquor: &CopperLiquor,
    t: f64,
) -> Result<CopperWashed, HpError> {
    let p = &params()?.copper;
    if !(p.minimum_wash_k - 1e-9..=p.maximum_wash_k + 1e-9).contains(&t) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if feed.pressure_pa < p.minimum_wash_pressure_pa * (1.0 - 1e-9)
        || feed.pressure_pa > hp_params()?.eos.maximum_pressure_pa * (1.0 + 1e-9)
    {
        return Err(refused(Refusal::PressureRange));
    }
    let g = feed.amounts;
    if g.oxygen > 0.0 || g.ammonia > 0.0 {
        return Err(refused(Refusal::CompositionRange));
    }
    if !positive(g.total()) {
        return Err(refused(Refusal::NoGas));
    }
    let loading = liquor.loading();
    let mut absorbed = Gases {
        hydrogen: g.hydrogen * p.gas_loss_fraction,
        nitrogen: g.nitrogen * p.gas_loss_fraction,
        ..Gases::default()
    };
    let y_out = copper_pressure_pa(loading, t)? / feed.pressure_pa;
    let others = g.total() - g.carbon_monoxide - absorbed.hydrogen - absorbed.nitrogen;
    let leaving = if y_out < 1.0 {
        (y_out / (1.0 - y_out) * others).min(g.carbon_monoxide)
    } else {
        g.carbon_monoxide
    };
    let taken = g.carbon_monoxide - leaving;
    absorbed.carbon_monoxide = taken;
    let limit = copper_loading(g.fraction(Gas::CarbonMonoxide) * feed.pressure_pa, t)?;
    let least = if taken > 0.0 {
        if limit <= loading {
            return Err(refused(Refusal::CopperLiquorShort));
        }
        taken / (limit - loading)
    } else {
        0.0
    };
    if liquor.copper_mol < least {
        return Err(refused(Refusal::CopperLiquorShort));
    }
    let washed = g.minus(&absorbed);
    let out = CopperLiquor {
        copper_mol: liquor.copper_mol,
        carbon_monoxide_mol: liquor.carbon_monoxide_mol + taken,
        hydrogen_mol: liquor.hydrogen_mol + absorbed.hydrogen,
        nitrogen_mol: liquor.nitrogen_mol + absorbed.nitrogen,
    };
    let elements = element_table()?;
    let mut before = g.element_mol(elements)?;
    add_elements(
        &mut before,
        &liquor.lot()?.element_mol(elements).map_err(data_error)?,
    );
    let mut after = washed.element_mol(elements)?;
    add_elements(
        &mut after,
        &out.lot()?.element_mol(elements).map_err(data_error)?,
    );
    check_elements(&before, &after, 1e-10, "copper wash")?;
    Ok(CopperWashed {
        gas: GasCharge::new(washed, feed.pressure_pa, t)?,
        liquor: out,
        absorbed,
        rich_loading_limit: limit,
        least_copper_mol: least,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Regenerated {
    pub liquor: CopperLiquor,
    /// CO, H2 and N2 given off at 1 atm.
    pub released: Gases,
    /// Heat to drive the gases off and warm the liquor (after the
    /// exchangers), J, and the steam it takes, kg.
    pub heat_j: f64,
    pub steam_kg: f64,
}

/// Warms the liquor from `from_k` to `t` at 1 atm: it keeps the lean
/// loading; the rest and the dissolved H2 and N2 come off.
pub fn regenerate(liquor: &CopperLiquor, t: f64, from_k: f64) -> Result<Regenerated, HpError> {
    let p = &params()?.copper;
    if !(p.minimum_regeneration_k - 1e-9..=p.maximum_regeneration_k + 1e-9).contains(&t) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(from_k.is_finite() && from_k > 0.0) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let keep = liquor.copper_mol * lean_loading(t)?;
    let given = (liquor.carbon_monoxide_mol - keep).max(0.0);
    let released = Gases {
        carbon_monoxide: given,
        hydrogen: liquor.hydrogen_mol,
        nitrogen: liquor.nitrogen_mol,
        ..Gases::default()
    };
    let out = CopperLiquor {
        copper_mol: liquor.copper_mol,
        carbon_monoxide_mol: liquor.carbon_monoxide_mol - given,
        hydrogen_mol: 0.0,
        nitrogen_mol: 0.0,
    };
    let elements = ElementTable::builtin().map_err(data_error)?;
    // The heat of giving CO off follows the fit's temperature dependence
    // [estimate]; the liquor warms as water [simplification].
    let desorption = p.ln_k_b_k * GAS_CONSTANT * given;
    let water_kg = molar_mass_kg("H2O", &elements)?;
    let capacity = hp_params()?.water.liquid_heat_capacity_j_per_mol_k / water_kg;
    let warming =
        liquor.mass_kg(&elements)? * capacity * (t - from_k).max(0.0) * (1.0 - p.heat_recovery);
    let heat = desorption + warming;
    // Condensing steam at 100 C.
    let thermo = thermo()?;
    let latent =
        (thermo.ideal(Gas::Water, 373.15)?.h - thermo.liquid_water_enthalpy(373.15)?) / water_kg;
    let before = liquor.lot()?.element_mol(&elements).map_err(data_error)?;
    let mut after = out.lot()?.element_mol(&elements).map_err(data_error)?;
    add_elements(&mut after, &released.element_mol(&elements)?);
    check_elements(&before, &after, 1e-10, "regeneration")?;
    Ok(Regenerated {
        liquor: out,
        released,
        heat_j: heat,
        steam_kg: heat / latent,
    })
}
