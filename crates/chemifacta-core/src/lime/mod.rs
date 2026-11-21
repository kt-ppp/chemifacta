//! CER1b-2 lime binders (docs/process/CER1b-2.md; LIME1a decision; CER1
//! design decisions 1, 3 and 4): burning limestone and clayey limestone
//! (the decomposition bound from USGS B2131 and the furnace air; overburning
//! as a burn that slakes slowly; the hydraulic phases inside their
//! stoichiometric bound), slaking (the heat and the water), mixing a mortar,
//! moulding specimens, curing them (the carbonation front of an air lime,
//! hydration of the hydraulic phases where liquid water reaches) and testing
//! their strength (only inside the public-domain series; outside them the
//! strength is not evaluated, which is not zero).
//!
//! Lots are the metallurgy lots (`metallurgy::lot::Lot`); a burnt, slaked,
//! mixed or moulded lot carries its history in `Lot::lime`. True
//! compositions and model results are backend values.

pub mod calcine;
pub mod carbonation;
pub mod lots;
pub mod mortar;
pub mod params;
pub mod slake;
pub mod strength;

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

pub use crate::metallurgy::Error;
use crate::{
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot, WATER_RECORD, species_molar_mass, species_molar_mass_formula},
        thermo::{Species, Thermochemistry},
    },
};

pub const MATERIAL_LIMESTONE: &str = "material.limestone_ore";
pub const MATERIAL_CLAYEY_LIMESTONE: &str = "material.argillaceous_limestone";
pub const MATERIAL_QUICKLIME: &str = "material.quicklime";
pub const MATERIAL_SLAKED_LIME: &str = "material.slaked_lime";
pub const MATERIAL_MORTAR: &str = "material.lime_mortar";
pub const MATERIAL_SAND: &str = crate::glass::lots::MATERIAL_SAND;
/// A lot of water is the water record itself.
pub const MATERIAL_WATER: &str = WATER_RECORD;

pub const PORTLANDITE_RECORD: &str = "species.legacy_025";
pub const LARNITE_RECORD: &str = "substance.larnite";
pub const GEHLENITE_RECORD: &str = "substance.gehlenite";
pub const CSH_RECORD: &str = "material.calcium_silicate_hydrate";
/// Phase code of the oxides of a dehydrated clay (metakaolin) counted on the
/// oxide basis.
pub const CLAY_PHASE: &str = "clay";
pub const REFERENCE_K: f64 = 298.15;
pub const SECONDS_PER_DAY: f64 = 86_400.0;

/// The amounts of a lime lot, mol, by what the model holds. Every lime lot
/// is made of these and nothing else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Amounts {
    pub calcite: f64,
    pub lime: f64,
    pub portlandite: f64,
    pub larnite: f64,
    pub gehlenite: f64,
    /// The representative C-S-H, 3CaO.2SiO2.3H2O [simplification].
    pub csh: f64,
    pub quartz: f64,
    /// SiO2 and Al2O3 of a dehydrated clay (metakaolin), oxide basis.
    pub clay_sio2: f64,
    pub clay_al2o3: f64,
    pub kaolinite: f64,
    pub corundum: f64,
    pub hematite: f64,
    /// Free liquid water.
    pub water: f64,
}

const OUTSIDE: Error = Error::Input("component outside the lime model");

impl Amounts {
    /// Read a lot. Anything outside the lime model (moisture of another
    /// record, carbon, organic matter, ash, metals, ...) is refused.
    pub fn of(lot: &Lot) -> Result<Self, Error> {
        let mut a = Self::default();
        for c in &lot.components {
            match c {
                Component::Phase { species, mol } => {
                    let slot = match species {
                        Species::Calcite => &mut a.calcite,
                        Species::Lime => &mut a.lime,
                        Species::Quartz => &mut a.quartz,
                        Species::Kaolinite => &mut a.kaolinite,
                        Species::Corundum => &mut a.corundum,
                        Species::Hematite => &mut a.hematite,
                        _ => return Err(OUTSIDE),
                    };
                    *slot += mol;
                }
                Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => {
                    let slot = match (record.as_str(), formula.as_str(), phase.as_str()) {
                        (PORTLANDITE_RECORD, "Ca(OH)2", "s") => &mut a.portlandite,
                        (LARNITE_RECORD, "Ca2SiO4", "s") => &mut a.larnite,
                        (GEHLENITE_RECORD, "Ca2Al2SiO7", "s") => &mut a.gehlenite,
                        (CSH_RECORD, "Ca3Si2O10H6", "s") => &mut a.csh,
                        (WATER_RECORD, "H2O", "l") => &mut a.water,
                        ("substance.quartz", "SiO2", CLAY_PHASE) => &mut a.clay_sio2,
                        ("substance.alumina", "Al2O3", CLAY_PHASE) => &mut a.clay_al2o3,
                        // Ash-like oxides of a survey sample (none yet) and
                        // anything else are outside.
                        _ => return Err(OUTSIDE),
                    };
                    *slot += mol;
                }
                Component::Matrix { .. } | Component::Unresolved { .. } => return Err(OUTSIDE),
            }
        }
        let all = [
            a.calcite,
            a.lime,
            a.portlandite,
            a.larnite,
            a.gehlenite,
            a.csh,
            a.quartz,
            a.clay_sio2,
            a.clay_al2o3,
            a.kaolinite,
            a.corundum,
            a.hematite,
            a.water,
        ];
        if all.iter().any(|x| !(x.is_finite() && *x >= 0.0)) {
            return Err(Error::Input("component amount must be nonnegative"));
        }
        Ok(a)
    }

    /// The components in a fixed order (zero amounts left out).
    pub fn components(&self) -> Vec<Component> {
        let phase = |species, mol| Component::Phase { species, mol };
        let chem = |record: &str, formula: &str, phase: &str, mol| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        };
        [
            phase(Species::Calcite, self.calcite),
            phase(Species::Lime, self.lime),
            chem(PORTLANDITE_RECORD, "Ca(OH)2", "s", self.portlandite),
            chem(LARNITE_RECORD, "Ca2SiO4", "s", self.larnite),
            chem(GEHLENITE_RECORD, "Ca2Al2SiO7", "s", self.gehlenite),
            chem(CSH_RECORD, "Ca3Si2O10H6", "s", self.csh),
            phase(Species::Quartz, self.quartz),
            chem("substance.quartz", "SiO2", CLAY_PHASE, self.clay_sio2),
            chem("substance.alumina", "Al2O3", CLAY_PHASE, self.clay_al2o3),
            phase(Species::Kaolinite, self.kaolinite),
            phase(Species::Corundum, self.corundum),
            phase(Species::Hematite, self.hematite),
            chem(WATER_RECORD, "H2O", "l", self.water),
        ]
        .into_iter()
        .filter(|c| match c {
            Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol > 0.0,
            _ => true,
        })
        .collect()
    }

    /// Mass of each part, kg.
    pub fn masses(&self, elements: &ElementTable) -> Result<Masses, Error> {
        let f = |formula: &str| species_molar_mass_formula(formula, elements);
        let s = |species: Species| species_molar_mass(species, elements);
        Ok(Masses {
            lime_m: f("CaO")?,
            portlandite_m: f("Ca(OH)2")?,
            larnite_m: f("Ca2SiO4")?,
            gehlenite_m: f("Ca2Al2SiO7")?,
            csh_m: f("Ca3Si2O10H6")?,
            water_m: f("H2O")?,
            calcite_m: s(Species::Calcite)?,
            quartz_m: s(Species::Quartz)?,
            alumina_m: f("Al2O3")?,
            kaolinite_m: s(Species::Kaolinite)?,
            hematite_m: s(Species::Hematite)?,
        })
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let m = self.masses(elements)?;
        Ok(self.calcite * m.calcite_m
            + self.lime * m.lime_m
            + self.portlandite * m.portlandite_m
            + self.larnite * m.larnite_m
            + self.gehlenite * m.gehlenite_m
            + self.csh * m.csh_m
            + (self.quartz + self.clay_sio2) * m.quartz_m
            + (self.clay_al2o3 + self.corundum) * m.alumina_m
            + self.kaolinite * m.kaolinite_m
            + self.hematite * m.hematite_m
            + self.water * m.water_m)
    }

    /// Calcium in the lime that slakes or is slaked (CaO and Ca(OH)2), mol:
    /// the "lime contained" of a paste, counted as quicklime.
    pub fn free_calcium(&self) -> f64 {
        self.lime + self.portlandite
    }

    /// Mass of the hydraulic phases (larnite, gehlenite, their hydrate), kg.
    pub fn hydraulic_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let m = self.masses(elements)?;
        Ok(self.larnite * m.larnite_m + self.gehlenite * m.gehlenite_m + self.csh * m.csh_m)
    }
}

/// Molar masses used by the lime model, kg/mol.
#[derive(Debug, Clone, Copy)]
pub struct Masses {
    pub lime_m: f64,
    pub portlandite_m: f64,
    pub larnite_m: f64,
    pub gehlenite_m: f64,
    pub csh_m: f64,
    pub water_m: f64,
    pub calcite_m: f64,
    pub quartz_m: f64,
    pub alumina_m: f64,
    pub kaolinite_m: f64,
    pub hematite_m: f64,
}

/// How much of something is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    None,
    Few,
    Many,
}

/// The history a lime lot carries (`Lot::lime`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LimeState {
    /// Burnt in the furnace (quicklime, or a charge that did not react).
    Burnt(calcine::Burn),
    /// Slaked lime (putty or dry hydrate).
    Slaked(slake::Slaked),
    /// A fresh mortar, before moulding.
    Mortar(Box<mortar::Recipe>),
    /// A moulded specimen and its curing.
    Specimen(Box<mortar::Specimen>),
}

pub(crate) fn thermo() -> Result<&'static Thermochemistry, Error> {
    static T: OnceLock<Result<Thermochemistry, Error>> = OnceLock::new();
    T.get_or_init(Thermochemistry::builtin)
        .as_ref()
        .map_err(Clone::clone)
}

fn ledger_scalar(id: &str) -> Result<f64, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    ledger
        .property(id)
        .filter(|p| p.values.len() == 1 && p.values[0].is_finite())
        .map(|p| p.values[0])
        .ok_or_else(|| Error::Data(format!("missing {id}")))
}

/// Whether a ledger source is cleared for use.
pub(crate) fn source_cleared(id: &str) -> Result<bool, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    Ok(ledger
        .sources()
        .any(|s| s.id == id && s.permission == crate::ledger::Permission::Cleared))
}

/// Enthalpies at 298.15 K (USGS B2131), J/mol: formation from the elements.
#[derive(Debug, Clone, Copy)]
pub struct Enthalpy298 {
    pub calcite: f64,
    pub lime: f64,
    pub carbon_dioxide: f64,
    pub steam: f64,
    pub quartz: f64,
    pub corundum: f64,
    pub kaolinite: f64,
    pub hematite: f64,
    pub portlandite: f64,
    pub water: f64,
    pub larnite: f64,
    pub gehlenite: f64,
}

pub fn enthalpy_298() -> Result<&'static Enthalpy298, Error> {
    static H: OnceLock<Result<Enthalpy298, Error>> = OnceLock::new();
    H.get_or_init(|| {
        let t = thermo()?;
        let h = |s: Species| t.at(s, REFERENCE_K).map(|p| p.enthalpy_j_per_mol);
        Ok(Enthalpy298 {
            calcite: h(Species::Calcite)?,
            lime: h(Species::Lime)?,
            carbon_dioxide: h(Species::CarbonDioxide)?,
            steam: h(Species::Steam)?,
            quartz: h(Species::Quartz)?,
            corundum: h(Species::Corundum)?,
            kaolinite: h(Species::Kaolinite)?,
            hematite: h(Species::Hematite)?,
            portlandite: ledger_scalar("usgs.portlandite.formation_enthalpy")?,
            water: ledger_scalar("usgs.water.formation_enthalpy")?,
            larnite: ledger_scalar("usgs.larnite.formation_enthalpy")?,
            gehlenite: ledger_scalar("usgs.gehlenite.formation_enthalpy")?,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

impl Enthalpy298 {
    /// The enthalpy of a lot's amounts at 298.15 K, J. The clay oxides
    /// count as corundum and quartz and the C-S-H is not valued
    /// [simplification: their heats of formation are not in the source];
    /// callers that form C-S-H report its heat as not evaluated.
    pub fn of(&self, a: &Amounts) -> f64 {
        a.calcite * self.calcite
            + a.lime * self.lime
            + a.portlandite * self.portlandite
            + a.larnite * self.larnite
            + a.gehlenite * self.gehlenite
            + (a.quartz + a.clay_sio2) * self.quartz
            + (a.clay_al2o3 + a.corundum) * self.corundum
            + a.kaolinite * self.kaolinite
            + a.hematite * self.hematite
            + a.water * self.water
    }

    /// CaO + H2O(l) -> Ca(OH)2 at 298.15 K, J/mol.
    pub fn slaking(&self) -> f64 {
        self.portlandite - self.lime - self.water
    }

    /// Ca(OH)2 + CO2 -> CaCO3 + H2O(l) at 298.15 K, J/mol.
    pub fn carbonation(&self) -> f64 {
        self.calcite + self.water - self.portlandite - self.carbon_dioxide
    }
}

pub(crate) fn add(map: &mut BTreeMap<String, f64>, key: &str, n: f64) {
    *map.entry(key.to_owned()).or_insert(0.0) += n;
}

/// Elements of a lot before = elements after + what left (`gone`, element
/// mol). Checked on every lime operation.
pub(crate) fn check_elements(
    before: &Lot,
    after: &Lot,
    gone: &BTreeMap<String, f64>,
    what: &str,
    elements: &ElementTable,
) -> Result<(), Error> {
    let a = before.element_mol(elements)?;
    let mut b = after.element_mol(elements)?;
    for (k, n) in gone {
        add(&mut b, k, *n);
    }
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for k in keys {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        if (x - y).abs() > 1e-9 * x.abs().max(y.abs()).max(1e-12) {
            return Err(Error::Balance(format!("{what} element {k}")));
        }
    }
    Ok(())
}

/// Element mol of a gas or water exchange given by formula.
pub fn element_mol_of(
    formulas: &BTreeMap<String, f64>,
    elements: &ElementTable,
) -> Result<BTreeMap<String, f64>, Error> {
    let mut out = BTreeMap::new();
    for (formula, n) in formulas {
        let f = crate::formula::Formula::parse(formula, elements)
            .map_err(|e| Error::Data(e.to_string()))?;
        for (e, k) in f.composition() {
            add(&mut out, e, f64::from(*k) * n);
        }
    }
    Ok(out)
}

pub(crate) fn level(share: f64, many_above: f64, none_below: f64) -> Level {
    if share > many_above {
        Level::Many
    } else if share < none_below {
        Level::None
    } else {
        Level::Few
    }
}
