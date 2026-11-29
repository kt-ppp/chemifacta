//! FAT1b fats and soap (docs/process/FAT1b.md; FAT1 design decisions 1-7;
//! FAT1a decision and case A): fat lots as acyl chains (bound in the
//! triglycerides or free), their glycerol backbone, water and unsaponifiable
//! matter; causticizing soda ash with slaked lime (the existing aqueous
//! equilibrium); saponification inside its stoichiometric bound; salting out
//! (a provisional partition); hard water (calcium and magnesium take the soap
//! 1:2 as a precipitate [simplification]) with Clark's soap test; the
//! saponification value, acid value and free alkali by titration.
//!
//! Lots are the metallurgy lots (`metallurgy::lot::Lot`). A chain is carried
//! by its formula under a record for its role (bound acyl, free acid, sodium
//! soap, calcium or magnesium soap), so any measured chain keeps its own
//! elements. True compositions and model results are backend values.

pub mod analysis;
pub mod causticize;
pub mod data;
pub mod hardness;
pub mod kettle;
pub mod lots;
pub mod params;
pub mod recovery;
pub mod view;
pub mod works;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use crate::metallurgy::Error;
use crate::{
    element::ElementTable,
    formula::Formula,
    metallurgy::{
        lot::{Component, Lot, WATER_RECORD, species_molar_mass_formula},
        thermo::Species,
    },
};

// Lot materials.
pub const MATERIAL_TALLOW: &str = "material.tallow";
pub const MATERIAL_OLIVE_OIL: &str = "material.olive_oil";
pub const MATERIAL_COCONUT_OIL: &str = "material.coconut_oil";
pub const MATERIAL_SODA_ASH: &str = crate::glass::lots::MATERIAL_SODA_ASH;
pub const MATERIAL_SLAKED_LIME: &str = crate::lime::MATERIAL_SLAKED_LIME;
/// Common salt is the NaCl record itself.
pub const MATERIAL_SALT: &str = "species.legacy_020";
/// A lot of water is the water record itself.
pub const MATERIAL_WATER: &str = WATER_RECORD;
/// Whatever is weighed together in a pot, kettle or bottle of the bench.
pub const MATERIAL_MIX: &str = "material.soap_bench_mix";
pub const MATERIAL_LYE: &str = "material.caustic_lye";
pub const MATERIAL_MUD: &str = "material.lime_mud";
/// A kettle boiled with salt and left to rest: it can be parted.
pub const MATERIAL_SALTED: &str = "material.salted_soap_batch";
pub const MATERIAL_SOAP: &str = "material.soap";
pub const MATERIAL_SPENT_LYE: &str = "material.spent_lye";
pub const MATERIAL_TEST_WATER: &str = "material.test_water";
pub const MATERIAL_SOAP_SOLUTION: &str = "material.soap_solution";

// Records of the chain roles and the other lot components.
pub const ACYL_RECORD: &str = "material.fat_acyl";
pub const GLYCERYL_RECORD: &str = "material.fat_glyceryl";
pub const ACID_RECORD: &str = "material.fatty_acid";
pub const SOAP_RECORD: &str = "material.sodium_soap";
pub const CALCIUM_SOAP_RECORD: &str = "material.calcium_soap";
pub const MAGNESIUM_SOAP_RECORD: &str = "material.magnesium_soap";
pub const GLYCEROL_RECORD: &str = "substance.glycerol";
pub const UNSAPONIFIABLE_RECORD: &str = "material.fat_unsaponifiable";
pub const UNIDENTIFIED_RECORD: &str = "material.fat_unidentified";
pub const FAT_ASH_RECORD: &str = "material.fat_ash";
/// Mineral/evaporite impurities carried in industrial soda ash or salt lots;
/// inert and settled into the factory's mud/scum rather than entering the curd.
pub const REAGENT_IMPURITY_RECORD: &str = "material.soap_reagent_impurity";
pub const PORTLANDITE_RECORD: &str = "species.legacy_025";
pub const SODA_RECORD: &str = "species.legacy_027";
pub const SALT_RECORD: &str = "species.legacy_020";
pub const CALCITE_RECORD: &str = "species.legacy_023";
pub const QUICKLIME_RECORD: &str = "species.legacy_024";

/// Phase codes of the lot components: a fat (oil) phase, the soap phase, a
/// dissolved species, liquid water, a solid.
pub const FAT_PHASE: &str = "fat";
pub const SOAP_PHASE: &str = "soap";
pub const AQUEOUS: &str = "aq";
pub const LIQUID: &str = "l";
pub const SOLID: &str = "s";

pub const REFERENCE_K: f64 = 298.15;

/// A fatty acid chain: carbons and C=C double bonds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Chain {
    pub carbons: u32,
    pub double_bonds: u32,
}

impl Chain {
    /// A straight chain of 4 to 30 carbons with at most one double bond per
    /// two carbons past the carboxyl.
    pub fn new(carbons: u32, double_bonds: u32) -> Result<Self, Error> {
        if !(4..=30).contains(&carbons) || 2 * double_bonds > carbons - 2 {
            return Err(Error::Input("fatty acid chain outside 4..30 carbons"));
        }
        Ok(Self {
            carbons,
            double_bonds,
        })
    }

    fn hydrogens_acid(&self) -> u32 {
        2 * self.carbons - 2 * self.double_bonds
    }

    /// The free acid, RCOOH.
    pub fn acid_formula(&self) -> String {
        format!("C{}H{}O2", self.carbons, self.hydrogens_acid())
    }

    /// The acyl group bound in a glyceride, RCO.
    pub fn acyl_formula(&self) -> String {
        format!("C{}H{}O", self.carbons, self.hydrogens_acid() - 1)
    }

    /// The sodium soap, RCOONa.
    pub fn soap_formula(&self) -> String {
        format!("C{}H{}NaO2", self.carbons, self.hydrogens_acid() - 1)
    }

    /// A calcium or magnesium soap of two of these chains, M(RCOO)2.
    pub fn metal_soap_formula(&self, metal: &str) -> String {
        format!(
            "C{}H{}{metal}O4",
            2 * self.carbons,
            2 * (self.hydrogens_acid() - 1)
        )
    }

    /// "12:0", for reports.
    pub fn code(&self) -> String {
        format!("{}:{}", self.carbons, self.double_bonds)
    }
}

/// The dissolved species the soap model holds (those the aqueous equilibrium
/// can return for Na, Ca, Mg, Cl and C), with their ledger records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Ion {
    Hydrogen,
    Hydroxide,
    Sodium,
    Calcium,
    Magnesium,
    Chloride,
    Carbonate,
    Bicarbonate,
    CarbonDioxide,
    MagnesiumHydroxide,
    MagnesiumCarbonate,
}

pub const IONS: [(Ion, &str, &str); 11] = [
    (Ion::Hydrogen, "species.legacy_003", "H+"),
    (Ion::Hydroxide, "species.legacy_004", "OH-"),
    (Ion::Sodium, "species.legacy_005", "Na+"),
    (Ion::Calcium, "species.legacy_007", "Ca^2+"),
    (Ion::Magnesium, "species.legacy_008", "Mg^2+"),
    (Ion::Chloride, "species.legacy_011", "Cl-"),
    (Ion::Carbonate, "species.legacy_013", "CO3^2-"),
    (Ion::Bicarbonate, "species.legacy_014", "HCO3-"),
    (Ion::CarbonDioxide, "species.legacy_016", "CO2"),
    (Ion::MagnesiumHydroxide, "species.legacy_061", "MgOH+"),
    (Ion::MagnesiumCarbonate, "species.legacy_062", "MgCO3"),
];

impl Ion {
    pub fn formula(self) -> &'static str {
        IONS[self as usize].2
    }
    pub fn record(self) -> &'static str {
        IONS[self as usize].1
    }
}

/// The solids the soap model takes part with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Solid {
    SodaAsh,
    Salt,
    Portlandite,
    Calcite,
    Quicklime,
}

pub const SOLIDS: [(Solid, &str, &str); 5] = [
    (Solid::SodaAsh, SODA_RECORD, "Na2CO3"),
    (Solid::Salt, SALT_RECORD, "NaCl"),
    (Solid::Portlandite, PORTLANDITE_RECORD, "Ca(OH)2"),
    (Solid::Calcite, CALCITE_RECORD, "CaCO3"),
    (Solid::Quicklime, QUICKLIME_RECORD, "CaO"),
];

impl Solid {
    pub fn formula(self) -> &'static str {
        SOLIDS[self as usize].2
    }
}

/// The amounts of a soap-bench lot, mol, by what the model holds. Every lot
/// of the soap bench is made of these and nothing else.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Amounts {
    /// Acyl chains bound in glycerides.
    pub acyl: BTreeMap<Chain, f64>,
    /// The glycerol backbone of the glycerides, C3H5O3 (a triglyceride is
    /// one backbone and three acyl groups).
    pub glyceryl: f64,
    /// Free fatty acids.
    pub acid: BTreeMap<Chain, f64>,
    /// Sodium soap, mol of chains.
    pub soap: BTreeMap<Chain, f64>,
    /// Calcium and magnesium soaps, mol of M(RCOO)2 of each chain.
    pub calcium_soap: BTreeMap<Chain, f64>,
    pub magnesium_soap: BTreeMap<Chain, f64>,
    /// Dissolved glycerol.
    pub glycerol: f64,
    pub water: f64,
    pub ions: [f64; IONS.len()],
    pub solids: [f64; SOLIDS.len()],
    /// Matter carried unchanged: unsaponifiable matter, unidentified lipid,
    /// ash (masses, elements not reported) and inert minerals.
    pub inert: Vec<Component>,
}

const OUTSIDE: Error = Error::Input("component outside the soap model");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Acyl,
    Acid,
    Soap,
    CalciumSoap,
    MagnesiumSoap,
}

fn chain_of(formula: &str, role: Role, elements: &ElementTable) -> Result<Chain, Error> {
    let f = Formula::parse(formula, elements).map_err(|e| Error::Data(e.to_string()))?;
    let n = |e: &str| f.composition().get(e).copied().unwrap_or(0);
    let carbons = match role {
        Role::CalciumSoap | Role::MagnesiumSoap => n("C") / 2,
        _ => n("C"),
    };
    let hydrogens = match role {
        Role::Acid => n("H"),
        Role::CalciumSoap | Role::MagnesiumSoap => n("H") / 2 + 1,
        _ => n("H") + 1,
    };
    if carbons < 4 || hydrogens > 2 * carbons || (2 * carbons - hydrogens) % 2 != 0 {
        return Err(OUTSIDE);
    }
    let chain = Chain::new(carbons, (2 * carbons - hydrogens) / 2)?;
    let expected = match role {
        Role::Acyl => chain.acyl_formula(),
        Role::Acid => chain.acid_formula(),
        Role::Soap => chain.soap_formula(),
        Role::CalciumSoap => chain.metal_soap_formula("Ca"),
        Role::MagnesiumSoap => chain.metal_soap_formula("Mg"),
    };
    if expected != formula {
        return Err(OUTSIDE);
    }
    Ok(chain)
}

pub(crate) fn add_to(map: &mut BTreeMap<Chain, f64>, chain: Chain, mol: f64) {
    *map.entry(chain).or_insert(0.0) += mol;
}

pub(crate) fn total(map: &BTreeMap<Chain, f64>) -> f64 {
    map.values().sum()
}

/// Take `mol` from the chains in proportion to their amounts (no chain
/// selectivity [simplification]); returns what was taken per chain.
pub(crate) fn take_proportional(map: &mut BTreeMap<Chain, f64>, mol: f64) -> BTreeMap<Chain, f64> {
    let have = total(map);
    let mut out = BTreeMap::new();
    if have <= 0.0 || mol <= 0.0 {
        return out;
    }
    let share = (mol / have).min(1.0);
    for (chain, n) in map.iter_mut() {
        let t = if share >= 1.0 { *n } else { *n * share };
        *n -= t;
        if *n < 1e-300 {
            *n = 0.0;
        }
        out.insert(*chain, t);
    }
    map.retain(|_, n| *n > 0.0);
    out
}

impl Amounts {
    /// Read a lot. Anything outside the soap model is refused.
    pub fn of(lot: &Lot, elements: &ElementTable) -> Result<Self, Error> {
        let mut a = Self::default();
        for c in &lot.components {
            match c {
                Component::Phase { species, mol } => match species {
                    Species::Calcite => a.solids[Solid::Calcite as usize] += mol,
                    Species::Lime => a.solids[Solid::Quicklime as usize] += mol,
                    Species::Quartz
                    | Species::Hematite
                    | Species::Kaolinite
                    | Species::Corundum
                    | Species::Periclase
                    | Species::Cristobalite
                    | Species::Pseudowollastonite
                    | Species::Magnetite
                    | Species::Wustite => a.inert.push(c.clone()),
                    _ => return Err(OUTSIDE),
                },
                Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => {
                    let role = match (record.as_str(), phase.as_str()) {
                        (ACYL_RECORD, FAT_PHASE) => Some(Role::Acyl),
                        (ACID_RECORD, FAT_PHASE) => Some(Role::Acid),
                        (SOAP_RECORD, SOAP_PHASE) => Some(Role::Soap),
                        (CALCIUM_SOAP_RECORD, SOLID) => Some(Role::CalciumSoap),
                        (MAGNESIUM_SOAP_RECORD, SOLID) => Some(Role::MagnesiumSoap),
                        _ => None,
                    };
                    if let Some(role) = role {
                        let chain = chain_of(formula, role, elements)?;
                        let map = match role {
                            Role::Acyl => &mut a.acyl,
                            Role::Acid => &mut a.acid,
                            Role::Soap => &mut a.soap,
                            Role::CalciumSoap => &mut a.calcium_soap,
                            Role::MagnesiumSoap => &mut a.magnesium_soap,
                        };
                        add_to(map, chain, *mol);
                        continue;
                    }
                    let (r, f, p) = (record.as_str(), formula.as_str(), phase.as_str());
                    if (r, f, p) == (GLYCERYL_RECORD, "C3H5O3", FAT_PHASE) {
                        a.glyceryl += mol;
                    } else if (r, f, p) == (GLYCEROL_RECORD, "C3H8O3", AQUEOUS) {
                        a.glycerol += mol;
                    } else if (r, f, p) == (WATER_RECORD, "H2O", LIQUID) {
                        a.water += mol;
                    } else if let Some(i) = IONS
                        .iter()
                        .position(|(_, rec, form)| (r, f, p) == (*rec, *form, AQUEOUS))
                    {
                        a.ions[i] += mol;
                    } else if let Some(i) = SOLIDS
                        .iter()
                        .position(|(_, rec, form)| (r, f, p) == (*rec, *form, SOLID))
                    {
                        a.solids[i] += mol;
                    } else if matches!(
                        (r, f, p),
                        (crate::lime::LARNITE_RECORD, "Ca2SiO4", SOLID)
                            | (crate::lime::GEHLENITE_RECORD, "Ca2Al2SiO7", SOLID)
                            | ("substance.quartz", "SiO2", crate::lime::CLAY_PHASE)
                            | ("substance.alumina", "Al2O3", crate::lime::CLAY_PHASE)
                    ) {
                        a.inert.push(c.clone());
                    } else {
                        return Err(OUTSIDE);
                    }
                }
                Component::Unresolved { record, .. } => match record.as_str() {
                    UNSAPONIFIABLE_RECORD
                    | UNIDENTIFIED_RECORD
                    | FAT_ASH_RECORD
                    | REAGENT_IMPURITY_RECORD => a.inert.push(c.clone()),
                    _ => return Err(OUTSIDE),
                },
                Component::Matrix { .. } => return Err(OUTSIDE),
            }
        }
        let maps = [
            &a.acyl,
            &a.acid,
            &a.soap,
            &a.calcium_soap,
            &a.magnesium_soap,
        ];
        let scalars = [a.glyceryl, a.glycerol, a.water];
        if maps.iter().flat_map(|m| m.values()).any(|x| !ok(*x))
            || scalars.iter().any(|x| !ok(*x))
            || a.ions.iter().chain(&a.solids).any(|x| !ok(*x))
        {
            return Err(Error::Input("component amount must be nonnegative"));
        }
        // A glyceride's backbone goes with three acyl groups (diglycerides and
        // monoglycerides are not resolved [simplification]).
        let bound = total(&a.acyl);
        if (3.0 * a.glyceryl - bound).abs() > 1e-9 * bound.max(3.0 * a.glyceryl).max(1e-12) {
            return Err(Error::Input("glyceride backbone and acyl groups disagree"));
        }
        Ok(a)
    }

    /// The components in a fixed order (zero amounts left out).
    pub fn components(&self) -> Vec<Component> {
        let chem = |record: &str, formula: String, phase: &str, mol: f64| Component::Chemical {
            record: record.into(),
            formula,
            phase: phase.into(),
            mol,
        };
        let mut out = Vec::new();
        for (c, n) in &self.acyl {
            out.push(chem(ACYL_RECORD, c.acyl_formula(), FAT_PHASE, *n));
        }
        out.push(chem(
            GLYCERYL_RECORD,
            "C3H5O3".into(),
            FAT_PHASE,
            self.glyceryl,
        ));
        for (c, n) in &self.acid {
            out.push(chem(ACID_RECORD, c.acid_formula(), FAT_PHASE, *n));
        }
        for (c, n) in &self.soap {
            out.push(chem(SOAP_RECORD, c.soap_formula(), SOAP_PHASE, *n));
        }
        for (c, n) in &self.calcium_soap {
            out.push(chem(
                CALCIUM_SOAP_RECORD,
                c.metal_soap_formula("Ca"),
                SOLID,
                *n,
            ));
        }
        for (c, n) in &self.magnesium_soap {
            out.push(chem(
                MAGNESIUM_SOAP_RECORD,
                c.metal_soap_formula("Mg"),
                SOLID,
                *n,
            ));
        }
        out.push(chem(
            GLYCEROL_RECORD,
            "C3H8O3".into(),
            AQUEOUS,
            self.glycerol,
        ));
        out.push(chem(WATER_RECORD, "H2O".into(), LIQUID, self.water));
        for ((_, record, formula), n) in IONS.iter().zip(&self.ions) {
            out.push(chem(record, (*formula).into(), AQUEOUS, *n));
        }
        for ((solid, record, formula), n) in SOLIDS.iter().zip(&self.solids) {
            out.push(match solid {
                // As the lime lots hold them, so a mud can go to the kiln.
                Solid::Calcite => Component::Phase {
                    species: Species::Calcite,
                    mol: *n,
                },
                Solid::Quicklime => Component::Phase {
                    species: Species::Lime,
                    mol: *n,
                },
                _ => chem(record, (*formula).into(), SOLID, *n),
            });
        }
        out.retain(|c| match c {
            Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol > 0.0,
            _ => true,
        });
        out.extend(self.inert.iter().cloned());
        out
    }

    /// A lot of these amounts.
    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        Lot::new(material, origin, self.components())
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        self.lot(MATERIAL_MIX, "").mass_kg(elements)
    }

    /// The same composition scaled by `factor`.
    pub fn scaled(&self, factor: f64) -> Self {
        let s = |m: &BTreeMap<Chain, f64>| m.iter().map(|(c, n)| (*c, n * factor)).collect();
        Self {
            acyl: s(&self.acyl),
            glyceryl: self.glyceryl * factor,
            acid: s(&self.acid),
            soap: s(&self.soap),
            calcium_soap: s(&self.calcium_soap),
            magnesium_soap: s(&self.magnesium_soap),
            glycerol: self.glycerol * factor,
            water: self.water * factor,
            ions: self.ions.map(|n| n * factor),
            solids: self.solids.map(|n| n * factor),
            inert: Lot::new(MATERIAL_MIX, "", self.inert.clone())
                .scaled(factor)
                .components,
        }
    }

    /// Both together.
    pub fn plus(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for (map, extra) in [
            (&mut out.acyl, &other.acyl),
            (&mut out.acid, &other.acid),
            (&mut out.soap, &other.soap),
            (&mut out.calcium_soap, &other.calcium_soap),
            (&mut out.magnesium_soap, &other.magnesium_soap),
        ] {
            for (c, n) in extra {
                add_to(map, *c, *n);
            }
        }
        out.glyceryl += other.glyceryl;
        out.glycerol += other.glycerol;
        out.water += other.water;
        for (a, b) in out.ions.iter_mut().zip(&other.ions) {
            *a += b;
        }
        for (a, b) in out.solids.iter_mut().zip(&other.solids) {
            *a += b;
        }
        let merged = Lot::new(MATERIAL_MIX, "", out.inert.clone())
            .merged(&Lot::new(MATERIAL_MIX, "", other.inert.clone()))
            .map(|l| l.components)
            .unwrap_or_else(|_| {
                let mut v = out.inert.clone();
                v.extend(other.inert.iter().cloned());
                v
            });
        out.inert = merged;
        out
    }

    pub fn ion(&self, ion: Ion) -> f64 {
        self.ions[ion as usize]
    }
    pub fn ion_mut(&mut self, ion: Ion) -> &mut f64 {
        &mut self.ions[ion as usize]
    }
    pub fn solid(&self, solid: Solid) -> f64 {
        self.solids[solid as usize]
    }
    pub fn solid_mut(&mut self, solid: Solid) -> &mut f64 {
        &mut self.solids[solid as usize]
    }

    /// All chains, in whatever form, mol.
    pub fn chains(&self) -> f64 {
        total(&self.acyl)
            + total(&self.acid)
            + total(&self.soap)
            + 2.0 * (total(&self.calcium_soap) + total(&self.magnesium_soap))
    }

    /// Chains still as fat (bound or free acid), mol.
    pub fn fat_chains(&self) -> f64 {
        total(&self.acyl) + total(&self.acid)
    }

    /// Water mass, kg.
    pub fn water_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        Ok(self.water * species_molar_mass_formula("H2O", elements)?)
    }

    /// Mass of the sodium soap, kg.
    pub fn soap_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut kg = 0.0;
        for (c, n) in &self.soap {
            kg += n * species_molar_mass_formula(&c.soap_formula(), elements)?;
        }
        Ok(kg)
    }

    /// The dissolved part (water, glycerol, ions) as its own amounts.
    pub fn liquor(&self) -> Self {
        Self {
            glycerol: self.glycerol,
            water: self.water,
            ions: self.ions,
            ..Self::default()
        }
    }

    /// The amounts without the dissolved part.
    pub fn without_liquor(&self) -> Self {
        Self {
            glycerol: 0.0,
            water: 0.0,
            ions: [0.0; IONS.len()],
            ..self.clone()
        }
    }

    /// Bases a phenolphthalein end point counts, mol of H+ they take:
    /// hydroxide, carbonate (to bicarbonate), lime and soda ash.
    pub fn phenolphthalein_base(&self) -> f64 {
        self.ion(Ion::Hydroxide)
            + self.ion(Ion::Carbonate)
            + self.ion(Ion::MagnesiumHydroxide)
            + self.ion(Ion::MagnesiumCarbonate)
            + self.solid(Solid::SodaAsh)
            + 2.0 * (self.solid(Solid::Portlandite) + self.solid(Solid::Quicklime))
    }

    /// Acids a phenolphthalein end point counts, mol of OH- they take: free
    /// fatty acid and bicarbonate.
    pub fn phenolphthalein_acid(&self) -> f64 {
        total(&self.acid) + self.ion(Ion::Bicarbonate) + self.ion(Ion::Hydrogen)
    }
}

fn ok(x: f64) -> bool {
    x.is_finite() && x >= 0.0
}

/// Molar masses by formula, kg/mol.
pub(crate) fn molar(formula: &str, elements: &ElementTable) -> Result<f64, Error> {
    species_molar_mass_formula(formula, elements)
}

/// Elements of a lot before = elements after + what left (`gone`, element
/// mol); the masses of unresolved matter too. Checked on every soap
/// operation.
pub(crate) fn check_conserved(
    before: &[&Lot],
    after: &[&Lot],
    gone: &BTreeMap<String, f64>,
    what: &str,
    elements: &ElementTable,
) -> Result<(), Error> {
    let tally = |lots: &[&Lot]| -> Result<BTreeMap<String, f64>, Error> {
        let mut out = BTreeMap::new();
        for lot in lots {
            for (e, n) in lot.element_mol(elements)? {
                crate::lime::add(&mut out, &e, n);
            }
            for (r, kg) in lot.unresolved_kg() {
                crate::lime::add(&mut out, &format!("unresolved:{r}"), kg);
            }
            crate::lime::add(&mut out, "charge", lot.charge(elements)?);
        }
        Ok(out)
    };
    let a = tally(before)?;
    let mut b = tally(after)?;
    for (k, n) in gone {
        crate::lime::add(&mut b, k, *n);
    }
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for k in keys {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        let scale = if k == "charge" {
            a.values().fold(0.0_f64, |m, v| m.max(v.abs()))
        } else {
            x.abs().max(y.abs())
        };
        if (x - y).abs() > 1e-9 * scale.max(1e-12) {
            return Err(Error::Balance(format!("{what} {k}")));
        }
    }
    Ok(())
}

/// Element mol of formulas (`{formula: mol}`).
pub fn element_mol_of(
    formulas: &BTreeMap<String, f64>,
    elements: &ElementTable,
) -> Result<BTreeMap<String, f64>, Error> {
    crate::lime::element_mol_of(formulas, elements)
}

/// Chain amounts as a list for records (JSON map keys must be strings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChainAmount {
    pub chain: Chain,
    pub mol: f64,
}

pub fn chain_list(map: &BTreeMap<Chain, f64>) -> Vec<ChainAmount> {
    map.iter()
        .map(|(chain, mol)| ChainAmount {
            chain: *chain,
            mol: *mol,
        })
        .collect()
}

/// How much of something is seen.
pub use crate::lime::Level;
