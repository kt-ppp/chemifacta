//! FERM2-2 food chemicals: sugar refining (lime defecation, carbonatation with carbon dioxide
//! or sulphur dioxide, evaporation, bone-char filtration, washing and revivification of the
//! black, crystallisation in the vacuum pan and the centrifugal, drying) and the sodium
//! bicarbonate of the pharmacopoeia.
//!
//! Sourced figures live in `data/ferm2/food-tables.toml` (equal to the ledger properties
//! `ferm2b.*`); everything else is provisional and sits in `data/ferm2/food.toml`. Every
//! operation conserves the elements it handles (checked by `audit`), reports the heat of its
//! reactions and refuses input outside its range with a code. No text for the screen is made
//! here: appearances, readings and verdicts are keys (docs/core/FERM2-2.md).

pub mod bed;
pub mod data;
pub mod sugar;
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
pub const N2: &str = "species.legacy_054";
pub const SO2: &str = "species.legacy_055";
pub const SO2_AQ: &str = "species.legacy_073";
pub const CO: &str = "species.legacy_052";
pub const NACL: &str = "species.legacy_020";
pub const CAOH2: &str = "species.legacy_025";
pub const CACO3: &str = "species.legacy_023";
pub const CASO4: &str = "species.legacy_034";
pub const CAS: &str = "species.legacy_050";
pub const NA2CO3: &str = "species.legacy_027";
pub const NAHCO3: &str = "species.legacy_028";
pub const CARBON: &str = "species.legacy_056";
pub const FE2O3: &str = "species.legacy_072";
pub const HYDROGEN: &str = "substance.hydrogen";
pub const QUARTZ: &str = "substance.quartz";
pub const WHITLOCKITE: &str = "substance.whitlockite";
pub const H3PO4: &str = "aqueous.h3po4_aq";
pub const SUCROSE: &str = "substance.sucrose";
pub const GLUCOSE: &str = "substance.glucose";
pub const FRUCTOSE: &str = "substance.fructose";
pub const OXALIC: &str = "substance.oxalic_acid";
pub const CA_OXALATE: &str = "substance.calcium_oxalate";
pub const CA_LACTATE: &str = "substance.calcium_lactate";
pub const CA_SULFITE: &str = "substance.calcium_sulfite";

pub const LIQUOR_MATERIAL: &str = "material.sugar_liquor";
pub const RAW_SUGAR_MATERIAL: &str = "material.raw_sugar";
pub const CRYSTALS_MATERIAL: &str = "material.sugar_crystals";
pub const SCUM_MATERIAL: &str = "material.carbonation_scum";
pub const CHAR_MATERIAL: &str = "material.bone_char";
pub const VAPOUR_MATERIAL: &str = "material.food_vapour";
pub const BICARBONATE_MATERIAL: &str = "material.bicarbonate_lot";
pub const LIME_MATERIAL: &str = "material.slaked_lime";

/// Labels of the unidentified lumps (element lumps, not species).
pub const ORGANIC: &str = "ferm2:organic_nonsugar";
pub const COLOUR: &str = "ferm2:colour";
pub const COAG_ORGANIC: &str = "ferm2:coagulated_organic";
pub const COAG_COLOUR: &str = "ferm2:coagulated_colour";
pub const ADS_ORGANIC: &str = "ferm2:adsorbed_organic";
pub const ADS_COLOUR: &str = "ferm2:adsorbed_colour";
pub const DEPOSIT: &str = "ferm2:char_deposit";
pub const SULPHIDE_COLOUR: &str = "ferm2:sulphide_colour";
pub const IRON_COLOUR: &str = "ferm2:iron_colour";
/// FERM1 labels that may arrive in a lot.
pub const FERM1_REMAINDER: &str = "ferm1:crop_remainder";
pub const FERM1_ASH: &str = "ferm1:crop_ash";

const RECORDS: [&str; 27] = [
    WATER,
    CO2,
    O2,
    N2,
    SO2,
    SO2_AQ,
    CO,
    NACL,
    CAOH2,
    CACO3,
    CASO4,
    CAS,
    NA2CO3,
    NAHCO3,
    CARBON,
    FE2O3,
    HYDROGEN,
    QUARTZ,
    WHITLOCKITE,
    H3PO4,
    SUCROSE,
    GLUCOSE,
    FRUCTOSE,
    OXALIC,
    CA_OXALATE,
    CA_LACTATE,
    CA_SULFITE,
];

// ------------------------------------------------------------------ Errors & Tables

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FoodError {
    #[error("food data error: {0}")]
    Data(String),
    #[error("organic error: {0}")]
    Organic(String),
    #[error("food operation refused: {0}")]
    Refused(&'static str),
}

impl From<OrganicError> for FoodError {
    fn from(value: OrganicError) -> Self {
        Self::Organic(value.to_string())
    }
}

pub(crate) fn require(ok: bool, code: &'static str) -> Result<(), FoodError> {
    if ok {
        Ok(())
    } else {
        Err(FoodError::Refused(code))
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
    /// Specific rotations: sucrose, glucose, fructose.
    pub rotation: [f64; 3],
    /// Pharmacopoeial bicarbonate: NaHCO3 minimum (dry), ignition loss minimum, g per mL N acid.
    pub bicarbonate_spec: [f64; 3],
    info: BTreeMap<String, Info>,
}

pub type Fed = BTreeMap<String, f64>;

impl Tables {
    pub fn builtin() -> Result<Self, FoodError> {
        let ledger = Ledger::builtin().map_err(|e| FoodError::Data(e.to_string()))?;
        let elements = ElementTable::builtin().map_err(|e| FoodError::Data(e.to_string()))?;
        let sourced = data::sourced(&ledger)?;
        let settings = data::settings()?;
        let mut info = BTreeMap::new();
        for rec in RECORDS {
            let record = ledger
                .get(rec)
                .ok_or_else(|| FoodError::Data(format!("missing ledger record {rec}")))?;
            let text = record
                .structure
                .as_ref()
                .and_then(|s| s.formula.as_ref())
                .ok_or_else(|| FoodError::Data(format!("record {rec} has no formula")))?;
            let f = Formula::parse(text, &elements).map_err(|e| FoodError::Data(e.to_string()))?;
            let molar = f
                .molar_mass(&elements)
                .map_err(|e| FoodError::Data(e.to_string()))?
                .0;
            let composition = f
                .composition()
                .iter()
                .map(|(s, n)| (s.clone(), f64::from(*n)))
                .collect();
            info.insert(rec.to_owned(), Info { composition, molar });
        }
        let rot = ledger
            .property("ferm1.sugar.rotation")
            .ok_or_else(|| FoodError::Data("missing ferm1.sugar.rotation".into()))?;
        let rotation = [rot.values[0], rot.values[1], rot.values[4]];
        let pharma =
            crate::pharma::data::sourced(&ledger).map_err(|e| FoodError::Data(e.to_string()))?;
        let bicarbonate_spec = pharma.bicarbonate.spec;
        Ok(Self {
            ledger,
            elements,
            sourced,
            settings,
            rotation,
            bicarbonate_spec,
            info,
        })
    }

    pub fn info(&self, record: &str) -> Result<&Info, FoodError> {
        self.info
            .get(record)
            .ok_or(FoodError::Refused("unknown_substance"))
    }

    /// kg/mol.
    pub fn molar(&self, record: &str) -> Result<f64, FoodError> {
        Ok(self.info(record)?.molar)
    }

    pub fn atomic_kg(&self, symbol: &str) -> Result<f64, FoodError> {
        Formula::parse(symbol, &self.elements)
            .map_err(|e| FoodError::Data(e.to_string()))?
            .molar_mass(&self.elements)
            .map(|m| m.0)
            .map_err(|e| FoodError::Data(e.to_string()))
    }

    pub fn mass_kg(&self, lot: &OrganicLot) -> Result<f64, FoodError> {
        Ok(lot.mass_kg(&self.ledger, &self.elements)?)
    }

    /// Add the elements of `mol` moles of a record to a map.
    pub fn add_elements(&self, map: &mut Fed, record: &str, mol: f64) -> Result<(), FoodError> {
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
    ) -> Result<(), FoodError> {
        require(
            value.is_finite() && value >= range[0] && value <= range[1],
            code,
        )
    }

    pub fn check_charge(&self, kg: f64) -> Result<(), FoodError> {
        self.range_check(kg, self.settings.ranges.charge_kg, "charge_out_of_range")
    }

    pub fn check_water(&self, kg: f64) -> Result<(), FoodError> {
        self.range_check(kg, self.settings.ranges.water_kg, "water_out_of_range")
    }

    pub fn check_hours(&self, h: f64) -> Result<(), FoodError> {
        self.range_check(h, self.settings.ranges.hours, "hours_out_of_range")
    }

    /// An element lump of the given composition (mol per element), label and no phase.
    pub fn lump(
        &self,
        label: &str,
        els: BTreeMap<String, f64>,
    ) -> Result<UnidentifiedComposition, FoodError> {
        if els.is_empty() || els.values().all(|v| *v <= 1e-14) {
            return Ok(UnidentifiedComposition::from_unresolved_mass(label, 0.0)?);
        }
        Ok(UnidentifiedComposition::from_element_mol(
            label,
            None,
            None,
            els,
            0.0,
            &self.elements,
        )?)
    }

    /// A lump of C, H, O, N of `kg` from mass percents.
    pub fn chon(
        &self,
        label: &str,
        kg: f64,
        pct: [f64; 4],
    ) -> Result<UnidentifiedComposition, FoodError> {
        let mut els = BTreeMap::new();
        for (sym, p) in ["C", "H", "O", "N"].into_iter().zip(pct) {
            let mol = kg * p / 100.0 / self.atomic_kg(sym)?;
            if mol > 0.0 {
                els.insert(sym.to_owned(), mol);
            }
        }
        self.lump(label, els)
    }

    /// A lump of the elements of `mol` moles of a record.
    pub fn lump_of(
        &self,
        label: &str,
        record: &str,
        mol: f64,
    ) -> Result<UnidentifiedComposition, FoodError> {
        let mut els = BTreeMap::new();
        self.add_elements(&mut els, record, mol)?;
        self.lump(label, els)
    }
}

// ------------------------------------------------------------------ Parts of a lot

/// The phase a record has by default in a liquor.
pub fn default_phase(record: &str) -> Phase {
    match record {
        WATER => Phase::Liquid,
        CO2 | O2 | N2 | SO2 | CO | HYDROGEN => Phase::Gas,
        _ => Phase::Aqueous,
    }
}

/// A lot taken apart so that a process can change it and put it back. Components are kept
/// by record and phase: dissolved (aqueous), precipitated, crystalline or adsorbed (solid),
/// water (liquid) and gas.
#[derive(Debug, Clone, Default)]
pub struct Parts {
    comps: BTreeMap<(String, Phase), f64>,
    unid: Vec<UnidentifiedComposition>,
}

impl Parts {
    pub fn of(lot: &OrganicLot) -> Self {
        let mut p = Self::default();
        for c in &lot.components {
            *p.comps.entry((c.record.clone(), c.phase)).or_default() += c.mol;
        }
        p.unid = lot.unidentified.clone();
        p
    }

    /// Moles of a record in any phase.
    pub fn mol(&self, record: &str) -> f64 {
        self.comps
            .iter()
            .filter(|((r, _), _)| r == record)
            .map(|(_, v)| *v)
            .sum()
    }

    pub fn mol_in(&self, record: &str, phase: Phase) -> f64 {
        self.comps
            .get(&(record.to_owned(), phase))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn set_in(&mut self, record: &str, phase: Phase, mol: f64) {
        let key = (record.to_owned(), phase);
        if mol > 1e-15 {
            self.comps.insert(key, mol);
        } else {
            self.comps.remove(&key);
        }
    }

    pub fn add_in(&mut self, record: &str, phase: Phase, mol: f64) {
        let now = self.mol_in(record, phase);
        self.set_in(record, phase, now + mol);
    }

    /// Add in the default phase of the record.
    pub fn add(&mut self, record: &str, mol: f64) {
        self.add_in(record, default_phase(record), mol);
    }

    /// Take up to `mol` of a record from one phase; returns what was taken.
    pub fn take_in(&mut self, record: &str, phase: Phase, mol: f64) -> f64 {
        let now = self.mol_in(record, phase);
        let got = mol.min(now).max(0.0);
        self.set_in(record, phase, now - got);
        got
    }

    /// Take a share of a record from one phase.
    pub fn take_share(&mut self, record: &str, phase: Phase, share: f64) -> f64 {
        let n = self.mol_in(record, phase) * share.clamp(0.0, 1.0);
        self.take_in(record, phase, n)
    }

    /// Remove a record in every phase and return the total.
    pub fn remove_all(&mut self, record: &str) -> f64 {
        let n = self.mol(record);
        self.comps.retain(|(r, _), _| r != record);
        n
    }

    pub fn entries(&self) -> Vec<(String, Phase, f64)> {
        self.comps
            .iter()
            .map(|((r, p), v)| (r.clone(), *p, *v))
            .collect()
    }

    pub fn push_unid(&mut self, u: UnidentifiedComposition) {
        if u.mass_kg > 1e-15 || u.element_mol.values().any(|v| *v > 1e-15) {
            self.unid.push(u);
        }
    }

    pub fn unid(&self) -> &[UnidentifiedComposition] {
        &self.unid
    }

    pub fn unid_mass(&self, label: &str) -> f64 {
        self.unid
            .iter()
            .filter(|u| u.label == label)
            .map(|u| u.mass_kg)
            .sum()
    }

    /// Take a share of the lumps with a label (all lumps with the label scale together).
    pub fn take_lump_share(&mut self, label: &str, share: f64) -> Option<UnidentifiedComposition> {
        let share = share.clamp(0.0, 1.0);
        let mut taken: Vec<UnidentifiedComposition> = Vec::new();
        for u in &mut self.unid {
            if u.label == label {
                taken.push(scale_unid(u, share));
                *u = scale_unid(u, 1.0 - share);
            }
        }
        self.unid
            .retain(|u| u.mass_kg > 1e-15 || u.element_mol.values().any(|v| *v > 1e-15));
        merge_unid(taken)
    }

    /// Move a share of a lump to another label (same elements).
    pub fn relabel_share(&mut self, from: &str, to: &str, share: f64) {
        if let Some(mut u) = self.take_lump_share(from, share) {
            u.label = to.to_owned();
            self.push_unid(u);
        }
    }

    pub fn take_all_unid(&mut self) -> Vec<UnidentifiedComposition> {
        std::mem::take(&mut self.unid)
    }

    pub fn mass_kg(&self, t: &Tables) -> Result<f64, FoodError> {
        let mut kg = self.unid.iter().map(|u| u.mass_kg).sum::<f64>();
        for ((r, _), mol) in &self.comps {
            kg += mol * t.molar(r)?;
        }
        Ok(kg)
    }

    /// Mass of a record in one phase, kg.
    pub fn kg_in(&self, record: &str, phase: Phase, t: &Tables) -> f64 {
        t.molar(record)
            .map_or(0.0, |m| m * self.mol_in(record, phase))
    }

    pub fn kg(&self, record: &str, t: &Tables) -> f64 {
        t.molar(record).map_or(0.0, |m| m * self.mol(record))
    }

    pub fn scaled(&self, f: f64) -> Self {
        Self {
            comps: self.comps.iter().map(|(k, v)| (k.clone(), v * f)).collect(),
            unid: self.unid.iter().map(|u| scale_unid(u, f)).collect(),
        }
    }

    pub fn merge(&mut self, other: Self) {
        for ((r, ph), v) in other.comps {
            self.add_in(&r, ph, v);
        }
        for u in other.unid {
            self.push_unid(u);
        }
    }

    pub fn into_lot(
        self,
        material: &str,
        origin: &str,
        t: &Tables,
    ) -> Result<OrganicLot, FoodError> {
        let comps: Vec<OrganicComponent> = self
            .comps
            .into_iter()
            .filter(|(_, mol)| *mol > 1e-14)
            .map(|((record, phase), mol)| OrganicComponent { record, phase, mol })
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

pub(crate) fn scale_unid(u: &UnidentifiedComposition, f: f64) -> UnidentifiedComposition {
    let mut out = u.clone();
    out.mass_kg *= f;
    out.charge_mol *= f;
    for v in out.element_mol.values_mut() {
        *v *= f;
    }
    out
}

fn merge_unid(parts: Vec<UnidentifiedComposition>) -> Option<UnidentifiedComposition> {
    let mut it = parts.into_iter();
    let mut first = it.next()?;
    for u in it {
        first.mass_kg += u.mass_kg;
        first.charge_mol += u.charge_mol;
        for (k, v) in u.element_mol {
            *first.element_mol.entry(k).or_default() += v;
        }
    }
    Some(first)
}

/// Total elements of lots, mol.
pub fn totals(lots: &[&OrganicLot], t: &Tables) -> Result<Fed, FoodError> {
    let mut out: Fed = BTreeMap::new();
    for lot in lots {
        for (el, mol) in lot.element_mol(&t.ledger, &t.elements)? {
            *out.entry(el).or_default() += mol;
        }
    }
    Ok(out)
}

/// Check that the products hold the feed plus the reagents fed from outside, element by
/// element.
pub fn audit(
    inputs: &[&OrganicLot],
    fed: &Fed,
    outputs: &[&OrganicLot],
    t: &Tables,
) -> Result<(), FoodError> {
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
            return Err(FoodError::Organic(format!(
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
) -> Result<(OrganicLot, Option<OrganicLot>), FoodError> {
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
) -> Result<OrganicLot, FoodError> {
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
    /// The product that goes on (liquor, crystals, bed, char).
    Main,
    /// A liquor that was parted (syrup, sweet-water).
    Liquor,
    /// What stays on the filter or in the apparatus (scum, scale, spent bed).
    Residue,
    /// Gas and vapour that left the apparatus.
    Vapour,
}

/// What an operation made. The reagents `fed` from outside count as an addition to the
/// inputs when the elements are audited.
#[derive(Debug, Clone)]
pub struct Run {
    pub outputs: Vec<(Role, OrganicLot)>,
    pub fed: Fed,
    /// Heat released by the reactions, kJ (negative when heat was taken in).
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
) -> Result<Run, FoodError> {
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
    DiffusionJuice,
    RawSugar,
    Lime,
    BoneChar,
    BicarbonateCrude,
    BicarbonatePure,
}

fn sugar_stock(
    s: &data::SugarStock,
    kg: f64,
    material: &str,
    solid_sugar: bool,
    t: &Tables,
) -> Result<OrganicLot, FoodError> {
    let mut p = Parts::default();
    let sugar_phase = if solid_sugar {
        Phase::Solid
    } else {
        Phase::Aqueous
    };
    let mut rest = 1.0;
    let mut put = |p: &mut Parts, rec: &str, share: f64, phase: Phase| -> Result<(), FoodError> {
        p.add_in(rec, phase, kg * share / t.molar(rec)?);
        rest -= share;
        Ok(())
    };
    put(&mut p, SUCROSE, s.sucrose, sugar_phase)?;
    put(&mut p, GLUCOSE, s.glucose, Phase::Aqueous)?;
    put(&mut p, FRUCTOSE, s.fructose, Phase::Aqueous)?;
    put(&mut p, NACL, s.nacl, Phase::Aqueous)?;
    put(&mut p, CASO4, s.caso4, Phase::Aqueous)?;
    put(&mut p, H3PO4, s.phosphoric, Phase::Aqueous)?;
    put(&mut p, OXALIC, s.oxalic, Phase::Aqueous)?;
    p.push_unid(t.chon(ORGANIC, kg * s.organic, t.settings.lumps.organic)?);
    p.push_unid(t.chon(COLOUR, kg * s.colour, t.settings.lumps.colour)?);
    rest -= s.organic + s.colour;
    require(rest > 0.0, "bad_stock")?;
    p.add_in(WATER, Phase::Liquid, kg * rest / t.molar(WATER)?);
    p.into_lot(material, "ferm2:stock", t)
}

/// A lot of a merchant's article or of the works: juice and raw sugar as the settings give
/// them, slaked lime with a little limestone, new bone-black as the analysis of the source
/// (the undetermined part taken as calcium phosphate, shares scaled to add up to one), and
/// the works product sodium bicarbonate.
pub fn stock(kind: Stock, kg: f64, t: &Tables) -> Result<OrganicLot, FoodError> {
    t.check_charge(kg)?;
    let st = &t.settings.stock;
    match kind {
        Stock::DiffusionJuice => sugar_stock(&st.juice, kg, LIQUOR_MATERIAL, false, t),
        Stock::RawSugar => sugar_stock(&st.raw_sugar, kg, RAW_SUGAR_MATERIAL, true, t),
        Stock::Lime => {
            let mut p = Parts::default();
            p.add_in(
                CAOH2,
                Phase::Solid,
                kg * st.lime.hydroxide / t.molar(CAOH2)?,
            );
            p.add_in(
                CACO3,
                Phase::Solid,
                kg * (1.0 - st.lime.hydroxide) / t.molar(CACO3)?,
            );
            p.into_lot(LIME_MATERIAL, "ferm2:stock", t)
        }
        Stock::BoneChar => new_char(kg, t),
        Stock::BicarbonateCrude | Stock::BicarbonatePure => {
            let b = if kind == Stock::BicarbonateCrude {
                &st.bicarbonate_crude
            } else {
                &st.bicarbonate_pure
            };
            let mut p = Parts::default();
            let bic = 1.0 - b.carbonate - b.nacl - b.water;
            p.add_in(NAHCO3, Phase::Solid, kg * bic / t.molar(NAHCO3)?);
            p.add_in(NA2CO3, Phase::Solid, kg * b.carbonate / t.molar(NA2CO3)?);
            p.add_in(NACL, Phase::Solid, kg * b.nacl / t.molar(NACL)?);
            p.add_in(WATER, Phase::Liquid, kg * b.water / t.molar(WATER)?);
            p.into_lot(BICARBONATE_MATERIAL, "ferm2:stock", t)
        }
    }
}

/// New bone-black from the analysis of the source (percent by mass).
pub fn new_char(kg: f64, t: &Tables) -> Result<OrganicLot, FoodError> {
    let c = &t.sourced.char.composition;
    let fe2o3_per_fe = t.molar(FE2O3)? / (2.0 * t.atomic_kg("Fe")?);
    let shares = [
        (CARBON, c[0] / 100.0),
        (QUARTZ, c[1] / 100.0),
        (CASO4, c[2] / 100.0),
        (CAS, c[3] / 100.0),
        (CACO3, c[4] / 100.0),
        (FE2O3, c[5] / 100.0 * fe2o3_per_fe),
    ];
    let known: f64 = shares.iter().map(|(_, s)| s).sum();
    let mut p = Parts::default();
    for (rec, share) in shares {
        p.add_in(rec, Phase::Solid, kg * share / t.molar(rec)?);
    }
    p.add_in(
        WHITLOCKITE,
        Phase::Solid,
        kg * (1.0 - known) / t.molar(WHITLOCKITE)?,
    );
    p.into_lot(CHAR_MATERIAL, "ferm2:stock", t)
}
