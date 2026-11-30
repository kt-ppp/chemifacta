//! ORG1b: Structure-ID organic lots, reaction vocabulary, non-executable
//! hypotheses, and reverse-indexed execution of verified reaction records with
//! element, mass, charge, and energy conservation audits.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    element::ElementTable,
    formula::Formula,
    ledger::{Evidence, Kind, Ledger, LedgerError, LedgerStamp, Permission, Record},
    polymer::{self, PolymerComponent},
    provenance::Range,
    species::{Phase, Species},
};

pub const UNIDENTIFIED_ORGANIC_RESIDUE_RECORD: &str = "material.unidentified_organic_residue";

#[derive(Debug, Clone, PartialEq, Error)]
pub enum OrganicError {
    #[error("invalid organic input: {0}")]
    InvalidInput(String),
    #[error("ledger error: {0}")]
    Ledger(String),
    #[error("reaction {id} refused ({reason:?}): {detail}")]
    Refused {
        id: String,
        reason: RefusalReason,
        detail: String,
    },
    #[error("conservation violation: {0}")]
    Conservation(String),
    #[error("serialization error: {0}")]
    Serialization(String),
}

impl From<LedgerError> for OrganicError {
    fn from(value: LedgerError) -> Self {
        Self::Ledger(value.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalReason {
    OutsideTemperatureScope,
    OutsidePressureScope,
    OutsideResidenceTimeScope,
    OutsideCompositionScope,
    EquipmentMismatch,
    ScaleMismatch,
    CatalystStateMismatch,
    MissingReactant,
    MissingCatalyst,
    MissingMedium,
    PendingThermochemistry,
    /// POLY1a: no reaction record covers a lot holding polymer components.
    PolymerInFeed,
}

/// Shared vocabulary for organic equipment ports, materials, heat exchange,
/// separation, and observations (ORG1a section 4). Never generates reactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactionClass {
    Nitration,
    Sulfonation,
    Halogenation,
    ReductionHydrogenation,
    Oxidation,
    Esterification,
    AminationAlkylation,
    Condensation,
    DiazotizationCoupling,
    /// ORG1f: a sulphonate group replaced by hydroxyl in molten alkali.
    AlkaliFusion,
    /// ORG1f: an acid or a base sets a dissolved salt's organic part free.
    AcidBase,
}

/// A canonical substance record ID paired with its physical phase.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeciesRef {
    pub record: String,
    pub phase: Phase,
}

impl SpeciesRef {
    pub fn new(record: impl Into<String>, phase: Phase) -> Self {
        Self {
            record: record.into(),
            phase,
        }
    }
}

/// Identified component in an [`OrganicLot`], keyed by canonical structure ID
/// and phase so positional isomers never collide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganicComponent {
    pub record: String,
    pub phase: Phase,
    pub mol: f64,
}

/// Explicit remainder for unidentified or unseparated composition in an
/// [`OrganicLot`] (e.g. isomer-ambiguous legacy species, coal-tar remainder
/// matrix, unmeasured side-product retention stream, or unanalysed ash).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnidentifiedComposition {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<Phase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_formula: Option<String>,
    /// Element amounts in mol. Empty only when the source did not report
    /// elemental composition (pure mass-conserved unresolved remainder).
    #[serde(default)]
    pub element_mol: BTreeMap<String, f64>,
    #[serde(default)]
    pub charge_mol: f64,
    pub mass_kg: f64,
}

impl UnidentifiedComposition {
    pub fn from_element_mol(
        label: impl Into<String>,
        phase: Option<Phase>,
        original_formula: Option<String>,
        element_mol: BTreeMap<String, f64>,
        charge_mol: f64,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let label = label.into();
        if label.trim().is_empty() {
            return Err(OrganicError::InvalidInput(
                "unidentified composition requires a non-empty label".into(),
            ));
        }
        if element_mol.is_empty() {
            return Err(OrganicError::InvalidInput(
                "element_mol cannot be empty for elemental remainder".into(),
            ));
        }
        if !charge_mol.is_finite() {
            return Err(OrganicError::InvalidInput(
                "charge_mol must be finite".into(),
            ));
        }
        let mut mass_kg = 0.0;
        let mut clean = BTreeMap::new();
        for (sym, mol) in element_mol {
            if !mol.is_finite() || mol < 0.0 {
                return Err(OrganicError::InvalidInput(format!(
                    "negative or non-finite element amount for {sym}"
                )));
            }
            let mm = element_molar_mass_kg(&sym, elements)?;
            if mol > 0.0 {
                mass_kg += mol * mm;
                clean.insert(sym, mol);
            }
        }
        Ok(Self {
            label,
            phase,
            original_formula,
            element_mol: clean,
            charge_mol,
            mass_kg,
        })
    }

    pub fn from_unresolved_mass(
        label: impl Into<String>,
        mass_kg: f64,
    ) -> Result<Self, OrganicError> {
        let label = label.into();
        if label.trim().is_empty() || !mass_kg.is_finite() || mass_kg < 0.0 {
            return Err(OrganicError::InvalidInput(
                "unresolved mass remainder requires a label and nonnegative finite mass".into(),
            ));
        }
        Ok(Self {
            label,
            phase: None,
            original_formula: None,
            element_mol: BTreeMap::new(),
            charge_mol: 0.0,
            mass_kg,
        })
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), OrganicError> {
        if self.label.trim().is_empty()
            || !self.mass_kg.is_finite()
            || self.mass_kg < 0.0
            || !self.charge_mol.is_finite()
        {
            return Err(OrganicError::InvalidInput(
                "invalid unidentified composition metadata".into(),
            ));
        }
        if !self.element_mol.is_empty() {
            let mut computed_mass = 0.0;
            for (sym, mol) in &self.element_mol {
                if !mol.is_finite() || *mol < 0.0 {
                    return Err(OrganicError::InvalidInput(format!(
                        "invalid element amount for {sym}"
                    )));
                }
                computed_mass += *mol * element_molar_mass_kg(sym, elements)?;
            }
            let tol = 1e-9 * computed_mass.max(1.0);
            if (computed_mass - self.mass_kg).abs() > tol {
                return Err(OrganicError::InvalidInput(format!(
                    "unidentified composition mass {} kg disagrees with element sum {} kg",
                    self.mass_kg, computed_mass
                )));
            }
        }
        Ok(())
    }
}

/// Structure-ID organic lot with explicit phase per component and explicit
/// unidentified remainders (ORG1b item 5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganicLot {
    #[serde(
        default = "crate::ledger::current_stamp",
        deserialize_with = "crate::ledger::deserialize_stamp",
        skip_serializing_if = "Option::is_none"
    )]
    pub ledger: Option<LedgerStamp>,
    pub material: String,
    pub origin: String,
    /// Empty for a lot that is all unidentified (e.g. pitch); the TOML form
    /// then has no `components` table.
    #[serde(default)]
    pub components: Vec<OrganicComponent>,
    #[serde(default)]
    pub unidentified: Vec<UnidentifiedComposition>,
    /// POLY1a: polymers as their amounts, one of each polymer and form.
    /// Never serialized when empty, so earlier lots keep their bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub polymers: Vec<PolymerComponent>,
}

impl OrganicLot {
    pub fn new(
        material: impl Into<String>,
        origin: impl Into<String>,
        components: Vec<OrganicComponent>,
        unidentified: Vec<UnidentifiedComposition>,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let mut lot = Self {
            ledger: Some(LedgerStamp::current()),
            material: material.into(),
            origin: origin.into(),
            components,
            unidentified,
            polymers: Vec::new(),
        };
        lot.normalize()?;
        lot.validate(ledger, elements)?;
        Ok(lot)
    }

    /// POLY1a: the lot with these polymer parts added. Parts of one polymer
    /// in one form combine (see [`PolymerComponent::merged`]).
    pub fn with_polymers(
        mut self,
        more: Vec<PolymerComponent>,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let mut parts = std::mem::take(&mut self.polymers);
        parts.extend(more);
        self.polymers = polymer::combine(parts, ledger, elements)?;
        self.validate(ledger, elements)?;
        Ok(self)
    }

    /// Canonicalize component ordering `(record, phase)` and merge duplicate entries
    /// so every operation is independent of insertion order.
    pub fn normalize(&mut self) -> Result<(), OrganicError> {
        let mut grouped: BTreeMap<(String, Phase), f64> = BTreeMap::new();
        for c in &self.components {
            if !c.mol.is_finite() || c.mol < 0.0 {
                return Err(OrganicError::InvalidInput(format!(
                    "component {}({}) amount must be finite and nonnegative",
                    c.record, c.phase
                )));
            }
            if c.mol > 0.0 {
                *grouped.entry((c.record.clone(), c.phase)).or_default() += c.mol;
            }
        }
        self.components = grouped
            .into_iter()
            .filter_map(|((record, phase), mol)| {
                (mol > 0.0).then_some(OrganicComponent { record, phase, mol })
            })
            .collect();

        let mut merged_unid: Vec<UnidentifiedComposition> = Vec::new();
        for u in self.unidentified.drain(..) {
            if !u.mass_kg.is_finite() || u.mass_kg < 0.0 {
                return Err(OrganicError::InvalidInput(
                    "unidentified mass must be finite and nonnegative".into(),
                ));
            }
            if u.mass_kg == 0.0 && u.element_mol.values().all(|&m| m == 0.0) && u.charge_mol == 0.0
            {
                continue;
            }
            if let Some(existing) = merged_unid.iter_mut().find(|x| {
                x.label == u.label
                    && x.phase == u.phase
                    && x.original_formula == u.original_formula
                    && x.element_mol.is_empty() == u.element_mol.is_empty()
            }) {
                for (sym, mol) in u.element_mol {
                    *existing.element_mol.entry(sym).or_default() += mol;
                }
                existing.charge_mol += u.charge_mol;
                existing.mass_kg += u.mass_kg;
            } else {
                merged_unid.push(u);
            }
        }
        merged_unid.sort_by(|a, b| {
            (&a.label, &a.phase, &a.original_formula).cmp(&(
                &b.label,
                &b.phase,
                &b.original_formula,
            ))
        });
        self.unidentified = merged_unid;
        // Polymer parts only take their order here: combining two of one
        // polymer needs their masses (see `with_polymers`).
        self.polymers.sort_by(|a, b| a.key().cmp(&b.key()));
        Ok(())
    }

    pub fn validate(&self, ledger: &Ledger, elements: &ElementTable) -> Result<(), OrganicError> {
        if self.material.trim().is_empty() || self.origin.trim().is_empty() {
            return Err(OrganicError::InvalidInput(
                "lot material and origin must be non-empty".into(),
            ));
        }
        if let Some(stamp) = &self.ledger {
            stamp.validate()?;
        }
        ledger.validate_references(
            std::iter::once(self.material.as_str())
                .chain(self.components.iter().map(|c| c.record.as_str())),
        )?;
        for c in &self.components {
            if !c.mol.is_finite() || c.mol < 0.0 {
                return Err(OrganicError::InvalidInput(format!(
                    "component {} amount must be finite and nonnegative",
                    c.record
                )));
            }
            let rec = ledger.get(&c.record).ok_or_else(|| {
                OrganicError::InvalidInput(format!("unknown component record {}", c.record))
            })?;
            let _ = record_formula(rec, elements)?;
        }
        for u in &self.unidentified {
            u.validate(elements)?;
        }
        if !self.polymers.windows(2).all(|w| w[0].key() < w[1].key()) {
            return Err(OrganicError::InvalidInput(
                "polymer parts must be in order, one of each polymer and form".into(),
            ));
        }
        for p in &self.polymers {
            p.validate(ledger, elements)?;
        }
        Ok(())
    }

    /// Migrate legacy `(Species, mol)` pairs into an [`OrganicLot`].
    /// Only species explicitly bound in the ledger's `legacy_species` table are
    /// mapped to a canonical record ID; isomer-ambiguous or unmapped formulas
    /// remain in `unidentified` with exact elemental, mass, and charge conservation.
    pub fn from_legacy_species(
        material: impl Into<String>,
        origin: impl Into<String>,
        items: &[(Species, f64)],
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let mut components = Vec::new();
        let mut unidentified = Vec::new();
        for (species, mol) in items {
            if !mol.is_finite() || *mol < 0.0 {
                return Err(OrganicError::InvalidInput(
                    "legacy species amount must be finite and nonnegative".into(),
                ));
            }
            if *mol == 0.0 {
                continue;
            }
            if let Some(rec) = ledger.legacy_species(species) {
                components.push(OrganicComponent {
                    record: rec.id.clone(),
                    phase: species.phase(),
                    mol: *mol,
                });
            } else {
                let mut el_mol = BTreeMap::new();
                for (sym, count) in species.formula().composition() {
                    el_mol.insert(sym.clone(), f64::from(*count) * *mol);
                }
                let charge_mol = f64::from(species.formula().charge_number()) * *mol;
                let formula_label = canonical_formula_string(species.formula());
                unidentified.push(UnidentifiedComposition::from_element_mol(
                    format!(
                        "unmapped_legacy_species:{formula_label}({})",
                        species.phase()
                    ),
                    Some(species.phase()),
                    Some(formula_label),
                    el_mol,
                    charge_mol,
                    elements,
                )?);
            }
        }
        Self::new(material, origin, components, unidentified, ledger, elements)
    }

    /// Convert an existing [`crate::metallurgy::lot::Lot`] into an [`OrganicLot`],
    /// preserving definite chemical records with concrete formulas and keeping
    /// matrices and unresolved components as explicit unidentified remainders.
    pub fn from_metallurgy_lot(
        lot: &crate::metallurgy::lot::Lot,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        lot.validate(elements)
            .map_err(|e| OrganicError::InvalidInput(e.to_string()))?;
        let mut components = Vec::new();
        let mut unidentified = Vec::new();
        for c in &lot.components {
            match c {
                crate::metallurgy::lot::Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => {
                    if *mol == 0.0 {
                        continue;
                    }
                    let parsed_phase = phase
                        .parse::<Phase>()
                        .map_err(|e| OrganicError::InvalidInput(e.to_string()))?;
                    let parsed_formula = Formula::parse(formula, elements)
                        .map_err(|e| OrganicError::InvalidInput(e.to_string()))?;
                    let matched = ledger.get(record).and_then(|rec| {
                        let rec_f = record_formula(rec, elements).ok()?;
                        (rec_f == parsed_formula).then_some(rec)
                    });
                    if let Some(rec) = matched {
                        components.push(OrganicComponent {
                            record: rec.id.clone(),
                            phase: parsed_phase,
                            mol: *mol,
                        });
                    } else {
                        let mut el_mol = BTreeMap::new();
                        for (sym, count) in parsed_formula.composition() {
                            el_mol.insert(sym.clone(), f64::from(*count) * *mol);
                        }
                        let charge_mol = f64::from(parsed_formula.charge_number()) * *mol;
                        unidentified.push(UnidentifiedComposition::from_element_mol(
                            record.clone(),
                            Some(parsed_phase),
                            Some(formula.clone()),
                            el_mol,
                            charge_mol,
                            elements,
                        )?);
                    }
                }
                crate::metallurgy::lot::Component::Phase { species, mol } => {
                    if *mol == 0.0 {
                        continue;
                    }
                    let mut el_mol = BTreeMap::new();
                    for (sym, count) in species.composition() {
                        el_mol.insert((*sym).to_owned(), count * *mol);
                    }
                    unidentified.push(UnidentifiedComposition::from_element_mol(
                        format!("metallurgy_phase:{species:?}"),
                        Some(Phase::Solid),
                        None,
                        el_mol,
                        0.0,
                        elements,
                    )?);
                }
                crate::metallurgy::lot::Component::Matrix {
                    record,
                    mass_kg,
                    mass_fractions,
                } => {
                    if *mass_kg == 0.0 {
                        continue;
                    }
                    let mut el_mol = BTreeMap::new();
                    for (sym, frac) in mass_fractions {
                        let mm = element_molar_mass_kg(sym, elements)?;
                        let m = frac * *mass_kg / mm;
                        if m > 0.0 {
                            el_mol.insert(sym.clone(), m);
                        }
                    }
                    unidentified.push(UnidentifiedComposition::from_element_mol(
                        record.clone(),
                        None,
                        None,
                        el_mol,
                        0.0,
                        elements,
                    )?);
                }
                crate::metallurgy::lot::Component::Unresolved { record, mass_kg } => {
                    if *mass_kg == 0.0 {
                        continue;
                    }
                    unidentified.push(UnidentifiedComposition::from_unresolved_mass(
                        record.clone(),
                        *mass_kg,
                    )?);
                }
            }
        }
        Self::new(
            lot.material.clone(),
            lot.origin.clone(),
            components,
            unidentified,
            ledger,
            elements,
        )
    }

    /// Set of active `(record_id, phase)` pairs present with `mol > 0.0`.
    pub fn active_species(&self) -> BTreeSet<(String, Phase)> {
        self.components
            .iter()
            .filter(|c| c.mol > 0.0)
            .map(|c| (c.record.clone(), c.phase))
            .collect()
    }

    pub fn mol_of(&self, record: &str, phase: Phase) -> f64 {
        self.components
            .iter()
            .filter(|c| c.record == record && c.phase == phase)
            .map(|c| c.mol)
            .sum()
    }

    pub fn element_mol(
        &self,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<BTreeMap<String, f64>, OrganicError> {
        let mut out = BTreeMap::new();
        for c in &self.components {
            let rec = ledger.get(&c.record).ok_or_else(|| {
                OrganicError::InvalidInput(format!("unknown record {}", c.record))
            })?;
            let f = record_formula(rec, elements)?;
            for (sym, count) in f.composition() {
                *out.entry(sym.clone()).or_default() += f64::from(*count) * c.mol;
            }
        }
        for u in &self.unidentified {
            for (sym, mol) in &u.element_mol {
                *out.entry(sym.clone()).or_default() += *mol;
            }
        }
        for p in &self.polymers {
            for (sym, mol) in p.element_mol(ledger)? {
                *out.entry(sym).or_default() += mol;
            }
        }
        Ok(out)
    }

    pub fn charge_mol(
        &self,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<f64, OrganicError> {
        let mut q = 0.0;
        for c in &self.components {
            let rec = ledger.get(&c.record).ok_or_else(|| {
                OrganicError::InvalidInput(format!("unknown record {}", c.record))
            })?;
            let f = record_formula(rec, elements)?;
            q += f64::from(f.charge_number()) * c.mol;
        }
        for u in &self.unidentified {
            q += u.charge_mol;
        }
        Ok(q)
    }

    pub fn unresolved_mass_kg(&self) -> f64 {
        self.unidentified
            .iter()
            .filter(|u| u.element_mol.is_empty())
            .map(|u| u.mass_kg)
            .sum()
    }

    pub fn mass_kg(&self, ledger: &Ledger, elements: &ElementTable) -> Result<f64, OrganicError> {
        let mut kg = 0.0;
        for c in &self.components {
            let rec = ledger.get(&c.record).ok_or_else(|| {
                OrganicError::InvalidInput(format!("unknown record {}", c.record))
            })?;
            let f = record_formula(rec, elements)?;
            let mm = f
                .molar_mass(elements)
                .map_err(|e| OrganicError::InvalidInput(e.to_string()))?
                .0;
            kg += mm * c.mol;
        }
        for u in &self.unidentified {
            kg += u.mass_kg;
        }
        for p in &self.polymers {
            kg += p.mass_kg(ledger, elements)?;
        }
        Ok(kg)
    }

    pub fn split(
        &self,
        fraction: f64,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<(Self, Self), OrganicError> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err(OrganicError::InvalidInput(
                "split fraction must lie in [0, 1]".into(),
            ));
        }
        let mut taken_comps = Vec::with_capacity(self.components.len());
        let mut rest_comps = Vec::with_capacity(self.components.len());
        for c in &self.components {
            let t = c.mol * fraction;
            let r = (c.mol - t).max(0.0);
            if t > 0.0 {
                taken_comps.push(OrganicComponent {
                    record: c.record.clone(),
                    phase: c.phase,
                    mol: t,
                });
            }
            if r > 0.0 {
                rest_comps.push(OrganicComponent {
                    record: c.record.clone(),
                    phase: c.phase,
                    mol: r,
                });
            }
        }
        let mut taken_unid = Vec::with_capacity(self.unidentified.len());
        let mut rest_unid = Vec::with_capacity(self.unidentified.len());
        for u in &self.unidentified {
            let mut t_el = BTreeMap::new();
            let mut r_el = BTreeMap::new();
            for (sym, mol) in &u.element_mol {
                let t = *mol * fraction;
                let r = (*mol - t).max(0.0);
                if t > 0.0 {
                    t_el.insert(sym.clone(), t);
                }
                if r > 0.0 {
                    r_el.insert(sym.clone(), r);
                }
            }
            let t_q = u.charge_mol * fraction;
            let r_q = u.charge_mol - t_q;
            let t_m = u.mass_kg * fraction;
            let r_m = (u.mass_kg - t_m).max(0.0);
            if t_m > 0.0 || !t_el.is_empty() {
                taken_unid.push(UnidentifiedComposition {
                    label: u.label.clone(),
                    phase: u.phase,
                    original_formula: u.original_formula.clone(),
                    element_mol: t_el,
                    charge_mol: t_q,
                    mass_kg: t_m,
                });
            }
            if r_m > 0.0 || !r_el.is_empty() {
                rest_unid.push(UnidentifiedComposition {
                    label: u.label.clone(),
                    phase: u.phase,
                    original_formula: u.original_formula.clone(),
                    element_mol: r_el,
                    charge_mol: r_q,
                    mass_kg: r_m,
                });
            }
        }
        let mut taken_polymers = Vec::with_capacity(self.polymers.len());
        let mut rest_polymers = Vec::with_capacity(self.polymers.len());
        for p in &self.polymers {
            let (t, r) = p.split(fraction)?;
            taken_polymers.push(t);
            rest_polymers.push(r);
        }
        let taken = Self::new(
            self.material.clone(),
            self.origin.clone(),
            taken_comps,
            taken_unid,
            ledger,
            elements,
        )?
        .with_polymers(taken_polymers, ledger, elements)?;
        let rest = Self::new(
            self.material.clone(),
            self.origin.clone(),
            rest_comps,
            rest_unid,
            ledger,
            elements,
        )?
        .with_polymers(rest_polymers, ledger, elements)?;
        Ok((taken, rest))
    }

    pub fn merged(
        &self,
        other: &Self,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        if self.material != other.material {
            return Err(OrganicError::InvalidInput(
                "cannot merge organic lots of different materials".into(),
            ));
        }
        let mut comps = self.components.clone();
        comps.extend(other.components.iter().cloned());
        let mut unid = self.unidentified.clone();
        unid.extend(other.unidentified.iter().cloned());
        let origin = if self.origin == other.origin {
            self.origin.clone()
        } else {
            format!("{}+{}", self.origin, other.origin)
        };
        let mut polymers = self.polymers.clone();
        polymers.extend(other.polymers.iter().cloned());
        Self::new(self.material.clone(), origin, comps, unid, ledger, elements)?
            .with_polymers(polymers, ledger, elements)
    }

    /// Serialize this organic lot to canonical TOML text with the current
    /// [`LedgerStamp`] header.
    pub fn save_toml(&self) -> Result<String, OrganicError> {
        let mut copy = self.clone();
        copy.ledger = Some(LedgerStamp::current());
        copy.normalize()?;
        Ok(copy.encode_toml())
    }

    pub fn load_toml(
        input: &str,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let mut lot: Self =
            toml::from_str(input).map_err(|e| OrganicError::Serialization(e.to_string()))?;
        lot.normalize()?;
        let polymers = std::mem::take(&mut lot.polymers);
        lot.polymers = polymer::combine(polymers, ledger, elements)?;
        lot.validate(ledger, elements)?;
        Ok(lot)
    }

    fn encode_toml(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let _ = writeln!(out, "material = {:?}", self.material);
        let _ = writeln!(out, "origin = {:?}", self.origin);
        if let Some(stamp) = &self.ledger {
            let _ = writeln!(out, "\n[ledger]");
            let _ = writeln!(out, "version = {:?}", stamp.version);
            let _ = writeln!(out, "content_hash = {:?}", stamp.content_hash);
        }
        for c in &self.components {
            let _ = writeln!(out, "\n[[components]]");
            let _ = writeln!(out, "record = {:?}", c.record);
            let _ = writeln!(out, "phase = {:?}", c.phase.to_string());
            let _ = writeln!(out, "mol = {:?}", c.mol);
        }
        for u in &self.unidentified {
            let _ = writeln!(out, "\n[[unidentified]]");
            let _ = writeln!(out, "label = {:?}", u.label);
            if let Some(p) = u.phase {
                let _ = writeln!(out, "phase = {:?}", p.to_string());
            }
            if let Some(f) = &u.original_formula {
                let _ = writeln!(out, "original_formula = {f:?}");
            }
            let _ = writeln!(out, "charge_mol = {:?}", u.charge_mol);
            let _ = writeln!(out, "mass_kg = {:?}", u.mass_kg);
            if !u.element_mol.is_empty() {
                let _ = writeln!(out, "[unidentified.element_mol]");
                for (sym, mol) in &u.element_mol {
                    let _ = writeln!(out, "{sym:?} = {mol:?}");
                }
            }
        }
        for p in &self.polymers {
            p.encode_toml(&mut out);
        }
        out
    }
}

/// Signed stoichiometric term in a reaction pathway: negative for reactants
/// consumed, positive for products formed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedStoichiometryTerm {
    pub record: String,
    pub phase: Phase,
    pub coefficient: i32,
}

/// Optional atom-to-atom mapping between a reactant atom and a product atom
/// in a pathway (ORG1a section 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AtomMapEntry {
    pub reactant_record: String,
    pub reactant_atom: usize,
    pub product_record: String,
    pub product_atom: usize,
}

/// A stoichiometrically balanced pathway (e.g. main branch or ortho/meta/para
/// competing branch) of a [`VerifiedReactionRecord`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionPathway {
    pub id: String,
    pub terms: Vec<SignedStoichiometryTerm>,
    #[serde(default)]
    pub atom_mapping: Vec<AtomMapEntry>,
    /// Standard reaction enthalpy of this pathway per mole of pathway extent [J/mol].
    /// `None` if thermochemistry is not yet cleared/determined; never silently assumed 0.
    #[serde(default)]
    pub standard_enthalpy_j_per_mol: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactionScale {
    Lab,
    Pilot,
    Industrial,
}

/// Distinguishes an unreported value from a reported zero and a reported
/// non-zero measurement with units (ORG1a section 4: "数値の未報告と報告されたゼロを区別する").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportedValue {
    Unreported,
    ReportedZero { unit: String },
    Value { value: f64, unit: String },
}

impl ReportedValue {
    pub fn validate(&self, field: &str) -> Result<(), OrganicError> {
        match self {
            Self::Unreported => Ok(()),
            Self::ReportedZero { unit } => {
                if unit.trim().is_empty() {
                    return Err(OrganicError::InvalidInput(format!(
                        "{field}: reported zero requires a unit"
                    )));
                }
                Ok(())
            }
            Self::Value { value, unit } => {
                if !value.is_finite() || *value < 0.0 || unit.trim().is_empty() {
                    return Err(OrganicError::InvalidInput(format!(
                        "{field}: reported value must be finite, nonnegative, and carry a unit"
                    )));
                }
                Ok(())
            }
        }
    }
}

/// Observation conditions, applicability scope, analytical provenance, and
/// license permission of a [`VerifiedReactionRecord`] (ORG1a section 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionObservationScope {
    pub temperature_k: Range,
    pub pressure_pa: Range,
    #[serde(default)]
    pub residence_time_s: Option<Range>,
    #[serde(default)]
    pub composition_range: Option<Range>,
    #[serde(default)]
    pub composition_unit: Option<String>,
    pub equipment_kind: String,
    pub scale: ReactionScale,
    #[serde(default)]
    pub catalyst_state: Option<String>,
    pub feed_mixing_notes: String,
    #[serde(default)]
    pub measured_lot: Option<String>,
    pub analytical_method: String,
    pub detection_limit: ReportedValue,
    #[serde(default)]
    pub replicates: Option<u32>,
    pub uncertainty: ReportedValue,
    pub source: String,
    pub locator: String,
    pub permission: Permission,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YieldBasis {
    Mole,
    Carbon,
    Mass,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum YieldDenominator {
    /// Denominator for conversion and isolated yield: initial limiting reactant fed.
    LimitingReactantFed { record: String, phase: Phase },
    /// Denominator for pathway selectivity: limiting reactant consumed.
    LimitingReactantConsumed { record: String, phase: Phase },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseModelKind {
    MeasuredNode,
    ValidatedInterpolation,
    IndustrialAggregate,
    RateLaw,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConversionSpec {
    pub fraction: f64,
    pub basis: YieldBasis,
    pub denominator: YieldDenominator,
    pub uncertainty: ReportedValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathwaySelectivity {
    pub pathway_id: String,
    pub fraction: f64,
    pub basis: YieldBasis,
    pub denominator: YieldDenominator,
    pub uncertainty: ReportedValue,
}

/// Isolated yield after separation/workup, relative to theoretical yield from
/// the limiting reactant fed. Never used as a substitute for conversion,
/// selectivity, reaction rate, or equilibrium (ORG1a section 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IsolatedYieldSpec {
    pub product: SpeciesRef,
    pub pathway_id: String,
    pub fraction: f64,
    pub basis: YieldBasis,
    pub denominator: YieldDenominator,
    pub uncertainty: ReportedValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionResponse {
    pub model_kind: ResponseModelKind,
    pub limiting_reactant: SpeciesRef,
    pub conversion: ConversionSpec,
    pub pathway_selectivities: Vec<PathwaySelectivity>,
    #[serde(default)]
    pub isolated_yields: Vec<IsolatedYieldSpec>,
    /// Ledger material record for any unmeasured consumed fraction when
    /// pathway selectivities sum to less than 1.
    #[serde(default)]
    pub unmeasured_retention_record: Option<String>,
}

/// Individual verified reaction record ready for physical evaluation once
/// validated against the [`Ledger`] (ORG1a section 4, ORG1b item 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedReactionRecord {
    pub id: String,
    pub version: u32,
    pub class: ReactionClass,
    pub reactants: Vec<SpeciesRef>,
    #[serde(default)]
    pub catalysts: Vec<SpeciesRef>,
    #[serde(default)]
    pub media: Vec<SpeciesRef>,
    pub pathways: Vec<ReactionPathway>,
    pub scope: ReactionObservationScope,
    pub response: ReactionResponse,
    pub classification: Evidence,
    pub evaluated: bool,
    pub reviewed: bool,
}

/// Unverified reaction hypothesis with rationale, uncertainty, and verifying
/// observations (ORG1a section 4, ORG1b item 4). Distinct type from
/// [`VerifiedReactionRecord`]: never accepted by [`VerifiedReactionRegistry`]
/// for physical execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReactionHypothesis {
    pub id: String,
    pub class: ReactionClass,
    pub proposed_reactants: Vec<SpeciesRef>,
    pub candidate_products: Vec<SpeciesRef>,
    pub rationale: String,
    pub uncertainty_notes: String,
    pub verifying_observations: Vec<String>,
}

impl ReactionHypothesis {
    pub fn validate(&self, ledger: &Ledger) -> Result<(), OrganicError> {
        if self.id.trim().is_empty()
            || self.rationale.trim().is_empty()
            || self.uncertainty_notes.trim().is_empty()
            || self.proposed_reactants.is_empty()
            || self.candidate_products.is_empty()
            || self.verifying_observations.is_empty()
            || self
                .verifying_observations
                .iter()
                .any(|s| s.trim().is_empty())
        {
            return Err(OrganicError::InvalidInput(format!(
                "hypothesis {:?} requires rationale, uncertainty, reactants, products, and verifying observations",
                self.id
            )));
        }
        for sp in self
            .proposed_reactants
            .iter()
            .chain(self.candidate_products.iter())
        {
            if ledger.get(&sp.record).is_none() {
                return Err(OrganicError::InvalidInput(format!(
                    "hypothesis {:?} references unknown ledger record {:?}",
                    self.id, sp.record
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "entry_kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReactionCatalogEntry {
    Verified(Box<VerifiedReactionRecord>),
    Hypothesis(ReactionHypothesis),
}

impl VerifiedReactionRecord {
    pub fn validate(&self, ledger: &Ledger, elements: &ElementTable) -> Result<(), OrganicError> {
        if self.id.trim().is_empty() || self.version == 0 {
            return Err(OrganicError::InvalidInput(
                "reaction record requires a non-empty ID and version >= 1".into(),
            ));
        }
        if !self.reviewed || self.scope.permission != Permission::Cleared {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} cannot be registered for execution unless reviewed=true and permission=cleared",
                self.id
            )));
        }
        if let Some(src) = ledger.sources().find(|s| s.id == self.scope.source)
            && src.permission != Permission::Cleared
        {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} source {:?} is not cleared in ledger",
                self.id, self.scope.source
            )));
        }
        validate_positive_range(self.scope.temperature_k, "temperature_k")?;
        validate_positive_range(self.scope.pressure_pa, "pressure_pa")?;
        if let Some(rt) = self.scope.residence_time_s {
            validate_nonnegative_range(rt, "residence_time_s")?;
        }
        if let Some(cr) = self.scope.composition_range {
            validate_nonnegative_range(cr, "composition_range")?;
            if self
                .scope
                .composition_unit
                .as_ref()
                .is_none_or(|u| u.trim().is_empty())
            {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} composition_range requires composition_unit",
                    self.id
                )));
            }
        }
        for (label, text) in [
            ("equipment_kind", &self.scope.equipment_kind),
            ("feed_mixing_notes", &self.scope.feed_mixing_notes),
            ("analytical_method", &self.scope.analytical_method),
            ("source", &self.scope.source),
            ("locator", &self.scope.locator),
        ] {
            if text.trim().is_empty() {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} requires non-empty {label}",
                    self.id
                )));
            }
        }
        if self.scope.replicates == Some(0) {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} replicates cannot be 0",
                self.id
            )));
        }
        self.scope.detection_limit.validate("detection_limit")?;
        self.scope.uncertainty.validate("uncertainty")?;

        if self.reactants.is_empty() || self.pathways.is_empty() {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} requires at least one reactant and one pathway",
                self.id
            )));
        }
        for sp in self
            .reactants
            .iter()
            .chain(self.catalysts.iter())
            .chain(self.media.iter())
        {
            let rec = ledger.get(&sp.record).ok_or_else(|| {
                OrganicError::InvalidInput(format!(
                    "reaction {} references unknown record {}",
                    self.id, sp.record
                ))
            })?;
            let _ = record_formula(rec, elements)?;
        }
        if !self.reactants.contains(&self.response.limiting_reactant) {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} limiting reactant {:?} must be listed in reactants",
                self.id, self.response.limiting_reactant
            )));
        }

        let mut pathway_ids = BTreeSet::new();
        for pathway in &self.pathways {
            if pathway.id.trim().is_empty() || !pathway_ids.insert(pathway.id.clone()) {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} has empty or duplicate pathway ID {:?}",
                    self.id, pathway.id
                )));
            }
            if let Some(dh) = pathway.standard_enthalpy_j_per_mol
                && !dh.is_finite()
            {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} pathway {} has non-finite enthalpy",
                    self.id, pathway.id
                )));
            }
            let mut has_reactant = false;
            let mut has_product = false;
            let mut has_limiting = false;
            let mut el_delta: BTreeMap<String, i128> = BTreeMap::new();
            let mut charge_delta = 0_i128;
            for term in &pathway.terms {
                if term.coefficient == 0 {
                    return Err(OrganicError::InvalidInput(format!(
                        "reaction {} pathway {} has zero stoichiometric coefficient",
                        self.id, pathway.id
                    )));
                }
                if term.coefficient < 0 {
                    has_reactant = true;
                    let sp = SpeciesRef::new(term.record.clone(), term.phase);
                    if !self.reactants.contains(&sp) {
                        return Err(OrganicError::InvalidInput(format!(
                            "reaction {} pathway {} consumes undeclared reactant {}({})",
                            self.id, pathway.id, term.record, term.phase
                        )));
                    }
                    if sp == self.response.limiting_reactant {
                        has_limiting = true;
                    }
                } else {
                    has_product = true;
                }
                let rec = ledger.get(&term.record).ok_or_else(|| {
                    OrganicError::InvalidInput(format!(
                        "reaction {} pathway {} references unknown record {}",
                        self.id, pathway.id, term.record
                    ))
                })?;
                let f = record_formula(rec, elements)?;
                let coeff = i128::from(term.coefficient);
                for (sym, count) in f.composition() {
                    let entry = el_delta.entry(sym.clone()).or_default();
                    *entry = entry
                        .checked_add(coeff * i128::from(*count))
                        .ok_or_else(|| {
                            OrganicError::InvalidInput("stoichiometry overflow".into())
                        })?;
                }
                charge_delta = charge_delta
                    .checked_add(coeff * i128::from(f.charge_number()))
                    .ok_or_else(|| OrganicError::InvalidInput("charge overflow".into()))?;
            }
            if !has_reactant || !has_product || !has_limiting {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} pathway {} must consume the limiting reactant and produce at least one product",
                    self.id, pathway.id
                )));
            }
            el_delta.retain(|_, v| *v != 0);
            if !el_delta.is_empty() || charge_delta != 0 {
                return Err(OrganicError::Conservation(format!(
                    "reaction {} pathway {} is unbalanced: element deltas {el_delta:?}, charge delta {charge_delta}",
                    self.id, pathway.id
                )));
            }
            for am in &pathway.atom_mapping {
                let r_rec = ledger.get(&am.reactant_record).ok_or_else(|| {
                    OrganicError::InvalidInput(format!(
                        "unknown atom_mapping reactant record {}",
                        am.reactant_record
                    ))
                })?;
                let p_rec = ledger.get(&am.product_record).ok_or_else(|| {
                    OrganicError::InvalidInput(format!(
                        "unknown atom_mapping product record {}",
                        am.product_record
                    ))
                })?;
                let r_graph = r_rec
                    .structure
                    .as_ref()
                    .and_then(|s| s.graph.as_ref())
                    .ok_or_else(|| {
                        OrganicError::InvalidInput(format!(
                            "atom_mapping requires molecular graph on {}",
                            am.reactant_record
                        ))
                    })?;
                let p_graph = p_rec
                    .structure
                    .as_ref()
                    .and_then(|s| s.graph.as_ref())
                    .ok_or_else(|| {
                        OrganicError::InvalidInput(format!(
                            "atom_mapping requires molecular graph on {}",
                            am.product_record
                        ))
                    })?;
                let r_atom = r_graph.atoms.get(am.reactant_atom).ok_or_else(|| {
                    OrganicError::InvalidInput(format!(
                        "reactant atom index {} out of bounds on {}",
                        am.reactant_atom, am.reactant_record
                    ))
                })?;
                let p_atom = p_graph.atoms.get(am.product_atom).ok_or_else(|| {
                    OrganicError::InvalidInput(format!(
                        "product atom index {} out of bounds on {}",
                        am.product_atom, am.product_record
                    ))
                })?;
                if r_atom.element != p_atom.element || r_atom.isotope != p_atom.isotope {
                    return Err(OrganicError::Conservation(format!(
                        "atom_mapping element/isotope mismatch: {}:{} ({:?}) -> {}:{} ({:?})",
                        am.reactant_record,
                        am.reactant_atom,
                        r_atom.element,
                        am.product_record,
                        am.product_atom,
                        p_atom.element
                    )));
                }
            }
        }

        // Validate conversion and selectivity definitions and denominators.
        let conv = &self.response.conversion;
        if !conv.fraction.is_finite() || !(0.0..=1.0).contains(&conv.fraction) {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} conversion fraction must lie in [0, 1]",
                self.id
            )));
        }
        conv.uncertainty.validate("conversion.uncertainty")?;
        let expected_fed = YieldDenominator::LimitingReactantFed {
            record: self.response.limiting_reactant.record.clone(),
            phase: self.response.limiting_reactant.phase,
        };
        if conv.denominator != expected_fed {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} conversion denominator must be limiting_reactant_fed ({:?})",
                self.id, expected_fed
            )));
        }
        if conv.basis == YieldBasis::Carbon {
            let lim_rec = ledger.get(&self.response.limiting_reactant.record).unwrap();
            let lim_f = record_formula(lim_rec, elements)?;
            if !lim_f.composition().contains_key("C") {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} uses carbon basis but limiting reactant {} has no carbon",
                    self.id, self.response.limiting_reactant.record
                )));
            }
        }

        let expected_consumed = YieldDenominator::LimitingReactantConsumed {
            record: self.response.limiting_reactant.record.clone(),
            phase: self.response.limiting_reactant.phase,
        };
        if self.response.pathway_selectivities.len() != self.pathways.len() {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} must specify selectivity for every pathway",
                self.id
            )));
        }
        let mut sel_sum = 0.0;
        let mut seen_sel_pathways = BTreeSet::new();
        for sel in &self.response.pathway_selectivities {
            if !pathway_ids.contains(&sel.pathway_id)
                || !seen_sel_pathways.insert(sel.pathway_id.clone())
            {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} has invalid or duplicate selectivity pathway_id {:?}",
                    self.id, sel.pathway_id
                )));
            }
            if !sel.fraction.is_finite() || !(0.0..=1.0).contains(&sel.fraction) {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} pathway {} selectivity must lie in [0, 1]",
                    self.id, sel.pathway_id
                )));
            }
            if sel.denominator != expected_consumed {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} pathway {} selectivity denominator must be limiting_reactant_consumed",
                    self.id, sel.pathway_id
                )));
            }
            sel.uncertainty.validate("selectivity.uncertainty")?;
            sel_sum += sel.fraction;
        }
        if sel_sum > 1.0 + 1e-9 {
            return Err(OrganicError::InvalidInput(format!(
                "reaction {} pathway selectivities sum to {sel_sum} (> 1.0)",
                self.id
            )));
        }
        if sel_sum < 1.0 - 1e-9 {
            let ret = self
                .response
                .unmeasured_retention_record
                .as_deref()
                .ok_or_else(|| {
                    OrganicError::InvalidInput(format!(
                        "reaction {} selectivity sum {sel_sum} < 1.0 requires unmeasured_retention_record",
                        self.id
                    ))
                })?;
            if ledger.get(ret).is_none() {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} unmeasured_retention_record {ret:?} not found in ledger",
                    self.id
                )));
            }
        }

        // Validate isolated yield records and check they do not exceed theoretical pathway yield.
        for iso in &self.response.isolated_yields {
            if !iso.fraction.is_finite() || !(0.0..=1.0).contains(&iso.fraction) {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} isolated yield fraction must lie in [0, 1]",
                    self.id
                )));
            }
            if iso.denominator != expected_fed {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} isolated yield denominator must be limiting_reactant_fed",
                    self.id
                )));
            }
            iso.uncertainty.validate("isolated_yield.uncertainty")?;
            let sel = self
                .response
                .pathway_selectivities
                .iter()
                .find(|s| s.pathway_id == iso.pathway_id)
                .ok_or_else(|| {
                    OrganicError::InvalidInput(format!(
                        "reaction {} isolated yield references unknown pathway {:?}",
                        self.id, iso.pathway_id
                    ))
                })?;
            let pathway = self
                .pathways
                .iter()
                .find(|p| p.id == iso.pathway_id)
                .unwrap();
            let gives_product = pathway.terms.iter().any(|t| {
                t.coefficient > 0 && t.record == iso.product.record && t.phase == iso.product.phase
            });
            if !gives_product {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} isolated yield product {:?} is not produced by pathway {}",
                    self.id, iso.product, iso.pathway_id
                )));
            }
            let theoretical_in_reactor = conv.fraction * sel.fraction;
            if iso.fraction > theoretical_in_reactor + 1e-9 {
                return Err(OrganicError::InvalidInput(format!(
                    "reaction {} isolated yield {} exceeds in-reactor formation {} (conversion * selectivity)",
                    self.id, iso.fraction, theoretical_in_reactor
                )));
            }
        }
        Ok(())
    }
}

/// Conditions for evaluating a [`VerifiedReactionRecord`] on an [`OrganicLot`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReactionRunConditions {
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub residence_time_s: Option<f64>,
    pub composition_value: Option<f64>,
    pub equipment_kind: String,
    pub scale: ReactionScale,
    pub catalyst_state: Option<String>,
    /// Optional cap on limiting reactant moles processed (e.g. equipment or heat-removal capacity).
    pub max_limiting_reactant_mol: Option<f64>,
    /// Whether to partition isolated products from mother liquor / unisolated residue
    /// using the record's `isolated_yields`.
    pub apply_isolation: bool,
    /// When true, refuses execution if any active pathway lacks `standard_enthalpy_j_per_mol`.
    pub require_thermochemistry: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EnergyAudit {
    /// Reaction enthalpy and required external heat exchange balanced:
    /// `reaction_enthalpy_j - external_heat_input_j == 0` within tolerance.
    Balanced {
        reaction_enthalpy_j: f64,
        external_heat_input_j: f64,
        residual_j: f64,
    },
    /// One or more pathways have no evaluated formation/reaction enthalpy yet;
    /// energy is explicitly marked pending rather than silently set to 0 J.
    PendingThermochemistry,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConservationAudit {
    pub max_element_residual_mol: f64,
    pub mass_residual_kg: f64,
    pub charge_residual_mol: f64,
    pub unresolved_mass_residual_kg: f64,
    pub energy: EnergyAudit,
}

impl ConservationAudit {
    pub fn verify(
        input: &OrganicLot,
        outputs: &[&OrganicLot],
        energy: EnergyAudit,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let in_el = input.element_mol(ledger, elements)?;
        let in_mass = input.mass_kg(ledger, elements)?;
        let in_charge = input.charge_mol(ledger, elements)?;
        let in_unres = input.unresolved_mass_kg();

        let mut out_el: BTreeMap<String, f64> = BTreeMap::new();
        let mut out_mass = 0.0;
        let mut out_charge = 0.0;
        let mut out_unres = 0.0;
        for lot in outputs {
            for (sym, mol) in lot.element_mol(ledger, elements)? {
                *out_el.entry(sym).or_default() += mol;
            }
            out_mass += lot.mass_kg(ledger, elements)?;
            out_charge += lot.charge_mol(ledger, elements)?;
            out_unres += lot.unresolved_mass_kg();
        }

        let all_syms: BTreeSet<String> = in_el.keys().chain(out_el.keys()).cloned().collect();
        let mut max_el_res = 0.0_f64;
        for sym in all_syms {
            let a = in_el.get(&sym).copied().unwrap_or(0.0);
            let b = out_el.get(&sym).copied().unwrap_or(0.0);
            let diff = (b - a).abs();
            max_el_res = max_el_res.max(diff);
            if diff > 1e-11 * a.max(1.0) {
                return Err(OrganicError::Conservation(format!(
                    "element {sym} not conserved: in={a} mol, out={b} mol (diff={diff})"
                )));
            }
        }
        let mass_res = (out_mass - in_mass).abs();
        if mass_res > 1e-11 * in_mass.max(1.0) {
            return Err(OrganicError::Conservation(format!(
                "mass not conserved: in={in_mass} kg, out={out_mass} kg (diff={mass_res})"
            )));
        }
        let charge_res = (out_charge - in_charge).abs();
        if charge_res > 1e-11 {
            return Err(OrganicError::Conservation(format!(
                "charge not conserved: in={in_charge} mol, out={out_charge} mol (diff={charge_res})"
            )));
        }
        let unres_res = (out_unres - in_unres).abs();
        if unres_res > 1e-12 * in_unres.max(1.0) {
            return Err(OrganicError::Conservation(format!(
                "unresolved mass not conserved: in={in_unres} kg, out={out_unres} kg"
            )));
        }
        if let EnergyAudit::Balanced { residual_j, .. } = &energy
            && residual_j.abs() > 1e-9
        {
            return Err(OrganicError::Conservation(format!(
                "thermal energy not conserved: residual {residual_j} J"
            )));
        }
        Ok(Self {
            max_element_residual_mol: max_el_res,
            mass_residual_kg: mass_res,
            charge_residual_mol: charge_res,
            unresolved_mass_residual_kg: unres_res,
            energy,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReactionExecutionResult {
    pub reaction_id: String,
    pub reaction_version: u32,
    pub limiting_reactant_fed_mol: f64,
    pub limiting_reactant_consumed_mol: f64,
    /// Pathway ID -> pathway extent in mol.
    pub pathway_extents_mol: BTreeMap<String, f64>,
    /// Unmeasured consumed limiting reactant mol routed to the retention stream.
    pub unmeasured_limiting_reactant_mol: f64,
    /// Resulting reactor lot (or isolated product lot when `apply_isolation = true`).
    pub product_lot: OrganicLot,
    /// Separated mother liquor / unisolated retention stream when `apply_isolation = true`.
    pub mother_liquor_lot: Option<OrganicLot>,
    pub audit: ConservationAudit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchEvaluationResult {
    pub candidate_ids: Vec<String>,
    pub executed: Vec<ReactionExecutionResult>,
    pub final_lot: OrganicLot,
}

/// Reverse-indexed container of verified organic reaction records (ORG1b item 4,
/// ORG1 decision 7). Indexes reactions by required reactant `(record_id, phase)`
/// and evaluates matching candidates in fixed deterministic ID order.
#[derive(Debug, Clone)]
pub struct VerifiedReactionRegistry {
    records: Vec<VerifiedReactionRecord>,
    by_id: BTreeMap<String, usize>,
    by_reactant: BTreeMap<(String, Phase), Vec<usize>>,
}

impl VerifiedReactionRegistry {
    pub fn from_records(
        records: impl IntoIterator<Item = VerifiedReactionRecord>,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let mut sorted: Vec<VerifiedReactionRecord> = records.into_iter().collect();
        sorted.sort_by(|a, b| a.id.cmp(&b.id));
        let mut by_id = BTreeMap::new();
        let mut by_reactant: BTreeMap<(String, Phase), Vec<usize>> = BTreeMap::new();
        for (idx, rec) in sorted.iter().enumerate() {
            rec.validate(ledger, elements)?;
            if by_id.insert(rec.id.clone(), idx).is_some() {
                return Err(OrganicError::InvalidInput(format!(
                    "duplicate verified reaction ID {:?}",
                    rec.id
                )));
            }
            for reactant in &rec.reactants {
                let list = by_reactant
                    .entry((reactant.record.clone(), reactant.phase))
                    .or_default();
                if !list.contains(&idx) {
                    list.push(idx);
                }
            }
        }
        Ok(Self {
            records: sorted,
            by_id,
            by_reactant,
        })
    }

    /// Separate a mixed catalog of verified records and hypotheses: only
    /// [`VerifiedReactionRecord`] entries enter the executable registry, while
    /// [`ReactionHypothesis`] entries are validated and returned separately.
    pub fn from_catalog(
        entries: impl IntoIterator<Item = ReactionCatalogEntry>,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<(Self, Vec<ReactionHypothesis>), OrganicError> {
        let mut verified = Vec::new();
        let mut hypotheses = Vec::new();
        for entry in entries {
            match entry {
                ReactionCatalogEntry::Verified(r) => verified.push(*r),
                ReactionCatalogEntry::Hypothesis(h) => {
                    h.validate(ledger)?;
                    hypotheses.push(h);
                }
            }
        }
        hypotheses.sort_by(|a, b| a.id.cmp(&b.id));
        let registry = Self::from_records(verified, ledger, elements)?;
        Ok((registry, hypotheses))
    }

    pub fn records(&self) -> &[VerifiedReactionRecord] {
        &self.records
    }

    pub fn get(&self, id: &str) -> Option<&VerifiedReactionRecord> {
        self.by_id.get(id).map(|&idx| &self.records[idx])
    }

    /// Reverse-lookup candidate reactions from the active species present in `lot`.
    /// Never scans the [`Ledger`]; visits only reaction indices linked to `lot`'s
    /// active species and returns candidates whose required reactants, catalysts,
    /// and media are all present in `lot`, in fixed deterministic order.
    pub fn candidate_reactions(&self, lot: &OrganicLot) -> Vec<&VerifiedReactionRecord> {
        let active = lot.active_species();
        let mut candidate_indices = BTreeSet::new();
        for sp in &active {
            if let Some(indices) = self.by_reactant.get(sp) {
                for &idx in indices {
                    candidate_indices.insert(idx);
                }
            }
        }
        candidate_indices
            .into_iter()
            .filter_map(|idx| {
                let rec = &self.records[idx];
                let ready = rec
                    .reactants
                    .iter()
                    .chain(rec.catalysts.iter())
                    .chain(rec.media.iter())
                    .all(|req| active.contains(&(req.record.clone(), req.phase)));
                ready.then_some(rec)
            })
            .collect()
    }

    pub fn execute_reaction(
        &self,
        reaction_id: &str,
        lot: &OrganicLot,
        conditions: &ReactionRunConditions,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<ReactionExecutionResult, OrganicError> {
        lot.validate(ledger, elements)?;
        let rec = self.get(reaction_id).ok_or_else(|| {
            OrganicError::InvalidInput(format!("unknown verified reaction ID {reaction_id:?}"))
        })?;
        self.execute_record(rec, lot, conditions, ledger, elements)
    }

    pub fn evaluate_candidates_in_order(
        &self,
        lot: &OrganicLot,
        conditions: &ReactionRunConditions,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<BatchEvaluationResult, OrganicError> {
        lot.validate(ledger, elements)?;
        let candidates = self.candidate_reactions(lot);
        let candidate_ids: Vec<String> = candidates.iter().map(|r| r.id.clone()).collect();
        let mut current = lot.clone();
        let mut executed = Vec::new();
        for rec in candidates {
            let still_present = rec
                .reactants
                .iter()
                .chain(rec.catalysts.iter())
                .chain(rec.media.iter())
                .all(|req| current.mol_of(&req.record, req.phase) > 0.0);
            if !still_present {
                continue;
            }
            let res = self.execute_record(rec, &current, conditions, ledger, elements)?;
            current = if let Some(ml) = &res.mother_liquor_lot {
                res.product_lot.merged(ml, ledger, elements)?
            } else {
                res.product_lot.clone()
            };
            executed.push(res);
        }
        Ok(BatchEvaluationResult {
            candidate_ids,
            executed,
            final_lot: current,
        })
    }

    fn execute_record(
        &self,
        rec: &VerifiedReactionRecord,
        lot: &OrganicLot,
        conditions: &ReactionRunConditions,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<ReactionExecutionResult, OrganicError> {
        // POLY1a: what a polymer does in these conditions is not recorded.
        if !lot.polymers.is_empty() {
            return Err(OrganicError::Refused {
                id: rec.id.clone(),
                reason: RefusalReason::PolymerInFeed,
                detail: "the feed holds polymer components".to_owned(),
            });
        }
        // 1. Check physical applicability scope and equipment/catalyst/medium requirements.
        if !rec.scope.temperature_k.contains(conditions.temperature_k) {
            return Err(OrganicError::Refused {
                id: rec.id.clone(),
                reason: RefusalReason::OutsideTemperatureScope,
                detail: format!(
                    "temperature {} K outside [{}, {}] K",
                    conditions.temperature_k,
                    rec.scope.temperature_k.min,
                    rec.scope.temperature_k.max
                ),
            });
        }
        if !rec.scope.pressure_pa.contains(conditions.pressure_pa) {
            return Err(OrganicError::Refused {
                id: rec.id.clone(),
                reason: RefusalReason::OutsidePressureScope,
                detail: format!(
                    "pressure {} Pa outside [{}, {}] Pa",
                    conditions.pressure_pa, rec.scope.pressure_pa.min, rec.scope.pressure_pa.max
                ),
            });
        }
        if let Some(rt_range) = rec.scope.residence_time_s {
            let Some(rt) = conditions.residence_time_s else {
                return Err(OrganicError::Refused {
                    id: rec.id.clone(),
                    reason: RefusalReason::OutsideResidenceTimeScope,
                    detail: "residence_time_s required by reaction scope".into(),
                });
            };
            if !rt_range.contains(rt) {
                return Err(OrganicError::Refused {
                    id: rec.id.clone(),
                    reason: RefusalReason::OutsideResidenceTimeScope,
                    detail: format!(
                        "residence time {rt} s outside [{}, {}] s",
                        rt_range.min, rt_range.max
                    ),
                });
            }
        }
        if let Some(comp_range) = rec.scope.composition_range {
            let Some(cv) = conditions.composition_value else {
                return Err(OrganicError::Refused {
                    id: rec.id.clone(),
                    reason: RefusalReason::OutsideCompositionScope,
                    detail: "composition_value required by reaction scope".into(),
                });
            };
            if !comp_range.contains(cv) {
                return Err(OrganicError::Refused {
                    id: rec.id.clone(),
                    reason: RefusalReason::OutsideCompositionScope,
                    detail: format!(
                        "composition {cv} outside [{}, {}]",
                        comp_range.min, comp_range.max
                    ),
                });
            }
        }
        if conditions.equipment_kind != rec.scope.equipment_kind {
            return Err(OrganicError::Refused {
                id: rec.id.clone(),
                reason: RefusalReason::EquipmentMismatch,
                detail: format!(
                    "equipment {:?} does not match required {:?}",
                    conditions.equipment_kind, rec.scope.equipment_kind
                ),
            });
        }
        if conditions.scale != rec.scope.scale {
            return Err(OrganicError::Refused {
                id: rec.id.clone(),
                reason: RefusalReason::ScaleMismatch,
                detail: format!(
                    "scale {:?} does not match required {:?}",
                    conditions.scale, rec.scope.scale
                ),
            });
        }
        if let Some(req_cat_state) = &rec.scope.catalyst_state
            && conditions.catalyst_state.as_ref() != Some(req_cat_state)
        {
            return Err(OrganicError::Refused {
                id: rec.id.clone(),
                reason: RefusalReason::CatalystStateMismatch,
                detail: format!(
                    "catalyst state {:?} does not match required {:?}",
                    conditions.catalyst_state, req_cat_state
                ),
            });
        }
        for r in &rec.reactants {
            if lot.mol_of(&r.record, r.phase) <= 0.0 {
                return Err(OrganicError::Refused {
                    id: rec.id.clone(),
                    reason: RefusalReason::MissingReactant,
                    detail: format!("missing reactant {}({})", r.record, r.phase),
                });
            }
        }
        for cat in &rec.catalysts {
            if lot.mol_of(&cat.record, cat.phase) <= 0.0 {
                return Err(OrganicError::Refused {
                    id: rec.id.clone(),
                    reason: RefusalReason::MissingCatalyst,
                    detail: format!("missing catalyst {}({})", cat.record, cat.phase),
                });
            }
        }
        for med in &rec.media {
            if lot.mol_of(&med.record, med.phase) <= 0.0 {
                return Err(OrganicError::Refused {
                    id: rec.id.clone(),
                    reason: RefusalReason::MissingMedium,
                    detail: format!("missing medium {}({})", med.record, med.phase),
                });
            }
        }
        let all_enthalpies_known = rec
            .pathways
            .iter()
            .all(|p| p.standard_enthalpy_j_per_mol.is_some());
        if conditions.require_thermochemistry && !all_enthalpies_known {
            return Err(OrganicError::Refused {
                id: rec.id.clone(),
                reason: RefusalReason::PendingThermochemistry,
                detail: "one or more pathways lack cleared standard_enthalpy_j_per_mol".into(),
            });
        }

        // 2. Compute limiting reactant conversion and pathway extents, capped by
        // available co-reactants and optional equipment capacity.
        let lim = &rec.response.limiting_reactant;
        let lim_available = lot.mol_of(&lim.record, lim.phase);
        let lim_fed = match conditions.max_limiting_reactant_mol {
            Some(cap) => {
                if !cap.is_finite() || cap <= 0.0 {
                    return Err(OrganicError::InvalidInput(
                        "max_limiting_reactant_mol must be positive and finite".into(),
                    ));
                }
                lim_available.min(cap)
            }
            None => lim_available,
        };
        let desired_lim_consumed = lim_fed * rec.response.conversion.fraction;

        // Per unit of limiting reactant consumed, how much of each reactant is
        // consumed across defined pathways + unmeasured retention stream?
        let mut sel_map: BTreeMap<&str, f64> = BTreeMap::new();
        let mut sel_sum = 0.0;
        for s in &rec.response.pathway_selectivities {
            sel_map.insert(s.pathway_id.as_str(), s.fraction);
            sel_sum += s.fraction;
        }
        let unmeasured_sel = (1.0 - sel_sum).max(0.0);

        let mut net_consumption_per_lim: BTreeMap<(String, Phase), f64> = BTreeMap::new();
        if unmeasured_sel > 0.0 {
            *net_consumption_per_lim
                .entry((lim.record.clone(), lim.phase))
                .or_default() += unmeasured_sel;
        }
        let mut pathway_extent_per_lim: BTreeMap<String, f64> = BTreeMap::new();
        for pathway in &rec.pathways {
            let sel = sel_map.get(pathway.id.as_str()).copied().unwrap_or(0.0);
            let lim_coeff = pathway
                .terms
                .iter()
                .find(|t| t.record == lim.record && t.phase == lim.phase && t.coefficient < 0)
                .map(|t| f64::from(-t.coefficient))
                .unwrap();
            let extent_per_lim = sel / lim_coeff;
            pathway_extent_per_lim.insert(pathway.id.clone(), extent_per_lim);
            for term in &pathway.terms {
                if term.coefficient < 0 {
                    *net_consumption_per_lim
                        .entry((term.record.clone(), term.phase))
                        .or_default() += f64::from(-term.coefficient) * extent_per_lim;
                }
            }
        }

        let mut scale_factor = 1.0_f64;
        if desired_lim_consumed > 0.0 {
            for ((r_id, r_phase), per_lim) in &net_consumption_per_lim {
                let needed = desired_lim_consumed * *per_lim;
                let avail = lot.mol_of(r_id, *r_phase);
                if needed > avail && needed > 0.0 {
                    scale_factor = scale_factor.min(avail / needed);
                }
            }
        }
        let actual_lim_consumed = desired_lim_consumed * scale_factor;

        // 3. Apply pathway stoichiometry to component map.
        let mut comp_map: BTreeMap<(String, Phase), f64> = BTreeMap::new();
        for c in &lot.components {
            *comp_map.entry((c.record.clone(), c.phase)).or_default() += c.mol;
        }
        let mut pathway_extents_mol = BTreeMap::new();
        let mut total_enthalpy_j = 0.0;
        for pathway in &rec.pathways {
            let extent = actual_lim_consumed
                * pathway_extent_per_lim
                    .get(&pathway.id)
                    .copied()
                    .unwrap_or(0.0);
            pathway_extents_mol.insert(pathway.id.clone(), extent);
            if let Some(dh) = pathway.standard_enthalpy_j_per_mol {
                total_enthalpy_j += extent * dh;
            }
            for term in &pathway.terms {
                let entry = comp_map
                    .entry((term.record.clone(), term.phase))
                    .or_default();
                *entry += f64::from(term.coefficient) * extent;
                if *entry < 0.0 && entry.abs() <= 1e-14 {
                    *entry = 0.0;
                }
            }
        }

        // 4. Route any unmeasured consumed limiting reactant to the elemental
        // retention stream so elements, charge, and mass close identically.
        let unmeasured_lim_mol = actual_lim_consumed * unmeasured_sel;
        let mut unid = lot.unidentified.clone();
        if unmeasured_lim_mol > 0.0 {
            let lim_entry = comp_map.entry((lim.record.clone(), lim.phase)).or_default();
            *lim_entry = (*lim_entry - unmeasured_lim_mol).max(0.0);
            let lim_rec = ledger.get(&lim.record).unwrap();
            let lim_f = record_formula(lim_rec, elements)?;
            let mut el_mol = BTreeMap::new();
            for (sym, count) in lim_f.composition() {
                el_mol.insert(sym.clone(), f64::from(*count) * unmeasured_lim_mol);
            }
            let q_mol = f64::from(lim_f.charge_number()) * unmeasured_lim_mol;
            let ret_label = rec
                .response
                .unmeasured_retention_record
                .clone()
                .unwrap_or_else(|| UNIDENTIFIED_ORGANIC_RESIDUE_RECORD.to_owned());
            unid.push(UnidentifiedComposition::from_element_mol(
                ret_label,
                Some(lim.phase),
                None,
                el_mol,
                q_mol,
                elements,
            )?);
        }

        let reactor_components: Vec<OrganicComponent> = comp_map
            .iter()
            .filter_map(|((record, phase), &mol)| {
                (mol > 0.0).then_some(OrganicComponent {
                    record: record.clone(),
                    phase: *phase,
                    mol,
                })
            })
            .collect();

        // 5. Optional isolation / workup partition between isolated product lot
        // and mother liquor / retention lot.
        let (product_lot, mother_liquor_lot) = if conditions.apply_isolation
            && !rec.response.isolated_yields.is_empty()
        {
            let mut isolated_comps = Vec::new();
            let mut ml_map = comp_map;
            for iso in &rec.response.isolated_yields {
                let pathway = rec
                    .pathways
                    .iter()
                    .find(|p| p.id == iso.pathway_id)
                    .unwrap();
                let lim_coeff = pathway
                    .terms
                    .iter()
                    .find(|t| t.record == lim.record && t.phase == lim.phase && t.coefficient < 0)
                    .map(|t| f64::from(-t.coefficient))
                    .unwrap();
                let prod_coeff = pathway
                    .terms
                    .iter()
                    .find(|t| {
                        t.record == iso.product.record
                            && t.phase == iso.product.phase
                            && t.coefficient > 0
                    })
                    .map(|t| f64::from(t.coefficient))
                    .unwrap();
                let theoretical_prod_mol = lim_fed * scale_factor * (prod_coeff / lim_coeff);
                let target_isolated = theoretical_prod_mol * iso.fraction;
                let key = (iso.product.record.clone(), iso.product.phase);
                let avail = ml_map.get(&key).copied().unwrap_or(0.0);
                let taken = target_isolated.min(avail);
                if taken > 0.0 {
                    if let Some(rem) = ml_map.get_mut(&key) {
                        *rem = (*rem - taken).max(0.0);
                    }
                    isolated_comps.push(OrganicComponent {
                        record: iso.product.record.clone(),
                        phase: iso.product.phase,
                        mol: taken,
                    });
                }
            }
            let ml_comps: Vec<OrganicComponent> = ml_map
                .into_iter()
                .filter_map(|((record, phase), mol)| {
                    (mol > 0.0).then_some(OrganicComponent { record, phase, mol })
                })
                .collect();
            let prod = OrganicLot::new(
                lot.material.clone(),
                format!("{}:isolated:{}", lot.origin, rec.id),
                isolated_comps,
                Vec::new(),
                ledger,
                elements,
            )?;
            let ml = OrganicLot::new(
                UNIDENTIFIED_ORGANIC_RESIDUE_RECORD,
                format!("{}:mother_liquor:{}", lot.origin, rec.id),
                ml_comps,
                unid,
                ledger,
                elements,
            )?;
            (prod, Some(ml))
        } else {
            let prod = OrganicLot::new(
                lot.material.clone(),
                lot.origin.clone(),
                reactor_components,
                unid,
                ledger,
                elements,
            )?;
            (prod, None)
        };

        let energy_audit = if all_enthalpies_known {
            let external_heat_input_j = total_enthalpy_j;
            EnergyAudit::Balanced {
                reaction_enthalpy_j: total_enthalpy_j,
                external_heat_input_j,
                residual_j: total_enthalpy_j - external_heat_input_j,
            }
        } else {
            EnergyAudit::PendingThermochemistry
        };

        let audit = match &mother_liquor_lot {
            Some(ml) => {
                ConservationAudit::verify(lot, &[&product_lot, ml], energy_audit, ledger, elements)?
            }
            None => {
                ConservationAudit::verify(lot, &[&product_lot], energy_audit, ledger, elements)?
            }
        };

        Ok(ReactionExecutionResult {
            reaction_id: rec.id.clone(),
            reaction_version: rec.version,
            limiting_reactant_fed_mol: lim_fed * scale_factor,
            limiting_reactant_consumed_mol: actual_lim_consumed,
            pathway_extents_mol,
            unmeasured_limiting_reactant_mol: unmeasured_lim_mol,
            product_lot,
            mother_liquor_lot,
            audit,
        })
    }
}

fn record_formula(rec: &Record, elements: &ElementTable) -> Result<Formula, OrganicError> {
    if !matches!(
        rec.kind,
        Kind::Molecule | Kind::Ion | Kind::Crystal | Kind::Element | Kind::Amorphous
    ) {
        return Err(OrganicError::InvalidInput(format!(
            "record {} has kind {:?}, not a definite chemical species",
            rec.id, rec.kind
        )));
    }
    let s = rec.structure.as_ref().ok_or_else(|| {
        OrganicError::InvalidInput(format!("record {} has no structure block", rec.id))
    })?;
    let f = s.formula.as_ref().ok_or_else(|| {
        OrganicError::InvalidInput(format!("record {} has no molecular formula", rec.id))
    })?;
    Formula::parse(f, elements).map_err(|e| OrganicError::InvalidInput(e.to_string()))
}

pub(crate) fn element_molar_mass_kg(
    symbol: &str,
    elements: &ElementTable,
) -> Result<f64, OrganicError> {
    Formula::parse(symbol, elements)
        .map_err(|e| OrganicError::InvalidInput(e.to_string()))?
        .molar_mass(elements)
        .map(|m| m.0)
        .map_err(|e| OrganicError::InvalidInput(e.to_string()))
}

fn canonical_formula_string(formula: &Formula) -> String {
    let mut s = String::new();
    for (sym, count) in formula.composition() {
        s.push_str(sym);
        if *count > 1 {
            s.push_str(&count.to_string());
        }
    }
    let q = formula.charge_number();
    if q == 1 {
        s.push('+');
    } else if q == -1 {
        s.push('-');
    } else if q > 1 {
        s.push_str(&format!("^{q}+"));
    } else if q < -1 {
        s.push_str(&format!("^{}-", -q));
    }
    s
}

fn validate_positive_range(range: Range, name: &str) -> Result<(), OrganicError> {
    if !range.min.is_finite() || !range.max.is_finite() || range.min <= 0.0 || range.min > range.max
    {
        return Err(OrganicError::InvalidInput(format!("invalid {name} range")));
    }
    Ok(())
}

fn validate_nonnegative_range(range: Range, name: &str) -> Result<(), OrganicError> {
    if !range.min.is_finite() || !range.max.is_finite() || range.min < 0.0 || range.min > range.max
    {
        return Err(OrganicError::InvalidInput(format!("invalid {name} range")));
    }
    Ok(())
}
