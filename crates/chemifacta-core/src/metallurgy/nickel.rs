//! ADV1f-2: the dry nickel route of the sulfide ore (Schnabel, Handbook of Metallurgy, vol. 2,
//! 1898): roast, smelting to a coarse matte, oxidising fusion to an iron-free matte, dead roast to
//! the oxide, reduction with charcoal (docs/process/ADV1f.md).
//!
//! Operating-value models like the copper route (`copper_sulfide`): there are no rows for the
//! liquid matte and slag, so no equilibrium of them is computed; the element destinations come from
//! `data/metallurgy/nickel.toml`, and every element balance closes by construction.
//!
//! - **Roast**: the oxygen supplied burns the pyrite first, then the millerite.
//! - **Matte smelting**: the nickel goes to the matte as Ni3S2, the sulfur left holds iron as FeS,
//!   ferric oxide is reduced by the charge's carbon and then by FeS, the rest goes to the slag. The
//!   slag keeps the sourced share of nickel. A charge without sulfur enough for the nickel, a matte
//!   outside the sourced grades or a slag outside the sourced silica is refused (outside the
//!   model, not "impossible").
//! - **Refining**: iron goes to a silica slag down to the sourced remainder; the sulfur with it
//!   leaves as SO2; the slag keeps the sourced share of nickel.
//! - **Dead roast**: iron sulfide first, then the nickel sulfides to NiO.
//! - **Reduction**: NiO + C = Ni + CO, then Fe2O3 + 3C = 2Fe + 3CO, as far as the charcoal goes.
//!
//! Heats are given for the roast, the dead roast and the reduction, from USGS Bulletin 2131.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, ledger::Ledger};

use super::{
    Error,
    lead::{LeadSpecies, LeadThermo},
    lot::{Component, Lot, species_molar_mass_formula},
    thermo::{Data, REFERENCE_K, Species, evaluate_data, load_data},
};

pub const VALUES_SOURCE: &str = include_str!("../../../../data/metallurgy/nickel.toml");

// Ledger records of the route's materials.
pub const ORE_RECORD: &str = "material.nickel_sulfide_ore";
pub const CALCINE_RECORD: &str = "material.nickel_calcine";
pub const MATTE_RECORD: &str = "material.nickel_matte";
pub const MATTE_SLAG_RECORD: &str = "material.nickel_matte_slag";
pub const REFINED_RECORD: &str = "material.nickel_refined_matte";
pub const REFINING_SLAG_RECORD: &str = "material.nickel_refining_slag";
pub const OXIDE_RECORD: &str = "material.nickel_oxide_roasted";
pub const METAL_RECORD: &str = "material.crude_nickel";

pub const MILLERITE: (&str, &str) = ("substance.millerite", "NiS");
pub const HEAZLEWOODITE: (&str, &str) = ("substance.heazlewoodite", "Ni3S2");
pub const BUNSENITE: (&str, &str) = ("substance.bunsenite", "NiO");
pub const NICKEL: (&str, &str) = ("substance.nickel", "Ni");
pub const PYRITE: (&str, &str) = ("species.legacy_071", "FeS2");
pub const TROILITE: (&str, &str) = ("substance.troilite", "FeS");

/// Refusal keys (the screen words them). "Outside the model", never "impossible".
pub const REFUSAL_ROAST_TEMPERATURE: &str = "refusal.nickel_roast_temperature";
pub const REFUSAL_OVER_ROASTED: &str = "refusal.nickel_over_roasted";
pub const REFUSAL_NO_MATTE: &str = "refusal.nickel_no_matte";
pub const REFUSAL_MATTE_GRADE: &str = "refusal.nickel_matte_grade";
pub const REFUSAL_SLAG_RANGE: &str = "refusal.nickel_slag_range";
pub const REFUSAL_CHARGE_ELEMENT: &str = "refusal.nickel_charge_element";
pub const REFUSAL_REFINE_GRADE: &str = "refusal.nickel_refine_grade";
pub const REFUSAL_NOTHING_TO_REFINE: &str = "refusal.nickel_nothing_to_refine";
pub const REFUSAL_DEAD_ROAST_TEMPERATURE: &str = "refusal.nickel_dead_roast_temperature";
pub const REFUSAL_REDUCTION_TEMPERATURE: &str = "refusal.nickel_reduction_temperature";
pub const REFUSAL_REDUCTION_TIME: &str = "refusal.nickel_reduction_time";

// ---------------------------------------------------------------------
// Operating values
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoastValues {
    pub temperature_min_k: f64,
    pub temperature_max_k: f64,
    pub air_ratio_max: f64,
    pub heat_up_s: f64,
    pub draw_s: f64,
    pub hold_max_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatteValues {
    pub sulfur_burnt_share: f64,
    pub slag_nickel_mass_fraction: f64,
    pub matte_grade_range: [f64; 2],
    pub slag_sio2_range: [f64; 2],
    pub slag_cao_range: [f64; 2],
    pub slag_al2o3_range: [f64; 2],
    pub heat_up_s: f64,
    pub tap_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefiningValues {
    pub matte_grade_range: [f64; 2],
    pub iron_left_mass_fraction: f64,
    pub slag_nickel_mass_fraction: f64,
    pub slag_sio2_range: [f64; 2],
    pub duration_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReductionValues {
    pub temperature_min_k: f64,
    pub temperature_max_k: f64,
    pub hold_min_s: f64,
    pub hold_max_s: f64,
    pub heat_up_s: f64,
    pub cool_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Values {
    pub schema_version: u32,
    pub classification: String,
    pub roast: RoastValues,
    pub matte: MatteValues,
    pub refining: RefiningValues,
    pub dead_roast: RoastValues,
    pub reduction: ReductionValues,
}

impl Values {
    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let range = |r: &[f64; 2]| frac(r[0]) && frac(r[1]) && r[0] < r[1];
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let roast = |r: &RoastValues| {
            pos(r.temperature_min_k)
                && r.temperature_min_k < r.temperature_max_k
                && pos(r.air_ratio_max)
                && pos(r.heat_up_s)
                && pos(r.draw_s)
                && pos(r.hold_max_s)
        };
        let (m, f, d) = (&self.matte, &self.refining, &self.reduction);
        if self.schema_version != 1
            || self.classification != "provisional"
            || !roast(&self.roast)
            || !roast(&self.dead_roast)
            || !(frac(m.sulfur_burnt_share)
                && m.slag_nickel_mass_fraction >= 0.0
                && m.slag_nickel_mass_fraction < 0.1
                && range(&m.matte_grade_range)
                && range(&m.slag_sio2_range)
                && range(&m.slag_cao_range)
                && range(&m.slag_al2o3_range)
                && pos(m.heat_up_s)
                && pos(m.tap_s))
            || !(range(&f.matte_grade_range)
                && pos(f.iron_left_mass_fraction)
                && f.iron_left_mass_fraction < 0.1
                && f.slag_nickel_mass_fraction >= 0.0
                && f.slag_nickel_mass_fraction < 0.2
                && range(&f.slag_sio2_range)
                && pos(f.duration_s))
            || !(pos(d.temperature_min_k)
                && d.temperature_min_k < d.temperature_max_k
                && pos(d.hold_min_s)
                && d.hold_min_s < d.hold_max_s
                && pos(d.heat_up_s)
                && pos(d.cool_s))
        {
            return Err(Error::Data("nickel values are inconsistent".into()));
        }
        Ok(())
    }
}

pub fn values() -> Result<&'static Values, Error> {
    static V: OnceLock<Result<Values, Error>> = OnceLock::new();
    V.get_or_init(|| {
        let v: Values = toml::from_str(VALUES_SOURCE)
            .map_err(|e| Error::Data(format!("nickel values: {e}")))?;
        v.validate()?;
        Ok(v)
    })
    .as_ref()
    .map_err(Clone::clone)
}

// ---------------------------------------------------------------------
// Thermochemistry
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum NiSpecies {
    Nickel,
    Millerite,
    Heazlewoodite,
    Bunsenite,
}

/// A substance of a heat balance.
#[derive(Debug, Clone, Copy)]
enum Sub {
    Ni(NiSpecies),
    Lead(LeadSpecies),
    Base(Species),
}

/// USGS rows of the nickel phases next to pyrite, SO2 and the MET1 species.
#[derive(Debug, Clone)]
struct NickelThermo {
    own: BTreeMap<NiSpecies, Data>,
    lead: LeadThermo,
}

impl NickelThermo {
    fn builtin() -> Result<Self, Error> {
        let ledger = Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let mut own = BTreeMap::new();
        for (s, key) in [
            (NiSpecies::Nickel, "nickel"),
            (NiSpecies::Millerite, "millerite"),
            (NiSpecies::Heazlewoodite, "heazlewoodite"),
            (NiSpecies::Bunsenite, "bunsenite"),
        ] {
            own.insert(s, load_data(&ledger, &[key])?);
        }
        Ok(Self {
            own,
            lead: LeadThermo::from_ledger(&ledger)?,
        })
    }

    /// Formation enthalpy at 298.15 K plus the printed increment, J/mol.
    fn h(&self, sub: Sub, kelvin: f64) -> Result<f64, Error> {
        match sub {
            Sub::Ni(s) => Ok(evaluate_data(&self.own[&s], kelvin, false)?.enthalpy_j_per_mol),
            Sub::Lead(s) => self.lead.enthalpy_of(s, kelvin),
            Sub::Base(s) => self.lead.base_enthalpy_of(s, kelvin),
        }
    }
}

fn thermo() -> Result<&'static NickelThermo, Error> {
    static T: OnceLock<Result<NickelThermo, Error>> = OnceLock::new();
    T.get_or_init(NickelThermo::builtin)
        .as_ref()
        .map_err(Clone::clone)
}

// ---------------------------------------------------------------------
// Lots
// ---------------------------------------------------------------------

fn chem(rec: (&str, &str), mol: f64) -> Component {
    Component::Chemical {
        record: rec.0.into(),
        formula: rec.1.into(),
        phase: "s".into(),
        mol,
    }
}

/// Moles of `formula` in a lot, as a chemical or as the phase of the same formula.
fn mol_of(lot: &Lot, formula: &str) -> f64 {
    let phase = match formula {
        "Fe2O3" => Some(Species::Hematite),
        "C" => Some(Species::Carbon),
        "CaCO3" => Some(Species::Calcite),
        "Fe" => Some(Species::Iron),
        _ => None,
    };
    let chemical: f64 = lot
        .components
        .iter()
        .filter_map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => Some(*mol),
            _ => None,
        })
        .sum();
    chemical + phase.map_or(0.0, |s| lot.phase_mol(s))
}

/// The components of a lot except the formulas a step rewrites.
fn others(lot: &Lot, rewritten: &[&str]) -> Vec<Component> {
    lot.components
        .iter()
        .filter(|c| match c {
            Component::Chemical { formula, .. } => !rewritten.contains(&formula.as_str()),
            Component::Phase {
                species: Species::Hematite,
                ..
            } => !rewritten.contains(&"Fe2O3"),
            Component::Phase {
                species: Species::Carbon,
                ..
            } => !rewritten.contains(&"C"),
            Component::Phase {
                species: Species::Iron,
                ..
            } => !rewritten.contains(&"Fe"),
            _ => true,
        })
        .cloned()
        .collect()
}

fn lot_of(material: &str, origin: &str, parts: Vec<Component>) -> Lot {
    let components = parts
        .into_iter()
        .filter(|c| match c {
            Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol > 0.0,
            _ => true,
        })
        .collect();
    Lot::new(material, origin, components)
}

/// Elements the lots took from the room (+) or gave to it (-).
fn exchange(
    charge: &[&Lot],
    products: &[&Lot],
    e: &ElementTable,
) -> Result<BTreeMap<String, f64>, Error> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in products {
        for (k, v) in lot.element_mol(e)? {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    for lot in charge {
        for (k, v) in lot.element_mol(e)? {
            *out.entry(k).or_insert(0.0) -= v;
        }
    }
    out.retain(|_, v| v.abs() > 1e-12);
    Ok(out)
}

/// The elements of several lots, refused when one is outside `allowed`.
fn elements_of(
    lots: &[&Lot],
    allowed: &[&str],
    e: &ElementTable,
) -> Result<BTreeMap<String, f64>, Error> {
    let mut out = BTreeMap::new();
    for lot in lots {
        lot.validate(e)?;
        if !lot.unresolved_kg().is_empty() {
            return Err(Error::Range(REFUSAL_CHARGE_ELEMENT));
        }
        for (k, v) in lot.element_mol(e)? {
            if v > 0.0 && !allowed.contains(&k.as_str()) {
                return Err(Error::Range(REFUSAL_CHARGE_ELEMENT));
            }
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    Ok(out)
}

fn within(x: f64, r: &[f64; 2]) -> bool {
    x >= r[0] && x <= r[1]
}

// ---------------------------------------------------------------------
// The roast and the dead roast
// ---------------------------------------------------------------------

/// What the player sets for a roast or a dead roast.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoastSettings {
    pub temperature_k: f64,
    /// Oxygen supplied over what the step's reference burning needs.
    pub air_ratio: f64,
    pub hold_s: f64,
}

impl RoastSettings {
    fn check(&self, v: &RoastValues, refusal: &'static str) -> Result<f64, Error> {
        if !(self.temperature_k.is_finite()
            && (v.temperature_min_k..=v.temperature_max_k).contains(&self.temperature_k))
        {
            return Err(Error::Range(refusal));
        }
        if !(self.air_ratio.is_finite() && (0.0..=v.air_ratio_max).contains(&self.air_ratio)) {
            return Err(Error::Input("air ratio outside the furnace's range"));
        }
        if !(self.hold_s.is_finite() && (0.0..=v.hold_max_s).contains(&self.hold_s)) {
            return Err(Error::Input("hold time outside the bench's limit"));
        }
        Ok(v.heat_up_s + self.hold_s + v.draw_s)
    }

    /// Time of a roast of the ore, s.
    pub fn roast_seconds(&self) -> Result<f64, Error> {
        self.check(&values()?.roast, REFUSAL_ROAST_TEMPERATURE)
    }

    /// Time of a dead roast of the matte, s.
    pub fn dead_roast_seconds(&self) -> Result<f64, Error> {
        self.check(&values()?.dead_roast, REFUSAL_DEAD_ROAST_TEMPERATURE)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoastResult {
    pub product: Lot,
    pub so2_mol: f64,
    pub o2_supplied_mol: f64,
    pub o2_consumed_mol: f64,
    /// Share of the sulfur of the charge that left as SO2.
    pub sulfur_removed: f64,
    /// Enthalpy of the roast reactions at the roast temperature, J (negative = heat released).
    /// The iron sulfide of a matte has no printed rows and is left out [simplification].
    pub reaction_enthalpy_j: f64,
    pub duration_s: f64,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
}

/// One burning: sulfide moles available, O2 per mole, products per mole.
struct Burn {
    formula: &'static str,
    o2: f64,
    so2: f64,
    nio: f64,
    fe2o3: f64,
    heat: Option<Sub>,
}

const BURN_PYRITE: Burn = Burn {
    formula: "FeS2",
    o2: 2.75,
    so2: 2.0,
    nio: 0.0,
    fe2o3: 0.5,
    heat: Some(Sub::Lead(LeadSpecies::Pyrite)),
};
const BURN_TROILITE: Burn = Burn {
    formula: "FeS",
    o2: 1.75,
    so2: 1.0,
    nio: 0.0,
    fe2o3: 0.5,
    heat: None,
};
const BURN_HEAZLEWOODITE: Burn = Burn {
    formula: "Ni3S2",
    o2: 3.5,
    so2: 2.0,
    nio: 3.0,
    fe2o3: 0.0,
    heat: Some(Sub::Ni(NiSpecies::Heazlewoodite)),
};
const BURN_MILLERITE: Burn = Burn {
    formula: "NiS",
    o2: 1.5,
    so2: 1.0,
    nio: 1.0,
    fe2o3: 0.0,
    heat: Some(Sub::Ni(NiSpecies::Millerite)),
};

/// Burn the sulfides in the order given with `o2` moles of oxygen.
#[allow(clippy::too_many_arguments)]
fn burn(
    charge: &Lot,
    order: &[&Burn],
    supplied: f64,
    kelvin: f64,
    duration_s: f64,
    material: &str,
    origin: &str,
    e: &ElementTable,
) -> Result<RoastResult, Error> {
    let t = thermo()?;
    let mut left_o2 = supplied;
    let (mut so2, mut nio, mut fe2o3, mut heat) = (0.0, 0.0, 0.0, 0.0);
    let mut remaining: Vec<(&str, f64)> = Vec::new();
    for b in order {
        let have = mol_of(charge, b.formula);
        let burnt = have.min(left_o2 / b.o2);
        left_o2 = (left_o2 - burnt * b.o2).max(0.0);
        so2 += burnt * b.so2;
        nio += burnt * b.nio;
        fe2o3 += burnt * b.fe2o3;
        remaining.push((b.formula, have - burnt));
        if let Some(sub) = b.heat
            && burnt > 0.0
        {
            let products = b.so2 * t.h(Sub::Lead(LeadSpecies::SulfurDioxide), kelvin)?
                + b.nio * t.h(Sub::Ni(NiSpecies::Bunsenite), kelvin)?
                + b.fe2o3 * t.h(Sub::Base(Species::Hematite), kelvin)?;
            let reactants = t.h(sub, kelvin)? + b.o2 * t.h(Sub::Base(Species::Oxygen), kelvin)?;
            heat += burnt * (products - reactants);
        }
    }
    let mut rewritten: Vec<&str> = order.iter().map(|b| b.formula).collect();
    rewritten.extend(["NiO", "Fe2O3"]);
    let mut parts = others(charge, &rewritten);
    for (formula, mol) in remaining {
        let rec = match formula {
            "FeS2" => PYRITE,
            "FeS" => TROILITE,
            "Ni3S2" => HEAZLEWOODITE,
            _ => MILLERITE,
        };
        parts.push(chem(rec, mol));
    }
    parts.push(chem(BUNSENITE, mol_of(charge, "NiO") + nio));
    parts.push(Component::Phase {
        species: Species::Hematite,
        mol: mol_of(charge, "Fe2O3") + fe2o3,
    });
    let product = lot_of(material, origin, parts);
    let exchange = exchange(&[charge], &[&product], e)?;
    let s = charge.element_mol(e)?.get("S").copied().unwrap_or(0.0);
    Ok(RoastResult {
        product,
        so2_mol: so2,
        o2_supplied_mol: supplied,
        o2_consumed_mol: supplied - left_o2,
        sulfur_removed: if s > 0.0 { so2 / s } else { 0.0 },
        reaction_enthalpy_j: heat,
        duration_s,
        atmosphere_exchange_mol: exchange,
    })
}

/// Roast the ore: the air ratio is the oxygen over what burns the pyrite.
pub fn roast(
    charge: &Lot,
    settings: &RoastSettings,
    e: &ElementTable,
) -> Result<RoastResult, Error> {
    let duration_s = settings.roast_seconds()?;
    charge.validate(e)?;
    let reference = BURN_PYRITE.o2 * mol_of(charge, "FeS2");
    if reference <= 0.0 || mol_of(charge, "NiS") + mol_of(charge, "NiO") <= 0.0 {
        return Err(Error::Input("the roast needs a nickel ore with pyrite"));
    }
    burn(
        charge,
        &[&BURN_PYRITE, &BURN_MILLERITE],
        settings.air_ratio * reference,
        settings.temperature_k,
        duration_s,
        CALCINE_RECORD,
        "nickel-roast",
        e,
    )
}

/// Dead roast the refined matte: the air ratio is the oxygen over what burns all its sulfides.
pub fn dead_roast(
    charge: &Lot,
    settings: &RoastSettings,
    e: &ElementTable,
) -> Result<RoastResult, Error> {
    let duration_s = settings.dead_roast_seconds()?;
    charge.validate(e)?;
    let order = [
        &BURN_PYRITE,
        &BURN_TROILITE,
        &BURN_HEAZLEWOODITE,
        &BURN_MILLERITE,
    ];
    let reference: f64 = order.iter().map(|b| b.o2 * mol_of(charge, b.formula)).sum();
    if reference <= 0.0 || mol_of(charge, "Ni3S2") + mol_of(charge, "NiS") <= 0.0 {
        return Err(Error::Input("the dead roast needs a nickel sulfide"));
    }
    burn(
        charge,
        &order,
        settings.air_ratio * reference,
        settings.temperature_k,
        duration_s,
        OXIDE_RECORD,
        "nickel-dead-roast",
        e,
    )
}

// ---------------------------------------------------------------------
// Matte smelting and the oxidising fusion
// ---------------------------------------------------------------------

/// What the player sets for the ore smelting.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatteSettings {
    pub hold_s: f64,
}

impl MatteSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        let v = values()?;
        if !(self.hold_s.is_finite() && (0.0..=v.roast.hold_max_s).contains(&self.hold_s)) {
            return Err(Error::Input("hold time outside the bench's limit"));
        }
        Ok(v.matte.heat_up_s + self.hold_s + v.matte.tap_s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmeltResult {
    pub matte: Lot,
    pub slag: Lot,
    /// Mass fraction of nickel in the matte.
    pub matte_grade: f64,
    pub slag_sio2: f64,
    pub slag_cao: f64,
    pub slag_al2o3: f64,
    /// Share of the nickel of the charge in the matte.
    pub nickel_recovery: f64,
    pub so2_mol: f64,
    pub duration_s: f64,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
}

const SMELT_ELEMENTS: [&str; 12] = [
    "Ni", "S", "Fe", "Si", "Ca", "Al", "Mg", "Na", "K", "O", "C", "H",
];

/// Slag oxides: element, atoms of it per formula unit, formula, record.
const SLAG_OXIDES: [(&str, f64, &str, &str); 7] = [
    ("Si", 1.0, "SiO2", "substance.quartz"),
    ("Fe", 1.0, "FeO", "substance.ferrous_oxide"),
    ("Ca", 1.0, "CaO", "species.legacy_024"),
    ("Al", 2.0, "Al2O3", "substance.alumina"),
    ("Mg", 1.0, "MgO", "substance.magnesia"),
    ("Na", 2.0, "Na2O", "substance.sodium_oxide"),
    ("K", 2.0, "K2O", "substance.potassium_oxide"),
];

fn get(map: &BTreeMap<String, f64>, k: &str) -> f64 {
    map.get(k).copied().unwrap_or(0.0)
}

/// Smelt a roasted ore with its fluxes (and carbon) to a coarse matte and a slag.
pub fn smelt(
    charge: &Lot,
    fluxes: &[&Lot],
    settings: &MatteSettings,
    e: &ElementTable,
) -> Result<SmeltResult, Error> {
    let duration_s = settings.seconds()?;
    let v = &values()?.matte;
    let mut lots = vec![charge];
    lots.extend_from_slice(fluxes);
    let el = elements_of(&lots, &SMELT_ELEMENTS, e)?;
    let ni = get(&el, "Ni");
    if ni <= 0.0 {
        return Err(Error::Input("the charge holds no nickel"));
    }
    let (s, fe) = (get(&el, "S"), get(&el, "Fe"));
    let ferric: f64 = lots.iter().map(|l| mol_of(l, "Fe2O3")).sum();
    let carbonate: f64 = lots.iter().map(|l| mol_of(l, "CaCO3")).sum();
    let reducer = (get(&el, "C") - carbonate).max(0.0);
    // Fe2O3 + C = 2FeO + CO, then 3Fe2O3 + FeS = 7FeO + SO2.
    let ferric_by_sulfide = (ferric - reducer).max(0.0);
    let s_burnt = v.sulfur_burnt_share * s;
    let s_left = s - s_burnt - ferric_by_sulfide / 3.0;
    let s_for_nickel = ni * 2.0 / 3.0;
    if s_left < s_for_nickel {
        return Err(Error::Range(REFUSAL_OVER_ROASTED));
    }
    let fes = fe.min(s_left - s_for_nickel);
    let so2 = s - s_for_nickel - fes;

    let mass = |f: &str| species_molar_mass_formula(f, e);
    let mut oxides = [0.0; 7];
    let mut oxide_kg = [0.0; 7];
    for (i, (element, atoms, formula, _)) in SLAG_OXIDES.iter().enumerate() {
        let mut n = get(&el, element);
        if *element == "Fe" {
            n -= fes;
        }
        oxides[i] = (n / atoms).max(0.0);
        oxide_kg[i] = oxides[i] * mass(formula)?;
    }
    let oxides_kg: f64 = oxide_kg.iter().sum();
    // The slag holds f of its mass as nickel, in entrained Ni3S2.
    let (f, m_ni, m_ni3s2) = (v.slag_nickel_mass_fraction, mass("Ni")?, mass("Ni3S2")?);
    let ni_slag = f * oxides_kg / (m_ni - f * m_ni3s2 / 3.0);
    if ni_slag >= ni {
        return Err(Error::Range(REFUSAL_NO_MATTE));
    }
    let ni_matte = ni - ni_slag;
    let matte = lot_of(
        MATTE_RECORD,
        "nickel-smelting",
        vec![chem(HEAZLEWOODITE, ni_matte / 3.0), chem(TROILITE, fes)],
    );
    let grade = ni_matte * m_ni / matte.mass_kg(e)?;
    if !within(grade, &v.matte_grade_range) {
        return Err(Error::Range(REFUSAL_MATTE_GRADE));
    }
    let mut slag_parts: Vec<Component> = SLAG_OXIDES
        .iter()
        .zip(oxides)
        .map(|((_, _, formula, record), mol)| chem((record, formula), mol))
        .collect();
    slag_parts.push(chem(HEAZLEWOODITE, ni_slag / 3.0));
    let slag = lot_of(MATTE_SLAG_RECORD, "nickel-smelting", slag_parts);
    let slag_kg = slag.mass_kg(e)?;
    let (sio2, cao, al2o3) = (
        oxide_kg[0] / slag_kg,
        oxide_kg[2] / slag_kg,
        oxide_kg[3] / slag_kg,
    );
    if !(within(sio2, &v.slag_sio2_range)
        && within(cao, &v.slag_cao_range)
        && within(al2o3, &v.slag_al2o3_range))
    {
        return Err(Error::Range(REFUSAL_SLAG_RANGE));
    }
    let exchange = exchange(&lots, &[&matte, &slag], e)?;
    Ok(SmeltResult {
        matte,
        slag,
        matte_grade: grade,
        slag_sio2: sio2,
        slag_cao: cao,
        slag_al2o3: al2o3,
        nickel_recovery: ni_matte / ni,
        so2_mol: so2,
        duration_s,
        atmosphere_exchange_mol: exchange,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefineResult {
    pub refined: Lot,
    pub slag: Lot,
    pub matte_grade_in: f64,
    pub matte_grade_out: f64,
    pub slag_sio2: f64,
    pub nickel_recovery: f64,
    pub so2_mol: f64,
    pub duration_s: f64,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
}

/// Time of the oxidising fusion, s.
pub fn refine_seconds() -> Result<f64, Error> {
    Ok(values()?.refining.duration_s)
}

/// The oxidising fusion of a coarse matte with silica.
pub fn refine(matte: &Lot, fluxes: &[&Lot], e: &ElementTable) -> Result<RefineResult, Error> {
    let v = &values()?.refining;
    let mass = |f: &str| species_molar_mass_formula(f, e);
    let (m_ni, m_fe, m_fes, m_feo, m_sio2, m_ni3s2) = (
        mass("Ni")?,
        mass("Fe")?,
        mass("FeS")?,
        mass("FeO")?,
        mass("SiO2")?,
        mass("Ni3S2")?,
    );
    let in_matte = elements_of(&[matte], &["Ni", "S", "Fe"], e)?;
    let grade_in = get(&in_matte, "Ni") * m_ni / matte.mass_kg(e)?;
    if !within(grade_in, &v.matte_grade_range) {
        return Err(Error::Range(REFUSAL_REFINE_GRADE));
    }
    let mut lots = vec![matte];
    lots.extend_from_slice(fluxes);
    let el = elements_of(&lots, &["Ni", "S", "Fe", "Si", "O"], e)?;
    let (ni, s, fe, si) = (
        get(&el, "Ni"),
        get(&el, "S"),
        get(&el, "Fe"),
        get(&el, "Si"),
    );
    // Iron left per mole of nickel left, from its share of the refined matte's mass.
    let w = v.iron_left_mass_fraction;
    let beta = w * m_ni3s2 / 3.0 / (m_fe - w * m_fes);
    if fe <= beta * ni {
        return Err(Error::Range(REFUSAL_NOTHING_TO_REFINE));
    }
    // The slag holds f of its mass as nickel, in entrained Ni3S2; solved for the nickel there.
    let f = v.slag_nickel_mass_fraction;
    let oxides0 = (fe - beta * ni) * m_feo + si * m_sio2;
    let ni_slag = f * oxides0 / (m_ni - f * beta * m_feo - f * m_ni3s2 / 3.0);
    if ni_slag >= ni {
        return Err(Error::Range(REFUSAL_NO_MATTE));
    }
    let ni_left = ni - ni_slag;
    let fe_left = beta * ni_left;
    let so2 = s - ni * 2.0 / 3.0 - fe_left;
    if so2 < 0.0 {
        return Err(Error::Range(REFUSAL_REFINE_GRADE));
    }
    let refined = lot_of(
        REFINED_RECORD,
        "nickel-refining",
        vec![chem(HEAZLEWOODITE, ni_left / 3.0), chem(TROILITE, fe_left)],
    );
    let slag = lot_of(
        REFINING_SLAG_RECORD,
        "nickel-refining",
        vec![
            chem(("substance.quartz", "SiO2"), si),
            chem(("substance.ferrous_oxide", "FeO"), fe - fe_left),
            chem(HEAZLEWOODITE, ni_slag / 3.0),
        ],
    );
    let sio2 = si * m_sio2 / slag.mass_kg(e)?;
    if !within(sio2, &v.slag_sio2_range) {
        return Err(Error::Range(REFUSAL_SLAG_RANGE));
    }
    let exchange = exchange(&lots, &[&refined, &slag], e)?;
    Ok(RefineResult {
        matte_grade_out: ni_left * m_ni / refined.mass_kg(e)?,
        refined,
        slag,
        matte_grade_in: grade_in,
        slag_sio2: sio2,
        nickel_recovery: ni_left / ni,
        so2_mol: so2,
        duration_s: v.duration_s,
        atmosphere_exchange_mol: exchange,
    })
}

// ---------------------------------------------------------------------
// Reduction
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReductionSettings {
    pub temperature_k: f64,
    pub hold_s: f64,
}

impl ReductionSettings {
    pub fn seconds(&self) -> Result<f64, Error> {
        let v = &values()?.reduction;
        if !(self.temperature_k.is_finite()
            && (v.temperature_min_k..=v.temperature_max_k).contains(&self.temperature_k))
        {
            return Err(Error::Range(REFUSAL_REDUCTION_TEMPERATURE));
        }
        if !(self.hold_s.is_finite() && (v.hold_min_s..=v.hold_max_s).contains(&self.hold_s)) {
            return Err(Error::Range(REFUSAL_REDUCTION_TIME));
        }
        Ok(v.heat_up_s + self.hold_s + v.cool_s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReductionResult {
    pub metal: Lot,
    /// Share of the nickel oxide reduced.
    pub oxide_reduced: f64,
    pub co_mol: f64,
    /// Enthalpy of the reactions at the temperature, J (positive = heat taken in).
    pub reaction_enthalpy_j: f64,
    pub duration_s: f64,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
}

/// Reduce the oxide with charcoal.
pub fn reduce(
    oxide: &Lot,
    charcoal: &Lot,
    settings: &ReductionSettings,
    e: &ElementTable,
) -> Result<ReductionResult, Error> {
    let duration_s = settings.seconds()?;
    oxide.validate(e)?;
    charcoal.validate(e)?;
    if charcoal
        .element_mol(e)?
        .iter()
        .any(|(k, v)| *v > 0.0 && k != "C")
    {
        return Err(Error::Input("the reducing agent is charcoal"));
    }
    let nio = mol_of(oxide, "NiO");
    let carbon = mol_of(charcoal, "C") + mol_of(oxide, "C");
    if nio <= 0.0 || carbon <= 0.0 {
        return Err(Error::Input(
            "the reduction needs nickel oxide and charcoal",
        ));
    }
    let ferric = mol_of(oxide, "Fe2O3");
    let x_ni = nio.min(carbon);
    let x_fe = ferric.min((carbon - x_ni) / 3.0);
    let carbon_left = (carbon - x_ni - 3.0 * x_fe).max(0.0);
    let mut parts = others(oxide, &["NiO", "Ni", "Fe2O3", "Fe", "C"]);
    parts.push(chem(NICKEL, mol_of(oxide, "Ni") + x_ni));
    parts.push(chem(BUNSENITE, nio - x_ni));
    parts.push(Component::Phase {
        species: Species::Iron,
        mol: mol_of(oxide, "Fe") + 2.0 * x_fe,
    });
    parts.push(Component::Phase {
        species: Species::Hematite,
        mol: ferric - x_fe,
    });
    parts.push(Component::Phase {
        species: Species::Carbon,
        mol: carbon_left,
    });
    let metal = lot_of(METAL_RECORD, "nickel-reduction", parts);
    let th = thermo()?;
    let t = settings.temperature_k;
    let co = th.h(Sub::Base(Species::CarbonMonoxide), t)?;
    let c = th.h(Sub::Base(Species::Carbon), t)?;
    let heat_ni =
        th.h(Sub::Ni(NiSpecies::Nickel), t)? + co - th.h(Sub::Ni(NiSpecies::Bunsenite), t)? - c;
    let heat_fe = 2.0 * th.h(Sub::Base(Species::Iron), t)? + 3.0 * co
        - th.h(Sub::Base(Species::Hematite), t)?
        - 3.0 * c;
    let exchange = exchange(&[oxide, charcoal], &[&metal], e)?;
    Ok(ReductionResult {
        metal,
        oxide_reduced: x_ni / nio,
        co_mol: x_ni + 3.0 * x_fe,
        reaction_enthalpy_j: x_ni * heat_ni + x_fe * heat_fe,
        duration_s,
        atmosphere_exchange_mol: exchange,
    })
}

/// Enthalpy of NiS + 1.5 O2 = NiO + SO2 and its kin at 298.15 K, for checks.
#[doc(hidden)]
pub fn enthalpy_298(formula: &str) -> Result<f64, Error> {
    let sub = match formula {
        "Ni" => Sub::Ni(NiSpecies::Nickel),
        "NiS" => Sub::Ni(NiSpecies::Millerite),
        "Ni3S2" => Sub::Ni(NiSpecies::Heazlewoodite),
        "NiO" => Sub::Ni(NiSpecies::Bunsenite),
        _ => return Err(Error::Input("not a nickel phase")),
    };
    thermo()?.h(sub, REFERENCE_K)
}
