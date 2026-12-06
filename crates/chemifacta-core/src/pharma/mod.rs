//! FERM2 medicinal chemicals: salicylic acid by Kolbe's and Schmitt's carboxylation of
//! sodium phenate, acetanilide from aniline and acetic acid, acetylsalicylic acid from
//! salicylic acid and acetic anhydride, methyl salicylate, ether by Boullay's
//! continuous process, chloroform from alcohol or acetone and bleaching powder, and the
//! crystallising, drying and rectifying that turn the crude products into the ones a
//! pharmacopoeia describes.
//!
//! Sourced figures live in `data/ferm2/pharma-tables.toml` (equal to the ledger
//! properties `ferm2.*`); everything else is provisional and sits in
//! `data/ferm2/pharma.toml`. Every operation conserves the elements it handles (checked by
//! `audit`), reports the heat of its reactions and refuses input outside its range with a
//! code. No text for the screen is made here: appearances, readings and verdicts are
//! keys (docs/core/FERM2-1.md).

pub mod data;
pub mod process;
pub mod view;
pub mod works;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    element::ElementTable,
    formula::Formula,
    ledger::Ledger,
    organic::{OrganicComponent, OrganicError, OrganicLot, UnidentifiedComposition},
    species::Phase,
};

// ------------------------------------------------------------------ Record IDs

pub const WATER: &str = "species.legacy_001";
pub const CO2: &str = "species.legacy_015";
pub const O2: &str = "species.legacy_053";
pub const SO2: &str = "species.legacy_055";
pub const NACL: &str = "species.legacy_020";
pub const CACL2: &str = "species.legacy_026";
pub const CAOH2: &str = "species.legacy_025";
pub const NA2SO4: &str = "species.legacy_036";
pub const HCL_AQ: &str = "species.legacy_057";
pub const H2SO4_L: &str = "species.legacy_047";
pub const H2SO4_AQ: &str = "species.legacy_060";
pub const NAHCO3: &str = "species.legacy_028";

pub const PHENOL: &str = "substance.phenol";
pub const ANILINE: &str = "substance.aniline";
pub const ETHANOL: &str = "substance.ethanol";
pub const ACETONE: &str = "substance.acetone";
pub const ACETIC: &str = "substance.acetic_acid";
pub const METHANOL: &str = "substance.methanol";
pub const NAOH: &str = "substance.sodium_hydroxide";
pub const PHENOXIDE: &str = "substance.sodium_phenoxide";
pub const ACETALDEHYDE: &str = "substance.acetaldehyde";
pub const BLEACH_COMPOUND: &str = "substance.bleaching_powder_compound";
pub const ETHYLENE: &str = "substance.ethylene";
pub const HYDROGEN: &str = "substance.hydrogen";

pub const SALICYLIC: &str = "substance.salicylic_acid";
pub const PHBA: &str = "substance.p_hydroxybenzoic_acid";
pub const SALSALATE: &str = "substance.salicylosalicylic_acid";
pub const NA_SALICYLATE: &str = "substance.sodium_salicylate";
pub const NA_PHB: &str = "substance.sodium_p_hydroxybenzoate";
pub const DISODIUM: &str = "substance.disodium_salicylate";
pub const ACETANILIDE: &str = "substance.acetanilide";
pub const ASPIRIN: &str = "substance.acetylsalicylic_acid";
pub const METHYL_SALICYLATE: &str = "substance.methyl_salicylate";
pub const ETHER: &str = "substance.diethyl_ether";
pub const CHLOROFORM: &str = "substance.chloroform";
pub const ANHYDRIDE: &str = "substance.acetic_anhydride";
pub const CA_FORMATE: &str = "substance.calcium_formate";
pub const CA_ACETATE: &str = "substance.calcium_acetate";

pub const CAKE_MATERIAL: &str = "material.salicylate_cake";
pub const CRUDE_MATERIAL: &str = "material.salicylic_crude";
pub const LIQUOR_MATERIAL: &str = "material.pharma_liquor";
pub const CRYSTALS_MATERIAL: &str = "material.pharma_crystals";
pub const OIL_MATERIAL: &str = "material.pharma_oil";
pub const RESIDUE_MATERIAL: &str = "material.pharma_residue";
pub const VAPOUR_MATERIAL: &str = "material.pharma_vapour";
pub const BLEACH_MATERIAL: &str = "material.bleaching_powder";
pub const CRUDE_ETHER_MATERIAL: &str = "material.crude_ether";
pub const CRUDE_CHLOROFORM_MATERIAL: &str = "material.crude_chloroform";

pub const RESIN_LABEL: &str = "ferm2:resinous_matter";
pub const IRON_LABEL: &str = "ferm2:iron_salicylate";

/// Every record a pharma lot may hold (the formula and the molar mass are read once).
const RECORDS: [&str; 40] = [
    WATER,
    CO2,
    O2,
    SO2,
    NACL,
    CACL2,
    CAOH2,
    NA2SO4,
    HCL_AQ,
    H2SO4_L,
    H2SO4_AQ,
    NAHCO3,
    PHENOL,
    ANILINE,
    ETHANOL,
    ACETONE,
    ACETIC,
    METHANOL,
    NAOH,
    PHENOXIDE,
    ACETALDEHYDE,
    BLEACH_COMPOUND,
    ETHYLENE,
    HYDROGEN,
    SALICYLIC,
    PHBA,
    SALSALATE,
    NA_SALICYLATE,
    NA_PHB,
    DISODIUM,
    ACETANILIDE,
    ASPIRIN,
    METHYL_SALICYLATE,
    ETHER,
    CHLOROFORM,
    ANHYDRIDE,
    CA_FORMATE,
    CA_ACETATE,
    "species.legacy_016",
    "species.legacy_073",
];

// ------------------------------------------------------------------ Errors & Tables

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PharmaError {
    #[error("pharma data error: {0}")]
    Data(String),
    #[error("organic error: {0}")]
    Organic(String),
    #[error("pharma operation refused: {0}")]
    Refused(&'static str),
}

impl From<OrganicError> for PharmaError {
    fn from(value: OrganicError) -> Self {
        Self::Organic(value.to_string())
    }
}

pub(crate) fn require(ok: bool, code: &'static str) -> Result<(), PharmaError> {
    if ok {
        Ok(())
    } else {
        Err(PharmaError::Refused(code))
    }
}

#[derive(Debug, Clone)]
pub struct Info {
    pub composition: Vec<(String, f64)>,
    /// kg/mol.
    pub molar: f64,
}

pub struct Tables {
    pub ledger: Ledger,
    pub elements: ElementTable,
    pub sourced: data::SourcedData,
    pub settings: &'static data::Settings,
    info: BTreeMap<String, Info>,
}

pub type Fed = BTreeMap<String, f64>;

impl Tables {
    pub fn builtin() -> Result<Self, PharmaError> {
        let ledger = Ledger::builtin().map_err(|e| PharmaError::Data(e.to_string()))?;
        let elements = ElementTable::builtin().map_err(|e| PharmaError::Data(e.to_string()))?;
        let sourced = data::sourced(&ledger)?;
        let settings = data::settings()?;
        let mut info = BTreeMap::new();
        for rec in RECORDS {
            let record = ledger
                .get(rec)
                .ok_or_else(|| PharmaError::Data(format!("missing ledger record {rec}")))?;
            let text = record
                .structure
                .as_ref()
                .and_then(|s| s.formula.as_ref())
                .ok_or_else(|| PharmaError::Data(format!("record {rec} has no formula")))?;
            let f =
                Formula::parse(text, &elements).map_err(|e| PharmaError::Data(e.to_string()))?;
            let molar = f
                .molar_mass(&elements)
                .map_err(|e| PharmaError::Data(e.to_string()))?
                .0;
            let composition = f
                .composition()
                .iter()
                .map(|(s, n)| (s.clone(), f64::from(*n)))
                .collect();
            info.insert(rec.to_owned(), Info { composition, molar });
        }
        Ok(Self {
            ledger,
            elements,
            sourced,
            settings,
            info,
        })
    }

    pub fn info(&self, record: &str) -> Result<&Info, PharmaError> {
        self.info
            .get(record)
            .ok_or(PharmaError::Refused("unknown_substance"))
    }

    /// kg/mol.
    pub fn molar(&self, record: &str) -> Result<f64, PharmaError> {
        Ok(self.info(record)?.molar)
    }

    pub fn atomic_kg(&self, symbol: &str) -> Result<f64, PharmaError> {
        Formula::parse(symbol, &self.elements)
            .map_err(|e| PharmaError::Data(e.to_string()))?
            .molar_mass(&self.elements)
            .map(|m| m.0)
            .map_err(|e| PharmaError::Data(e.to_string()))
    }

    pub fn mass_kg(&self, lot: &OrganicLot) -> Result<f64, PharmaError> {
        Ok(lot.mass_kg(&self.ledger, &self.elements)?)
    }

    /// Add the elements of `mol` moles of a record to a map.
    pub fn add_elements(&self, map: &mut Fed, record: &str, mol: f64) -> Result<(), PharmaError> {
        for (sym, n) in &self.info(record)?.composition {
            *map.entry(sym.clone()).or_default() += n * mol;
        }
        Ok(())
    }

    pub fn range_check(
        &self,
        value: f64,
        range: [f64; 2],
        code: &'static str,
    ) -> Result<(), PharmaError> {
        require(
            value.is_finite() && value >= range[0] && value <= range[1],
            code,
        )
    }

    pub fn check_charge(&self, kg: f64) -> Result<(), PharmaError> {
        self.range_check(kg, self.settings.ranges.charge_kg, "charge_out_of_range")
    }

    pub fn check_water(&self, kg: f64) -> Result<(), PharmaError> {
        self.range_check(kg, self.settings.ranges.water_kg, "water_out_of_range")
    }

    pub fn check_temperature(&self, k: f64) -> Result<(), PharmaError> {
        self.range_check(
            k,
            self.settings.ranges.temperature_k,
            "temperature_out_of_range",
        )
    }

    pub fn check_hours(&self, h: f64) -> Result<(), PharmaError> {
        self.range_check(h, self.settings.ranges.hours, "hours_out_of_range")
    }

    pub fn check_pressure(&self, p: f64) -> Result<(), PharmaError> {
        self.range_check(p, self.settings.ranges.pressure_pa, "pressure_out_of_range")
    }
}

// ------------------------------------------------------------------ Parts of a lot

fn phase_of(record: &str) -> Phase {
    match record {
        CO2 | O2 | SO2 | ETHYLENE | HYDROGEN => Phase::Gas,
        HCL_AQ | H2SO4_AQ | PHENOXIDE | "species.legacy_016" | "species.legacy_073" => {
            Phase::Aqueous
        }
        PHENOL | NAOH | NACL | CACL2 | CAOH2 | NA2SO4 | NAHCO3 | BLEACH_COMPOUND | SALICYLIC
        | PHBA | SALSALATE | NA_SALICYLATE | NA_PHB | DISODIUM | ACETANILIDE | ASPIRIN
        | CA_FORMATE | CA_ACETATE => Phase::Solid,
        _ => Phase::Liquid,
    }
}

/// A lot taken apart so that a process can change it and put it back.
#[derive(Debug, Clone, Default)]
pub struct Parts {
    comps: BTreeMap<String, f64>,
    unid: Vec<UnidentifiedComposition>,
}

impl Parts {
    pub fn of(lot: &OrganicLot) -> Self {
        let mut p = Self::default();
        for c in &lot.components {
            *p.comps.entry(c.record.clone()).or_default() += c.mol;
        }
        p.unid = lot.unidentified.clone();
        p
    }

    pub fn mol(&self, record: &str) -> f64 {
        self.comps.get(record).copied().unwrap_or(0.0)
    }

    pub fn set(&mut self, record: &str, mol: f64) {
        if mol > 0.0 {
            self.comps.insert(record.to_owned(), mol);
        } else {
            self.comps.remove(record);
        }
    }

    pub fn add(&mut self, record: &str, mol: f64) {
        let now = self.mol(record);
        self.set(record, now + mol);
    }

    /// Take up to `mol` of a record; returns what was taken.
    pub fn take(&mut self, record: &str, mol: f64) -> f64 {
        let now = self.mol(record);
        let got = mol.min(now).max(0.0);
        self.set(record, now - got);
        got
    }

    pub fn records(&self) -> Vec<String> {
        self.comps.keys().cloned().collect()
    }

    pub fn push_unid(&mut self, u: UnidentifiedComposition) {
        self.unid.push(u);
    }

    pub fn unid(&self) -> &[UnidentifiedComposition] {
        &self.unid
    }

    pub fn take_all_unid(&mut self) -> Vec<UnidentifiedComposition> {
        std::mem::take(&mut self.unid)
    }

    pub fn unid_mass(&self, label: &str) -> f64 {
        self.unid
            .iter()
            .filter(|u| u.label == label)
            .map(|u| u.mass_kg)
            .sum()
    }

    pub fn mass_kg(&self, t: &Tables) -> Result<f64, PharmaError> {
        let mut kg = self.unid.iter().map(|u| u.mass_kg).sum::<f64>();
        for (r, mol) in &self.comps {
            kg += mol * t.molar(r)?;
        }
        Ok(kg)
    }

    /// A share of everything in these parts.
    pub fn scaled(&self, f: f64) -> Self {
        Self {
            comps: self.comps.iter().map(|(k, v)| (k.clone(), v * f)).collect(),
            unid: self.unid.iter().map(|u| scale_unid(u, f)).collect(),
        }
    }

    pub fn merge(&mut self, other: Self) {
        for (k, v) in other.comps {
            self.add(&k, v);
        }
        self.unid.extend(other.unid);
    }

    pub fn into_lot(
        self,
        material: &str,
        origin: &str,
        t: &Tables,
    ) -> Result<OrganicLot, PharmaError> {
        let comps: Vec<OrganicComponent> = self
            .comps
            .into_iter()
            .filter(|(_, mol)| *mol > 1e-14)
            .map(|(record, mol)| OrganicComponent {
                phase: phase_of(&record),
                record,
                mol,
            })
            .collect();
        let unid: Vec<UnidentifiedComposition> = self
            .unid
            .into_iter()
            .filter(|u| u.mass_kg > 1e-14 || u.element_mol.values().any(|v| *v > 1e-14))
            .collect();
        Ok(OrganicLot::new(
            material,
            origin,
            comps,
            unid,
            &t.ledger,
            &t.elements,
        )?)
    }
}

fn scale_unid(u: &UnidentifiedComposition, f: f64) -> UnidentifiedComposition {
    let mut out = u.clone();
    out.mass_kg *= f;
    out.charge_mol *= f;
    for v in out.element_mol.values_mut() {
        *v *= f;
    }
    out
}

/// A lump of the elements of `mol` moles of a record, kept under a label.
pub(crate) fn lump_of(
    label: &str,
    record: &str,
    mol: f64,
    t: &Tables,
) -> Result<UnidentifiedComposition, PharmaError> {
    let mut els = BTreeMap::new();
    t.add_elements(&mut els, record, mol)?;
    if els.values().all(|v| *v <= 1e-14) {
        return Ok(UnidentifiedComposition::from_unresolved_mass(label, 0.0)?);
    }
    Ok(UnidentifiedComposition::from_element_mol(
        label,
        None,
        None,
        els,
        0.0,
        &t.elements,
    )?)
}

/// Total elements of lots, mol.
pub fn totals(lots: &[&OrganicLot], t: &Tables) -> Result<Fed, PharmaError> {
    let mut out: Fed = BTreeMap::new();
    for lot in lots {
        for (el, mol) in lot.element_mol(&t.ledger, &t.elements)? {
            *out.entry(el).or_default() += mol;
        }
    }
    Ok(out)
}

/// Check that the products hold the feed plus the reagents fed from outside,
/// element by element.
pub fn audit(
    inputs: &[&OrganicLot],
    fed: &Fed,
    outputs: &[&OrganicLot],
    t: &Tables,
) -> Result<(), PharmaError> {
    let mut before = totals(inputs, t)?;
    for (el, mol) in fed {
        *before.entry(el.clone()).or_default() += mol;
    }
    let after = totals(outputs, t)?;
    let scale: f64 = before.values().map(|v| v.abs()).sum::<f64>().max(1e-12);
    for el in before.keys().chain(after.keys()) {
        let a = before.get(el).copied().unwrap_or(0.0);
        let b = after.get(el).copied().unwrap_or(0.0);
        if (a - b).abs() > 1e-9 * scale {
            return Err(PharmaError::Organic(format!(
                "element {el}: before {a} mol, after {b} mol"
            )));
        }
    }
    Ok(())
}

/// Take `kg` of a lot, the rest if any stays.
pub fn take_kg(
    source: &OrganicLot,
    kg: f64,
    t: &Tables,
) -> Result<(OrganicLot, Option<OrganicLot>), PharmaError> {
    let mass = t.mass_kg(source)?;
    require(
        kg.is_finite() && kg > 0.0 && kg <= mass + 1e-6,
        "insufficient_material",
    )?;
    if kg >= mass - 1e-6 {
        return Ok((source.clone(), None));
    }
    let (taken, rest) = source.split(kg / mass, &t.ledger, &t.elements)?;
    Ok((taken, Some(rest)))
}

/// Pour `taken` onto `onto`: the result keeps the material of the vessel's lot.
pub fn pour_onto(
    onto: Option<&OrganicLot>,
    taken: OrganicLot,
    t: &Tables,
) -> Result<OrganicLot, PharmaError> {
    let Some(onto) = onto else {
        return Ok(taken);
    };
    let mut other = taken;
    other.material = onto.material.clone();
    Ok(onto.merged(&other, &t.ledger, &t.elements)?)
}

// ------------------------------------------------------------------ Results

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The product that stays in the vessel (cake, crystals, crude, mixture).
    Main,
    /// A liquid taken from it (mother liquor).
    Liquor,
    /// A liquid distilled over (condensed).
    Distillate,
    /// First runnings.
    Forerun,
    /// What is left in the pot or on the filter.
    Residue,
    /// Gas and vapour that left the apparatus.
    Vapour,
}

/// What an operation made. The reagents `fed` from outside count as an addition
/// to the inputs when the elements are audited.
#[derive(Debug, Clone)]
pub struct Run {
    pub outputs: Vec<(Role, OrganicLot)>,
    pub fed: Fed,
    /// Heat released by the reactions, kJ (negative when the reactions took heat in).
    pub heat_kj: f64,
    /// Named extents and shares of the run, for the notebook and the tests.
    pub report: Vec<(&'static str, f64)>,
}

impl Run {
    pub fn get(&self, role: Role) -> Option<&OrganicLot> {
        self.outputs
            .iter()
            .find(|(r, _)| *r == role)
            .map(|(_, l)| l)
    }

    pub fn value(&self, key: &str) -> f64 {
        self.report
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(0.0, |(_, v)| *v)
    }
}

/// Build the run and check the element balance.
pub(crate) fn finish(
    inputs: &[&OrganicLot],
    fed: Fed,
    outputs: Vec<(Role, OrganicLot)>,
    heat_kj: f64,
    report: Vec<(&'static str, f64)>,
    t: &Tables,
) -> Result<Run, PharmaError> {
    let refs: Vec<&OrganicLot> = outputs.iter().map(|(_, l)| l).collect();
    audit(inputs, &fed, &refs, t)?;
    Ok(Run {
        outputs,
        fed,
        heat_kj,
        report,
    })
}

// ------------------------------------------------------------------ Stock

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stock {
    Phenol,
    Aniline,
    GlacialAceticAcid,
    AceticAnhydride,
    Methanol,
    Ethanol90,
    Acetone,
    BleachingPowder,
}

/// A lot of a merchant's article. Strengths: glacial acetic acid 99.5 %, ethanol 90 % by
/// mass, bleaching powder 35 % available chlorine [provisional]; the others are pure.
pub fn stock(kind: Stock, kg: f64, t: &Tables) -> Result<OrganicLot, PharmaError> {
    t.check_charge(kg)?;
    let mut p = Parts::default();
    let mut put = |rec: &str, share: f64| -> Result<(), PharmaError> {
        p.add(rec, kg * share / t.molar(rec)?);
        Ok(())
    };
    let material = match kind {
        Stock::Phenol => {
            put(PHENOL, 1.0)?;
            CRYSTALS_MATERIAL
        }
        Stock::Aniline => {
            put(ANILINE, 1.0)?;
            OIL_MATERIAL
        }
        Stock::GlacialAceticAcid => {
            put(ACETIC, 0.995)?;
            put(WATER, 0.005)?;
            OIL_MATERIAL
        }
        Stock::AceticAnhydride => {
            put(ANHYDRIDE, 1.0)?;
            OIL_MATERIAL
        }
        Stock::Methanol => {
            put(METHANOL, 1.0)?;
            OIL_MATERIAL
        }
        Stock::Ethanol90 => {
            put(ETHANOL, 0.9)?;
            put(WATER, 0.1)?;
            OIL_MATERIAL
        }
        Stock::Acetone => {
            put(ACETONE, 1.0)?;
            OIL_MATERIAL
        }
        Stock::BleachingPowder => {
            // Available chlorine as Cl2: the compound CaCl2O.H2O is Ca(OH)2 + Cl2.
            let cl2 = t.atomic_kg("Cl")? * 2.0;
            let share = t.settings.chloroform.available_chlorine * t.molar(BLEACH_COMPOUND)? / cl2;
            put(BLEACH_COMPOUND, share)?;
            put(CAOH2, 1.0 - share)?;
            BLEACH_MATERIAL
        }
    };
    p.into_lot(material, "ferm2:stock", t)
}
