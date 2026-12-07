//! FERM3 provisions: glue and gelatin from hide pieces and bones ([`gelatin`]), starch washed
//! out of the tuber ([`starch`]), and salting and pickling ([`preserve`]).
//! [`works`] runs a day of the two works on the same operations.
//!
//! Everything is a `metallurgy::lot::Lot`, the lot of both the bench and a warehouse, so
//! elements are conserved from the raw material to the product (checked by [`audit`]). Every
//! operation is linear in the size of the charge, deterministic, and refuses input outside its
//! range with a code. No text for the screen is made here (docs/core/FERM3.md).

pub mod data;
pub mod gelatin;
pub mod preserve;
pub mod starch;
pub mod view;
pub mod works;

use std::collections::BTreeMap;

use thiserror::Error;

use crate::{
    element::ElementTable,
    formula::Formula,
    metallurgy::lot::{Component, Lot},
};

pub use data::{Settings, settings};

// ------------------------------------------------------------------ Records

pub const WATER: Chem = Chem::new("species.legacy_001", "H2O", "l");
pub const SALT: Chem = Chem::new("species.legacy_020", "NaCl", "s");
pub const CALCIUM_CHLORIDE: Chem = Chem::new("species.legacy_058", "CaCl2", "aq");
pub const MAGNESIUM_CHLORIDE: Chem = Chem::new("species.legacy_041", "MgCl2", "s");
pub const LIME: Chem = Chem::new("species.legacy_025", "Ca(OH)2", "s");
pub const CHALK: Chem = Chem::new("species.legacy_023", "CaCO3", "s");
pub const CARBON_DIOXIDE: Chem = Chem::new("species.legacy_015", "CO2", "g");
pub const HYDROCHLORIC: Chem = Chem::new("species.legacy_057", "HCl", "aq");
pub const PHOSPHORIC: Chem = Chem::new("aqueous.h3po4_aq", "H3PO4", "aq");
pub const TRICALCIUM: Chem = Chem::new("substance.whitlockite", "Ca3(PO4)2", "s");
pub const DICALCIUM: Chem = Chem::new("substance.dicalcium_phosphate", "CaHPO4", "s");
pub const MONOCALCIUM: Chem = Chem::new("substance.monocalcium_phosphate", "Ca(H2PO4)2", "aq");
pub const ACETIC_ACID: Chem = Chem::new("substance.acetic_acid", "C2H4O2", "aq");

/// Collagen as it comes, and collagen swollen and opened by the lime.
pub const COLLAGEN: &str = "ferm3:collagen";
pub const LIMED_COLLAGEN: &str = "ferm3:limed_collagen";
/// Gelatin whose chains still set, and its break-down products.
pub const GELATIN: &str = "ferm3:gelatin";
pub const DEGRADED: &str = "ferm3:degraded_gelatin";
/// The albumins and mucins the lime is there to remove.
pub const MUCIN: &str = "ferm3:mucin";
pub const FAT: &str = "ferm3:fat";
/// Hair, membranes and bone cells that give no glue.
pub const TISSUE: &str = "ferm3:tissue";
pub const MEAT_PROTEIN: &str = "ferm3:meat_protein";
/// The mineral matter of meat, kept as a mass.
pub const MEAT_ASH: &str = "ferm3:meat_ash";

pub const HIDE_MATERIAL: &str = "material.hide_pieces";
pub const BONE_MATERIAL: &str = "material.animal_bone";
pub const OSSEIN_MATERIAL: &str = "material.ossein";
pub const LIQUOR_MATERIAL: &str = "material.gelatin_liquor";
pub const JELLY_MATERIAL: &str = "material.gelatin_jelly";
pub const GELATIN_MATERIAL: &str = "material.animal_gelatin";
pub const PHOSPHATE_MATERIAL: &str = "material.precipitated_phosphate";
pub const WASTE_MATERIAL: &str = "material.glue_waste";
pub const WATER_MATERIAL: &str = "material.water";
pub const VAPOUR_MATERIAL: &str = "material.food_vapour";
pub const LIME_MATERIAL: &str = "material.slaked_lime";
pub const ACID_MATERIAL: &str = "material.hydrochloric_acid";
pub const PHOSPHORIC_MATERIAL: &str = "material.phosphoric_acid";
pub const STARCH_MILK_MATERIAL: &str = "material.starch_milk";
pub const STARCH_CAKE_MATERIAL: &str = "material.starch_cake";
pub const STARCH_PULP_MATERIAL: &str = "material.starch_pulp";
pub const MEAT_MATERIAL: &str = "material.animal_meat";
/// The warehouse's one item of salted meat and preserved roots.
pub const PRESERVED_FOOD_MATERIAL: &str = "material.preserved_food";
pub const SALT_MATERIAL: &str = "material.curing_salt";
pub const VINEGAR_MATERIAL: &str = "material.vinegar_solution";
pub const PRESERVED_MEAT_MATERIAL: &str = "material.preserved_meat";
pub const PRESERVED_ROOTS_MATERIAL: &str = "material.preserved_roots";
pub const SPOILED_MATERIAL: &str = "material.spoiled_food";
pub const BRINE_MATERIAL: &str = "material.curing_liquor";

/// A definite chemical a FERM3 lot may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chem {
    pub record: &'static str,
    pub formula: &'static str,
    pub phase: &'static str,
}

impl Chem {
    const fn new(record: &'static str, formula: &'static str, phase: &'static str) -> Self {
        Self {
            record,
            formula,
            phase,
        }
    }
}

// ------------------------------------------------------------------ Errors

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProvisionError {
    #[error("provisions data error: {0}")]
    Data(String),
    #[error("provisions operation refused: {0}")]
    Refused(&'static str),
}

pub(crate) fn require(ok: bool, code: &'static str) -> Result<(), ProvisionError> {
    if ok {
        Ok(())
    } else {
        Err(ProvisionError::Refused(code))
    }
}

pub(crate) fn range(
    value: f64,
    bounds: [f64; 2],
    code: &'static str,
) -> Result<(), ProvisionError> {
    require(
        value.is_finite() && value >= bounds[0] && value <= bounds[1],
        code,
    )
}

pub(crate) fn elements() -> Result<&'static ElementTable, ProvisionError> {
    static TABLE: std::sync::OnceLock<Option<ElementTable>> = std::sync::OnceLock::new();
    TABLE
        .get_or_init(|| ElementTable::builtin().ok())
        .as_ref()
        .ok_or_else(|| ProvisionError::Data("no element table".into()))
}

/// kg/mol of a formula.
pub fn molar_kg(formula: &str) -> Result<f64, ProvisionError> {
    let e = elements()?;
    let parsed = Formula::parse(formula, e).map_err(|x| ProvisionError::Data(x.to_string()))?;
    parsed
        .molar_mass(e)
        .map(|m| m.0)
        .map_err(|x| ProvisionError::Data(x.to_string()))
}

pub fn mass_kg(lot: &Lot) -> Result<f64, ProvisionError> {
    lot.mass_kg(elements()?)
        .map_err(|x| ProvisionError::Data(x.to_string()))
}

// ------------------------------------------------------------------ Mix

/// Mass fractions of C, H, N, O from percentages, made to sum to one.
fn fractions(percent: [f64; 4]) -> BTreeMap<String, f64> {
    let total: f64 = percent.iter().sum();
    ["C", "H", "N", "O"]
        .into_iter()
        .zip(percent)
        .filter(|(_, p)| *p > 0.0)
        .map(|(e, p)| (e.to_owned(), p / total))
        .collect()
}

/// The analysis of a FERM3 matrix.
pub fn analysis(label: &str) -> Result<BTreeMap<String, f64>, ProvisionError> {
    let s = settings()?;
    Ok(match label {
        FAT => fractions(s.meat.fat_analysis),
        MEAT_PROTEIN => fractions(s.meat.protein_analysis),
        _ => fractions(s.sourced.gelatin_analysis),
    })
}

#[derive(Debug, Clone, PartialEq)]
struct Solid {
    kg: f64,
    fractions: BTreeMap<String, f64>,
}

/// A lot taken apart so a process can move its parts and put it back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mix {
    chemicals: BTreeMap<(String, String), (String, f64)>,
    matrices: BTreeMap<String, Solid>,
    unresolved: BTreeMap<String, f64>,
}

impl Mix {
    pub fn of(lot: &Lot) -> Result<Self, ProvisionError> {
        let mut m = Self::default();
        for c in &lot.components {
            match c {
                Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => {
                    let entry = m
                        .chemicals
                        .entry((record.clone(), phase.clone()))
                        .or_insert_with(|| (formula.clone(), 0.0));
                    entry.1 += mol;
                }
                Component::Matrix {
                    record,
                    mass_kg,
                    mass_fractions,
                } => m.add_matrix_as(record, *mass_kg, mass_fractions),
                Component::Unresolved { record, mass_kg } => {
                    *m.unresolved.entry(record.clone()).or_default() += mass_kg;
                }
                Component::Phase { .. } => {
                    return Err(ProvisionError::Refused("wrong_material"));
                }
            }
        }
        Ok(m)
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let mut components = Vec::new();
        for ((record, phase), (formula, mol)) in &self.chemicals {
            if *mol > 0.0 {
                components.push(Component::Chemical {
                    record: record.clone(),
                    formula: formula.clone(),
                    phase: phase.clone(),
                    mol: *mol,
                });
            }
        }
        for (record, s) in &self.matrices {
            if s.kg > 0.0 {
                components.push(Component::Matrix {
                    record: record.clone(),
                    mass_kg: s.kg,
                    mass_fractions: s.fractions.clone(),
                });
            }
        }
        for (record, kg) in &self.unresolved {
            if *kg > 0.0 {
                components.push(Component::Unresolved {
                    record: record.clone(),
                    mass_kg: *kg,
                });
            }
        }
        Lot::new(material, origin, components)
    }

    pub fn mol(&self, c: Chem) -> f64 {
        self.chemicals
            .iter()
            .filter(|((r, _), _)| r == c.record)
            .map(|(_, (_, n))| n)
            .sum()
    }

    /// kg of a chemical, in whatever phase.
    pub fn kg(&self, c: Chem) -> Result<f64, ProvisionError> {
        Ok(self.mol(c) * molar_kg(c.formula)?)
    }

    /// Add (or with a negative amount, take) moles of a chemical.
    pub fn add(&mut self, c: Chem, mol: f64) {
        if mol == 0.0 {
            return;
        }
        if mol < 0.0 {
            let have = self.mol(c);
            let keep = if have > 0.0 {
                ((have + mol) / have).max(0.0)
            } else {
                0.0
            };
            for ((r, _), (_, n)) in &mut self.chemicals {
                if r == c.record {
                    *n *= keep;
                }
            }
            return;
        }
        let entry = self
            .chemicals
            .entry((c.record.to_owned(), c.phase.to_owned()))
            .or_insert_with(|| (c.formula.to_owned(), 0.0));
        entry.1 += mol;
    }

    pub fn add_kg(&mut self, c: Chem, kg: f64) -> Result<(), ProvisionError> {
        self.add(c, kg / molar_kg(c.formula)?);
        Ok(())
    }

    pub fn matrix_kg(&self, label: &str) -> f64 {
        self.matrices.get(label).map_or(0.0, |s| s.kg)
    }

    pub fn unresolved_of(&self, label: &str) -> f64 {
        self.unresolved.get(label).copied().unwrap_or(0.0)
    }

    pub fn add_unresolved(&mut self, label: &str, kg: f64) {
        *self.unresolved.entry(label.to_owned()).or_default() += kg;
    }

    fn add_matrix_as(&mut self, label: &str, kg: f64, fractions: &BTreeMap<String, f64>) {
        if kg <= 0.0 {
            return;
        }
        let s = self.matrices.entry(label.to_owned()).or_insert(Solid {
            kg: 0.0,
            fractions: fractions.clone(),
        });
        if s.fractions != *fractions {
            let total = s.kg + kg;
            let mut mixed = BTreeMap::new();
            for e in s.fractions.keys().chain(fractions.keys()) {
                let a = s.fractions.get(e).copied().unwrap_or(0.0);
                let b = fractions.get(e).copied().unwrap_or(0.0);
                mixed.insert(e.clone(), (a * s.kg + b * kg) / total);
            }
            s.fractions = mixed;
        }
        s.kg += kg;
    }

    /// Add a FERM3 matrix with its analysis.
    pub fn add_matrix(&mut self, label: &str, kg: f64) -> Result<(), ProvisionError> {
        self.add_matrix_as(label, kg, &analysis(label)?);
        Ok(())
    }

    /// Turn `kg` of one matrix into another of the same analysis.
    pub fn turn(&mut self, from: &str, to: &str, kg: f64) {
        let Some(s) = self.matrices.get_mut(from) else {
            return;
        };
        let moved = kg.clamp(0.0, s.kg);
        s.kg -= moved;
        let fractions = s.fractions.clone();
        self.add_matrix_as(to, moved, &fractions);
    }

    /// Move a share of a matrix into another mix.
    pub fn move_matrix(&mut self, into: &mut Mix, label: &str, share: f64) {
        let Some(s) = self.matrices.get_mut(label) else {
            return;
        };
        let moved = s.kg * share.clamp(0.0, 1.0);
        s.kg -= moved;
        let fractions = s.fractions.clone();
        into.add_matrix_as(label, moved, &fractions);
    }

    /// Move a share of a chemical into another mix, keeping its phase.
    pub fn move_chemical(&mut self, into: &mut Mix, c: Chem, share: f64) {
        let share = share.clamp(0.0, 1.0);
        for ((record, phase), (formula, mol)) in &mut self.chemicals {
            if record == c.record {
                let moved = *mol * share;
                *mol -= moved;
                into.chemicals
                    .entry((record.clone(), phase.clone()))
                    .or_insert_with(|| (formula.clone(), 0.0))
                    .1 += moved;
            }
        }
    }

    /// Move a share of a chemical named by its record alone.
    pub fn move_record(&mut self, into: &mut Mix, record: &str, share: f64) {
        let share = share.clamp(0.0, 1.0);
        for (key, (formula, mol)) in &mut self.chemicals {
            if key.0 == record {
                let moved = *mol * share;
                *mol -= moved;
                into.chemicals
                    .entry(key.clone())
                    .or_insert_with(|| (formula.clone(), 0.0))
                    .1 += moved;
            }
        }
    }

    pub fn move_unresolved(&mut self, into: &mut Mix, label: &str, share: f64) {
        let Some(kg) = self.unresolved.get_mut(label) else {
            return;
        };
        let moved = *kg * share.clamp(0.0, 1.0);
        *kg -= moved;
        into.add_unresolved(label, moved);
    }

    /// Move a share of everything but water.
    pub fn move_solutes(&mut self, into: &mut Mix, share: f64) {
        let all: Vec<_> = self
            .chemicals
            .keys()
            .filter(|(r, _)| r != WATER.record)
            .cloned()
            .collect();
        for (record, phase) in all {
            if let Some((formula, mol)) = self.chemicals.get_mut(&(record.clone(), phase.clone())) {
                let moved = *mol * share.clamp(0.0, 1.0);
                *mol -= moved;
                let formula = formula.clone();
                into.chemicals
                    .entry((record, phase))
                    .or_insert((formula, 0.0))
                    .1 += moved;
            }
        }
    }

    pub fn merge(&mut self, other: &Mix) {
        for (k, (formula, mol)) in &other.chemicals {
            self.chemicals
                .entry(k.clone())
                .or_insert_with(|| (formula.clone(), 0.0))
                .1 += mol;
        }
        for (label, s) in &other.matrices {
            self.add_matrix_as(label, s.kg, &s.fractions);
        }
        for (label, kg) in &other.unresolved {
            self.add_unresolved(label, *kg);
        }
    }

    pub fn total_kg(&self) -> Result<f64, ProvisionError> {
        mass_kg(&self.lot("material.mix", ""))
    }

    pub fn water_kg(&self) -> Result<f64, ProvisionError> {
        self.kg(WATER)
    }

    /// Everything but water.
    pub fn dry_kg(&self) -> Result<f64, ProvisionError> {
        Ok((self.total_kg()? - self.water_kg()?).max(0.0))
    }
}

/// A lot of the wanted material (or any of them), taken apart.
pub(crate) fn mix_of(lot: &Lot, materials: &[&str]) -> Result<Mix, ProvisionError> {
    require(materials.contains(&lot.material.as_str()), "wrong_material")?;
    range(
        mass_kg(lot)?,
        settings()?.ranges.charge_kg,
        "charge_out_of_range",
    )?;
    Mix::of(lot)
}

/// A lot of water, or none: its amount in kg.
pub(crate) fn water_in(lot: Option<&Lot>) -> Result<Mix, ProvisionError> {
    match lot {
        None => Ok(Mix::default()),
        Some(l) => {
            require(l.material == WATER_MATERIAL, "not_water")?;
            Mix::of(l)
        }
    }
}

// ------------------------------------------------------------------ Audit

/// Elements and unresolved masses of the inputs equal those of the outputs.
pub fn audit(inputs: &[&Lot], outputs: &[&Lot]) -> Result<(), ProvisionError> {
    let e = elements()?;
    let mut balance: BTreeMap<String, f64> = BTreeMap::new();
    let mut scale: BTreeMap<String, f64> = BTreeMap::new();
    for (sign, lots) in [(1.0, inputs), (-1.0, outputs)] {
        for lot in lots {
            let mols = lot
                .element_mol(e)
                .map_err(|x| ProvisionError::Data(x.to_string()))?;
            for (k, v) in mols.into_iter().chain(lot.unresolved_kg()) {
                *balance.entry(k.clone()).or_default() += sign * v;
                *scale.entry(k).or_default() += v.abs();
            }
        }
    }
    for (k, v) in balance {
        if v.abs() > 1e-9 * scale.get(&k).copied().unwrap_or(0.0).max(1.0) {
            return Err(ProvisionError::Data(format!("{k} is not conserved: {v}")));
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ Stocks

/// What the bench and the merchants stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stock {
    Hide,
    Bone,
    Lime,
    HydrochloricAcid,
    PhosphoricAcid,
    Water,
    Meat,
    PureSalt,
    CommonSalt,
    Vinegar,
}

/// A fresh lot of `kg` of a stock.
pub fn stock(kind: Stock, kg: f64) -> Result<Lot, ProvisionError> {
    let s = settings()?;
    range(kg, s.ranges.charge_kg, "charge_out_of_range")?;
    let mut m = Mix::default();
    let material = match kind {
        Stock::Hide => {
            let h = &s.hide;
            m.add_kg(WATER, kg * h.water)?;
            m.add_kg(SALT, kg * h.salt)?;
            for (label, share) in [
                (COLLAGEN, h.collagen),
                (MUCIN, h.mucin),
                (FAT, h.fat),
                (TISSUE, h.tissue),
            ] {
                m.add_matrix(label, kg * share)?;
            }
            HIDE_MATERIAL
        }
        Stock::Bone => {
            let b = &s.bone;
            m.add_kg(WATER, kg * b.water)?;
            m.add_kg(TRICALCIUM, kg * b.calcium_phosphate)?;
            m.add_kg(CHALK, kg * b.calcium_carbonate)?;
            for (label, share) in [
                (COLLAGEN, b.collagen),
                (MUCIN, b.mucin),
                (FAT, b.fat),
                (TISSUE, b.tissue),
            ] {
                m.add_matrix(label, kg * share)?;
            }
            BONE_MATERIAL
        }
        Stock::Lime => {
            m.add_kg(LIME, kg)?;
            LIME_MATERIAL
        }
        Stock::HydrochloricAcid => {
            m.add_kg(HYDROCHLORIC, kg * s.bench.acid_strength)?;
            m.add_kg(WATER, kg * (1.0 - s.bench.acid_strength))?;
            ACID_MATERIAL
        }
        Stock::PhosphoricAcid => {
            m.add_kg(PHOSPHORIC, kg * s.bench.phosphoric_strength)?;
            m.add_kg(WATER, kg * (1.0 - s.bench.phosphoric_strength))?;
            PHOSPHORIC_MATERIAL
        }
        Stock::Water => {
            m.add_kg(WATER, kg)?;
            WATER_MATERIAL
        }
        Stock::Meat => {
            let meat = &s.meat;
            m.add_kg(WATER, kg * meat.water)?;
            m.add_matrix(MEAT_PROTEIN, kg * meat.protein)?;
            m.add_matrix(FAT, kg * meat.fat)?;
            m.add_unresolved(MEAT_ASH, kg * meat.ash);
            MEAT_MATERIAL
        }
        Stock::PureSalt => {
            m.add_kg(SALT, kg)?;
            SALT_MATERIAL
        }
        Stock::CommonSalt => {
            let (ca, mg) = (s.bench.crude_calcium, s.bench.crude_magnesium);
            m.add_kg(SALT, kg * (1.0 - ca - mg))?;
            m.add_kg(CALCIUM_CHLORIDE, kg * ca)?;
            m.add_kg(MAGNESIUM_CHLORIDE, kg * mg)?;
            SALT_MATERIAL
        }
        Stock::Vinegar => {
            m.add_kg(ACETIC_ACID, kg * s.bench.vinegar_acid)?;
            m.add_kg(WATER, kg * (1.0 - s.bench.vinegar_acid))?;
            VINEGAR_MATERIAL
        }
    };
    Ok(m.lot(material, "ferm3:stock"))
}
