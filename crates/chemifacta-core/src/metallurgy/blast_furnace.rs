//! MET1d-2 blast furnace, MET1a case A (docs/process/MET1d-2.md): a few
//! zones bounded by an equilibrium and closed by heat balances, never the
//! flow inside the furnace.
//!
//! - **Preheating zone** (298.15 K up to the reserve zone): the gas from
//!   below heats the burden, reduces the iron oxides to wustite Fe0.947O by CO
//!   and calcines the limestone; the fuel's volatile elements leave (H as H2,
//!   O with the fuel's carbon as CO, N as N2) [simplification: the
//!   enthalpy of the fuel's organic matter is taken as that of these
//!   products, since its heat of formation is unknown].
//! - **Reserve zone** (`reserve_zone_k`): the gas can reduce wustite to iron
//!   only up to the wustite/iron equilibrium (the USGS reaction
//!   `wustite_to_iron_by_co`, Rist's W point), times the gas utilization ω
//!   that Bell (1872) measured for furnaces of the same height [history].
//! - **Reduction-and-melting zone** (down to the hearth):
//!   the rest of the wustite is reduced by carbon, the iron takes up carbon
//!   and silicon [simplification, provisional], the tuyeres burn carbon to
//!   CO with the blast, and the pig iron and slag leave at the hearth
//!   temperature. Liquid phases have no printed rows: pig iron is delta/gamma
//!   iron plus the printed heat of fusion of iron, the slag's CaO + SiO2
//!   (the smaller amount) is pseudowollastonite plus its printed heat of
//!   fusion, and the rest of the lime or silica stays a solid oxide
//!   [coordinator's decision Q1 A]. No superheat above `hearth_k`, no heat
//!   of solution of C or Si in iron, no heat of the ash, S or P.
//!
//! MET1d-2b (docs/process/MET1d-2b.md): the burden may carry kaolinite (it
//! leaves as alumina, silica and steam) and the fuel the oxides of its ash
//! (lime, silica, alumina, magnesia and iron oxide in the balances; P2O5
//! reduced to the pig iron's phosphorus with carbon, its heat taken as that of
//! its reduction products [simplification]; MnO, Na2O, K2O, TiO2 and the
//! unresolved remainder go to the slag without heat data). The hearth follows
//! the slag (coordinator's answer on SLAG1a 5, case B-2; Turner p.229): its
//! temperature is max(`hearth_k`, liquidus + `slag_superheat_k`) up to
//! `hearth_max_k`, and the heat balance counts the pig iron and slag at that
//! temperature. The free silica above the last printed quartz row (1700 K) is
//! cristobalite, the silicon above 1685 K liquid. Whether the slag flows is
//! the liquidus judgement of [`super::slag`].
//!
//! Heat lost through the walls and in the tuyere water is Bell's measured
//! loss of the Wear furnace scaled to the furnace's make by geometric
//! similarity [estimate]; the furnace height for ω is scaled the same way.
//!
//! The fuel is never fitted: given the charge, the least fuel is found for
//! which (1) the reduction-and-melting zone closes its heat balance with the
//! gas leaving at the reserve zone temperature, and (2) the whole furnace
//! closes its balance with the top gas at or above `top_gas_min_k`. Given the
//! fuel actually charged, the top-gas temperature closes the balance.
//! Element and enthalpy balances are checked on every result.
//! Deterministic: fixed orders, fixed bisection counts, no randomness.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Error,
    lot::{ASH_COMPONENT_OXIDES, Component, Lot, species_molar_mass},
    reduction::{AIR_OXYGEN_MOLE_FRACTION, calcite_decomposition_temperature},
    slag::{self, Judgement},
    thermo::{REFERENCE_K, Species, Thermochemistry, reaction_set},
};

pub const PIG_IRON_RECORD: &str = "material.pig_iron";
pub const SLAG_RECORD: &str = "material.blast_furnace_slag";
const SULFUR_RECORD: &str = "element.s";
const PHOSPHORUS_RECORD: &str = "element.p";
/// Ambient pressure of the shaft for the calcination check, Pa.
const SHAFT_PA: f64 = 101_325.0;
const FEET_M: f64 = 0.3048;
/// Mineral phases a burden lot (ore, flux) may carry.
const BURDEN_PHASES: [Species; 9] = [
    Species::Hematite,
    Species::Magnetite,
    Species::Wustite,
    Species::Quartz,
    Species::Calcite,
    Species::Lime,
    Species::Kaolinite,
    Species::Corundum,
    Species::Periclase,
];
/// Ash oxides that go to the slag without heat data [simplification].
const MINOR_OXIDES: [&str; 4] = ["MnO", "Na2O", "K2O", "TiO2"];
const BISECTION_STEPS: u32 = 80;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FurnaceData {
    pub schema_version: u32,
    pub model: ModelSettings,
    pub bell1872: Bell1872,
}

/// Provisional and design settings (data/metallurgy/blast-furnace.toml).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSettings {
    pub classification: String,
    pub reserve_zone_k: f64,
    /// Lowest hearth temperature (MET1d-2 decision Q1 A), K.
    pub hearth_k: f64,
    /// Highest hearth temperature: the top of the printed rows of every
    /// hearth phase (MET1d-2b, case B-2), K.
    pub hearth_max_k: f64,
    /// Superheat of the slag above its liquidus at the hearth, K
    /// [provisional, no source].
    pub slag_superheat_k: f64,
    pub top_gas_min_k: f64,
    pub pig_carbon_mass_fraction: f64,
    pub pig_silicon_mass_fraction: f64,
    pub sulfur_slag_metal_ratio: f64,
    pub phosphorus_to_metal: f64,
    pub slag_feo_max: f64,
    pub slag_basicity_min: f64,
    pub slag_basicity_max: f64,
    pub stove_efficiency: f64,
    pub stove_max_blast_k: f64,
    pub stack_loss_lower_share: f64,
}

/// Facts transcribed from Bell (1872); see the data file for the pages.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bell1872 {
    pub kilojoule_per_kcal: f64,
    pub long_ton_kg: f64,
    pub cwt_kg: f64,
    pub wall_reference_height_ft: f64,
    pub wall_reference_make_tons_per_hour: f64,
    /// [square feet, kilogramme units per square foot per hour].
    pub wall_bands: Vec<[f64; 2]>,
    pub wall_printed_total_kcal_per_hour: f64,
    pub tuyere_water_cwt_per_hour: f64,
    pub tuyere_water_rise_k: f64,
    pub iron_fe_cwt: f64,
    pub height_pair: [String; 2],
    pub furnaces: Vec<BellFurnace>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BellFurnace {
    pub id: String,
    pub locator: String,
    pub height_ft: f64,
    pub blast_c: f64,
    pub gas_c: f64,
    pub coke_cwt: f64,
    pub carbon_dioxide_cwt: f64,
    pub carbon_monoxide_cwt: f64,
    pub limestone_carbon_cwt: f64,
}

impl FurnaceData {
    pub fn from_toml(text: &str) -> Result<Self, Error> {
        let data: Self = toml::from_str(text).map_err(|e| Error::Data(e.to_string()))?;
        data.validate()?;
        Ok(data)
    }

    fn validate(&self) -> Result<(), Error> {
        let m = &self.model;
        let b = &self.bell1872;
        let fraction = |x: f64| x.is_finite() && (0.0..1.0).contains(&x);
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let ok = self.schema_version == 1
            && m.classification == "provisional"
            && REFERENCE_K < m.reserve_zone_k
            && m.reserve_zone_k < m.hearth_k
            && m.hearth_k < m.hearth_max_k
            && m.slag_superheat_k.is_finite()
            && m.slag_superheat_k >= 0.0
            && REFERENCE_K < m.top_gas_min_k
            && m.top_gas_min_k < m.reserve_zone_k
            && fraction(m.pig_carbon_mass_fraction)
            && fraction(m.pig_silicon_mass_fraction)
            && m.pig_carbon_mass_fraction + m.pig_silicon_mass_fraction < 0.5
            && positive(m.sulfur_slag_metal_ratio)
            && (0.0..=1.0).contains(&m.phosphorus_to_metal)
            && fraction(m.slag_feo_max)
            && positive(m.slag_basicity_min)
            && m.slag_basicity_min < m.slag_basicity_max
            && fraction(m.stove_efficiency)
            && m.stove_max_blast_k > REFERENCE_K
            && (0.0..=1.0).contains(&m.stack_loss_lower_share)
            && positive(b.kilojoule_per_kcal)
            && positive(b.long_ton_kg)
            && positive(b.cwt_kg)
            && positive(b.wall_reference_height_ft)
            && positive(b.wall_reference_make_tons_per_hour)
            && !b.wall_bands.is_empty()
            && b.wall_bands
                .iter()
                .all(|w| positive(w[0]) && positive(w[1]))
            && positive(b.tuyere_water_cwt_per_hour)
            && positive(b.tuyere_water_rise_k)
            && positive(b.iron_fe_cwt)
            && b.height_pair.iter().all(|id| b.furnace(id).is_some())
            && b.furnaces.iter().all(|f| {
                positive(f.height_ft)
                    && positive(f.coke_cwt)
                    && positive(f.carbon_dioxide_cwt)
                    && positive(f.carbon_monoxide_cwt)
                    && f.limestone_carbon_cwt >= 0.0
            });
        // The transcribed bands must give Bell's printed total.
        let total: f64 = b.wall_bands.iter().map(|w| w[0] * w[1]).sum();
        if !ok || (total - b.wall_printed_total_kcal_per_hour).abs() > 1.0 {
            return Err(Error::Data("invalid blast furnace data".into()));
        }
        Ok(())
    }
}

impl Bell1872 {
    pub fn furnace(&self, id: &str) -> Option<&BellFurnace> {
        self.furnaces.iter().find(|f| f.id == id)
    }

    /// The make of the reference furnace, t of iron per day (2 tons an hour).
    pub fn reference_make_t_per_day(&self) -> f64 {
        self.wall_reference_make_tons_per_hour * self.long_ton_kg / 1000.0 * 24.0
    }

    /// Heat lost by the reference furnace, W: (lower zone, upper zone). The
    /// bosh and hearth bands and the tuyere water are lower zone; the main
    /// stack is shared by `lower_share` [simplification].
    pub fn reference_loss_w(&self, lower_share: f64) -> (f64, f64) {
        let kw = |kcal_per_hour: f64| kcal_per_hour * self.kilojoule_per_kcal / 3.6;
        let stack = kw(self.wall_bands[0][0] * self.wall_bands[0][1]);
        let lower_bands: f64 = self.wall_bands[1..].iter().map(|w| kw(w[0] * w[1])).sum();
        let water = kw(self.tuyere_water_cwt_per_hour * self.cwt_kg * self.tuyere_water_rise_k);
        (
            lower_bands + water + stack * lower_share,
            stack * (1.0 - lower_share),
        )
    }

    /// Bell's furnace gas at the reserve zone: the CO2 share of the carbon
    /// gases after taking out the limestone's CO2 and the oxygen that the
    /// preheating zone removes (Fe2O3 to Fe0.947O). From his gas weights per
    /// ton of iron (no fuel rate of this model enters).
    pub fn reserve_zone_oxidation(&self, furnace: &BellFurnace) -> f64 {
        let (c, o) = (12.011, 15.999);
        let co2 = furnace.carbon_dioxide_cwt / (c + 2.0 * o);
        let co = furnace.carbon_monoxide_cwt / (c + o);
        let lime_c = furnace.limestone_carbon_cwt / c;
        let fe = self.iron_fe_cwt / 55.845;
        let carbon = co2 + co - lime_c;
        let oxygen = 2.0 * co2 + co - 2.0 * lime_c - fe * (1.5 - 1.0 / 0.947);
        oxygen / carbon - 1.0
    }
}

static DATA: OnceLock<Result<FurnaceData, Error>> = OnceLock::new();

/// The bundled data (data/metallurgy/blast-furnace.toml).
pub fn data() -> Result<&'static FurnaceData, Error> {
    DATA.get_or_init(|| {
        FurnaceData::from_toml(include_str!(
            "../../../../data/metallurgy/blast-furnace.toml"
        ))
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// CO2/(CO + CO2) of a gas at the wustite/iron equilibrium (W point).
pub fn wustite_iron_oxidation(thermo: &Thermochemistry, kelvin: f64) -> Result<f64, Error> {
    let reaction = reaction_set()
        .into_iter()
        .find(|r| r.id == "wustite_to_iron_by_co")
        .ok_or(Error::Data("missing wustite reduction".into()))?;
    let k = reaction.equilibrium_constant(thermo, kelvin)?;
    Ok(k / (1.0 + k))
}

/// The furnace's scale: its height and the heat it loses a day.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Scale {
    /// Pig iron a day at the furnace's set charge, t (sets its size).
    pub rated_make_t_per_day: f64,
    /// Height by geometric similarity with Bell's 80 ft furnace, m.
    pub height_m: f64,
    /// Gas utilization ω at that height (Bell's Clarence pair, linear in
    /// height, held at the pair's ends outside them).
    pub gas_utilization: f64,
    /// True when the height lies outside the Clarence pair (48-80 ft).
    pub utilization_held: bool,
    pub loss_lower_j_per_day: f64,
    pub loss_upper_j_per_day: f64,
}

pub fn scale(thermo: &Thermochemistry, rated_make_t_per_day: f64) -> Result<Scale, Error> {
    if !(rated_make_t_per_day.is_finite() && rated_make_t_per_day > 0.0) {
        return Err(Error::Input("furnace make must be positive"));
    }
    let d = data()?;
    let bell = &d.bell1872;
    let ratio = rated_make_t_per_day / bell.reference_make_t_per_day();
    let height_ft = bell.wall_reference_height_ft * ratio.cbrt();
    let x_w = wustite_iron_oxidation(thermo, d.model.reserve_zone_k)?;
    let mut pair: Vec<(f64, f64)> = bell
        .height_pair
        .iter()
        .filter_map(|id| bell.furnace(id))
        .map(|f| (f.height_ft, bell.reserve_zone_oxidation(f) / x_w))
        .collect();
    pair.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (low, high) = (pair[0], pair[1]);
    let held = height_ft < low.0 || height_ft > high.0;
    let h = height_ft.clamp(low.0, high.0);
    let omega = (low.1 + (high.1 - low.1) * (h - low.0) / (high.0 - low.0)).clamp(0.0, 1.0);
    let (lower_w, upper_w) = bell.reference_loss_w(d.model.stack_loss_lower_share);
    let area = ratio.powf(2.0 / 3.0);
    Ok(Scale {
        rated_make_t_per_day,
        height_m: height_ft * FEET_M,
        gas_utilization: omega,
        utilization_held: held,
        loss_lower_j_per_day: lower_w * area * 86_400.0,
        loss_upper_j_per_day: upper_w * area * 86_400.0,
    })
}

/// The day's operation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Operation {
    /// Blast temperature, K (298.15 K for cold blast: colder air is taken at
    /// 298.15 K, the first printed row [simplification, decision Q4]).
    pub blast_k: f64,
    /// A hot-blast stove burns top gas to heat the blast.
    pub stove: bool,
    pub scale: Scale,
}

/// The slag's four-oxide composition and IRON1a's window (MET1d-2 decision
/// Q2 A). Since MET1d-2b the window no longer decides whether the slag flows
/// (the liquidus does); it is kept for the comparison with the sources.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlagWindow {
    pub cao: f64,
    pub sio2: f64,
    pub al2o3: f64,
    pub feo: f64,
    pub basicity: f64,
    pub in_window: bool,
}

/// Which balance set the fuel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limit {
    /// The reduction-and-melting zone.
    Lower,
    /// The whole furnace with the top gas at its lowest temperature.
    Upper,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Smelt {
    pub pig_iron: Lot,
    pub slag: Lot,
    /// Top gas, mol (CO, CO2, N2, H2 and the steam of the clay).
    pub top_gas_mol: BTreeMap<Species, f64>,
    pub top_gas_k: f64,
    /// Air blown, mol (O2 and N2 of the blast).
    pub blast_o2_mol: f64,
    pub blast_n2_mol: f64,
    /// Share of the top gas the stove burns (0 without a stove).
    pub stove_gas_share: f64,
    /// Heat the stove gives the blast, J.
    pub stove_heat_j: f64,
    pub blast_k: f64,
    /// Share of the wustite oxygen removed by gas (the rest by carbon).
    pub indirect_share: f64,
    pub tuyere_carbon_mol: f64,
    pub limit: Limit,
    /// The liquidus judgement of the day's slag and the hearth temperature
    /// the balance used (MET1d-2b).
    pub judgement: Judgement,
    /// IRON1a's four-oxide window, for comparison only.
    pub slag_window: SlagWindow,
    pub enthalpy_in_j: f64,
    pub enthalpy_out_j: f64,
    pub heat_loss_j: f64,
    pub residual_j: f64,
    /// Heat surplus of the reduction-and-melting zone (>= 0 when it closes).
    pub lower_zone_surplus_j: f64,
    pub scale: Scale,
    pub estimated_data: bool,
    /// Ash remainder and oxides without heat data, kg (into the slag).
    pub inert_without_heat_data_kg: BTreeMap<String, f64>,
}

/// The burden's amounts, mol, gathered from the lots.
#[derive(Debug, Clone, Default)]
struct Amounts {
    fe: f64,
    oxide_o: f64,
    cao: f64,
    calcite: f64,
    sio2: f64,
    al2o3: f64,
    mgo: f64,
    /// Steam of the burden's clay (kaolinite).
    h2o: f64,
    /// Ash P2O5, mol.
    p2o5: f64,
    fixed_c: f64,
    volatile_co: f64,
    h2: f64,
    n2: f64,
    s: f64,
    p: f64,
    /// Fuel enthalpy at 298.15 K: the organic matter by definition (its
    /// volatiles as CO) and the ash oxides.
    fuel_h298: f64,
    /// Ash remainder and oxides without heat data, kg by record.
    ash: BTreeMap<String, f64>,
    /// Oxides without heat data, mol by formula.
    minor: BTreeMap<String, f64>,
}

impl Amounts {
    /// These amounts plus `factor` times `other` (a burden and its fuel).
    fn plus_scaled(&self, other: &Self, factor: f64) -> Self {
        let mut ash = self.ash.clone();
        for (record, kg) in &other.ash {
            *ash.entry(record.clone()).or_default() += kg * factor;
        }
        let mut minor = self.minor.clone();
        for (formula, mol) in &other.minor {
            *minor.entry(formula.clone()).or_default() += mol * factor;
        }
        Self {
            fe: self.fe + factor * other.fe,
            oxide_o: self.oxide_o + factor * other.oxide_o,
            cao: self.cao + factor * other.cao,
            calcite: self.calcite + factor * other.calcite,
            sio2: self.sio2 + factor * other.sio2,
            al2o3: self.al2o3 + factor * other.al2o3,
            mgo: self.mgo + factor * other.mgo,
            h2o: self.h2o + factor * other.h2o,
            p2o5: self.p2o5 + factor * other.p2o5,
            fixed_c: self.fixed_c + factor * other.fixed_c,
            volatile_co: self.volatile_co + factor * other.volatile_co,
            h2: self.h2 + factor * other.h2,
            n2: self.n2 + factor * other.n2,
            s: self.s + factor * other.s,
            p: self.p + factor * other.p,
            fuel_h298: self.fuel_h298 + factor * other.fuel_h298,
            ash,
            minor,
        }
    }
}

/// Enthalpy given to P2O5 at every temperature: that of its reduction
/// products 2 P + 5 CO - 5 C at 298.15 K, so that its reduction carries no
/// heat [simplification: no P2O5 heat data]. J/mol.
fn p2o5_enthalpy(thermo: &Thermochemistry) -> Result<f64, Error> {
    Ok(5.0
        * (thermo
            .at(Species::CarbonMonoxide, REFERENCE_K)?
            .enthalpy_j_per_mol
            - thermo.at(Species::Carbon, REFERENCE_K)?.enthalpy_j_per_mol))
}

/// An ash oxide component (a solid chemical of an analysed ash) into the
/// amounts; returns its enthalpy at 298.15 K, None when it is not one.
fn ash_oxide(
    formula: &str,
    mol: f64,
    a: &mut Amounts,
    thermo: &Thermochemistry,
) -> Result<Option<f64>, Error> {
    let h = |s: Species| {
        thermo
            .at(s, REFERENCE_K)
            .map(|p| mol * p.enthalpy_j_per_mol)
    };
    Ok(Some(match formula {
        "SiO2" => {
            a.sio2 += mol;
            h(Species::Quartz)?
        }
        "Al2O3" => {
            a.al2o3 += mol;
            h(Species::Corundum)?
        }
        "Fe2O3" => {
            a.fe += 2.0 * mol;
            a.oxide_o += 3.0 * mol;
            h(Species::Hematite)?
        }
        "CaO" => {
            a.cao += mol;
            h(Species::Lime)?
        }
        "MgO" => {
            a.mgo += mol;
            h(Species::Periclase)?
        }
        "P2O5" => {
            a.p2o5 += mol;
            mol * p2o5_enthalpy(thermo)?
        }
        f if MINOR_OXIDES.contains(&f) => {
            *a.minor.entry(f.to_owned()).or_default() += mol;
            0.0
        }
        _ => return Ok(None),
    }))
}

fn burden_lot(lot: &Lot, a: &mut Amounts, thermo: &Thermochemistry) -> Result<f64, Error> {
    let mut h = 0.0;
    for c in &lot.components {
        match c {
            Component::Phase { species, mol } if BURDEN_PHASES.contains(species) => {
                h += mol * thermo.at(*species, REFERENCE_K)?.enthalpy_j_per_mol;
                match species {
                    Species::Hematite => {
                        a.fe += 2.0 * mol;
                        a.oxide_o += 3.0 * mol;
                    }
                    Species::Magnetite => {
                        a.fe += 3.0 * mol;
                        a.oxide_o += 4.0 * mol;
                    }
                    Species::Wustite => {
                        a.fe += 0.947 * mol;
                        a.oxide_o += mol;
                    }
                    Species::Quartz => a.sio2 += mol,
                    Species::Calcite => {
                        a.calcite += mol;
                        a.cao += mol;
                    }
                    Species::Lime => a.cao += mol,
                    // The clay dehydrates in the preheating zone.
                    Species::Kaolinite => {
                        a.al2o3 += mol;
                        a.sio2 += 2.0 * mol;
                        a.h2o += 2.0 * mol;
                    }
                    Species::Corundum => a.al2o3 += mol,
                    Species::Periclase => a.mgo += mol,
                    _ => unreachable!(),
                }
            }
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if phase == "s" => match ash_oxide(formula, *mol, a, thermo)? {
                Some(x) => h += x,
                None => {
                    return Err(Error::Range(
                        "burden component outside the blast furnace model",
                    ));
                }
            },
            Component::Unresolved { record, mass_kg } => {
                *a.ash.entry(record.clone()).or_default() += mass_kg;
            }
            _ => {
                return Err(Error::Range(
                    "burden component outside the blast furnace model",
                ));
            }
        }
    }
    Ok(h)
}

fn fuel_lot(
    lot: &Lot,
    a: &mut Amounts,
    thermo: &Thermochemistry,
    elements: &ElementTable,
) -> Result<(), Error> {
    let mut volatile_co = 0.0;
    for c in &lot.components {
        match c {
            Component::Phase {
                species: Species::Carbon,
                mol,
            } => a.fixed_c += mol,
            Component::Matrix {
                mass_kg,
                mass_fractions,
                ..
            } => {
                let mut mol = BTreeMap::new();
                for (e, x) in mass_fractions {
                    if !matches!(e.as_str(), "C" | "H" | "O" | "N" | "S" | "P") {
                        return Err(Error::Range("fuel element outside the model"));
                    }
                    mol.insert(
                        e.as_str(),
                        x * mass_kg / super::lot::species_molar_mass_formula(e, elements)?,
                    );
                }
                let get = |e: &str| mol.get(e).copied().unwrap_or(0.0);
                if get("O") > get("C") {
                    return Err(Error::Range("fuel with more oxygen than carbon"));
                }
                a.fixed_c += get("C") - get("O");
                volatile_co += get("O");
                a.h2 += get("H") / 2.0;
                a.n2 += get("N") / 2.0;
                a.s += get("S");
                a.p += get("P");
            }
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if phase == "s" => match ash_oxide(formula, *mol, a, thermo)? {
                Some(x) => a.fuel_h298 += x,
                None => return Err(Error::Range("fuel component outside the model")),
            },
            Component::Unresolved { record, mass_kg } => {
                *a.ash.entry(record.clone()).or_default() += mass_kg;
            }
            _ => return Err(Error::Range("fuel component outside the model")),
        }
    }
    a.volatile_co += volatile_co;
    a.fuel_h298 += volatile_co
        * thermo
            .at(Species::CarbonMonoxide, REFERENCE_K)?
            .enthalpy_j_per_mol;
    Ok(())
}

/// Enthalpies of the fixed states the model uses (J/mol).
struct States {
    w_r: f64,
    cao_r: f64,
    sio2_r: f64,
    al2o3_r: f64,
    mgo_r: f64,
    c_r: f64,
    co_r: f64,
    co2_r: f64,
    n2_r: f64,
    o2_b: f64,
    n2_b: f64,
    /// P2O5 at any temperature (see [`p2o5_enthalpy`]).
    p2o5: f64,
    x_w: f64,
    estimated: bool,
    /// Molar masses, kg/mol.
    fe_kg: f64,
    c_kg: f64,
    si_kg: f64,
    s_kg: f64,
    p_kg: f64,
    cao_kg: f64,
    sio2_kg: f64,
    al2o3_kg: f64,
    mgo_kg: f64,
    p2o5_kg: f64,
    minor_kg: BTreeMap<&'static str, f64>,
    /// CO, CO2, N2, H2, steam at the lowest top-gas temperature, J/mol.
    gas_min: [f64; 5],
}

/// Enthalpies of the pig iron and slag phases at one hearth temperature.
struct Hearth {
    fe: f64,
    c: f64,
    si: f64,
    pw: f64,
    cao: f64,
    sio2: f64,
    al2o3: f64,
    mgo: f64,
    estimated: bool,
}

const TOP_GAS: [Species; 5] = [
    Species::CarbonMonoxide,
    Species::CarbonDioxide,
    Species::Nitrogen,
    Species::Hydrogen,
    Species::Steam,
];

fn states(
    thermo: &Thermochemistry,
    blast_k: f64,
    elements: &ElementTable,
) -> Result<States, Error> {
    let m = &data()?.model;
    let kg = |s: Species| species_molar_mass(s, elements);
    let formula_kg = |f: &str| super::lot::species_molar_mass_formula(f, elements);
    let mut gas_min = [0.0; 5];
    for (h, s) in gas_min.iter_mut().zip(TOP_GAS) {
        *h = thermo.at(s, m.top_gas_min_k)?.enthalpy_j_per_mol;
    }
    let r = m.reserve_zone_k;
    let mut estimated = false;
    let mut at = |s: Species, k: f64| -> Result<f64, Error> {
        let p = thermo.at(s, k)?;
        estimated |= p.estimated;
        Ok(p.enthalpy_j_per_mol)
    };
    let mut minor_kg = BTreeMap::new();
    for f in MINOR_OXIDES {
        minor_kg.insert(f, formula_kg(f)?);
    }
    Ok(States {
        w_r: at(Species::Wustite, r)?,
        cao_r: at(Species::Lime, r)?,
        sio2_r: at(Species::Quartz, r)?,
        al2o3_r: at(Species::Corundum, r)?,
        mgo_r: at(Species::Periclase, r)?,
        c_r: at(Species::Carbon, r)?,
        co_r: at(Species::CarbonMonoxide, r)?,
        co2_r: at(Species::CarbonDioxide, r)?,
        n2_r: at(Species::Nitrogen, r)?,
        o2_b: at(Species::Oxygen, blast_k)?,
        n2_b: at(Species::Nitrogen, blast_k)?,
        p2o5: p2o5_enthalpy(thermo)?,
        x_w: wustite_iron_oxidation(thermo, r)?,
        estimated,
        fe_kg: kg(Species::Iron)?,
        c_kg: kg(Species::Carbon)?,
        si_kg: kg(Species::Silicon)?,
        s_kg: formula_kg("S")?,
        p_kg: formula_kg("P")?,
        cao_kg: kg(Species::Lime)?,
        sio2_kg: kg(Species::Quartz)?,
        al2o3_kg: kg(Species::Corundum)?,
        mgo_kg: kg(Species::Periclase)?,
        p2o5_kg: formula_kg("P2O5")?,
        minor_kg,
        gas_min,
    })
}

/// The hearth's phases at `kelvin`: liquid iron (delta iron plus the
/// printed heat of fusion), graphite, silicon (liquid above 1685 K), the
/// slag's pseudowollastonite plus its heat of fusion, and the solid oxides
/// (the free silica as quartz up to its last printed row, cristobalite
/// above).
fn hearth(thermo: &Thermochemistry, kelvin: f64) -> Result<Hearth, Error> {
    let mut estimated = false;
    let mut at = |s: Species| -> Result<f64, Error> {
        let p = thermo.at(s, kelvin)?;
        estimated |= p.estimated;
        Ok(p.enthalpy_j_per_mol)
    };
    let fe_fusion = thermo
        .fusion(Species::Iron)
        .ok_or(Error::Data("missing iron fusion".into()))?
        .0;
    let pw_fusion = thermo
        .fusion(Species::Pseudowollastonite)
        .ok_or(Error::Data("missing pseudowollastonite fusion".into()))?
        .0;
    let silica = if kelvin <= thermo.range(Species::Quartz).1 {
        Species::Quartz
    } else {
        Species::Cristobalite
    };
    Ok(Hearth {
        fe: at(Species::Iron)? + fe_fusion,
        c: at(Species::Carbon)?,
        si: at(Species::Silicon)?,
        pw: at(Species::Pseudowollastonite)? + pw_fusion,
        cao: at(Species::Lime)?,
        sio2: at(silica)?,
        al2o3: at(Species::Corundum)?,
        mgo: at(Species::Periclase)?,
        estimated,
    })
}

/// The products of a charge (no fuel dependence but through the ash).
struct Products {
    n_fe: f64,
    n_c: f64,
    n_si: f64,
    s_pig: f64,
    s_slag: f64,
    p_pig: f64,
    p_slag: f64,
    /// Ash P2O5 left in the slag, and the carbon its reduced part takes, mol.
    p2o5_slag: f64,
    p2o5_carbon: f64,
    sio2_slag: f64,
}

/// The slag's masses for the liquidus: lime, alumina, silica, magnesia and
/// everything else, kg.
struct SlagMasses {
    cao: f64,
    al2o3: f64,
    sio2: f64,
    mgo: f64,
    other: f64,
}

fn composition(a: &Amounts, st: &States) -> Result<Products, Error> {
    let m = &data()?.model;
    let (fe_kg, c_kg, si_kg, s_kg, p_kg) = (st.fe_kg, st.c_kg, st.si_kg, st.s_kg, st.p_kg);
    let m_fe = a.fe * fe_kg;
    // Phosphorus: the share of the fuel's P and of the ash P2O5 that goes
    // into the pig iron [provisional]; P2O5 is reduced by carbon to CO.
    let p2o5_reduced = a.p2o5 * m.phosphorus_to_metal;
    let p_pig = a.p * m.phosphorus_to_metal + 2.0 * p2o5_reduced;
    // Sulfur: (S in slag, %) = L (S in pig, %), with the slag and pig masses
    // before the sulfur itself [simplification].
    let minor_kg: f64 = a
        .minor
        .iter()
        .map(|(f, n)| n * st.minor_kg.get(f.as_str()).copied().unwrap_or(0.0))
        .sum();
    let slag0 = a.cao * st.cao_kg
        + a.sio2 * st.sio2_kg
        + a.al2o3 * st.al2o3_kg
        + a.mgo * st.mgo_kg
        + minor_kg
        + a.ash.values().sum::<f64>();
    let pig0 = m_fe / (1.0 - m.pig_carbon_mass_fraction - m.pig_silicon_mass_fraction);
    let s_pig = a.s / (1.0 + m.sulfur_slag_metal_ratio * slag0 / pig0.max(1e-300));
    let base = m_fe + s_pig * s_kg + p_pig * p_kg;
    let mut n_si = m.pig_silicon_mass_fraction * base
        / (1.0 - m.pig_carbon_mass_fraction - m.pig_silicon_mass_fraction)
        / si_kg;
    if n_si > a.sio2 {
        n_si = a.sio2;
    }
    let pig_kg = (base + n_si * si_kg) / (1.0 - m.pig_carbon_mass_fraction);
    let n_c = m.pig_carbon_mass_fraction * pig_kg / c_kg;
    Ok(Products {
        n_fe: a.fe,
        n_c,
        n_si,
        s_pig,
        s_slag: a.s - s_pig,
        p_pig,
        p_slag: a.p - a.p * m.phosphorus_to_metal,
        p2o5_slag: a.p2o5 - p2o5_reduced,
        p2o5_carbon: 5.0 * p2o5_reduced,
        sio2_slag: a.sio2 - n_si,
    })
}

fn slag_masses(a: &Amounts, p: &Products, st: &States) -> SlagMasses {
    let minor_kg: f64 = a
        .minor
        .iter()
        .map(|(f, n)| n * st.minor_kg.get(f.as_str()).copied().unwrap_or(0.0))
        .sum();
    SlagMasses {
        cao: a.cao * st.cao_kg,
        al2o3: a.al2o3 * st.al2o3_kg,
        sio2: p.sio2_slag * st.sio2_kg,
        mgo: a.mgo * st.mgo_kg,
        other: minor_kg
            + p.p2o5_slag * st.p2o5_kg
            + p.s_slag * st.s_kg
            + p.p_slag * st.p_kg
            + a.ash.values().sum::<f64>(),
    }
}

/// The liquidus judgement of a slag's masses (the furnace's hearth rule).
fn judgement_of(s: &SlagMasses) -> Result<Judgement, Error> {
    let m = &data()?.model;
    slag::judge_slag(
        [s.cao, s.al2o3, s.sio2, s.mgo, s.other],
        m.hearth_k,
        m.hearth_max_k,
        m.slag_superheat_k,
    )
}

/// Enthalpies of the pig iron and slag at the hearth.
fn product_enthalpy(a: &Amounts, p: &Products, st: &States, h: &Hearth) -> (f64, f64) {
    let pw = a.cao.min(p.sio2_slag);
    (
        p.n_fe * h.fe + p.n_c * h.c + p.n_si * h.si,
        pw * h.pw
            + (a.cao - pw) * h.cao
            + (p.sio2_slag - pw) * h.sio2
            + a.al2o3 * h.al2o3
            + a.mgo * h.mgo
            + p.p2o5_slag * st.p2o5,
    )
}

/// One state of the furnace for a given tuyere carbon (mol).
struct Balance {
    indirect: f64,
    /// Fixed carbon this state needs, mol.
    carbon: f64,
    lower_surplus: f64,
    /// CO and CO2 rising out of the reserve zone, before the preheating
    /// zone's reductions.
    co: f64,
    co2: f64,
    blast_o2: f64,
    blast_n2: f64,
}

#[allow(clippy::too_many_arguments)] // The states of one balance.
fn balance(
    c_t: f64,
    a: &Amounts,
    p: &Products,
    st: &States,
    op: &Operation,
    pig_h: f64,
    slag_h: f64,
) -> Balance {
    let wustite = a.fe / 0.947;
    let k = op.scale.gas_utilization * st.x_w;
    let gas = c_t + wustite + 2.0 * p.n_si;
    let indirect = (k * gas / (1.0 + k)).min(wustite);
    let direct = wustite - indirect;
    let carbon = c_t + direct + p.n_c + 2.0 * p.n_si + p.p2o5_carbon;
    let blast_o2 = c_t / 2.0;
    let blast_n2 = blast_o2 * (1.0 - AIR_OXYGEN_MOLE_FRACTION) / AIR_OXYGEN_MOLE_FRACTION;
    let co = c_t + direct + 2.0 * p.n_si - indirect + p.p2o5_carbon;
    let co2 = indirect;
    let h_in = wustite * st.w_r
        + a.cao * st.cao_r
        + a.sio2 * st.sio2_r
        + a.al2o3 * st.al2o3_r
        + a.mgo * st.mgo_r
        + a.p2o5 * st.p2o5
        + carbon * st.c_r
        + blast_o2 * st.o2_b
        + blast_n2 * st.n2_b;
    let h_out = pig_h + slag_h + co * st.co_r + co2 * st.co2_r + blast_n2 * st.n2_r;
    Balance {
        indirect,
        carbon,
        lower_surplus: h_in - h_out - op.scale.loss_lower_j_per_day,
        co,
        co2,
        blast_o2,
        blast_n2,
    }
}

/// Tuyere carbon for a given fixed carbon, in closed form: the carbon
/// equation c_t + direct + n_C + 2 n_Si + C(P2O5) = fixed is linear in c_t on
/// each side of the point where the gas reduces all the wustite. 0 when the
/// fixed carbon does not even cover the reductions (the caller sees the
/// shortfall in `Balance::carbon`).
fn tuyere_carbon(fixed_c: f64, a: &Amounts, p: &Products, st: &States, op: &Operation) -> f64 {
    let wustite = a.fe / 0.947;
    let k = op.scale.gas_utilization * st.x_w;
    let share = k / (1.0 + k);
    let rest = fixed_c - p.n_c - 2.0 * p.n_si - p.p2o5_carbon;
    // Some wustite left for carbon: c_t (1 - share) = rest - w + share (w + 2 n_Si).
    let partial = (rest - wustite + share * (wustite + 2.0 * p.n_si)) / (1.0 - share);
    let c_t = if share * (partial + wustite + 2.0 * p.n_si) < wustite {
        partial
    } else {
        // The gas reduces all of it: no direct reduction.
        rest
    };
    c_t.max(0.0)
}

/// The top gas for a state (CO, CO2, N2, H2, steam), mol; None when the gas
/// cannot carry the preheating zone's reductions.
fn top_gas(b: &Balance, a: &Amounts) -> Option<BTreeMap<Species, f64>> {
    let up = a.oxide_o - a.fe / 0.947;
    let co = b.co - up + a.volatile_co;
    if co < 0.0 || up < -1e-12 * a.oxide_o.max(1.0) {
        return None;
    }
    Some(
        [
            (Species::CarbonMonoxide, co),
            (Species::CarbonDioxide, b.co2 + up + a.calcite),
            (Species::Nitrogen, b.blast_n2 + a.n2),
            (Species::Hydrogen, a.h2),
            (Species::Steam, a.h2o),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0.0)
        .collect(),
    )
}

fn gas_enthalpy(
    thermo: &Thermochemistry,
    gas: &BTreeMap<Species, f64>,
    kelvin: f64,
) -> Result<f64, Error> {
    let mut h = 0.0;
    for (s, n) in gas {
        h += n * thermo.at(*s, kelvin)?.enthalpy_j_per_mol;
    }
    Ok(h)
}

struct Charge {
    amounts: Amounts,
    burden_h298: f64,
}

fn gather(
    thermo: &Thermochemistry,
    ore: &Lot,
    flux: Option<&Lot>,
    fuel: &Lot,
    elements: &ElementTable,
) -> Result<Charge, Error> {
    ore.validate(elements)?;
    fuel.validate(elements)?;
    let mut a = Amounts::default();
    let mut h = burden_lot(ore, &mut a, thermo)?;
    if let Some(flux) = flux {
        flux.validate(elements)?;
        h += burden_lot(flux, &mut a, thermo)?;
    }
    if a.fe <= 0.0 {
        return Err(Error::Range("the ore carries no iron oxide"));
    }
    fuel_lot(fuel, &mut a, thermo, elements)?;
    Ok(Charge {
        amounts: a,
        burden_h298: h,
    })
}

/// Products, their judgement and their enthalpies at the hearth the slag
/// sets.
struct Outcome {
    p: Products,
    judgement: Judgement,
    hearth: Hearth,
    pig_h: f64,
    slag_h: f64,
}

fn outcome(a: &Amounts, st: &States, thermo: &Thermochemistry) -> Result<Outcome, Error> {
    let p = composition(a, st)?;
    let judgement = judgement_of(&slag_masses(a, &p, st))?;
    let hearth = hearth(thermo, judgement.hearth_k)?;
    let (pig_h, slag_h) = product_enthalpy(a, &p, st, &hearth);
    Ok(Outcome {
        p,
        judgement,
        hearth,
        pig_h,
        slag_h,
    })
}

/// Whether the charge with this fuel closes both balances (lower zone and
/// whole furnace with the top gas at its lowest temperature).
fn feasible(
    a: &Amounts,
    burden_h298: f64,
    st: &States,
    op: &Operation,
    thermo: &Thermochemistry,
) -> Result<bool, Error> {
    let o = outcome(a, st, thermo)?;
    let p = &o.p;
    let c_t = tuyere_carbon(a.fixed_c, a, p, st, op);
    let b = balance(c_t, a, p, st, op, o.pig_h, o.slag_h);
    if b.carbon > a.fixed_c * (1.0 + 1e-12) + 1e-12 || b.lower_surplus < 0.0 {
        return Ok(false);
    }
    let Some(gas) = top_gas(&b, a) else {
        return Ok(false);
    };
    let h_in = burden_h298 + a.fuel_h298 + b.blast_o2 * st.o2_b + b.blast_n2 * st.n2_b;
    let gas_h: f64 = TOP_GAS
        .iter()
        .zip(st.gas_min)
        .map(|(s, h)| gas.get(s).copied().unwrap_or(0.0) * h)
        .sum();
    let loss = op.scale.loss_lower_j_per_day + op.scale.loss_upper_j_per_day;
    Ok(h_in - o.pig_h - o.slag_h - gas_h - loss >= 0.0)
}

/// IRON1a's window on the four-oxide sum (MET1d-2 decision Q2 A), for
/// comparison: CaO 25-47 %, SiO2 33-56 %, Al2O3 11-23 % are not checked, only
/// FeO, B2 = CaO/SiO2 and SiO2 > 0 as in MET1d-2.
pub fn slag_window(
    cao_kg: f64,
    sio2_kg: f64,
    al2o3_kg: f64,
    feo_kg: f64,
) -> Result<SlagWindow, Error> {
    let m = &data()?.model;
    let sum = cao_kg + sio2_kg + al2o3_kg + feo_kg;
    let share = |x: f64| if sum > 0.0 { x / sum } else { 0.0 };
    let basicity = if sio2_kg > 0.0 {
        cao_kg / sio2_kg
    } else {
        f64::INFINITY
    };
    let in_window = sio2_kg > 0.0
        && share(feo_kg) <= m.slag_feo_max
        && (m.slag_basicity_min..=m.slag_basicity_max).contains(&basicity);
    Ok(SlagWindow {
        cao: share(cao_kg),
        sio2: share(sio2_kg),
        al2o3: share(al2o3_kg),
        feo: share(feo_kg),
        basicity,
        in_window,
    })
}

/// The least fuel (kg of `fuel`'s composition) for the charge; None when no
/// amount closes the balances (e.g. the losses alone exceed what the gas can
/// carry). `fuel` is any amount of the fuel: only its composition is used.
pub fn fuel_needed(
    thermo: &Thermochemistry,
    ore: &Lot,
    flux: Option<&Lot>,
    fuel: &Lot,
    op: &Operation,
    elements: &ElementTable,
) -> Result<Option<f64>, Error> {
    check_operation(op)?;
    let unit_kg = fuel.mass_kg(elements)?;
    if unit_kg <= 0.0 {
        return Err(Error::Input("fuel lot is empty"));
    }
    let st = states(thermo, op.blast_k, elements)?;
    let base = gather(thermo, ore, flux, &fuel.scaled(0.0), elements)?;
    // The fuel's amounts per kg (the balances take the burden plus kg times
    // these; no lot is built inside the search).
    let mut per_kg = Amounts::default();
    fuel_lot(&fuel.scaled(1.0 / unit_kg), &mut per_kg, thermo, elements)?;
    let with = |kg: f64| -> Result<bool, Error> {
        feasible(
            &base.amounts.plus_scaled(&per_kg, kg),
            base.burden_h298,
            &st,
            op,
            thermo,
        )
    };
    // Bracket: from the iron's mass upwards (the fuel of any real furnace is
    // of that order); give up beyond 1,000 times.
    let iron_kg = base.amounts.fe * 0.055845;
    let mut high = iron_kg.max(1e-6);
    let mut tries = 0;
    while !with(high)? {
        high *= 2.0;
        tries += 1;
        if tries > 10 {
            return Ok(None);
        }
    }
    let mut low = 0.0;
    for _ in 0..BISECTION_STEPS {
        let mid = 0.5 * (low + high);
        if with(mid)? {
            high = mid;
        } else {
            low = mid;
        }
    }
    // A hair above the bracket's end, so that the lots built from it (whose
    // amounts round differently from the per-kg sums) stay on the closing
    // side where the slag's judgement changes with its ash (MET1d-2b.1).
    Ok(Some(high * (1.0 + 1e-9)))
}

fn check_operation(op: &Operation) -> Result<(), Error> {
    let m = &data()?.model;
    if !(op.blast_k.is_finite() && op.blast_k >= REFERENCE_K) {
        return Err(Error::Input("blast below the first printed row"));
    }
    if op.blast_k > m.stove_max_blast_k || (!op.stove && op.blast_k > REFERENCE_K) {
        return Err(Error::Input(
            "blast temperature needs a stove within its range",
        ));
    }
    Ok(())
}

/// Smelt the charge with all of `fuel`: the top-gas temperature closes the
/// whole-furnace balance. Fails when the fuel does not close both balances
/// (use [`fuel_needed`] first).
pub fn smelt(
    thermo: &Thermochemistry,
    ore: &Lot,
    flux: Option<&Lot>,
    fuel: &Lot,
    op: &Operation,
    elements: &ElementTable,
) -> Result<Smelt, Error> {
    check_operation(op)?;
    let m = &data()?.model;
    let st = states(thermo, op.blast_k, elements)?;
    let charge = gather(thermo, ore, flux, fuel, elements)?;
    let a = &charge.amounts;
    let o = outcome(a, &st, thermo)?;
    let p = &o.p;
    let c_t = tuyere_carbon(a.fixed_c, a, p, &st, op);
    let b = balance(c_t, a, p, &st, op, o.pig_h, o.slag_h);
    let scale = a.fixed_c.max(1.0);
    if (b.carbon - a.fixed_c).abs() > 1e-9 * scale {
        return Err(Error::Range("fuel too small for the reduction"));
    }
    let heat_scale = o.pig_h.abs().max(o.slag_h.abs()).max(1.0);
    if b.lower_surplus < -1e-9 * heat_scale {
        return Err(Error::Range("the hearth is short of heat"));
    }
    let gas = top_gas(&b, a).ok_or(Error::Range("the gas cannot reduce the ore"))?;
    let blast_h = b.blast_o2 * st.o2_b + b.blast_n2 * st.n2_b;
    let h_in = charge.burden_h298 + a.fuel_h298 + blast_h;
    let loss = op.scale.loss_lower_j_per_day + op.scale.loss_upper_j_per_day;
    let f = |k: f64| -> Result<f64, Error> {
        Ok(h_in - o.pig_h - o.slag_h - gas_enthalpy(thermo, &gas, k)? - loss)
    };
    let (mut low, mut high) = (m.top_gas_min_k, m.reserve_zone_k);
    if f(low)? < -1e-9 * heat_scale {
        return Err(Error::Range("the top gas cannot preheat the burden"));
    }
    if f(high)? > 0.0 {
        return Err(Error::Range(
            "the top gas would leave above the reserve zone",
        ));
    }
    for _ in 0..BISECTION_STEPS {
        let mid = 0.5 * (low + high);
        if f(mid)? > 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    // Calcination above the reserve zone at the shaft's CO2 pressure.
    if a.calcite > 0.0 {
        let total: f64 = gas.values().sum();
        let co2 = gas.get(&Species::CarbonDioxide).copied().unwrap_or(0.0);
        match calcite_decomposition_temperature(thermo, SHAFT_PA * co2 / total)? {
            Some(k) if k < m.reserve_zone_k => {}
            _ => {
                return Err(Error::Range(
                    "limestone does not calcine above the reserve zone",
                ));
            }
        }
    }
    let top_k = 0.5 * (low + high);
    let h_out = o.pig_h + o.slag_h + gas_enthalpy(thermo, &gas, top_k)?;
    let residual = h_in - h_out - loss;
    if residual.abs() > 1e-6 * h_in.abs().max(h_out.abs()).max(1.0) {
        return Err(Error::Balance(format!("enthalpy residual {residual} J")));
    }
    // Stove: the blast's heat above 298.15 K from the top gas's CO and H2.
    let (stove_share, stove_heat) = if op.stove && op.blast_k > REFERENCE_K {
        let heat = blast_h
            - b.blast_o2 * thermo.at(Species::Oxygen, REFERENCE_K)?.enthalpy_j_per_mol
            - b.blast_n2
                * thermo
                    .at(Species::Nitrogen, REFERENCE_K)?
                    .enthalpy_j_per_mol;
        let h = |s: Species| thermo.at(s, REFERENCE_K).map(|p| p.enthalpy_j_per_mol);
        let co_lhv =
            h(Species::CarbonMonoxide)? + 0.5 * h(Species::Oxygen)? - h(Species::CarbonDioxide)?;
        let h2_lhv = h(Species::Hydrogen)? + 0.5 * h(Species::Oxygen)? - h(Species::Steam)?;
        let fuel_heat = gas.get(&Species::CarbonMonoxide).copied().unwrap_or(0.0) * co_lhv
            + gas.get(&Species::Hydrogen).copied().unwrap_or(0.0) * h2_lhv;
        let share = heat / (m.stove_efficiency * fuel_heat);
        if !(share.is_finite() && share <= 1.0) {
            return Err(Error::Range("the top gas cannot heat the blast"));
        }
        (share, heat)
    } else {
        (0.0, 0.0)
    };
    let pig_iron = pig_lot(p, &ore.origin);
    let slag = slag_lot(a, p, &ore.origin);
    check_elements(ore, flux, fuel, &b, &pig_iron, &slag, &gas, elements)?;
    let kg = |s: Species, n: f64| species_molar_mass(s, elements).map(|m| m * n);
    let window = slag_window(
        kg(Species::Lime, a.cao)?,
        kg(Species::Quartz, p.sio2_slag)?,
        kg(Species::Corundum, a.al2o3)?,
        0.0,
    )?;
    let mut inert = a.ash.clone();
    for (formula, record) in ASH_COMPONENT_OXIDES {
        if let Some(n) = a.minor.get(formula) {
            *inert.entry(record.to_owned()).or_default() +=
                n * st.minor_kg.get(formula).copied().unwrap_or(0.0);
        }
    }
    Ok(Smelt {
        pig_iron,
        slag,
        top_gas_mol: gas,
        top_gas_k: top_k,
        blast_o2_mol: b.blast_o2,
        blast_n2_mol: b.blast_n2,
        stove_gas_share: stove_share,
        stove_heat_j: stove_heat,
        blast_k: op.blast_k,
        indirect_share: b.indirect / (a.fe / 0.947),
        tuyere_carbon_mol: c_t,
        limit: if b.lower_surplus <= 1e-6 * heat_scale {
            Limit::Lower
        } else {
            Limit::Upper
        },
        judgement: o.judgement,
        slag_window: window,
        enthalpy_in_j: h_in,
        enthalpy_out_j: h_out,
        heat_loss_j: loss,
        residual_j: residual,
        lower_zone_surplus_j: b.lower_surplus,
        scale: op.scale,
        estimated_data: st.estimated || o.hearth.estimated,
        inert_without_heat_data_kg: inert,
    })
}

/// The pig iron and slag a charge makes with `fuel` (its ash included),
/// without the heat balance: the pig iron's mass sets the furnace's rated
/// make, the slag's composition the liquidus judgement before the day's
/// charge is decided.
pub fn charge_products(
    thermo: &Thermochemistry,
    ore: &Lot,
    flux: Option<&Lot>,
    fuel: &Lot,
    elements: &ElementTable,
) -> Result<(Lot, Lot), Error> {
    let st = states(thermo, REFERENCE_K, elements)?;
    let charge = gather(thermo, ore, flux, fuel, elements)?;
    let p = composition(&charge.amounts, &st)?;
    Ok((
        pig_lot(&p, &ore.origin),
        slag_lot(&charge.amounts, &p, &ore.origin),
    ))
}

/// Pig iron a charge makes, kg (sets the furnace's rated make).
pub fn pig_iron_kg(
    thermo: &Thermochemistry,
    ore: &Lot,
    flux: Option<&Lot>,
    elements: &ElementTable,
) -> Result<f64, Error> {
    let empty = Lot::new("material.coke", "", Vec::new());
    charge_products(thermo, ore, flux, &empty, elements)?
        .0
        .mass_kg(elements)
}

/// The liquidus judgement of a slag lot (e.g. the day's slag with the slag
/// held in the hearth): lime, alumina, silica and magnesia against the
/// measured liquidus; every other component counts as the other oxides.
pub fn slag_judgement(slag: &Lot, elements: &ElementTable) -> Result<Judgement, Error> {
    let (mut cao, mut al2o3, mut sio2, mut mgo, mut other) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for c in &slag.components {
        let kg = match c {
            Component::Phase { species, mol } => species_molar_mass(*species, elements)? * mol,
            Component::Chemical { formula, mol, .. } => {
                super::lot::species_molar_mass_formula(formula, elements)? * mol
            }
            Component::Matrix { mass_kg, .. } | Component::Unresolved { mass_kg, .. } => *mass_kg,
        };
        let formula = match c {
            Component::Phase { species, .. } => species.formula(),
            Component::Chemical { formula, .. } => formula.as_str(),
            _ => "",
        };
        match formula {
            "CaO" => cao += kg,
            "Al2O3" => al2o3 += kg,
            "SiO2" => sio2 += kg,
            "MgO" => mgo += kg,
            _ => other += kg,
        }
    }
    judgement_of(&SlagMasses {
        cao,
        al2o3,
        sio2,
        mgo,
        other,
    })
}

fn pig_lot(p: &Products, origin: &str) -> Lot {
    let mut c = vec![
        Component::Phase {
            species: Species::Iron,
            mol: p.n_fe,
        },
        Component::Phase {
            species: Species::Carbon,
            mol: p.n_c,
        },
    ];
    if p.n_si > 0.0 {
        c.push(Component::Phase {
            species: Species::Silicon,
            mol: p.n_si,
        });
    }
    push_element(&mut c, SULFUR_RECORD, "S", p.s_pig);
    push_element(&mut c, PHOSPHORUS_RECORD, "P", p.p_pig);
    Lot::new(PIG_IRON_RECORD, origin, c)
}

fn slag_lot(a: &Amounts, p: &Products, origin: &str) -> Lot {
    let mut c = Vec::new();
    for (species, mol) in [
        (Species::Lime, a.cao),
        (Species::Quartz, p.sio2_slag),
        (Species::Corundum, a.al2o3),
        (Species::Periclase, a.mgo),
    ] {
        if mol > 0.0 {
            c.push(Component::Phase { species, mol });
        }
    }
    for (formula, record) in ASH_COMPONENT_OXIDES {
        let mol = if formula == "P2O5" {
            p.p2o5_slag
        } else {
            a.minor.get(formula).copied().unwrap_or(0.0)
        };
        if mol > 0.0 {
            c.push(Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: "s".into(),
                mol,
            });
        }
    }
    push_element(&mut c, SULFUR_RECORD, "S", p.s_slag);
    push_element(&mut c, PHOSPHORUS_RECORD, "P", p.p_slag);
    for (record, kg) in &a.ash {
        if *kg > 0.0 {
            c.push(Component::Unresolved {
                record: record.clone(),
                mass_kg: *kg,
            });
        }
    }
    Lot::new(SLAG_RECORD, origin, c)
}

fn push_element(c: &mut Vec<Component>, record: &str, formula: &str, mol: f64) {
    if mol > 0.0 {
        c.push(Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: "s".into(),
            mol,
        });
    }
}

#[allow(clippy::too_many_arguments)] // The flows of one balance.
fn check_elements(
    ore: &Lot,
    flux: Option<&Lot>,
    fuel: &Lot,
    b: &Balance,
    pig: &Lot,
    slag: &Lot,
    gas: &BTreeMap<Species, f64>,
    elements: &ElementTable,
) -> Result<(), Error> {
    let mut before = ore.element_mol(elements)?;
    let add = |into: &mut BTreeMap<String, f64>, m: BTreeMap<String, f64>| {
        for (e, n) in m {
            *into.entry(e).or_default() += n;
        }
    };
    if let Some(flux) = flux {
        add(&mut before, flux.element_mol(elements)?);
    }
    add(&mut before, fuel.element_mol(elements)?);
    *before.entry("O".into()).or_default() += 2.0 * b.blast_o2;
    *before.entry("N".into()).or_default() += 2.0 * b.blast_n2;
    let mut after = pig.element_mol(elements)?;
    add(&mut after, slag.element_mol(elements)?);
    for (s, n) in gas {
        for (e, x) in s.composition() {
            *after.entry((*e).to_owned()).or_default() += x * n;
        }
    }
    let scale = before.values().fold(0.0_f64, |m, v| m.max(*v));
    for e in before.keys().chain(after.keys()) {
        let x = before.get(e).copied().unwrap_or(0.0);
        let y = after.get(e).copied().unwrap_or(0.0);
        if (x - y).abs() > 1e-9 * scale {
            return Err(Error::Balance(format!("element {e}: {x} in, {y} out")));
        }
    }
    let ash_in: f64 = ore
        .unresolved_kg()
        .values()
        .chain(flux.map(|f| f.unresolved_kg()).unwrap_or_default().values())
        .chain(fuel.unresolved_kg().values())
        .sum();
    let ash_out: f64 = slag.unresolved_kg().values().sum();
    if (ash_in - ash_out).abs() > 1e-9 * ash_in.max(1.0) {
        return Err(Error::Balance("ash not conserved".into()));
    }
    Ok(())
}

/// Smelt with at most `fuel_available` (the whole lot the warehouse holds):
/// the charge is the share `fraction` of `ore` and `flux` for which the
/// fuel suffices (1 when it does for the whole charge). Returns the share and
/// the fuel kg, or None when not even a hundredth of the charge can be kept
/// hot. The caller takes the ore, flux and fuel and calls [`smelt`].
pub fn plan(
    thermo: &Thermochemistry,
    ore: &Lot,
    flux: Option<&Lot>,
    fuel_available: &Lot,
    op: &Operation,
    elements: &ElementTable,
) -> Result<Option<(f64, f64)>, Error> {
    let available = fuel_available.mass_kg(elements)?;
    let need = |share: f64| -> Result<Option<f64>, Error> {
        fuel_needed(
            thermo,
            &ore.scaled(share),
            flux.map(|f| f.scaled(share)).as_ref(),
            fuel_available,
            op,
            elements,
        )
    };
    if let Some(kg) = need(1.0)?
        && kg <= available
    {
        return Ok(Some((1.0, kg)));
    }
    let fits =
        |share: f64| -> Result<bool, Error> { Ok(need(share)?.is_some_and(|kg| kg <= available)) };
    let floor = 0.01;
    if !fits(floor)? {
        return Ok(None);
    }
    let (mut low, mut high) = (floor, 1.0);
    for _ in 0..40 {
        let mid = 0.5 * (low + high);
        if fits(mid)? {
            low = mid;
        } else {
            high = mid;
        }
    }
    let kg = need(low)?.ok_or(Error::Solve("fuel plan"))?;
    Ok(Some((low, kg)))
}
