//! ELEC4e: carbon anodes for the aluminium cell (docs/process/ELEC4-5.md).
//!
//! - [`calcine`]: a coke's hydrogen, oxygen and nitrogen are driven off (as H2, CH4, CO and N2);
//!   carbon, sulfur and ash stay.
//! - [`mix`]: the calcined filler and a tenth to a quarter of pitch make a green block.
//! - [`bake`]: the binder's volatiles leave between two temperatures and half its mass stays as
//!   coke. A block baked too cold still holds binder and is no anode.
//! - [`assay`]: ash, sulfur and the volatiles still in a block.
//!
//! Every step keeps every element; the ash passes through unchanged. Rates and cracking are not
//! modelled [simplification]; the temperature range of the binder's release is provisional.

pub mod params;
pub mod works;

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::{Species, Thermochemistry},
    },
};
use params::params;

pub const CALCINED_COKE: &str = "material.calcined_coke";
pub const GREEN_ANODE: &str = "material.green_anode";
pub const UNDERBAKED_ANODE: &str = "material.underbaked_anode";
pub const CARBON_ANODE: &str = crate::electro::aluminium::species::CARBON_ANODE;
/// The matrices of the cokes the filler may be.
pub const OVEN_COKE: &str = "material.coke";
pub const PETROLEUM_COKE: &str = "material.petroleum_still_coke";
pub const PITCH: &str = "material.pitch";
const CARBON_MATRIX: &str = "material.anode_carbon";
const BINDER_MATRIX: &str = "material.pitch_binder";
const GAS_MATERIAL: &str = "material.retort_gas";
const VOLATILES: &str = "material.carbonization_loss";
const WATER_RECORD: &str = "species.legacy_001";

const ROOM_K: f64 = 298.15;
const WATER_LATENT_J_PER_KG: f64 = 2.442e6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A lot holds something the process model does not know.
    Material,
    Input(&'static str),
    /// Outside the range of the model.
    Range(&'static str),
    Data(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Material => write!(f, "a material outside the anode model"),
            Self::Input(s) | Self::Range(s) => f.write_str(s),
            Self::Data(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for Error {}

impl From<crate::metallurgy::Error> for Error {
    fn from(e: crate::metallurgy::Error) -> Self {
        Self::Data(e.to_string())
    }
}

fn within(x: f64, low: f64, high: f64, what: &'static str) -> Result<(), Error> {
    if x.is_finite() && x >= low && x <= high {
        Ok(())
    } else {
        Err(Error::Range(what))
    }
}

fn atomic(e: &ElementTable, symbol: &str) -> Result<f64, Error> {
    Ok(species_molar_mass_formula(symbol, e)?)
}

/// Elements of a carbonaceous material, mol.
type Mols = BTreeMap<String, f64>;

fn get(m: &Mols, k: &str) -> f64 {
    m.get(k).copied().unwrap_or(0.0)
}

fn add(m: &mut Mols, k: &str, n: f64) {
    if n != 0.0 {
        *m.entry(k.to_owned()).or_insert(0.0) += n;
    }
}

fn mols_kg(m: &Mols, e: &ElementTable) -> Result<f64, Error> {
    let mut kg = 0.0;
    for (k, n) in m {
        kg += n * atomic(e, k)?;
    }
    Ok(kg)
}

fn matrix(record: &str, m: &Mols, e: &ElementTable) -> Result<Option<Component>, Error> {
    let mut kg = BTreeMap::new();
    for (k, n) in m {
        if *n > 0.0 {
            kg.insert(k.clone(), n * atomic(e, k)?);
        }
    }
    let total: f64 = kg.values().sum();
    Ok((total > 0.0).then(|| Component::Matrix {
        record: record.into(),
        mass_kg: total,
        mass_fractions: kg.into_iter().map(|(k, m)| (k, m / total)).collect(),
    }))
}

/// A lot taken apart: the carbonaceous matrices (by record), free water and the ash.
#[derive(Debug, Clone, Default)]
pub struct Parts {
    /// Carbon and what is bound with it, mol by element.
    pub carbon: Mols,
    /// What is left of the pitch binder, mol by element.
    pub binder: Mols,
    pub water_mol: f64,
    /// The ash, carried unchanged.
    pub ash: Vec<Component>,
}

fn is_ash_phase(s: Species) -> bool {
    matches!(
        s,
        Species::Quartz
            | Species::Hematite
            | Species::Corundum
            | Species::Lime
            | Species::Periclase
            | Species::Calcite
    )
}

impl Parts {
    /// Read a coke or an anode lot whose carbonaceous matter is in the matrices `allowed`.
    pub fn read(lot: &Lot, allowed: &[&str], e: &ElementTable) -> Result<Self, Error> {
        lot.validate(e)?;
        let mut p = Self::default();
        for c in &lot.components {
            match c {
                Component::Matrix {
                    record,
                    mass_kg,
                    mass_fractions,
                } => {
                    if !allowed.contains(&record.as_str()) {
                        return Err(Error::Material);
                    }
                    let to = if record == BINDER_MATRIX {
                        &mut p.binder
                    } else {
                        &mut p.carbon
                    };
                    for (k, x) in mass_fractions {
                        if !matches!(k.as_str(), "C" | "H" | "O" | "N" | "S") {
                            return Err(Error::Material);
                        }
                        add(to, k, x * mass_kg / atomic(e, k)?);
                    }
                }
                Component::Phase { species, mol } => {
                    if *species == Species::Carbon {
                        add(&mut p.carbon, "C", *mol);
                    } else if is_ash_phase(*species) {
                        p.ash.push(c.clone());
                    } else {
                        return Err(Error::Material);
                    }
                }
                Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => {
                    if record == WATER_RECORD {
                        p.water_mol += mol;
                    } else if formula == "C" && phase == "s" {
                        add(&mut p.carbon, "C", *mol);
                    } else if phase == "s" {
                        p.ash.push(c.clone());
                    } else {
                        return Err(Error::Material);
                    }
                }
                Component::Unresolved { .. } => p.ash.push(c.clone()),
            }
        }
        Ok(p)
    }

    /// Coal-tar pitch of the tar still: every chemical and matrix of it is binder.
    pub fn pitch(lot: &Lot, e: &ElementTable) -> Result<Self, Error> {
        lot.validate(e)?;
        if lot.material != PITCH {
            return Err(Error::Material);
        }
        let mut p = Self::default();
        for c in &lot.components {
            match c {
                Component::Unresolved { .. } => p.ash.push(c.clone()),
                other => {
                    let one = Lot::new(PITCH, "", vec![other.clone()]);
                    for (k, n) in one.element_mol(e)? {
                        if !matches!(k.as_str(), "C" | "H" | "O" | "N" | "S") {
                            return Err(Error::Material);
                        }
                        add(&mut p.binder, &k, n);
                    }
                }
            }
        }
        Ok(p)
    }

    pub fn ash_kg(&self, e: &ElementTable) -> Result<f64, Error> {
        Ok(Lot::new("material.coal_ash", "", self.ash.clone()).mass_kg(e)?)
    }

    pub fn mass_kg(&self, e: &ElementTable) -> Result<f64, Error> {
        Ok(mols_kg(&self.carbon, e)?
            + mols_kg(&self.binder, e)?
            + self.ash_kg(e)?
            + self.water_mol * atomic(e, "H2O")?)
    }

    fn lot(&self, material: &str, origin: &str, e: &ElementTable) -> Result<Lot, Error> {
        let mut components = Vec::new();
        components.extend(matrix(CARBON_MATRIX, &self.carbon, e)?);
        components.extend(matrix(BINDER_MATRIX, &self.binder, e)?);
        components.extend(self.ash.iter().cloned());
        Ok(Lot::new(material, origin, components))
    }
}

/// Sensible heat of carbon (graphite, USGS B2131) from room temperature, J/mol.
fn carbon_heat(kelvin: f64) -> Result<f64, Error> {
    static T: OnceLock<Result<Thermochemistry, crate::metallurgy::Error>> = OnceLock::new();
    let t = T
        .get_or_init(Thermochemistry::builtin)
        .as_ref()
        .map_err(|e| Error::Data(e.to_string()))?;
    Ok(t.at(Species::Carbon, kelvin)?.enthalpy_j_per_mol
        - t.at(Species::Carbon, ROOM_K)?.enthalpy_j_per_mol)
}

/// Heat that warms `kg_carbon` of carbon and `ash_kg` of ash to `kelvin`, J.
fn warming(kg_carbon: f64, ash_kg: f64, kelvin: f64, e: &ElementTable) -> Result<f64, Error> {
    let f = &params()?.furnace;
    Ok(kg_carbon / atomic(e, "C")? * carbon_heat(kelvin)?
        + ash_kg * f.ash_j_per_kg_k * (kelvin - ROOM_K))
}

/// The heat of a firing, J.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Heat {
    /// Into the charge (and its packing).
    pub charge_j: f64,
    /// Lost through the walls while the temperature is held.
    pub walls_j: f64,
    /// Heat of the fuel burnt for both.
    pub fuel_j: f64,
}

impl Heat {
    fn of(charge_j: f64, charge_kg: f64, seconds: f64) -> Result<Self, Error> {
        let f = &params()?.furnace;
        let walls_j = f.hold_w_per_kg * charge_kg * seconds;
        Ok(Self {
            charge_j,
            walls_j,
            fuel_j: charge_j / f.efficiency + walls_j,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Calcined {
    pub coke: Lot,
    /// H2, CH4, CO, N2 and the moisture's steam.
    pub gas: Lot,
    /// Share of the charged mass that left.
    pub loss_fraction: f64,
    pub heat: Heat,
}

fn chemical(record: &str, formula: &str, mol: f64) -> Option<Component> {
    (mol > 0.0).then(|| Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "g".into(),
        mol,
    })
}

/// Calcine a raw coke (of the ovens or of a petroleum still) at `kelvin` for `seconds`.
/// Its hydrogen leaves half as H2 and half as CH4 [provisional], its oxygen as CO, its nitrogen
/// as N2; the sulfur stays [simplification].
pub fn calcine(coke: &Lot, kelvin: f64, seconds: f64, e: &ElementTable) -> Result<Calcined, Error> {
    let v = &params()?.validity;
    within(
        kelvin,
        v.calcination_min_k,
        v.calcination_max_k,
        "calcination temperature",
    )?;
    within(
        seconds,
        v.calcination_min_s,
        v.calcination_max_s,
        "calcination time",
    )?;
    let raw = Parts::read(coke, &[OVEN_COKE, PETROLEUM_COKE, CARBON_MATRIX], e)?;
    let charged = raw.mass_kg(e)?;
    if get(&raw.carbon, "C") <= 0.0 {
        return Err(Error::Input("the charge is a coke"));
    }
    let (h, o, n) = (
        get(&raw.carbon, "H"),
        get(&raw.carbon, "O"),
        get(&raw.carbon, "N"),
    );
    let methane = h / 8.0;
    let mut left = raw.carbon.clone();
    left.remove("H");
    left.remove("O");
    left.remove("N");
    add(&mut left, "C", -(methane + o));
    if get(&left, "C") < 0.0 {
        return Err(Error::Input("the charge is a coke"));
    }
    let gas = Lot::new(
        GAS_MATERIAL,
        "",
        [
            chemical("substance.hydrogen", "H2", h / 4.0),
            chemical("substance.methane", "CH4", methane),
            chemical("species.legacy_052", "CO", o),
            chemical("species.legacy_054", "N2", n / 2.0),
            chemical(WATER_RECORD, "H2O", raw.water_mol),
        ]
        .into_iter()
        .flatten()
        .collect(),
    );
    let ash_kg = raw.ash_kg(e)?;
    let carbon_kg = mols_kg(&raw.carbon, e)?;
    let water_kg = raw.water_mol * atomic(e, "H2O")?;
    let charge_j = warming(carbon_kg, ash_kg, kelvin, e)? + water_kg * WATER_LATENT_J_PER_KG;
    let out = Parts {
        carbon: left,
        ash: raw.ash.clone(),
        ..Parts::default()
    };
    Ok(Calcined {
        coke: out.lot(CALCINED_COKE, &coke.origin, e)?,
        loss_fraction: gas.mass_kg(e)? / charged,
        gas,
        heat: Heat::of(charge_j, charged, seconds)?,
    })
}

/// Knead the calcined `filler` with `pitch` and press a green block.
pub fn mix(filler: &Lot, pitch: &Lot, e: &ElementTable) -> Result<Lot, Error> {
    let v = &params()?.validity;
    if filler.material != CALCINED_COKE {
        return Err(Error::Input("the filler is a calcined coke"));
    }
    let f = Parts::read(filler, &[CARBON_MATRIX], e)?;
    let p = Parts::pitch(pitch, e)?;
    let (f_kg, p_kg) = (f.mass_kg(e)?, p.mass_kg(e)?);
    if !(f_kg > 0.0 && p_kg > 0.0) {
        return Err(Error::Input("a paste needs filler and pitch"));
    }
    within(
        p_kg / (f_kg + p_kg),
        v.binder_min - 1e-9,
        v.binder_max + 1e-9,
        "share of pitch in the paste",
    )?;
    let mut ash = f.ash.clone();
    ash.extend(p.ash.iter().cloned());
    Parts {
        carbon: f.carbon,
        binder: p.binder,
        water_mol: 0.0,
        ash,
    }
    .lot(GREEN_ANODE, &filler.origin, e)
}

/// The share of the binder's volatiles gone after a firing to `peak_k`.
pub fn released_share(peak_k: f64) -> Result<f64, Error> {
    let b = &params()?.binder;
    Ok(((peak_k - b.release_from_k) / (b.release_to_k - b.release_from_k)).clamp(0.0, 1.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Baked {
    /// An anode, or an under-baked block.
    pub anode: Lot,
    /// The volatiles of the binder, by element (they burn in the furnace, see [`burn`]).
    pub volatiles: Lot,
    pub released: f64,
    pub heat: Heat,
}

/// Bake a green (or under-baked) block to `peak_k`, held for `seconds`.
pub fn bake(block: &Lot, peak_k: f64, seconds: f64, e: &ElementTable) -> Result<Baked, Error> {
    let p = params()?;
    let v = &p.validity;
    within(peak_k, v.baking_min_k, v.baking_max_k, "baking temperature")?;
    within(seconds, v.baking_min_s, v.baking_max_s, "baking time")?;
    if block.material != GREEN_ANODE && block.material != UNDERBAKED_ANODE {
        return Err(Error::Input("the furnace takes a green block"));
    }
    let g = Parts::read(block, &[CARBON_MATRIX, BINDER_MATRIX], e)?;
    let binder_kg = mols_kg(&g.binder, e)?;
    let coke_mol = p.binder.coke_yield * binder_kg / atomic(e, "C")?;
    let mut all = g.binder.clone();
    add(&mut all, "C", -coke_mol);
    if get(&all, "C") < 0.0 {
        return Err(Error::Input("the binder is poorer in carbon than its coke"));
    }
    // A block already fired once has lost part of its binder; the share left behaves like fresh
    // binder [simplification].
    let released = released_share(peak_k)?;
    let mut carbon = g.carbon.clone();
    add(&mut carbon, "C", coke_mol * released);
    let mut binder = g.binder.clone();
    for n in binder.values_mut() {
        *n *= 1.0 - released;
    }
    binder.retain(|_, n| *n > 0.0);
    let gone: Mols = all.iter().map(|(k, n)| (k.clone(), n * released)).collect();
    let charged = g.mass_kg(e)?;
    let ash_kg = g.ash_kg(e)?;
    let warmed = (charged - ash_kg) + p.furnace.packing_kg_per_kg * charged;
    let out = Parts {
        carbon,
        binder,
        water_mol: 0.0,
        ash: g.ash.clone(),
    };
    let material = if out.binder.is_empty() {
        CARBON_ANODE
    } else {
        UNDERBAKED_ANODE
    };
    Ok(Baked {
        anode: out.lot(material, &block.origin, e)?,
        volatiles: Lot::new(
            GAS_MATERIAL,
            "",
            matrix(VOLATILES, &gone, e)?.into_iter().collect(),
        ),
        released,
        heat: Heat::of(warming(warmed, ash_kg, peak_k, e)?, charged, seconds)?,
    })
}

/// Burn a gas of the furnaces with air: `(flue gas, oxygen taken from the air, mol)`.
pub fn burn(gas: &Lot, e: &ElementTable) -> Result<(Lot, f64), Error> {
    let m = gas.element_mol(e)?;
    if m.keys()
        .any(|k| !matches!(k.as_str(), "C" | "H" | "O" | "N" | "S"))
    {
        return Err(Error::Material);
    }
    let (c, h, o, n, s) = (
        get(&m, "C"),
        get(&m, "H"),
        get(&m, "O"),
        get(&m, "N"),
        get(&m, "S"),
    );
    let oxygen = (2.0 * c + h / 2.0 + 2.0 * s - o) / 2.0;
    if oxygen < -1e-12 {
        return Err(Error::Input("the gas holds more oxygen than it burns with"));
    }
    let flue = Lot::new(
        GAS_MATERIAL,
        "",
        [
            chemical("species.legacy_015", "CO2", c),
            chemical(WATER_RECORD, "H2O", h / 2.0),
            chemical("species.legacy_055", "SO2", s),
            chemical("species.legacy_054", "N2", n / 2.0),
        ]
        .into_iter()
        .flatten()
        .collect(),
    );
    Ok((flue, oxygen.max(0.0)))
}

/// What the analysis of a coke or an anode reports, mass fractions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Assay {
    pub ash: f64,
    pub sulfur: f64,
    /// What would still leave on firing (hydrogen, oxygen, nitrogen and the binder's volatiles).
    pub volatile: f64,
}

pub fn assay(lot: &Lot, e: &ElementTable) -> Result<Assay, Error> {
    let p = Parts::read(
        lot,
        &[OVEN_COKE, PETROLEUM_COKE, CARBON_MATRIX, BINDER_MATRIX],
        e,
    )?;
    let total = p.mass_kg(e)?;
    if total <= 0.0 {
        return Err(Error::Input("an empty sample"));
    }
    let binder_kg = mols_kg(&p.binder, e)?;
    let loose: f64 = ["H", "O", "N"]
        .iter()
        .map(|k| Ok::<_, Error>(get(&p.carbon, k) * atomic(e, k)?))
        .sum::<Result<f64, Error>>()?;
    let volatile =
        loose + p.water_mol * atomic(e, "H2O")? + (1.0 - params()?.binder.coke_yield) * binder_kg;
    Ok(Assay {
        ash: p.ash_kg(e)? / total,
        sulfur: (get(&p.carbon, "S") + get(&p.binder, "S")) * atomic(e, "S")? / total,
        volatile: volatile / total,
    })
}

/// What a lot of this process looks like (keys only; no screen text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnodeAppearance {
    /// Dull grey-black lumps of raw coke.
    RawCoke,
    /// Hard ringing grains of calcined coke.
    CalcinedCoke,
    /// Black lumps of pitch.
    Pitch,
    /// A soft black pressed block.
    GreenBlock,
    /// A block that smells of tar and marks the fingers.
    UnderbakedBlock,
    /// A hard grey block that rings when struck.
    Anode,
}

pub fn view_lot(lot: &Lot) -> Option<AnodeAppearance> {
    Some(match lot.material.as_str() {
        OVEN_COKE | PETROLEUM_COKE => AnodeAppearance::RawCoke,
        CALCINED_COKE => AnodeAppearance::CalcinedCoke,
        PITCH => AnodeAppearance::Pitch,
        GREEN_ANODE => AnodeAppearance::GreenBlock,
        UNDERBAKED_ANODE => AnodeAppearance::UnderbakedBlock,
        CARBON_ANODE => AnodeAppearance::Anode,
        _ => return None,
    })
}
