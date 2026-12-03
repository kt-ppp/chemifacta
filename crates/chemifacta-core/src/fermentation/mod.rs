//! FERM1 sugars, starch and fermentation: crop lots, juice, saccharification
//! (malt diastase and pressure acid), yeast alcoholic fermentation after
//! Pasteur's balance, acetic fermentation (cask and trickling tower), and the
//! hand-over of the beer to the ORG1c ethanol-water still.
//!
//! The microbes and crops are invented (names in the game texts); the
//! stoichiometry, yields and rates are the measured ones where a source gives
//! them, and every other number is marked provisional in
//! `data/ferm1/fermentation.toml`. Every operation conserves the elements C, H,
//! O, N, S and Ca (checked by `audit`).

pub mod data;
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
    organic_still::binary::Equilibrium,
    polymer::{Ends, Measure, PolymerComponent, Topology},
    species::Phase,
};

// ------------------------------------------------------------------ Record IDs

pub use crate::resin::{
    ACETIC_ACID_RECORD, CACO3_SPECIES, CO2_SPECIES, H2SO4_AQ_SPECIES, METHANOL_RECORD, O2_SPECIES,
    PYROLIGNEOUS_RECORD, WATER_SPECIES, WOOD_TAR_LABEL,
};

pub const GLUCOSE_RECORD: &str = "substance.glucose";
pub const FRUCTOSE_RECORD: &str = "substance.fructose";
pub const SUCROSE_RECORD: &str = "substance.sucrose";
pub const MALTOSE_RECORD: &str = "substance.maltose";
pub const ETHANOL_RECORD: &str = "substance.ethanol";
pub const GLYCEROL_RECORD: &str = "substance.glycerol";
pub const SUCCINIC_RECORD: &str = "substance.succinic_acid";
pub const FUSEL_RECORD: &str = "substance.isoamyl_alcohol";
pub const ACETALDEHYDE_RECORD: &str = "substance.acetaldehyde";
pub const CASO4_SPECIES: &str = "species.legacy_034";

pub const STARCH_POLYMER: &str = "polymer.starch";
pub const ALPHA_UNIT: &str = "unit.alpha_1_4_anhydroglucose";

pub const GRAIN_RECORD: &str = "material.starchy_grain";
pub const MALT_RECORD: &str = "material.malted_grain";
pub const ROOT_RECORD: &str = "material.sugar_root";
pub const TUBER_RECORD: &str = "material.starch_tuber";
pub const JUICE_RECORD: &str = "material.sugar_juice";
pub const PULP_RECORD: &str = "material.crop_pulp";
pub const MASH_RECORD: &str = "material.saccharified_mash";
pub const BEER_RECORD: &str = "material.fermented_mash";
pub const VINEGAR_RECORD: &str = "material.fermented_vinegar";
pub const STILLAGE_RECORD: &str = "material.fermentation_stillage";
pub const SLUDGE_RECORD: &str = "material.saccharification_sludge";
pub const GAS_RECORD: &str = "material.fermentation_gas";
pub const WOOD_SPIRIT_RECORD: &str = "material.wood_spirit";
pub const SPIRIT_RECORD: &str = crate::organic_still::SPIRIT_MIXTURE_MATERIAL;

pub const REMAINDER_LABEL: &str = "ferm1:crop_remainder";
pub const ASH_LABEL: &str = "ferm1:crop_ash";
pub const DIASTASE_LABEL: &str = "ferm1:diastase_active";
pub const DENATURED_LABEL: &str = "ferm1:protein_denatured";
pub const CELLS_LABEL: &str = "ferm1:yeast_cells";
pub const DEGRADED_LABEL: &str = "ferm1:sugar_degradation_products";

const R_GAS: f64 = 8.314_462_618;

// ------------------------------------------------------------------ Errors & Tables

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FermError {
    #[error("fermentation data error: {0}")]
    Data(String),
    #[error("organic error: {0}")]
    Organic(String),
    #[error("fermentation operation refused: {0}")]
    Refused(&'static str),
}

impl From<OrganicError> for FermError {
    fn from(value: OrganicError) -> Self {
        Self::Organic(value.to_string())
    }
}

pub(crate) fn require(ok: bool, code: &'static str) -> Result<(), FermError> {
    if ok {
        Ok(())
    } else {
        Err(FermError::Refused(code))
    }
}

/// Molar masses used by the processes, kg/mol.
#[derive(Debug, Clone, Copy)]
pub struct Masses {
    pub water: f64,
    pub hexose: f64,
    pub disaccharide: f64,
    pub ethanol: f64,
    pub co2: f64,
    pub acetic: f64,
    pub glycerol: f64,
    pub succinic: f64,
    pub fusel: f64,
    pub acetaldehyde: f64,
    pub methanol: f64,
    pub h2so4: f64,
    pub caco3: f64,
    pub caso4: f64,
    pub unit: f64,
}

pub struct Tables {
    pub ledger: Ledger,
    pub elements: ElementTable,
    pub sourced: data::SourcedData,
    pub settings: &'static data::Settings,
    pub mm: Masses,
}

impl Tables {
    pub fn builtin() -> Result<Self, FermError> {
        let ledger = Ledger::builtin().map_err(|e| FermError::Data(e.to_string()))?;
        let elements = ElementTable::builtin().map_err(|e| FermError::Data(e.to_string()))?;
        let sourced = data::sourced(&ledger)?;
        let settings = data::settings()?;
        let molar = |f: &str| -> Result<f64, FermError> {
            Formula::parse(f, &elements)
                .map_err(|e| FermError::Data(e.to_string()))?
                .molar_mass(&elements)
                .map(|m| m.0)
                .map_err(|e| FermError::Data(e.to_string()))
        };
        let mm = Masses {
            water: molar("H2O")?,
            hexose: molar("C6H12O6")?,
            disaccharide: molar("C12H22O11")?,
            ethanol: molar("C2H6O")?,
            co2: molar("CO2")?,
            acetic: molar("C2H4O2")?,
            glycerol: molar("C3H8O3")?,
            succinic: molar("C4H6O4")?,
            fusel: molar("C5H12O")?,
            acetaldehyde: molar("C2H4O")?,
            methanol: molar("CH4O")?,
            h2so4: molar("H2SO4")?,
            caco3: molar("CaCO3")?,
            caso4: molar("CaSO4")?,
            unit: molar("C6H10O5")?,
        };
        Ok(Self {
            ledger,
            elements,
            sourced,
            settings,
            mm,
        })
    }

    pub fn molar_kg(&self, formula: &str) -> Result<f64, FermError> {
        Formula::parse(formula, &self.elements)
            .map_err(|e| FermError::Data(e.to_string()))?
            .molar_mass(&self.elements)
            .map(|m| m.0)
            .map_err(|e| FermError::Data(e.to_string()))
    }

    pub fn mass_kg(&self, lot: &OrganicLot) -> Result<f64, FermError> {
        Ok(lot.mass_kg(&self.ledger, &self.elements)?)
    }

    fn atomic_kg(&self, symbol: &str) -> Result<f64, FermError> {
        self.molar_kg(symbol)
    }

    /// Element amounts, mol, of `mol` moles of a formula.
    fn add_formula(
        &self,
        out: &mut BTreeMap<String, f64>,
        formula: &str,
        mol: f64,
    ) -> Result<(), FermError> {
        let f =
            Formula::parse(formula, &self.elements).map_err(|e| FermError::Data(e.to_string()))?;
        for (sym, count) in f.composition() {
            *out.entry(sym.clone()).or_default() += f64::from(*count) * mol;
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ Parts of a lot

fn phase_of(record: &str) -> Phase {
    match record {
        GLUCOSE_RECORD | FRUCTOSE_RECORD | SUCROSE_RECORD | MALTOSE_RECORD | GLYCEROL_RECORD
        | SUCCINIC_RECORD | H2SO4_AQ_SPECIES => Phase::Aqueous,
        CO2_SPECIES | O2_SPECIES => Phase::Gas,
        CACO3_SPECIES | CASO4_SPECIES => Phase::Solid,
        _ => Phase::Liquid,
    }
}

/// A lot taken apart so that a process can change it and put it back.
#[derive(Debug, Clone, Default)]
pub struct Parts {
    comps: BTreeMap<(String, Phase), f64>,
    unid: Vec<UnidentifiedComposition>,
    pub starch_units: f64,
    starch_chains: f64,
    starch_q: f64,
}

impl Parts {
    pub fn of(lot: &OrganicLot) -> Self {
        let mut p = Self::default();
        p.add_lot(lot);
        p
    }

    pub fn add_lot(&mut self, lot: &OrganicLot) {
        for c in &lot.components {
            *self.comps.entry((c.record.clone(), c.phase)).or_default() += c.mol;
        }
        self.unid.extend(lot.unidentified.iter().cloned());
        for poly in lot.polymers.iter().filter(|p| p.record == STARCH_POLYMER) {
            let units = poly.units_mol();
            self.starch_units += units;
            if let Topology::Chains {
                chains: Measure::Known(c),
                dp_square_sum: Measure::Known(q),
            } = poly.topology
            {
                self.starch_chains += c;
                self.starch_q += q;
            } else {
                // A polymer of unknown length counts as native starch.
                self.starch_chains += units / 1500.0;
                self.starch_q += units * 1500.0;
            }
        }
    }

    /// Moles of a record in any phase.
    pub fn mol(&self, record: &str) -> f64 {
        self.comps
            .iter()
            .filter(|((r, _), _)| r == record)
            .map(|(_, v)| *v)
            .sum()
    }

    pub fn put(&mut self, record: &str, mol: f64) {
        let key = (record.to_owned(), phase_of(record));
        // Other phases of the record are removed: a process works on the
        // whole of it.
        self.comps.retain(|(r, _), _| r != record);
        if mol > 0.0 {
            self.comps.insert(key, mol);
        }
    }

    pub fn add(&mut self, record: &str, mol: f64) {
        let now = self.mol(record);
        self.put(record, now + mol);
    }

    pub fn water_mol(&self) -> f64 {
        self.mol(WATER_SPECIES)
    }

    pub fn unid_mass(&self, label: &str) -> f64 {
        self.unid
            .iter()
            .filter(|u| u.label == label)
            .map(|u| u.mass_kg)
            .sum()
    }

    pub fn push_unid(&mut self, u: UnidentifiedComposition) {
        self.unid.push(u);
    }

    /// Remove every unidentified part with this label and return its mass.
    pub fn take_unid(&mut self, label: &str) -> f64 {
        let mut kg = 0.0;
        self.unid.retain(|u| {
            if u.label == label {
                kg += u.mass_kg;
                false
            } else {
                true
            }
        });
        kg
    }

    pub fn starch_dp(&self) -> f64 {
        if self.starch_chains > 0.0 {
            self.starch_units / self.starch_chains
        } else {
            0.0
        }
    }

    /// Replace the starch by `units` mol of average length `dp` (one
    /// population).
    pub fn set_starch(&mut self, units: f64, dp: f64) {
        self.starch_units = units.max(0.0);
        if self.starch_units > 0.0 {
            self.starch_chains = self.starch_units / dp.max(1.0);
            self.starch_q = self.starch_units * dp.max(1.0);
        } else {
            self.starch_chains = 0.0;
            self.starch_q = 0.0;
        }
    }

    /// Add a population of starch (units, length).
    pub fn add_starch(&mut self, units: f64, dp: f64) {
        if units > 0.0 {
            self.starch_units += units;
            self.starch_chains += units / dp.max(1.0);
            self.starch_q += units * dp.max(1.0);
        }
    }

    pub fn into_lot(
        self,
        material: &str,
        origin: &str,
        t: &Tables,
    ) -> Result<OrganicLot, FermError> {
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
        let mut polymers = Vec::new();
        if self.starch_units > 1e-12 {
            let chains = self.starch_chains.min(self.starch_units);
            let q = self.starch_q.max(self.starch_units * (1.0 - 1e-9));
            // Q N >= n^2 within rounding.
            let q = q.max(self.starch_units * self.starch_units / chains);
            polymers.push(starch_polymer(self.starch_units, chains, q));
        }
        Ok(
            OrganicLot::new(material, origin, comps, unid, &t.ledger, &t.elements)?.with_polymers(
                polymers,
                &t.ledger,
                &t.elements,
            )?,
        )
    }
}

fn starch_polymer(units_mol: f64, chains: f64, q: f64) -> PolymerComponent {
    let mut units = BTreeMap::new();
    units.insert(ALPHA_UNIT.to_owned(), units_mol);
    PolymerComponent {
        record: STARCH_POLYMER.to_owned(),
        units,
        topology: Topology::Chains {
            chains: Measure::Known(chains),
            dp_square_sum: Measure::Known(q),
        },
        ends: Ends::default(),
        links: Vec::new(),
        bound_atoms: BTreeMap::new(),
    }
}

fn unid_elements(
    label: &str,
    els: BTreeMap<String, f64>,
    t: &Tables,
) -> Result<UnidentifiedComposition, FermError> {
    if els.is_empty() || els.values().all(|v| *v <= 1e-14) {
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

/// A lump of C, H, O, N of `kg` from mass percents.
fn chon(
    label: &str,
    kg: f64,
    c: f64,
    h: f64,
    o: f64,
    n: f64,
    t: &Tables,
) -> Result<UnidentifiedComposition, FermError> {
    let mut els = BTreeMap::new();
    for (sym, pct) in [("C", c), ("H", h), ("O", o), ("N", n)] {
        let mol = kg * pct / 100.0 / t.atomic_kg(sym)?;
        if mol > 0.0 {
            els.insert(sym.to_owned(), mol);
        }
    }
    unid_elements(label, els, t)
}

fn protein(label: &str, kg: f64, t: &Tables) -> Result<UnidentifiedComposition, FermError> {
    chon(label, kg, 52.5, 7.0, 24.0, 16.5, t)
}

fn remainder(kg: f64, t: &Tables) -> Result<Vec<UnidentifiedComposition>, FermError> {
    let r = &t.settings.crop.remainder;
    let ash = kg * r.ash_fraction;
    let mut out = vec![chon(
        REMAINDER_LABEL,
        kg - ash,
        r.c_wt,
        r.h_wt,
        r.o_wt,
        r.n_wt,
        t,
    )?];
    if ash > 0.0 {
        out.push(UnidentifiedComposition::from_unresolved_mass(
            ASH_LABEL, ash,
        )?);
    }
    Ok(out)
}

// ------------------------------------------------------------------ Content (read a lot)

/// Amounts of the substances a fermentation follows, mol (kg for the
/// unidentified parts).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub water: f64,
    pub glucose: f64,
    pub fructose: f64,
    pub sucrose: f64,
    pub maltose: f64,
    pub ethanol: f64,
    pub acetic: f64,
    pub glycerol: f64,
    pub succinic: f64,
    pub fusel: f64,
    pub acetaldehyde: f64,
    pub methanol: f64,
    pub h2so4: f64,
    pub starch_units: f64,
    pub starch_dp: f64,
    pub diastase_active_kg: f64,
    pub denatured_kg: f64,
    pub cells_kg: f64,
    pub tar_kg: f64,
}

impl Content {
    pub fn of(lot: &OrganicLot) -> Self {
        let p = Parts::of(lot);
        Self {
            water: p.mol(WATER_SPECIES),
            glucose: p.mol(GLUCOSE_RECORD),
            fructose: p.mol(FRUCTOSE_RECORD),
            sucrose: p.mol(SUCROSE_RECORD),
            maltose: p.mol(MALTOSE_RECORD),
            ethanol: p.mol(ETHANOL_RECORD),
            acetic: p.mol(ACETIC_ACID_RECORD),
            glycerol: p.mol(GLYCEROL_RECORD),
            succinic: p.mol(SUCCINIC_RECORD),
            fusel: p.mol(FUSEL_RECORD),
            acetaldehyde: p.mol(ACETALDEHYDE_RECORD),
            methanol: p.mol(METHANOL_RECORD),
            h2so4: p.mol(H2SO4_AQ_SPECIES),
            starch_units: p.starch_units,
            starch_dp: p.starch_dp(),
            diastase_active_kg: p.unid_mass(DIASTASE_LABEL),
            denatured_kg: p.unid_mass(DENATURED_LABEL),
            cells_kg: p.unid_mass(CELLS_LABEL),
            tar_kg: p.unid_mass(WOOD_TAR_LABEL),
        }
    }
}

/// Add the elements of `mol` moles of a formula to a map.
fn feed(
    map: &mut BTreeMap<String, f64>,
    formula: &str,
    mol: f64,
    t: &Tables,
) -> Result<(), FermError> {
    t.add_formula(map, formula, mol)
}

fn check_charge(kg: f64, t: &Tables) -> Result<(), FermError> {
    let r = &t.settings.ranges;
    require(
        kg.is_finite() && kg >= r.charge_kg[0] && kg <= r.charge_kg[1],
        "charge_out_of_range",
    )
}

fn check_water(kg: f64, t: &Tables) -> Result<(), FermError> {
    let r = &t.settings.ranges;
    require(
        kg.is_finite() && kg >= r.water_kg[0] && kg <= r.water_kg[1],
        "water_out_of_range",
    )
}

fn check_temperature(k: f64, t: &Tables) -> Result<(), FermError> {
    let r = &t.settings.ranges;
    require(
        k.is_finite() && k >= r.temperature_k[0] && k <= r.temperature_k[1],
        "temperature_out_of_range",
    )
}

fn check_hours(h: f64, t: &Tables) -> Result<(), FermError> {
    let r = &t.settings.ranges;
    require(
        h.is_finite() && h >= r.hours[0] && h <= r.hours[1],
        "hours_out_of_range",
    )
}

pub fn take_kg(
    source: &OrganicLot,
    kg: f64,
    t: &Tables,
) -> Result<(OrganicLot, Option<OrganicLot>), FermError> {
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

pub const FERM_LIQUIDS: [&str; 8] = [
    JUICE_RECORD,
    MASH_RECORD,
    BEER_RECORD,
    VINEGAR_RECORD,
    STILLAGE_RECORD,
    WOOD_SPIRIT_RECORD,
    PYROLIGNEOUS_RECORD,
    SPIRIT_RECORD,
];

/// Pour `taken` onto `onto`: a lot of the same material joins it; two
/// liquids mix and the result keeps the material of the vessel's lot.
pub fn pour_onto(
    onto: Option<&OrganicLot>,
    taken: OrganicLot,
    t: &Tables,
) -> Result<OrganicLot, FermError> {
    let Some(onto) = onto else {
        return Ok(taken);
    };
    if onto.material == taken.material {
        return Ok(onto.merged(&taken, &t.ledger, &t.elements)?);
    }
    require(
        FERM_LIQUIDS.contains(&onto.material.as_str())
            && FERM_LIQUIDS.contains(&taken.material.as_str()),
        "pour",
    )?;
    let mut other = taken;
    other.material = onto.material.clone();
    Ok(onto.merged(&other, &t.ledger, &t.elements)?)
}

/// Total elements of lots, mol.
pub fn totals(lots: &[&OrganicLot], t: &Tables) -> Result<BTreeMap<String, f64>, FermError> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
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
    fed: &BTreeMap<String, f64>,
    outputs: &[&OrganicLot],
    t: &Tables,
) -> Result<(), FermError> {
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
            return Err(FermError::Organic(format!(
                "element {el}: before {a} mol, after {b} mol"
            )));
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ Lot constructors

fn starchy_lot(
    material: &str,
    kg: f64,
    starch: f64,
    moisture: f64,
    diastase: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, FermError> {
    check_charge(kg, t)?;
    let r = &t.settings.crop.remainder;
    let mut p = Parts::default();
    p.set_starch(kg * starch / t.mm.unit, r.native_starch_dp);
    p.put(WATER_SPECIES, kg * moisture / t.mm.water);
    if diastase > 0.0 {
        p.push_unid(protein(DIASTASE_LABEL, kg * diastase, t)?);
    }
    for u in remainder(kg * (1.0 - starch - moisture - diastase), t)? {
        p.push_unid(u);
    }
    p.into_lot(material, origin, t)
}

/// Starchy grain (invented crop), fresh composition of `settings.crop.grain`.
pub fn grain_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, FermError> {
    let g = &t.settings.crop.grain;
    starchy_lot(GRAIN_RECORD, kg, g.starch, g.moisture, 0.0, origin, t)
}

/// Malted grain: the same starch share, diastase kept as a protein part.
pub fn malt_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, FermError> {
    let m = &t.settings.crop.malt;
    starchy_lot(MALT_RECORD, kg, m.starch, m.moisture, m.diastase, origin, t)
}

/// Starch tuber (invented crop).
pub fn tuber_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, FermError> {
    let g = &t.settings.crop.tuber;
    starchy_lot(TUBER_RECORD, kg, g.starch, g.moisture, 0.0, origin, t)
}

/// Sugar root (invented crop): sucrose dissolved in its own water.
pub fn root_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, FermError> {
    check_charge(kg, t)?;
    let r = &t.settings.crop.root;
    let mut p = Parts::default();
    p.put(SUCROSE_RECORD, kg * r.sucrose / t.mm.disaccharide);
    p.put(WATER_SPECIES, kg * r.moisture / t.mm.water);
    for u in remainder(kg * (1.0 - r.sucrose - r.moisture), t)? {
        p.push_unid(u);
    }
    p.into_lot(ROOT_RECORD, origin, t)
}

/// Crude methanol of wood distillation, a reagent that can be mixed in by
/// mistake.
pub fn wood_spirit_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, FermError> {
    check_charge(kg, t)?;
    let mut p = Parts::default();
    p.put(METHANOL_RECORD, kg / t.mm.methanol);
    p.into_lot(WOOD_SPIRIT_RECORD, origin, t)
}

/// Crude wood vinegar (pyroligneous acid): acetic acid and methanol in
/// water, with the wood tar that stops acetic bacteria.
pub fn wood_vinegar_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, FermError> {
    check_charge(kg, t)?;
    let w = &t.settings.bench.wood_vinegar;
    let mut p = Parts::default();
    p.put(ACETIC_ACID_RECORD, kg * w.acetic / t.mm.acetic);
    p.put(METHANOL_RECORD, kg * w.methanol / t.mm.methanol);
    p.put(
        WATER_SPECIES,
        kg * (1.0 - w.acetic - w.methanol - w.tar) / t.mm.water,
    );
    p.push_unid(chon(WOOD_TAR_LABEL, kg * w.tar, 72.0, 6.5, 21.5, 0.0, t)?);
    p.into_lot(PYROLIGNEOUS_RECORD, origin, t)
}

// ------------------------------------------------------------------ Curves

fn interp(table: &[[f64; 2]], x: f64) -> f64 {
    let first = table[0];
    let last = table[table.len() - 1];
    if x <= first[0] {
        return first[1];
    }
    if x >= last[0] {
        return last[1];
    }
    let i = table
        .partition_point(|p| p[0] <= x)
        .clamp(1, table.len() - 1);
    let (a, b) = (table[i - 1], table[i]);
    a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
}

/// Decay rate (1/h) from the share of an enzyme left after one hour.
fn decay_rate(per_hour: f64) -> f64 {
    if per_hour <= 1e-12 {
        60.0
    } else {
        -per_hour.ln()
    }
}

fn add_water_fed(
    fed: &mut BTreeMap<String, f64>,
    water_kg: f64,
    t: &Tables,
) -> Result<f64, FermError> {
    let mol = water_kg / t.mm.water;
    feed(fed, "H2O", mol, t)?;
    Ok(mol)
}

// ------------------------------------------------------------------ 1. Juice

#[derive(Debug, Clone, PartialEq)]
pub struct JuiceResult {
    pub juice: OrganicLot,
    pub pulp: OrganicLot,
    pub fed_reagent_elements: BTreeMap<String, f64>,
    /// Share of the sucrose that went into the juice.
    pub sucrose_recovery: f64,
}

/// Press (or diffuse) the sugar root, with `water_kg` of water added. The
/// pulp keeps a fixed weight of liquor of the juice's strength, so more
/// water washes more sucrose out.
pub fn extract_juice(
    roots: &OrganicLot,
    kg: f64,
    water_kg: f64,
    t: &Tables,
) -> Result<JuiceResult, FermError> {
    require(roots.material == ROOT_RECORD, "wrong_material")?;
    check_charge(kg, t)?;
    check_water(water_kg, t)?;
    let (taken, _) = take_kg(roots, kg, t)?;
    let mut fed = BTreeMap::new();
    let added = add_water_fed(&mut fed, water_kg, t)?;
    let mut p = Parts::of(&taken);
    let water_mol = p.water_mol() + added;
    let sucrose = p.mol(SUCROSE_RECORD);
    let pulp_solids_kg: f64 = p.unid.iter().map(|u| u.mass_kg).sum();
    let keep_mol = pulp_solids_kg * t.settings.juice.pulp_water_per_kg / t.mm.water;
    require(keep_mol < water_mol * 0.999, "too_dry")?;
    let share = keep_mol / water_mol;

    let mut juice = Parts::default();
    juice.put(WATER_SPECIES, water_mol - keep_mol);
    juice.put(SUCROSE_RECORD, sucrose * (1.0 - share));
    let mut pulp = Parts::default();
    pulp.put(WATER_SPECIES, keep_mol);
    pulp.put(SUCROSE_RECORD, sucrose * share);
    pulp.unid = std::mem::take(&mut p.unid);
    let juice = juice.into_lot(JUICE_RECORD, "ferm1:juice", t)?;
    let pulp = pulp.into_lot(PULP_RECORD, "ferm1:pulp", t)?;
    audit(&[&taken], &fed, &[&juice, &pulp], t)?;
    Ok(JuiceResult {
        juice,
        pulp,
        fed_reagent_elements: fed,
        sucrose_recovery: 1.0 - share,
    })
}

// ------------------------------------------------------------------ 2. Malt saccharification

#[derive(Debug, Clone, PartialEq)]
pub struct MashResult {
    pub mash: OrganicLot,
    pub fed_reagent_elements: BTreeMap<String, f64>,
    pub maltose_mol: f64,
    /// Share of the starch that was gelatinised by the liquefying heat.
    pub gelatinised: f64,
    /// Share of the gelatinised starch turned to maltose.
    pub converted: f64,
    pub diastase_active_kg: f64,
}

/// Cook a starch crop with malt and rest it: liquefaction at `liquefy_k`, then
/// saccharification at `rest_k` for `rest_hours`. Diastase that meets more
/// than about 63 C is lost for good.
#[allow(clippy::too_many_arguments)]
pub fn saccharify_malt(
    base: &OrganicLot,
    base_kg: f64,
    malt: &OrganicLot,
    malt_kg: f64,
    water_kg: f64,
    liquefy_k: f64,
    rest_k: f64,
    rest_hours: f64,
    t: &Tables,
) -> Result<MashResult, FermError> {
    require(
        [GRAIN_RECORD, TUBER_RECORD, MALT_RECORD].contains(&base.material.as_str()),
        "wrong_material",
    )?;
    require(malt.material == MALT_RECORD, "wrong_material")?;
    check_charge(base_kg, t)?;
    check_charge(malt_kg, t)?;
    check_water(water_kg, t)?;
    check_temperature(liquefy_k, t)?;
    check_temperature(rest_k, t)?;
    check_hours(rest_hours, t)?;
    let s = &t.settings.mash;
    let (taken_base, _) = take_kg(base, base_kg, t)?;
    let (taken_malt, _) = take_kg(malt, malt_kg, t)?;
    let mut fed = BTreeMap::new();
    let added = add_water_fed(&mut fed, water_kg, t)?;
    let mut p = Parts::of(&taken_base);
    p.add_lot(&taken_malt);
    p.add(WATER_SPECIES, added);
    let starch_units = p.starch_units;
    let starch_kg = starch_units * t.mm.unit;
    require(starch_kg > 1e-9, "wrong_material")?;
    require(
        p.water_mol() * t.mm.water >= s.min_water_per_starch * starch_kg,
        "too_thick",
    )?;

    let gel =
        ((liquefy_k - s.gelatinise_k[0]) / (s.gelatinise_k[1] - s.gelatinise_k[0])).clamp(0.0, 1.0);
    let c_of = |k: f64| k - 273.15;
    let surv_l = interp(&s.diastase_survival_c, c_of(liquefy_k)).powf(s.liquefy_hours);
    let lam = decay_rate(interp(&t.settings.mash.diastase_survival_c, c_of(rest_k)));
    let effective_hours = if lam < 1e-9 {
        rest_hours
    } else {
        (1.0 - (-lam * rest_hours).exp()) / lam
    };
    let activity = interp(&s.saccharifying_activity_c, c_of(rest_k));
    let d_total = p.take_unid(DIASTASE_LABEL);
    let denatured_before = p.take_unid(DENATURED_LABEL);
    let d_after_liquefy = d_total * surv_l;
    let d_final = d_after_liquefy * (-lam * rest_hours).exp();
    let f_max = t.sourced.enzymes.diastase[6];
    let x = f_max
        * (1.0
            - (-s.saccharify_rate * (d_after_liquefy / starch_kg) * activity * effective_hours)
                .exp());

    let u_native = starch_units * (1.0 - gel);
    let u_gel = starch_units * gel;
    let maltose = x * u_gel / 2.0;
    let dp_native = t.settings.crop.remainder.native_starch_dp;
    let dp_gel = s.liquefied_dp + (s.leftover_dextrin_dp - s.liquefied_dp) * (x / f_max);
    p.set_starch(0.0, 1.0);
    p.add_starch(u_native, dp_native);
    p.add_starch(u_gel * (1.0 - x), dp_gel);
    p.add(MALTOSE_RECORD, maltose);
    p.add(WATER_SPECIES, -maltose);
    require(p.water_mol() > 0.0, "too_dry")?;
    let protein_kg = d_total + denatured_before;
    if d_final > 0.0 {
        p.push_unid(protein(DIASTASE_LABEL, d_final, t)?);
    }
    if protein_kg - d_final > 0.0 {
        p.push_unid(protein(DENATURED_LABEL, protein_kg - d_final, t)?);
    }
    let mash = p.into_lot(MASH_RECORD, "ferm1:malt_mash", t)?;
    audit(&[&taken_base, &taken_malt], &fed, &[&mash], t)?;
    Ok(MashResult {
        mash,
        fed_reagent_elements: fed,
        maltose_mol: maltose,
        gelatinised: gel,
        converted: x,
        diastase_active_kg: d_final,
    })
}

// ------------------------------------------------------------------ 3. Acid saccharification

#[derive(Debug, Clone, PartialEq)]
pub struct AcidResult {
    pub mash: OrganicLot,
    /// Calcium sulfate and spare chalk, if any.
    pub sludge: Option<OrganicLot>,
    pub gas: Option<OrganicLot>,
    pub fed_reagent_elements: BTreeMap<String, f64>,
    pub glucose_mol: f64,
    /// Parts of starch for 100 parts of glucose (theory 90).
    pub starch_per_100_glucose: f64,
    pub converted: f64,
}

/// Cook a starch crop with dilute sulfuric acid under pressure and neutralise
/// with chalk. Glucose is what the starch gives; part is lost to reversion
/// (short dextrin) and to degradation products.
#[allow(clippy::too_many_arguments)]
pub fn saccharify_acid(
    source: &OrganicLot,
    kg: f64,
    h2so4_kg: f64,
    water_kg: f64,
    temperature_k: f64,
    hours: f64,
    caco3_kg: f64,
    t: &Tables,
) -> Result<AcidResult, FermError> {
    require(
        [GRAIN_RECORD, TUBER_RECORD, MALT_RECORD].contains(&source.material.as_str()),
        "wrong_material",
    )?;
    check_charge(kg, t)?;
    check_water(water_kg, t)?;
    check_hours(hours, t)?;
    require(
        h2so4_kg.is_finite() && h2so4_kg >= 0.0 && caco3_kg.is_finite() && caco3_kg >= 0.0,
        "charge_out_of_range",
    )?;
    let a = &t.settings.acid;
    require(
        temperature_k >= a.temperature_k[0] && temperature_k <= a.temperature_k[1],
        "temperature_out_of_range",
    )?;
    let (taken, _) = take_kg(source, kg, t)?;
    let mut fed = BTreeMap::new();
    let added = add_water_fed(&mut fed, water_kg, t)?;
    let acid_mol = h2so4_kg / t.mm.h2so4;
    feed(&mut fed, "H2SO4", acid_mol, t)?;
    let chalk_mol = caco3_kg / t.mm.caco3;
    feed(&mut fed, "CaCO3", chalk_mol, t)?;
    let mut p = Parts::of(&taken);
    p.add(WATER_SPECIES, added);
    let units = p.starch_units;
    require(units * t.mm.unit > 1e-9, "wrong_material")?;
    let liquid_kg = p.water_mol() * t.mm.water + h2so4_kg;
    let acid_fraction = h2so4_kg / liquid_kg;
    let arrhenius = (-a.activation_j_per_mol / R_GAS
        * (1.0 / temperature_k - 1.0 / a.reference_temperature_k))
        .exp();
    let k = a.rate_per_h * acid_fraction / a.reference_acid_fraction * arrhenius;
    let converted = 1.0 - (-k * hours).exp();
    let degraded_share = 1.0 - (-a.degradation_per_h * arrhenius * hours).exp();
    let uc = units * converted;
    let reverted = uc * a.reversion_fraction;
    let degraded = (uc - reverted) * degraded_share;
    let glucose = uc - reverted - degraded;
    require(p.water_mol() >= glucose, "too_dry")?;

    let native_dp = p.starch_dp().max(1.0);
    p.set_starch(0.0, 1.0);
    p.add_starch(units - uc, native_dp);
    p.add_starch(reverted, a.reversion_dp);
    p.add(GLUCOSE_RECORD, glucose);
    p.add(WATER_SPECIES, -glucose);
    if degraded > 0.0 {
        let mut els = BTreeMap::new();
        t.add_formula(&mut els, "C6H10O5", degraded)?;
        p.push_unid(unid_elements(DEGRADED_LABEL, els, t)?);
    }
    let xi = acid_mol.min(chalk_mol);
    p.add(H2SO4_AQ_SPECIES, acid_mol - xi);
    p.add(WATER_SPECIES, xi);
    let mut sludge = Parts::default();
    sludge.put(CASO4_SPECIES, xi);
    sludge.put(CACO3_SPECIES, chalk_mol - xi);
    let mut gas = Parts::default();
    gas.put(CO2_SPECIES, xi);
    let mash = p.into_lot(MASH_RECORD, "ferm1:acid_mash", t)?;
    let sludge = if chalk_mol > 1e-12 {
        Some(sludge.into_lot(SLUDGE_RECORD, "ferm1:sludge", t)?)
    } else {
        None
    };
    let gas = if xi > 1e-12 {
        Some(gas.into_lot(GAS_RECORD, "ferm1:neutralisation_gas", t)?)
    } else {
        None
    };
    let mut outputs: Vec<&OrganicLot> = vec![&mash];
    outputs.extend(sludge.iter());
    outputs.extend(gas.iter());
    audit(&[&taken], &fed, &outputs, t)?;
    let ratio = if glucose > 0.0 {
        uc * t.mm.unit / (glucose * t.mm.hexose) * 100.0
    } else {
        0.0
    };
    Ok(AcidResult {
        mash,
        sludge,
        gas,
        fed_reagent_elements: fed,
        glucose_mol: glucose,
        starch_per_100_glucose: ratio,
        converted,
    })
}

// ------------------------------------------------------------------ 4. Alcoholic fermentation

/// The yeast strains of the bench (the names are in the game texts; what a
/// strain can do is for the player to find out).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strain {
    Brewing1,
    Brewing2Cold,
    WildMonosaccharide,
}

impl Strain {
    pub fn settings(self, t: &Tables) -> &data::StrainSettings {
        let s = &t.settings.strain;
        match self {
            Self::Brewing1 => &s.brewing_1,
            Self::Brewing2Cold => &s.brewing_2_cold,
            Self::WildMonosaccharide => &s.wild_monosaccharide,
        }
    }
}

/// Relative speed of the strain at a temperature (1 at its optimum): Slator's
/// temperature coefficients below the optimum, a straight fall to zero at the
/// temperature where the zymase stops (41 C for the standard strain).
pub fn activity(strain: Strain, temperature_k: f64, t: &Tables) -> f64 {
    let st = strain.settings(t);
    if temperature_k >= st.t_kill_k {
        return 0.0;
    }
    if temperature_k >= st.t_opt_k {
        return ((st.t_kill_k - temperature_k) / (st.t_kill_k - st.t_opt_k)).clamp(0.0, 1.0);
    }
    let q = &t.sourced.fermentation.slator_q10;
    let (q_low, c_low, q_high, c_high) = (q[0], q[1], q[2], q[3]);
    let q10_at = |kelvin: f64| -> f64 {
        let c = kelvin - 273.15;
        if c <= c_low {
            q_low
        } else if c >= c_high {
            q_high
        } else {
            q_low + (q_high - q_low) * (c - c_low) / (c_high - c_low)
        }
    };
    let steps = 200;
    let h = (st.t_opt_k - temperature_k) / f64::from(steps);
    let mut integral = 0.0;
    for i in 0..steps {
        let mid = temperature_k + (f64::from(i) + 0.5) * h;
        integral += q10_at(mid).ln() * st.cold_q10_factor / 10.0 * h;
    }
    (-integral).exp().max(t.settings.ferment.min_activity)
}

/// What Pasteur's balance gives for one mole of hexose fermented, mol.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    pub ethanol: f64,
    pub co2: f64,
    pub glycerol: f64,
    pub succinic: f64,
    pub fusel: f64,
    /// Carbon of the yeast cells and extract (cells are CH1.8O0.5).
    pub cell_carbon: f64,
    /// Water made (positive) or used (negative).
    pub water: f64,
}

/// The split of one mole of hexose into ethanol, carbon dioxide, glycerol,
/// succinic acid, fusel oil, cells and water: glycerol, succinic acid, cells
/// and fusel oil from the measured shares, ethanol, carbon dioxide and water
/// from the carbon, hydrogen and oxygen balances.
pub fn pasteur_split(temperature_k: f64, t: &Tables) -> Result<Split, FermError> {
    let p = &t.sourced.fermentation.pasteur;
    let f = &t.settings.ferment;
    let mm = &t.mm;
    let g = p[3] / p[0] * mm.hexose / mm.glycerol;
    let s = p[4] / p[0] * mm.hexose / mm.succinic;
    let cell_mass = mm.hexose * p[5] / p[0];
    let cell_per_c = t.atomic_kg("C")?
        + f.cell_h_per_c * t.atomic_kg("H")?
        + f.cell_o_per_c * t.atomic_kg("O")?;
    let b = cell_mass / cell_per_c;
    let share = (f.fusel_ethanol_fraction
        * (1.0 + f.fusel_per_kelvin * (temperature_k - f.fusel_reference_k)))
        .clamp(p[6], p[7]);
    let rho = share * mm.ethanol / mm.fusel;
    let a = 6.0 - 3.0 * g - 4.0 * s - b;
    let bo = 6.0 - 3.0 * g - 4.0 * s - f.cell_o_per_c * b;
    let ch = 12.0 - 8.0 * g - 6.0 * s - f.cell_h_per_c * b;
    let e = (ch - 2.0 * bo + 4.0 * a) / (12.0 + 30.0 * rho);
    let c = a - (2.0 + 5.0 * rho) * e;
    let w = bo - (1.0 + rho) * e - 2.0 * c;
    require(e > 0.0 && c > 0.0, "balance")?;
    Ok(Split {
        ethanol: e,
        co2: c,
        glycerol: g,
        succinic: s,
        fusel: rho * e,
        cell_carbon: b,
        water: w,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fermentation {
    pub beer: OrganicLot,
    pub gas: OrganicLot,
    pub fed_reagent_elements: BTreeMap<String, f64>,
    /// Hexose fermented, mol.
    pub hexose_mol: f64,
    /// Heat given off (Bouffard's 23.5 kcal per mole of glucose), kJ.
    pub heat_kj: f64,
    /// Ethanol mass fraction of the beer's liquid at the end.
    pub ethanol_fraction: f64,
    /// True if the ethanol the strain stands rose to its limit and the yeast
    /// stopped with sugar left.
    pub stopped_by_alcohol: bool,
}

fn liquid_mass_kg(p: &Parts, t: &Tables) -> f64 {
    let mut kg = 0.0;
    for ((record, _), mol) in &p.comps {
        let mass = match record.as_str() {
            WATER_SPECIES => t.mm.water,
            GLUCOSE_RECORD | FRUCTOSE_RECORD => t.mm.hexose,
            SUCROSE_RECORD | MALTOSE_RECORD => t.mm.disaccharide,
            ETHANOL_RECORD => t.mm.ethanol,
            GLYCEROL_RECORD => t.mm.glycerol,
            SUCCINIC_RECORD => t.mm.succinic,
            FUSEL_RECORD => t.mm.fusel,
            ACETIC_ACID_RECORD => t.mm.acetic,
            METHANOL_RECORD => t.mm.methanol,
            ACETALDEHYDE_RECORD => t.mm.acetaldehyde,
            H2SO4_AQ_SPECIES => t.mm.h2so4,
            _ => 0.0,
        };
        kg += mass * mol;
    }
    kg + p.starch_units * t.mm.unit
}

/// Ferment a must or mash with a yeast strain at a controlled temperature.
pub fn ferment_alcohol(
    must: &OrganicLot,
    kg: f64,
    strain: Strain,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Fermentation, FermError> {
    require(
        [JUICE_RECORD, MASH_RECORD, BEER_RECORD].contains(&must.material.as_str()),
        "wrong_material",
    )?;
    check_charge(kg, t)?;
    check_temperature(temperature_k, t)?;
    check_hours(hours, t)?;
    let (taken, _) = take_kg(must, kg, t)?;
    let st = strain.settings(t);
    let f = &t.settings.ferment;
    let mm = &t.mm;
    let mut p = Parts::of(&taken);
    let split = pasteur_split(temperature_k, t)?;
    let act = activity(strain, temperature_k, t);

    let mut glc = p.mol(GLUCOSE_RECORD);
    let mut fru = p.mol(FRUCTOSE_RECORD);
    let mut suc = p.mol(SUCROSE_RECORD);
    let mut mal = p.mol(MALTOSE_RECORD);
    let mut dex = p.starch_units;
    let dex_dp = p.starch_dp();
    let start_ethanol_kg = p.mol(ETHANOL_RECORD) * mm.ethanol;
    let m0 = liquid_mass_kg(&p, t);
    let mut diastase = p.take_unid(DIASTASE_LABEL);
    let denatured = p.take_unid(DENATURED_LABEL);
    let diastase_start = diastase;
    let a_dex = interp(
        &t.settings.mash.saccharifying_activity_c,
        temperature_k - 273.15,
    );
    let surv_h = interp(&t.settings.mash.diastase_survival_c, temperature_k - 273.15);

    let mut hexose = 0.0;
    let mut hydrolysis_water = 0.0;
    let mut elapsed = 0.0;
    let mut last_inhibition = 1.0;
    while elapsed < hours - 1e-12 {
        let dt = f.dt_hours.min(hours - elapsed);
        elapsed += dt;
        let ethanol_kg = start_ethanol_kg + split.ethanol * hexose * mm.ethanol;
        let liquid_kg = m0 - split.co2 * hexose * mm.co2;
        let fraction = ethanol_kg / liquid_kg;
        let inhibition = (1.0 - (fraction / st.tolerance).powf(f.inhibition_exponent)).max(0.0);
        last_inhibition = inhibition;
        let sugar_g =
            (glc * mm.hexose + fru * mm.hexose + suc * mm.disaccharide + mal * mm.disaccharide)
                * 1000.0;
        let c_gl = sugar_g / liquid_kg;
        let sat = c_gl / (c_gl + f.half_saturation_g_per_l);
        let base = f.k_opt_per_h * st.rate_scale * act * inhibition * sat * dt;
        let step = |pool: f64, rel: f64, usable: bool| -> f64 {
            if usable {
                pool * (1.0 - (-base * rel).exp())
            } else {
                0.0
            }
        };
        let x_glc = step(glc, 1.0, st.glucose);
        let x_fru = step(fru, f.fructose_rel, st.fructose);
        let x_suc = step(suc, f.sucrose_rel, st.sucrose);
        let x_mal = step(mal, f.maltose_rel, st.maltose);
        glc -= x_glc;
        fru -= x_fru;
        suc -= x_suc;
        mal -= x_mal;
        hexose += x_glc + x_fru + 2.0 * (x_suc + x_mal);
        hydrolysis_water += x_suc + x_mal;
        // Diastase left in the mash goes on turning dextrin into maltose.
        if diastase > 1e-12 && dex > 1e-12 {
            let dex_kg = dex * mm.unit;
            let conv = dex
                * (1.0
                    - (-t.settings.mash.dextrin_in_ferment_rate
                        * (diastase / dex_kg)
                        * a_dex
                        * dt)
                        .exp());
            dex -= conv;
            mal += conv / 2.0;
            hydrolysis_water += conv / 2.0;
            diastase *= surv_h.powf(dt);
        }
    }
    // The yeast has stopped when the alcohol holds it at under 2 % of its
    // free speed with fermentable sugar still there.
    let stopped = last_inhibition < 0.02
        && ((glc * st.glucose as u8 as f64)
            + (fru * st.fructose as u8 as f64)
            + (suc * st.sucrose as u8 as f64)
            + (mal * st.maltose as u8 as f64))
            > 1e-9;
    require(
        p.water_mol() + split.water * hexose - hydrolysis_water > 0.0,
        "too_dry",
    )?;

    // The loss of ethanol with the gas.
    let ethanol_made = split.ethanol * hexose;
    let ethanol_lost = ethanol_made * f.co2_ethanol_loss_fraction;
    p.put(GLUCOSE_RECORD, glc);
    p.put(FRUCTOSE_RECORD, fru);
    p.put(SUCROSE_RECORD, suc);
    p.put(MALTOSE_RECORD, mal);
    p.set_starch(dex, if dex_dp > 0.0 { dex_dp } else { 1.0 });
    p.add(WATER_SPECIES, split.water * hexose - hydrolysis_water);
    p.add(ETHANOL_RECORD, ethanol_made - ethanol_lost);
    p.add(GLYCEROL_RECORD, split.glycerol * hexose);
    p.add(SUCCINIC_RECORD, split.succinic * hexose);
    p.add(FUSEL_RECORD, split.fusel * hexose);
    let cell_c = split.cell_carbon * hexose;
    if cell_c > 0.0 {
        let mut els = BTreeMap::new();
        els.insert("C".to_owned(), cell_c);
        els.insert("H".to_owned(), cell_c * f.cell_h_per_c);
        els.insert("O".to_owned(), cell_c * f.cell_o_per_c);
        p.push_unid(unid_elements(CELLS_LABEL, els, t)?);
    }
    let protein_total = denatured + diastase_start;
    if diastase > 0.0 {
        p.push_unid(protein(DIASTASE_LABEL, diastase, t)?);
    }
    if protein_total - diastase > 1e-15 {
        p.push_unid(protein(DENATURED_LABEL, protein_total - diastase, t)?);
    }
    let mut gas = Parts::default();
    gas.put(CO2_SPECIES, split.co2 * hexose);
    if ethanol_lost > 0.0 {
        gas.comps
            .insert((ETHANOL_RECORD.to_owned(), Phase::Gas), ethanol_lost);
    }
    let ethanol_fraction = {
        let e_kg = p.mol(ETHANOL_RECORD) * mm.ethanol;
        let liquid = liquid_mass_kg(&p, t);
        e_kg / liquid
    };
    let beer = p.into_lot(BEER_RECORD, "ferm1:beer", t)?;
    let gas = gas.into_lot(GAS_RECORD, "ferm1:fermentation_gas", t)?;
    let fed = BTreeMap::new();
    audit(&[&taken], &fed, &[&beer, &gas], t)?;
    let heat_kj = hexose * t.sourced.fermentation.pasteur[8] * t.settings.analysis.heat_kj_per_kcal;
    Ok(Fermentation {
        beer,
        gas,
        fed_reagent_elements: fed,
        hexose_mol: hexose,
        heat_kj,
        ethanol_fraction,
        stopped_by_alcohol: stopped,
    })
}

// ------------------------------------------------------------------ 5. Acetic fermentation

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AceticStrain {
    SlowCask,
    FastTower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AceticMethod {
    /// Orleans: wooden casks, slow, little loss.
    Cask,
    /// Schutzenbach: a tower of shavings, fast, about 6 % lost.
    Tower,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Acetification {
    pub vinegar: OrganicLot,
    pub gas: OrganicLot,
    pub fed_reagent_elements: BTreeMap<String, f64>,
    /// Share of the ethanol that was oxidised.
    pub converted: f64,
    /// Acetic acid mass fraction at the end.
    pub acid_fraction: f64,
    /// True when wood tar stopped the bacteria.
    pub poisoned: bool,
}

fn acetic_activity(strain: &data::AceticStrain, temperature_k: f64, width_k: f64) -> f64 {
    if temperature_k >= strain.t_max_k {
        return 0.0;
    }
    if temperature_k >= strain.t_opt_k {
        let x = (temperature_k - strain.t_opt_k) / (strain.t_max_k - strain.t_opt_k);
        return (1.0 - x * x).max(0.0);
    }
    let x = (strain.t_opt_k - temperature_k) / width_k;
    (1.0 - x * x).max(0.0)
}

/// Oxidise the ethanol of a liquor to acetic acid with air. Wood tar in the
/// liquor stops the bacteria; ethanol above about 10 % slows them and above
/// 14 % stops them; so does acid near the strain's limit.
pub fn ferment_acetic(
    liquor: &OrganicLot,
    kg: f64,
    strain: AceticStrain,
    method: AceticMethod,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<Acetification, FermError> {
    require(
        [
            BEER_RECORD,
            VINEGAR_RECORD,
            STILLAGE_RECORD,
            PYROLIGNEOUS_RECORD,
            SPIRIT_RECORD,
        ]
        .contains(&liquor.material.as_str()),
        "wrong_material",
    )?;
    check_charge(kg, t)?;
    check_temperature(temperature_k, t)?;
    check_hours(hours, t)?;
    let (taken, _) = take_kg(liquor, kg, t)?;
    let a = &t.settings.acetic;
    let mm = &t.mm;
    let (sset, mset) = (
        match strain {
            AceticStrain::SlowCask => &a.slow_cask,
            AceticStrain::FastTower => &a.fast_tower,
        },
        match method {
            AceticMethod::Cask => &a.method_cask,
            AceticMethod::Tower => &a.method_tower,
        },
    );
    let mut p = Parts::of(&taken);
    let total_kg = t.mass_kg(&taken)?;
    let poisoned = p.unid_mass(WOOD_TAR_LABEL) / total_kg > a.tar_limit_fraction;
    let act = if poisoned {
        0.0
    } else {
        acetic_activity(sset, temperature_k, a.cool_width_k)
    };
    let mut ethanol = p.mol(ETHANOL_RECORD);
    let ethanol_start = ethanol;
    let mut acid_kg = p.mol(ACETIC_ACID_RECORD) * mm.acetic;
    let mut consumed = 0.0;
    let mut elapsed = 0.0;
    let k = sset.rate_per_h * mset.rate_multiplier;
    while elapsed < hours - 1e-12 {
        let dt = a.dt_hours.min(hours - elapsed);
        elapsed += dt;
        let w_e = ethanol * mm.ethanol / total_kg;
        let ethanol_factor = if w_e <= a.soft_ethanol_fraction {
            1.0
        } else if w_e >= a.hard_ethanol_fraction {
            0.0
        } else {
            (a.hard_ethanol_fraction - w_e) / (a.hard_ethanol_fraction - a.soft_ethanol_fraction)
        };
        let w_a = acid_kg / total_kg;
        let acid_factor = (1.0 - (w_a / sset.acid_max).powi(2)).max(0.0);
        let x = ethanol * (1.0 - (-k * act * ethanol_factor * acid_factor * dt).exp());
        ethanol -= x;
        consumed += x;
        acid_kg += x * (1.0 - mset.loss_fraction) * mm.acetic;
    }
    let to_acid = consumed * (1.0 - mset.loss_fraction);
    let to_aldehyde = consumed * mset.loss_fraction;
    let mut fed = BTreeMap::new();
    feed(&mut fed, "O2", to_acid + 0.5 * to_aldehyde, t)?;
    p.put(ETHANOL_RECORD, ethanol);
    p.add(ACETIC_ACID_RECORD, to_acid);
    p.add(WATER_SPECIES, consumed);
    let mut gas = Parts::default();
    gas.comps
        .insert((ACETALDEHYDE_RECORD.to_owned(), Phase::Gas), to_aldehyde);
    let vinegar = p.into_lot(VINEGAR_RECORD, "ferm1:vinegar", t)?;
    let gas = gas.into_lot(GAS_RECORD, "ferm1:acetic_gas", t)?;
    audit(&[&taken], &fed, &[&vinegar, &gas], t)?;
    let c = Content::of(&vinegar);
    Ok(Acetification {
        acid_fraction: c.acetic * mm.acetic / t.mass_kg(&vinegar)?,
        vinegar,
        gas,
        fed_reagent_elements: fed,
        converted: if ethanol_start > 0.0 {
            consumed / ethanol_start
        } else {
            0.0
        },
        poisoned,
    })
}

// ------------------------------------------------------------------ 6. Beer still

#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    /// Ethanol and water only, ready for the ORG1c still.
    pub spirit: OrganicLot,
    pub stillage: OrganicLot,
    /// Ethanol mass fraction of the spirit.
    pub strength: f64,
}

fn still_err(e: crate::organic_still::StillError) -> FermError {
    FermError::Data(e.to_string())
}

/// Drive the alcohol out of a fermented mash in a pot still of one stage
/// (Rayleigh's equation on the measured equilibrium) until the pot is nearly
/// free of it. The spirit is a lot of `material.ethanol_water_mixture` that the
/// ORG1c still takes as it is; everything else stays in the stillage.
pub fn strip_beer(beer: &OrganicLot, kg: f64, t: &Tables) -> Result<Strip, FermError> {
    require(beer.material == BEER_RECORD, "wrong_material")?;
    check_charge(kg, t)?;
    let (taken, _) = take_kg(beer, kg, t)?;
    let mut p = Parts::of(&taken);
    require(
        p.mol(METHANOL_RECORD) <= 1e-12 && p.mol(ACETALDEHYDE_RECORD) <= 1e-12,
        "methanol_present",
    )?;
    let e_kg = p.mol(ETHANOL_RECORD) * t.mm.ethanol;
    let w_kg = p.water_mol() * t.mm.water;
    require(e_kg > 1e-9 && w_kg > 0.0, "no_alcohol")?;
    let eq = Equilibrium::measured().map_err(still_err)?;
    let w0 = e_kg + w_kg;
    let x0 = e_kg / w0;
    let x_end = t.settings.strip.residual_ethanol_fraction.min(x0 * 0.5);
    require(x0 < eq.azeotrope(), "too_strong")?;
    let n = t.settings.strip.integration_steps;
    let (u0, u1) = (x0.ln(), x_end.ln());
    let h = (u1 - u0) / f64::from(n);
    let slope = |x: f64| -> Result<f64, FermError> {
        let y = eq.vapour(x).map_err(still_err)?;
        require(y > x, "no_enrichment")?;
        Ok(x / (y - x))
    };
    let (mut w, mut x, mut g) = (w0, x0, slope(x0)?);
    for i in 1..=n {
        let u = u0 + h * f64::from(i);
        let next_x = if i == n { x_end } else { u.exp() };
        let mid_x = (u - 0.5 * h).exp();
        let next_g = slope(next_x)?;
        let mid_g = slope(mid_x)?;
        w *= (h / 6.0 * (g + 4.0 * mid_g + next_g)).exp();
        x = next_x;
        g = next_g;
    }
    let distillate = w0 - w;
    let ethanol_out = (w0 * x0 - w * x).min(e_kg);
    let water_out = (distillate - ethanol_out).clamp(0.0, w_kg);
    let spirit = crate::organic_still::binary::spirit_lot(
        SPIRIT_RECORD,
        "ferm1:beer_still",
        crate::organic_still::binary::Spirit {
            ethanol_kg: ethanol_out,
            water_kg: water_out,
        },
        &t.ledger,
        &t.elements,
    )
    .map_err(still_err)?
    .ok_or(FermError::Refused("no_alcohol"))?;
    p.add(ETHANOL_RECORD, -ethanol_out / t.mm.ethanol);
    p.add(WATER_SPECIES, -water_out / t.mm.water);
    let stillage = p.into_lot(STILLAGE_RECORD, "ferm1:stillage", t)?;
    audit(&[&taken], &BTreeMap::new(), &[&spirit, &stillage], t)?;
    Ok(Strip {
        strength: ethanol_out / (ethanol_out + water_out),
        spirit,
        stillage,
    })
}
