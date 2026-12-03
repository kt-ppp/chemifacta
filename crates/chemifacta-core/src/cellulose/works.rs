//! POLY1d-2: industrial works chemistry for the four regenerated-cellulose plants
//! (docs/design/pet1-petroleum-polymers.md 「POLY1d の方針」, docs/process/POLY1d.md Q1-Q8 Option A):
//! - Pulp mill (`Sulfite` and `Soda` cooking, optional bleach + hot-alkali `dissolving` pulp,
//!   90% soda black-liquor alkali recovery)
//! - Carbon disulfide works (`Retort` and `ElectricFurnace`)
//! - Viscose works (`Rayon` fiber and `Cellophane` film with glycerin bath; steady-state bath
//!   recirculation)
//! - Cuprammonium works (equipment-only `extra_recovery_vats` and `wash_temp_k`, no research lock)
//!
//! All four delegate reaction stoichiometry and equipment recovery directly to `chemifacta_core::cellulose`
//! on a normalized reference batch and return `metallurgy::lot::Lot` streams verified to conserve
//! every element and unresolved mass within `1e-9`.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use super::{
    AMMONIA_AQ_RECORD, BROADLEAF_WOOD_RECORD, CACO3_SPECIES, CHARCOAL_ORG_LABEL, CO2_SPECIES,
    CONIFER_WOOD_RECORD, CS2_RECORD, CUPRAMMONIUM_RAYON_RECORD, CelluloseError, Cs2Route,
    DISSOLVING_PULP_RECORD, GLUCOSE_RECORD, GLYCEROL_RECORD, GRAPHITE_CARBON_SPECIES, H2SO4_RECORD,
    NA2S_RECORD, NA2SO4_SPECIES, NAOH_RECORD, POLYMER_CELLULOSE, PulpMethod, SULFUR_SPECIES,
    Tables, WATER_SPECIES, WOOD_ASH_LABEL, WOOD_LIGNIN_LABEL, ZNSO4_RECORD, cast_cellophane,
    cellulose_polymer, cook_pulp, dissolve_and_ripen, make_cs2, make_lot, prepare_cuprammonium,
    purify_pulp, require, spin_cuprammonium, spin_viscose_rayon, steep_and_age, unid_from_elements,
    xanthate,
};
use crate::{
    element::ElementTable,
    ledger::Ledger,
    metallurgy::lot::{Component, Lot, WOOD_ASH_RECORD},
    organic::{OrganicComponent, OrganicLot, UnidentifiedComposition},
    resin::works::{BROADLEAF_FOREST_SAMPLE, CONIFER_FOREST_SAMPLE, is_broadleaf_wood},
    species::Phase,
};

const WORKS_TOML: &str = include_str!("../../../../data/poly1d/cellulose-works.toml");
const AUDIT_TOL: f64 = 1e-9;

pub const CHALCANTHITE_RECORD: &str = "substance.chalcanthite";
pub const WOOD_RECORD: &str = "material.wood";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViscoseProduct {
    Rayon,
    Cellophane,
}

impl ViscoseProduct {
    pub fn code(self) -> &'static str {
        match self {
            Self::Rayon => "rayon",
            Self::Cellophane => "cellophane",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "rayon" => Some(Self::Rayon),
            "cellophane" => Some(Self::Cellophane),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulpMillChemSettings {
    pub sulfite_coal_heat_j_per_kg_pulp: f64,
    pub soda_coal_heat_j_per_kg_pulp: f64,
    pub purify_coal_heat_j_per_kg_pulp: f64,
    pub furnace_efficiency: f64,
    pub soda_alkali_recovery: f64,
    pub sulfite_sulfur_excess_factor: f64,
    pub sulfite_limestone_excess_factor: f64,
    pub sulfite_liquor_water_per_wood_kg: f64,
    pub soda_liquor_water_per_wood_kg: f64,
    pub purify_bleach_per_pulp_kg: f64,
    pub purify_naoh_per_pulp_kg: f64,
    pub purify_water_per_pulp_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cs2WorksChemSettings {
    pub retort_temp_k: f64,
    pub retort_heat_j_per_kg_cs2: f64,
    pub furnace_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViscoseWorksChemSettings {
    pub steep_naoh_wt_pct: f64,
    pub steep_liquor_per_pulp_kg: f64,
    pub aging_temp_k: f64,
    pub aging_hours: f64,
    pub xanthate_temp_k: f64,
    pub cs2_charge_ratio_cell: f64,
    pub ripen_temp_k: f64,
    pub ripen_hours: f64,
    pub bath_h2so4_wt_pct: f64,
    pub bath_na2so4_wt_pct: f64,
    pub bath_znso4_wt_pct: f64,
    pub bath_glucose_wt_pct: f64,
    pub bath_temp_k: f64,
    pub bath_kg_per_viscose_kg: f64,
    pub rayon_stretch_pct: f64,
    pub desulfur_na2s_per_cell_kg: f64,
    pub znso4_makeup_per_cell_kg: f64,
    pub glucose_makeup_per_cell_kg: f64,
    pub cellophane_glycerin_bath_wt_pct: f64,
    pub process_heat_j_per_kg_cell: f64,
    pub boiler_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuprammoniumWorksChemSettings {
    pub nh3_aq_wt_pct: f64,
    pub stretch_factor: f64,
    pub wash_water_per_dope_kg: f64,
    pub h2so4_excess_factor: f64,
    pub process_heat_j_per_kg_cell: f64,
    pub extra_vat_heat_j_per_kg_cell: f64,
    pub boiler_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksChemSettings {
    schema_version: u32,
    pub classification: String,
    pub pulp_mill: PulpMillChemSettings,
    pub cs2_works: Cs2WorksChemSettings,
    pub viscose_works: ViscoseWorksChemSettings,
    pub cuprammonium_works: CuprammoniumWorksChemSettings,
}

impl WorksChemSettings {
    fn check(self) -> Result<Self, CelluloseError> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let eff = |x: f64| x.is_finite() && x > 0.0 && x <= 1.0;
        let pm = &self.pulp_mill;
        let cs = &self.cs2_works;
        let vw = &self.viscose_works;
        let cw = &self.cuprammonium_works;
        if self.schema_version != 1
            || self.classification != "provisional"
            || !pos(pm.sulfite_coal_heat_j_per_kg_pulp)
            || !pos(pm.soda_coal_heat_j_per_kg_pulp)
            || !pos(pm.purify_coal_heat_j_per_kg_pulp)
            || !eff(pm.furnace_efficiency)
            || !(0.50..=0.95).contains(&pm.soda_alkali_recovery)
            || pm.sulfite_sulfur_excess_factor < 1.0
            || pm.sulfite_limestone_excess_factor < 1.0
            || !(2.0..=12.0).contains(&pm.sulfite_liquor_water_per_wood_kg)
            || !(2.0..=12.0).contains(&pm.soda_liquor_water_per_wood_kg)
            || pm.purify_bleach_per_pulp_kg < 0.08
            || pm.purify_naoh_per_pulp_kg < 0.03
            || pm.purify_water_per_pulp_kg < 4.0
            || !(1023.15..=1223.15).contains(&cs.retort_temp_k)
            || !pos(cs.retort_heat_j_per_kg_cs2)
            || !eff(cs.furnace_efficiency)
            || !(0.12..=0.25).contains(&vw.steep_naoh_wt_pct)
            || vw.steep_liquor_per_pulp_kg < 5.0
            || !(0.10..=0.50).contains(&vw.cs2_charge_ratio_cell)
            || vw.bath_kg_per_viscose_kg < 1.0
            || !pos(vw.process_heat_j_per_kg_cell)
            || !eff(vw.boiler_efficiency)
            || !(0.15..=0.35).contains(&cw.nh3_aq_wt_pct)
            || cw.wash_water_per_dope_kg < 0.5
            || cw.h2so4_excess_factor < 1.0
            || !pos(cw.process_heat_j_per_kg_cell)
            || !eff(cw.boiler_efficiency)
        {
            return Err(CelluloseError::Data(
                "invalid cellulose works settings".into(),
            ));
        }
        Ok(self)
    }
}

pub fn settings() -> Result<&'static WorksChemSettings, CelluloseError> {
    static S: OnceLock<Result<WorksChemSettings, String>> = OnceLock::new();
    match S.get_or_init(|| {
        toml::from_str::<WorksChemSettings>(WORKS_TOML)
            .map_err(|e| e.to_string())
            .and_then(|s| s.check().map_err(|e| e.to_string()))
    }) {
        Ok(s) => Ok(s),
        Err(e) => Err(CelluloseError::Data(e.clone())),
    }
}

// ------------------------------------------------------------------ Lot conversions & conservation

fn record_formula(ledger: &Ledger, record: &str) -> Result<String, CelluloseError> {
    ledger
        .get(record)
        .and_then(|r| r.structure.as_ref())
        .and_then(|s| s.formula.clone())
        .ok_or_else(|| CelluloseError::Data(format!("missing formula for {record}")))
}

fn element_matrix(
    record: &str,
    element_mol: &BTreeMap<String, f64>,
    elements: &ElementTable,
) -> Result<Option<Component>, CelluloseError> {
    let mut kg = BTreeMap::new();
    for (sym, n) in element_mol {
        if *n > 0.0 {
            let f = crate::formula::Formula::parse(sym, elements)
                .map_err(|e| CelluloseError::Data(e.to_string()))?
                .molar_mass(elements)
                .map_err(|e| CelluloseError::Data(e.to_string()))?
                .0;
            kg.insert(sym.clone(), n * f);
        }
    }
    let total: f64 = kg.values().sum();
    if total <= 1e-15 {
        return Ok(None);
    }
    Ok(Some(Component::Matrix {
        record: record.into(),
        mass_kg: total,
        mass_fractions: kg.into_iter().map(|(e, m)| (e, m / total)).collect(),
    }))
}

pub fn organic_to_works_lot(
    lot: &OrganicLot,
    material: &str,
    origin: &str,
    t: &Tables,
) -> Result<Lot, CelluloseError> {
    let mut components = Vec::new();
    for c in &lot.components {
        if c.mol > 1e-14 {
            components.push(Component::Chemical {
                record: c.record.clone(),
                formula: record_formula(&t.ledger, &c.record)?,
                phase: c.phase.to_string(),
                mol: c.mol,
            });
        }
    }
    for u in &lot.unidentified {
        let label = if u.label == WOOD_ASH_LABEL {
            WOOD_ASH_RECORD.to_owned()
        } else {
            u.label.clone()
        };
        if !u.element_mol.is_empty() {
            if let Some(m) = element_matrix(&label, &u.element_mol, &t.elements)? {
                components.push(m);
            }
        } else if u.mass_kg > 1e-14 {
            components.push(Component::Unresolved {
                record: label,
                mass_kg: u.mass_kg,
            });
        }
    }
    for p in &lot.polymers {
        let mols = p.element_mol(&t.ledger)?;
        if let Some(m) = element_matrix(&p.record, &mols, &t.elements)? {
            components.push(m);
        }
    }
    Ok(Lot::new(material, origin, components))
}

type BalanceTotals = (BTreeMap<String, f64>, BTreeMap<String, f64>);

fn works_balance(lots: &[&Lot], elements: &ElementTable) -> Result<BalanceTotals, CelluloseError> {
    let mut el = BTreeMap::new();
    let mut un = BTreeMap::new();
    for lot in lots {
        for (sym, n) in lot
            .element_mol(elements)
            .map_err(|e| CelluloseError::Data(e.to_string()))?
        {
            *el.entry(sym).or_default() += n;
        }
        for (rec, kg) in lot.unresolved_kg() {
            *un.entry(rec).or_default() += kg;
        }
    }
    Ok((el, un))
}

fn check_works_balance(
    before: &[&Lot],
    after: &[&Lot],
    elements: &ElementTable,
    label: &str,
) -> Result<(), CelluloseError> {
    let (eb, ub) = works_balance(before, elements)?;
    let (ea, ua) = works_balance(after, elements)?;
    let scale = eb.values().fold(0.0_f64, |a, b| a.max(*b)).max(1e-9);
    for sym in eb.keys().chain(ea.keys()) {
        let a = eb.get(sym).copied().unwrap_or(0.0);
        let b = ea.get(sym).copied().unwrap_or(0.0);
        if (a - b).abs() > AUDIT_TOL * scale {
            return Err(CelluloseError::Data(format!(
                "{label} element balance {sym}: {a} -> {b}"
            )));
        }
    }
    for rec in ub.keys().chain(ua.keys()) {
        let a = ub.get(rec).copied().unwrap_or(0.0);
        let b = ua.get(rec).copied().unwrap_or(0.0);
        if (a - b).abs() > AUDIT_TOL * a.max(b).max(1e-9) {
            return Err(CelluloseError::Data(format!(
                "{label} unresolved balance {rec}: {a} -> {b}"
            )));
        }
    }
    Ok(())
}

pub fn lot_chemical_kg(
    lot: &Lot,
    formula_or_record: &str,
    t: &Tables,
) -> Result<f64, CelluloseError> {
    let mut kg = 0.0;
    for c in &lot.components {
        match c {
            Component::Chemical {
                record,
                formula,
                mol,
                ..
            } if record == formula_or_record || formula == formula_or_record => {
                kg += mol * t.molar_kg(formula)?;
            }
            Component::Matrix {
                record, mass_kg, ..
            } if record == formula_or_record => {
                kg += mass_kg;
            }
            _ => {}
        }
    }
    Ok(kg)
}

fn merge_organic_components(
    a: &[OrganicComponent],
    b: &[OrganicComponent],
) -> Vec<OrganicComponent> {
    let mut out = a.to_vec();
    out.extend_from_slice(b);
    out
}

fn scale_organic_lot(
    lot: &OrganicLot,
    factor: f64,
    t: &Tables,
) -> Result<OrganicLot, CelluloseError> {
    let comps = lot
        .components
        .iter()
        .map(|c| OrganicComponent {
            record: c.record.clone(),
            phase: c.phase,
            mol: c.mol * factor,
        })
        .collect();
    let unid = super::scale_all_unid(&lot.unidentified, factor, t)?;
    let polys = lot
        .polymers
        .iter()
        .map(|p| {
            let mut p2 = p.clone();
            for v in p2.units.values_mut() {
                *v *= factor;
            }
            match &mut p2.topology {
                crate::polymer::Topology::Chains {
                    chains,
                    dp_square_sum,
                } => {
                    if let crate::polymer::Measure::Known(v) = chains {
                        *v *= factor;
                    }
                    if let crate::polymer::Measure::Known(v) = dp_square_sum {
                        *v *= factor;
                    }
                }
                crate::polymer::Topology::Network { .. } => {}
            }
            for link in &mut p2.links {
                if let crate::polymer::Measure::Known(v) = &mut link.count {
                    *v *= factor;
                }
                for v in link.atoms.values_mut() {
                    *v *= factor;
                }
                link.hydrogen_removed_mol *= factor;
            }
            for v in p2.bound_atoms.values_mut() {
                *v *= factor;
            }
            p2
        })
        .collect();
    make_lot(&lot.material, &lot.origin, comps, unid, polys, t)
}

fn pulp_lot_to_organic(lot: &Lot, dp: f64, t: &Tables) -> Result<OrganicLot, CelluloseError> {
    let m_agu = t.molar_kg("C6H10O5")?;
    let mut comps = Vec::new();
    let mut unids = Vec::new();
    let mut polys = Vec::new();
    for c in &lot.components {
        match c {
            Component::Chemical {
                record, phase, mol, ..
            } if *mol > 1e-14 => {
                let ph = match phase.as_str() {
                    "s" => Phase::Solid,
                    "l" => Phase::Liquid,
                    "g" => Phase::Gas,
                    "aq" => Phase::Aqueous,
                    _ => return Err(CelluloseError::Data(format!("unknown phase {phase}"))),
                };
                comps.push(OrganicComponent {
                    record: record.clone(),
                    phase: ph,
                    mol: *mol,
                });
            }
            Component::Matrix {
                record,
                mass_kg,
                mass_fractions,
            } if *mass_kg > 1e-14 => {
                if record == POLYMER_CELLULOSE {
                    polys.push(cellulose_polymer(*mass_kg / m_agu, dp, 0.0, false));
                } else {
                    let mut mols = BTreeMap::new();
                    for (sym, frac) in mass_fractions {
                        let m = *mass_kg * *frac / t.atomic_kg(sym)?;
                        if m > 0.0 {
                            mols.insert(sym.clone(), m);
                        }
                    }
                    unids.push(unid_from_elements(record, mols, t)?);
                }
            }
            Component::Unresolved { record, mass_kg } if *mass_kg > 1e-14 => {
                unids.push(UnidentifiedComposition::from_unresolved_mass(
                    record, *mass_kg,
                )?);
            }
            _ => {}
        }
    }
    make_lot(&lot.material, &lot.origin, comps, unids, polys, t)
}

fn restore_ash_components(lot: &mut Lot, ash_comps: &[Component]) {
    lot.components.retain(|c| match c {
        Component::Unresolved { record, .. } => {
            record != WOOD_ASH_LABEL && record != WOOD_ASH_RECORD
        }
        _ => true,
    });
    lot.components.extend(ash_comps.iter().cloned());
}

fn wood_lot_to_organic_unit(
    wood: &Lot,
    broadleaf: bool,
    t: &Tables,
) -> Result<(OrganicLot, f64, Vec<Component>), CelluloseError> {
    let total_kg = wood
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    require(total_kg.is_finite() && total_kg > 1e-9, "short")?;
    let unit = wood.scaled(1.0 / total_kg);
    let wood_els = unit
        .element_mol(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let ash_comps_unit = unit.ash_components();
    let ash_lot = Lot::new(WOOD_ASH_RECORD, "ash", ash_comps_unit);
    let ash_kg = ash_lot
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let ash_el = ash_lot
        .element_mol(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let mut org_els = wood_els;
    for (sym, mol) in ash_el {
        if let Some(v) = org_els.get_mut(&sym) {
            *v = (*v - mol).max(0.0);
        }
    }
    let m_c = t.atomic_kg("C")?;
    let m_h = t.atomic_kg("H")?;
    let m_o = t.atomic_kg("O")?;
    let org_kg = org_els.get("C").copied().unwrap_or(0.0) * m_c
        + org_els.get("H").copied().unwrap_or(0.0) * m_h
        + org_els.get("O").copied().unwrap_or(0.0) * m_o;
    let wset = if broadleaf {
        &t.settings.wood.broadleaf
    } else {
        &t.settings.wood.conifer
    };
    let cell_kg = org_kg * wset.cellulose_fraction_dry;
    let agu_mol = cell_kg / t.molar_kg("C6H10O5")?;
    let mut lig_els = org_els;
    for (sym, count) in [("C", 6.0), ("H", 10.0), ("O", 5.0)] {
        if let Some(v) = lig_els.get_mut(sym) {
            *v = (*v - agu_mol * count).max(0.0);
        }
    }
    let mut unids = vec![unid_from_elements(WOOD_LIGNIN_LABEL, lig_els, t)?];
    if ash_kg > 1e-14 {
        unids.push(UnidentifiedComposition::from_unresolved_mass(
            WOOD_ASH_LABEL,
            ash_kg,
        )?);
    }
    let record = if broadleaf {
        BROADLEAF_WOOD_RECORD
    } else {
        CONIFER_WOOD_RECORD
    };
    let org = make_lot(
        record,
        "wood-works",
        Vec::new(),
        unids,
        vec![cellulose_polymer(agu_mol, 950.0, 0.0, false)],
        t,
    )?;
    Ok((org, total_kg, wood.ash_components()))
}

fn chem_lot(material: &str, origin: &str, comps: Vec<(&str, &str, &str, f64)>) -> Lot {
    Lot::new(
        material,
        origin,
        comps
            .into_iter()
            .filter(|(_, _, _, mol)| *mol > 1e-15)
            .map(|(record, formula, phase, mol)| Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: phase.into(),
                mol,
            })
            .collect(),
    )
}

pub fn forest_sample_broadleaf(sample: &str) -> Result<bool, CelluloseError> {
    match sample {
        BROADLEAF_FOREST_SAMPLE => Ok(true),
        CONIFER_FOREST_SAMPLE => Ok(false),
        _ => Err(CelluloseError::Refused("wood_kind")),
    }
}

// ------------------------------------------------------------------ 1. Pulp Mill

#[derive(Debug, Clone, PartialEq)]
pub struct PulpMillRequirements {
    pub dry_wood_kg: f64,
    pub sulfur_kg: f64,
    pub limestone_caco3_kg: f64,
    pub naoh_kg: f64,
    pub bleach_powder_kg: f64,
    pub water_kg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PulpMillBatch {
    pub broadleaf: bool,
    pub pulp: Lot,
    pub spent_liquor: Lot,
    pub offgas: Option<Lot>,
    pub o2_in: Lot,
    pub wood_kg: f64,
    pub pulp_kg: f64,
    pub kept_water_kg: f64,
    pub fuel_heat_j: f64,
}

pub fn pulp_mill_requirements(
    broadleaf: bool,
    target_pulp_kg: f64,
    method: PulpMethod,
    dissolving: bool,
    t: &Tables,
) -> Result<PulpMillRequirements, CelluloseError> {
    require(target_pulp_kg.is_finite() && target_pulp_kg > 0.0, "short")?;
    let cs = &settings()?.pulp_mill;
    let wset = if broadleaf {
        &t.settings.wood.broadleaf
    } else {
        &t.settings.wood.conifer
    };
    let (cell_frac, lig_frac) = match method {
        PulpMethod::Sulfite => {
            if !broadleaf {
                (0.93, 0.05)
            } else {
                (0.78, 0.12)
            }
        }
        PulpMethod::Soda => {
            if broadleaf {
                (0.94, 0.05)
            } else {
                (0.84, 0.11)
            }
        }
    };
    let dry_org_frac = 1.0 - wset.ash_fraction_dry;
    let cell_dry_per_wood = dry_org_frac * wset.cellulose_fraction_dry * cell_frac;
    let lig_dry_per_wood = dry_org_frac * (1.0 - wset.cellulose_fraction_dry) * lig_frac;
    let unbleached_dry_per_wood = cell_dry_per_wood + lig_dry_per_wood;
    let unbleached_wet_per_wood =
        unbleached_dry_per_wood / (1.0 - t.settings.pulp.unbleached_moisture_fraction);
    let pulp_wet_per_wood = if dissolving {
        let diss_cell =
            cell_dry_per_wood * (1.0 - t.settings.pulp.dissolving_alkali_extract_fraction);
        let diss_lig = lig_dry_per_wood * 0.15;
        (diss_cell + diss_lig) / (1.0 - t.settings.pulp.dissolving_moisture_fraction)
    } else {
        unbleached_wet_per_wood
    };
    let dry_wood_kg = target_pulp_kg / pulp_wet_per_wood;
    let unbleached_kg = dry_wood_kg * unbleached_wet_per_wood;

    let (sulfur_kg, limestone_caco3_kg, cook_naoh_kg, cook_water) = match method {
        PulpMethod::Sulfite => {
            let water = dry_wood_kg * cs.sulfite_liquor_water_per_wood_kg;
            // Combined SO2 >= 1% of cook liquor; Ca(HSO3)2 = 2 SO2.
            let min_so2_kg = water * t.settings.pulp.sulfite_combined_so2_min_wt_pct;
            let ca_mol =
                (min_so2_kg / (2.0 * t.molar_kg("SO2")?)) * cs.sulfite_limestone_excess_factor;
            let s_mol = 2.0 * ca_mol * cs.sulfite_sulfur_excess_factor;
            (
                s_mol * t.atomic_kg("S")?,
                ca_mol * t.molar_kg("CaCO3")?,
                0.0,
                water,
            )
        }
        PulpMethod::Soda => {
            let full_naoh = dry_wood_kg * t.settings.pulp.soda_naoh_charge_fraction_dry;
            let makeup_naoh = full_naoh * (1.0 - cs.soda_alkali_recovery);
            (
                0.0,
                0.0,
                makeup_naoh,
                dry_wood_kg * cs.soda_liquor_water_per_wood_kg,
            )
        }
    };
    let (bleach_powder_kg, purify_naoh_kg, purify_water) = if dissolving {
        (
            unbleached_kg * cs.purify_bleach_per_pulp_kg,
            unbleached_kg * cs.purify_naoh_per_pulp_kg,
            unbleached_kg * cs.purify_water_per_pulp_kg,
        )
    } else {
        (0.0, 0.0, 0.0)
    };
    Ok(PulpMillRequirements {
        dry_wood_kg,
        sulfur_kg,
        limestone_caco3_kg,
        naoh_kg: cook_naoh_kg + purify_naoh_kg,
        bleach_powder_kg,
        water_kg: cook_water + purify_water,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn run_pulp_mill(
    wood: &Lot,
    method: PulpMethod,
    dissolving: bool,
    sulfur_kg: f64,
    limestone_caco3_kg: f64,
    naoh_kg: f64,
    bleach_powder_kg: f64,
    t: &Tables,
) -> Result<PulpMillBatch, CelluloseError> {
    let broadleaf = is_broadleaf_wood(wood).map_err(|_| CelluloseError::Refused("wood_kind"))?;
    let cs = &settings()?.pulp_mill;
    let (wood_unit, wood_kg, wood_ash) = wood_lot_to_organic_unit(wood, broadleaf, t)?;

    let (cook_water_1, cook_primary_1, cook_lime_1, cook_temp_k, cook_hours, recovered_naoh_mol_1) =
        match method {
            PulpMethod::Sulfite => (
                cs.sulfite_liquor_water_per_wood_kg,
                sulfur_kg / wood_kg,
                limestone_caco3_kg / wood_kg,
                413.15,
                8.0,
                0.0,
            ),
            PulpMethod::Soda => {
                let full_naoh_1 = t.settings.pulp.soda_naoh_charge_fraction_dry;
                let rec_mol = (full_naoh_1 * cs.soda_alkali_recovery) / t.molar_kg("NaOH")?;
                (
                    cs.soda_liquor_water_per_wood_kg,
                    full_naoh_1,
                    0.0,
                    443.15,
                    6.0,
                    rec_mol,
                )
            }
        };
    let cook = cook_pulp(
        &wood_unit,
        1.0,
        method,
        cook_primary_1,
        cook_lime_1,
        cook_water_1,
        cook_temp_k,
        cook_hours,
        t,
    )?;
    let unbleached_1_kg = t.mass_kg(&cook.pulp)?;

    let mut liq_comps = cook.spent_liquor.components.clone();
    if recovered_naoh_mol_1 > 0.0 {
        // Return 90% black-liquor NaOH internally so net makeup matches external input.
        let mut sub = recovered_naoh_mol_1;
        for c in &mut liq_comps {
            if c.record == NAOH_RECORD {
                let take = c.mol.min(sub);
                c.mol -= take;
                sub -= take;
            }
        }
    }
    let mut liq_unid = cook.spent_liquor.unidentified.clone();
    let mut liq_poly = cook.spent_liquor.polymers.clone();

    let (pulp_org_1, purify_naoh_1, purify_bleach_1, purify_water_1) = if dissolving {
        let b1 = bleach_powder_kg / wood_kg;
        let n1 = (naoh_kg / wood_kg)
            - match method {
                PulpMethod::Soda => {
                    t.settings.pulp.soda_naoh_charge_fraction_dry * (1.0 - cs.soda_alkali_recovery)
                }
                PulpMethod::Sulfite => 0.0,
            };
        let w1 = unbleached_1_kg * cs.purify_water_per_pulp_kg;
        let pur = purify_pulp(&cook.pulp, unbleached_1_kg, b1, n1, w1, t)?;
        liq_comps = merge_organic_components(&liq_comps, &pur.wash_effluent.components);
        liq_unid.extend(pur.wash_effluent.unidentified);
        liq_poly.extend(pur.wash_effluent.polymers);
        (pur.dissolving_pulp, n1, b1, w1)
    } else {
        (cook.pulp, 0.0, 0.0, 0.0)
    };

    let spent_org_1 = make_lot(
        WATER_SPECIES,
        "poly1d:pulp_mill_liquor",
        liq_comps,
        liq_unid,
        liq_poly,
        t,
    )?;

    let pulp_org = scale_organic_lot(&pulp_org_1, wood_kg, t)?;
    let spent_org = scale_organic_lot(&spent_org_1, wood_kg, t)?;
    let pulp_mat = pulp_org.material.clone();
    let pulp = organic_to_works_lot(&pulp_org, &pulp_mat, "pulp-mill", t)?;
    let mut spent_liquor = organic_to_works_lot(&spent_org, WATER_SPECIES, "pulp-mill-liquor", t)?;
    restore_ash_components(&mut spent_liquor, &wood_ash);
    let offgas = match &cook.offgas {
        Some(g) => {
            let g_scaled = scale_organic_lot(g, wood_kg, t)?;
            Some(organic_to_works_lot(
                &g_scaled,
                CO2_SPECIES,
                "pulp-mill-offgas",
                t,
            )?)
        }
        None => None,
    };

    // External inputs for element audit: wood + sulfur + CaCO3 + net NaOH + bleach + O2 + water.
    let m_h2o = t.molar_kg("H2O")?;
    let total_water_kg = (cook_water_1 + purify_water_1) * wood_kg;
    let s_mol = match method {
        PulpMethod::Sulfite => sulfur_kg / t.atomic_kg("S")?,
        PulpMethod::Soda => 0.0,
    };
    let ca_mol = match method {
        PulpMethod::Sulfite => limestone_caco3_kg / t.molar_kg("CaCO3")?,
        PulpMethod::Soda => 0.0,
    };
    let net_naoh_mol = match method {
        PulpMethod::Soda => {
            (t.settings.pulp.soda_naoh_charge_fraction_dry * (1.0 - cs.soda_alkali_recovery)
                + purify_naoh_1)
                * wood_kg
                / t.molar_kg("NaOH")?
        }
        PulpMethod::Sulfite => (purify_naoh_1 * wood_kg) / t.molar_kg("NaOH")?,
    };
    let bleach_mol = (purify_bleach_1 * wood_kg) / t.molar_kg("CaCl2O.H2O")?;
    let o2_in = chem_lot(
        "air.o2",
        "pulp-mill-air",
        vec![("species.legacy_005", "O2", "g", s_mol)],
    );
    let feed_check = chem_lot(
        "material.pulp_feed",
        "pulp-mill-feed",
        vec![
            (SULFUR_SPECIES, "S", "s", s_mol),
            (CACO3_SPECIES, "CaCO3", "s", ca_mol),
            (NAOH_RECORD, "NaOH", "s", net_naoh_mol),
            (super::BLEACH_COMPOUND_RECORD, "CaCl2O.H2O", "s", bleach_mol),
            (WATER_SPECIES, "H2O", "l", total_water_kg / m_h2o),
        ],
    );
    let mut after: Vec<&Lot> = vec![&pulp, &spent_liquor];
    if let Some(g) = &offgas {
        after.push(g);
    }
    check_works_balance(
        &[wood, &o2_in, &feed_check],
        &after,
        &t.elements,
        "pulp_mill",
    )?;

    let pulp_kg = pulp
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let base_heat = match method {
        PulpMethod::Sulfite => cs.sulfite_coal_heat_j_per_kg_pulp,
        PulpMethod::Soda => cs.soda_coal_heat_j_per_kg_pulp,
    };
    let purify_heat = if dissolving {
        cs.purify_coal_heat_j_per_kg_pulp
    } else {
        0.0
    };
    let fuel_heat_j = pulp_kg * (base_heat + purify_heat) / cs.furnace_efficiency;

    Ok(PulpMillBatch {
        broadleaf,
        pulp,
        spent_liquor,
        offgas,
        o2_in,
        wood_kg,
        pulp_kg,
        kept_water_kg: total_water_kg,
        fuel_heat_j,
    })
}

// ------------------------------------------------------------------ 2. CS2 Works

#[derive(Debug, Clone, PartialEq)]
pub struct Cs2WorksRequirements {
    pub charcoal_kg: f64,
    pub sulfur_kg: f64,
    pub expected_cs2_kg: f64,
    pub electric_kwh: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cs2WorksBatch {
    pub cs2: Lot,
    pub residue: Lot,
    pub charcoal_kg: f64,
    pub sulfur_kg: f64,
    pub cs2_kg: f64,
    pub fuel_heat_j: f64,
    pub electric_kwh: f64,
}

fn charcoal_to_organic_unit(
    charcoal: &Lot,
    t: &Tables,
) -> Result<(OrganicLot, f64, Vec<Component>), CelluloseError> {
    let total_kg = charcoal
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    require(total_kg.is_finite() && total_kg > 1e-9, "short")?;
    let unit = charcoal.scaled(1.0 / total_kg);
    let els = unit
        .element_mol(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let ash_comps_unit = unit.ash_components();
    let ash_lot = Lot::new(WOOD_ASH_RECORD, "ash", ash_comps_unit);
    let ash_kg = ash_lot
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let ash_el = ash_lot
        .element_mol(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let mut org_els = els;
    for (sym, mol) in ash_el {
        if let Some(v) = org_els.get_mut(&sym) {
            *v = (*v - mol).max(0.0);
        }
    }
    let c_mol = org_els.remove("C").unwrap_or(0.0);
    require(c_mol > 1e-9, "wrong_material")?;
    let mut unids = Vec::new();
    if !org_els.is_empty() {
        unids.push(unid_from_elements(CHARCOAL_ORG_LABEL, org_els, t)?);
    }
    if ash_kg > 1e-14 {
        unids.push(UnidentifiedComposition::from_unresolved_mass(
            WOOD_ASH_LABEL,
            ash_kg,
        )?);
    }
    let org = make_lot(
        "material.charcoal",
        "cs2-works",
        vec![super::comp(GRAPHITE_CARBON_SPECIES, Phase::Solid, c_mol)],
        unids,
        Vec::new(),
        t,
    )?;
    Ok((org, total_kg, charcoal.ash_components()))
}

pub fn cs2_works_requirements(
    charcoal: &Lot,
    target_cs2_kg: f64,
    route: Cs2Route,
    t: &Tables,
) -> Result<Cs2WorksRequirements, CelluloseError> {
    require(target_cs2_kg.is_finite() && target_cs2_kg > 0.0, "short")?;
    let (char_unit, _, _) = charcoal_to_organic_unit(charcoal, t)?;
    let c_mol_per_kg = char_unit.mol_of(GRAPHITE_CARBON_SPECIES, Phase::Solid);
    let (s_yield, c_eff, kwh_per_kg) = match route {
        Cs2Route::Retort => (
            t.settings.cs2.retort_s_yield,
            t.settings.cs2.retort_c_efficiency,
            0.0,
        ),
        Cs2Route::ElectricFurnace => (
            t.settings.cs2.electric_s_yield,
            t.settings.cs2.electric_c_efficiency,
            t.settings.cs2.electric_kwh_per_kg,
        ),
    };
    let cs2_mol_need = target_cs2_kg / t.molar_kg("CS2")?;
    let c_mol_need = cs2_mol_need / c_eff;
    let s_mol_need = (2.0 * cs2_mol_need) / s_yield;
    let charcoal_kg = c_mol_need / c_mol_per_kg;
    let sulfur_kg = s_mol_need * t.atomic_kg("S")?;
    Ok(Cs2WorksRequirements {
        charcoal_kg,
        sulfur_kg,
        expected_cs2_kg: target_cs2_kg,
        electric_kwh: target_cs2_kg * kwh_per_kg,
    })
}

pub fn run_cs2_works(
    charcoal: &Lot,
    sulfur_kg: f64,
    route: Cs2Route,
    t: &Tables,
) -> Result<Cs2WorksBatch, CelluloseError> {
    let cs = &settings()?.cs2_works;
    let (char_unit, char_kg, char_ash) = charcoal_to_organic_unit(charcoal, t)?;
    let s_per_char = sulfur_kg / char_kg;
    let res_1 = make_cs2(&char_unit, 1.0, s_per_char, route, cs.retort_temp_k, t)?;
    let cs2_org = scale_organic_lot(&res_1.cs2, char_kg, t)?;
    let res_org = scale_organic_lot(&res_1.residue, char_kg, t)?;
    let cs2 = organic_to_works_lot(&cs2_org, CS2_RECORD, "cs2-works", t)?;
    let mut residue = organic_to_works_lot(&res_org, "material.charcoal", "cs2-works-residue", t)?;
    restore_ash_components(&mut residue, &char_ash);

    let s_mol = sulfur_kg / t.atomic_kg("S")?;
    let s_feed = chem_lot(
        "material.sulfur",
        "cs2-feed",
        vec![(SULFUR_SPECIES, "S", "s", s_mol)],
    );
    check_works_balance(
        &[charcoal, &s_feed],
        &[&cs2, &residue],
        &t.elements,
        "cs2_works",
    )?;

    let cs2_kg = cs2
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let (fuel_heat_j, electric_kwh) = match route {
        Cs2Route::Retort => (
            cs2_kg * cs.retort_heat_j_per_kg_cs2 / cs.furnace_efficiency,
            0.0,
        ),
        Cs2Route::ElectricFurnace => (0.0, res_1.electric_kwh * char_kg),
    };
    Ok(Cs2WorksBatch {
        cs2,
        residue,
        charcoal_kg: char_kg,
        sulfur_kg,
        cs2_kg,
        fuel_heat_j,
        electric_kwh,
    })
}

// ------------------------------------------------------------------ 3. Viscose Works

#[derive(Debug, Clone, PartialEq)]
pub struct ViscoseWorksRequirements {
    pub pulp_kg: f64,
    pub cs2_kg: f64,
    pub naoh_kg: f64,
    pub h2so4_kg: f64,
    pub znso4_kg: f64,
    pub glucose_kg: f64,
    pub na2s_kg: f64,
    pub glycerol_kg: f64,
    pub process_water_kg: f64,
    pub expected_product_kg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViscoseWorksBatch {
    pub product: Lot,
    pub offgas: Lot,
    pub spent_bath: Lot,
    pub pulp_kg: f64,
    pub cs2_kg: f64,
    pub product_kg: f64,
    pub kept_water_kg: f64,
    pub fuel_heat_j: f64,
}

#[allow(clippy::type_complexity)]
fn viscose_unit_run(
    pulp: &Lot,
    product: ViscoseProduct,
    t: &Tables,
) -> Result<
    (
        f64,
        OrganicLot,
        OrganicLot,
        OrganicLot,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
    ),
    CelluloseError,
> {
    let vw = &settings()?.viscose_works;
    let total_pulp_kg = pulp
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    require(total_pulp_kg.is_finite() && total_pulp_kg > 1e-9, "short")?;
    require(pulp.material == DISSOLVING_PULP_RECORD, "wrong_material")?;

    let pulp_unit_full = pulp.scaled(1.0 / total_pulp_kg);
    // Run the POLY1d-1 lab sequence on 0.25 kg pulp so all intermediates fit lab charge_kg [0.005, 10.0].
    let base_pulp_kg = 0.25;
    let pulp_org = pulp_lot_to_organic(
        &pulp_unit_full.scaled(base_pulp_kg),
        t.settings.pulp.dissolving_dp,
        t,
    )?;
    let (agu_mol, _, _, _) = super::extract_polymer_units_and_ds(&pulp_org);
    let m_agu = t.molar_kg("C6H10O5")?;
    let m_naoh = t.molar_kg("NaOH")?;
    let m_h2o = t.molar_kg("H2O")?;
    let m_cs2 = t.molar_kg("CS2")?;
    let m_h2so4 = t.molar_kg("H2SO4")?;
    let m_na2so4 = t.molar_kg("Na2SO4")?;
    let m_znso4 = t.molar_kg("ZnSO4")?;
    let m_glucose = t.molar_kg("C6H12O6")?;
    let m_na2s = t.molar_kg("Na2S")?;
    let m_glyc = t.molar_kg("C3H8O3")?;
    let cell_kg = agu_mol * m_agu;

    // 1. Steep & age: dialyze/recycle excess press liquor NaOH + H2O.
    let steep_liq = base_pulp_kg * vw.steep_liquor_per_pulp_kg;
    let steep = steep_and_age(
        &pulp_org,
        base_pulp_kg,
        vw.steep_naoh_wt_pct,
        steep_liq,
        vw.aging_temp_k,
        vw.aging_hours,
        t,
    )?;
    let steep_net_naoh_kg = steep.alkali_cellulose.mol_of(NAOH_RECORD, Phase::Solid) * m_naoh;
    let steep_net_h2o_kg = (steep.alkali_cellulose.mol_of(WATER_SPECIES, Phase::Liquid)
        - pulp_org.mol_of(WATER_SPECIES, Phase::Liquid))
        * m_h2o;

    // 2. Xanthate
    let crumb_kg = t.mass_kg(&steep.alkali_cellulose)?;
    let cs2_need_kg = cell_kg * vw.cs2_charge_ratio_cell;
    let xan = xanthate(
        &steep.alkali_cellulose,
        crumb_kg,
        cs2_need_kg,
        vw.xanthate_temp_k,
        t,
    )?;

    // 3. Dissolve & ripen to ~6.5% total NaOH, ~7.5% cellulose
    let xan_kg = t.mass_kg(&xan.xanthate)?;
    let dope_target_kg = cell_kg / t.settings.viscose.dope_target_cellulose_wt_pct;
    let total_dope_naoh = dope_target_kg * t.settings.viscose.dope_target_naoh_wt_pct;
    let xan_naoh = xan.xanthate.mol_of(NAOH_RECORD, Phase::Solid) * m_naoh;
    let dissolve_naoh_kg = (total_dope_naoh - xan_naoh).max(0.0);
    let dissolve_water_kg = (dope_target_kg - xan_kg - dissolve_naoh_kg).max(xan_kg * 1.6);
    let rip = dissolve_and_ripen(
        &xan.xanthate,
        xan_kg,
        dissolve_naoh_kg,
        dissolve_water_kg,
        vw.ripen_temp_k,
        vw.ripen_hours,
        t,
    )?;
    require(!rip.gelled, "viscose_gelled")?;

    // 4. Form (Rayon or Cellophane)
    let viscose_kg = t.mass_kg(&rip.viscose)?;
    let bath_kg = viscose_kg * vw.bath_kg_per_viscose_kg;
    let bath = super::SpinningBathSpec {
        h2so4_wt_pct: vw.bath_h2so4_wt_pct,
        na2so4_wt_pct: vw.bath_na2so4_wt_pct,
        znso4_wt_pct: vw.bath_znso4_wt_pct,
        glucose_wt_pct: vw.bath_glucose_wt_pct,
        temperature_k: vw.bath_temp_k,
        bath_kg,
    };
    let na2s_kg = cell_kg * vw.desulfur_na2s_per_cell_kg;
    let reg = match product {
        ViscoseProduct::Rayon => spin_viscose_rayon(
            &rip.viscose,
            viscose_kg,
            &bath,
            vw.rayon_stretch_pct,
            na2s_kg,
            t,
        )?,
        ViscoseProduct::Cellophane => cast_cellophane(
            &rip.viscose,
            viscose_kg,
            &bath,
            vw.cellophane_glycerin_bath_wt_pct,
            na2s_kg,
            t,
        )?,
    };

    // Steady-state bath recycling:
    // - H2SO4 fed minus unconsumed bath H2SO4? Actually excess bath H2SO4 can stay in bath; only
    //   neutralization H2SO4 + purge is consumed, OR feed full H2SO4 and let excess purge.
    //   Let's feed exact neutralization H2SO4 * 1.05 (5% bath bleed) so acid cost matches USGS 1330-D (~1.1 kg/kg)!
    // - Na2SO4 fed = 0 (net formed Na2SO4 sustains the bath; purge excess).
    // - ZnSO4 & Glucose fed = makeup only (0.04 & 0.05 kg/kg cell).
    let bath_h2so4_fed_mol = (bath_kg * vw.bath_h2so4_wt_pct) / m_h2so4;
    let bath_h2so4_rem_mol = reg.spent_bath.mol_of(H2SO4_RECORD, Phase::Aqueous);
    let neut_h2so4_mol = (bath_h2so4_fed_mol - bath_h2so4_rem_mol).max(0.0);
    let recyc_h2so4_mol = bath_h2so4_rem_mol * 0.90; // 90% excess bath H2SO4 recycled, 10% purged
    let net_h2so4_mol = neut_h2so4_mol + (bath_h2so4_rem_mol - recyc_h2so4_mol);

    let bath_na2so4_fed_mol = (bath_kg * vw.bath_na2so4_wt_pct) / m_na2so4;
    let bath_znso4_fed_mol = (bath_kg * vw.bath_znso4_wt_pct) / m_znso4;
    let bath_glucose_fed_mol = (bath_kg * vw.bath_glucose_wt_pct) / m_glucose;
    let znso4_makeup_mol = (cell_kg * vw.znso4_makeup_per_cell_kg) / m_znso4;
    let glucose_makeup_mol = (cell_kg * vw.glucose_makeup_per_cell_kg) / m_glucose;

    // Adjust spent_bath to carry only net purged bath salts + press hemicellulose residues + water.
    let mut spent_comps = Vec::new();
    let bath_water_mol = reg.spent_bath.mol_of(WATER_SPECIES, Phase::Liquid);
    let pur_h2so4 = (bath_h2so4_rem_mol - recyc_h2so4_mol).max(0.0);
    let pur_na2so4 =
        (reg.spent_bath.mol_of(NA2SO4_SPECIES, Phase::Solid) - bath_na2so4_fed_mol).max(0.0);
    if bath_water_mol > 1e-14 {
        spent_comps.push(super::comp(WATER_SPECIES, Phase::Liquid, bath_water_mol));
    }
    if pur_h2so4 > 1e-14 {
        spent_comps.push(super::comp(H2SO4_RECORD, Phase::Aqueous, pur_h2so4));
    }
    if pur_na2so4 > 1e-14 {
        spent_comps.push(super::comp(NA2SO4_SPECIES, Phase::Solid, pur_na2so4));
    }
    if znso4_makeup_mol > 1e-14 {
        spent_comps.push(super::comp(ZNSO4_RECORD, Phase::Solid, znso4_makeup_mol));
    }
    if glucose_makeup_mol > 1e-14 {
        spent_comps.push(super::comp(
            GLUCOSE_RECORD,
            Phase::Solid,
            glucose_makeup_mol,
        ));
    }
    let na2s_mol = na2s_kg / m_na2s;
    if na2s_mol > 1e-14 {
        spent_comps.push(super::comp(NA2S_RECORD, Phase::Solid, na2s_mol));
    }
    let spent_bath = make_lot(
        WATER_SPECIES,
        "poly1d:viscose_spent_bath",
        spent_comps,
        steep.press_liquor.unidentified,
        Vec::new(),
        t,
    )?;

    let factor = total_pulp_kg / base_pulp_kg;
    let net_naoh_kg = (steep_net_naoh_kg + dissolve_naoh_kg) * factor;
    let net_h2so4_kg = net_h2so4_mol * m_h2so4 * factor;
    let cs2_kg = cs2_need_kg * factor;
    let znso4_kg = znso4_makeup_mol * m_znso4 * factor;
    let glucose_kg = glucose_makeup_mol * m_glucose * factor;
    let na2s_tot_kg = na2s_kg * factor;
    let glyc_kg = reg.product.mol_of(GLYCEROL_RECORD, Phase::Liquid) * m_glyc * factor;
    let bath_water_kg = bath_kg
        * (1.0
            - vw.bath_h2so4_wt_pct
            - vw.bath_na2so4_wt_pct
            - vw.bath_znso4_wt_pct
            - vw.bath_glucose_wt_pct);
    let net_water_kg = (steep_net_h2o_kg + dissolve_water_kg + bath_water_kg) * factor;
    let _ = (bath_znso4_fed_mol, bath_glucose_fed_mol, m_cs2);

    Ok((
        factor,
        reg.product,
        reg.offgas,
        spent_bath,
        cs2_kg,
        net_naoh_kg,
        net_h2so4_kg,
        znso4_kg,
        glucose_kg,
        na2s_tot_kg,
        glyc_kg,
        net_water_kg,
    ))
}

pub fn viscose_works_requirements(
    pulp: &Lot,
    product: ViscoseProduct,
    t: &Tables,
) -> Result<ViscoseWorksRequirements, CelluloseError> {
    let pulp_kg = pulp
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let (
        factor,
        prod_1,
        _,
        _,
        cs2_kg,
        naoh_kg,
        h2so4_kg,
        znso4_kg,
        glucose_kg,
        na2s_kg,
        glycerol_kg,
        process_water_kg,
    ) = viscose_unit_run(pulp, product, t)?;
    let expected_product_kg = t.mass_kg(&prod_1)? * factor;
    Ok(ViscoseWorksRequirements {
        pulp_kg,
        cs2_kg,
        naoh_kg,
        h2so4_kg,
        znso4_kg,
        glucose_kg,
        na2s_kg,
        glycerol_kg,
        process_water_kg,
        expected_product_kg,
    })
}

pub fn run_viscose_works(
    pulp: &Lot,
    cs2: &Lot,
    product: ViscoseProduct,
    t: &Tables,
) -> Result<ViscoseWorksBatch, CelluloseError> {
    let vw = &settings()?.viscose_works;
    let (
        factor,
        prod_1,
        offgas_1,
        bath_1,
        cs2_need_kg,
        naoh_kg,
        h2so4_kg,
        znso4_kg,
        glucose_kg,
        na2s_kg,
        glyc_kg,
        process_water_kg,
    ) = viscose_unit_run(pulp, product, t)?;
    let cs2_in_kg = cs2
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    require(
        (cs2_in_kg - cs2_need_kg).abs() <= 1e-6 * cs2_need_kg.max(1.0),
        "cs2_mismatch",
    )?;

    let prod_org = scale_organic_lot(&prod_1, factor, t)?;
    let offgas_org = scale_organic_lot(&offgas_1, factor, t)?;
    let bath_org = scale_organic_lot(&bath_1, factor, t)?;
    let prod_mat = prod_org.material.clone();
    let product_lot = organic_to_works_lot(&prod_org, &prod_mat, "viscose-works", t)?;
    let offgas = organic_to_works_lot(&offgas_org, CS2_RECORD, "viscose-works-offgas", t)?;
    let spent_bath = organic_to_works_lot(&bath_org, WATER_SPECIES, "viscose-works-bath", t)?;

    let feed_check = chem_lot(
        "material.viscose_feed",
        "viscose-feed",
        vec![
            (NAOH_RECORD, "NaOH", "s", naoh_kg / t.molar_kg("NaOH")?),
            (H2SO4_RECORD, "H2SO4", "aq", h2so4_kg / t.molar_kg("H2SO4")?),
            (ZNSO4_RECORD, "ZnSO4", "s", znso4_kg / t.molar_kg("ZnSO4")?),
            (
                GLUCOSE_RECORD,
                "C6H12O6",
                "s",
                glucose_kg / t.molar_kg("C6H12O6")?,
            ),
            (NA2S_RECORD, "Na2S", "s", na2s_kg / t.molar_kg("Na2S")?),
            (
                GLYCEROL_RECORD,
                "C3H8O3",
                "l",
                glyc_kg / t.molar_kg("C3H8O3")?,
            ),
            (
                WATER_SPECIES,
                "H2O",
                "l",
                process_water_kg / t.molar_kg("H2O")?,
            ),
        ],
    );
    check_works_balance(
        &[pulp, cs2, &feed_check],
        &[&product_lot, &offgas, &spent_bath],
        &t.elements,
        "viscose_works",
    )?;

    let pulp_kg = pulp
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let product_kg = product_lot
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let cell_kg = lot_chemical_kg(&product_lot, POLYMER_CELLULOSE, t)?;
    let fuel_heat_j = cell_kg * vw.process_heat_j_per_kg_cell / vw.boiler_efficiency;

    Ok(ViscoseWorksBatch {
        product: product_lot,
        offgas,
        spent_bath,
        pulp_kg,
        cs2_kg: cs2_in_kg,
        product_kg,
        kept_water_kg: process_water_kg,
        fuel_heat_j,
    })
}

// ------------------------------------------------------------------ 4. Cuprammonium Works

#[derive(Debug, Clone, PartialEq)]
pub struct CuprammoniumWorksRequirements {
    pub pulp_kg: f64,
    pub cuso4_5h2o_kg: f64,
    pub naoh_kg: f64,
    pub nh3_kg: f64,
    pub h2so4_kg: f64,
    pub process_water_kg: f64,
    pub cu_recovery_fraction: f64,
    pub nh3_recovery_fraction: f64,
    pub expected_rayon_kg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CuprammoniumWorksBatch {
    pub rayon: Lot,
    pub waste_effluent: Lot,
    pub pulp_kg: f64,
    pub rayon_kg: f64,
    pub cu_recovery_fraction: f64,
    pub nh3_recovery_fraction: f64,
    pub kept_water_kg: f64,
    pub fuel_heat_j: f64,
}

struct CupraRun {
    factor: f64,
    rayon_1: OrganicLot,
    waste_1: OrganicLot,
    cuso4_5h2o_kg: f64,
    naoh_kg: f64,
    nh3_kg: f64,
    h2so4_kg: f64,
    process_water_kg: f64,
    cu_recovery_fraction: f64,
    nh3_recovery_fraction: f64,
}

fn cupra_unit_run(
    pulp: &Lot,
    extra_recovery_vats: bool,
    wash_temp_k: f64,
    t: &Tables,
) -> Result<CupraRun, CelluloseError> {
    let cw = &settings()?.cuprammonium_works;
    let total_pulp_kg = pulp
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    require(total_pulp_kg.is_finite() && total_pulp_kg > 1e-9, "short")?;
    require(pulp.material == DISSOLVING_PULP_RECORD, "wrong_material")?;

    let pulp_unit_full = pulp.scaled(1.0 / total_pulp_kg);
    let base_pulp_kg = 0.50;
    let pulp_org = pulp_lot_to_organic(
        &pulp_unit_full.scaled(base_pulp_kg),
        t.settings.pulp.dissolving_dp,
        t,
    )?;
    let (agu_mol, _, _, _) = super::extract_polymer_units_and_ds(&pulp_org);
    let m_agu = t.molar_kg("C6H10O5")?;
    let m_cuoh2 = t.molar_kg("Cu(OH)2")?;
    let m_cuso4_5h2o = t.molar_kg("CuSO4·5H2O")?;
    let m_naoh = t.molar_kg("NaOH")?;
    let m_nh3 = t.molar_kg("NH3")?;
    let m_h2so4 = t.molar_kg("H2SO4")?;
    let m_h2o = t.molar_kg("H2O")?;
    let cell_kg = agu_mol * m_agu;

    let cuoh2_charge_kg = cell_kg * t.settings.cuprammonium.cuoh2_per_cellulose_kg;
    let nh3_charge_kg = cell_kg * t.settings.cuprammonium.ammonia_nh3_per_cellulose_kg;
    let nh3_aq_charge_kg = nh3_charge_kg / cw.nh3_aq_wt_pct;
    let prep = prepare_cuprammonium(
        &pulp_org,
        base_pulp_kg,
        cuoh2_charge_kg,
        nh3_aq_charge_kg,
        cw.nh3_aq_wt_pct,
        t,
    )?;

    let dope_kg = t.mass_kg(&prep.dope)?;
    let wash_water_kg = dope_kg * cw.wash_water_per_dope_kg;
    let cuoh2_mol_in = prep.dope.mol_of(super::CUOH2_RECORD, Phase::Solid);
    let nh3_mol_in = prep.dope.mol_of(AMMONIA_AQ_RECORD, Phase::Aqueous);
    // Estimate acid needed for lost Cu & NH3 (using base/vat recovery formulas).
    let temp_bonus = ((wash_temp_k - 313.15) / 100.0).clamp(-0.04, 0.04);
    let cu_rec = if extra_recovery_vats {
        (t.settings.cuprammonium.extra_vat_cu_recovery + 0.5 * temp_bonus).clamp(0.60, 0.92)
    } else {
        t.settings.cuprammonium.base_cu_recovery
    };
    let nh3_rec = if extra_recovery_vats {
        (t.settings.cuprammonium.extra_vat_nh3_recovery + temp_bonus).clamp(0.55, 0.88)
    } else {
        (t.settings.cuprammonium.base_nh3_recovery + 0.5 * temp_bonus).clamp(0.50, 0.72)
    };
    let cu_lost_mol = cuoh2_mol_in * (1.0 - cu_rec);
    let nh3_lost_mol = nh3_mol_in * (1.0 - nh3_rec);
    let h2so4_bath_mol = (cu_lost_mol + 0.5 * nh3_lost_mol) * cw.h2so4_excess_factor;
    let h2so4_bath_kg = h2so4_bath_mol * m_h2so4;

    let spin = spin_cuprammonium(
        &prep.dope,
        dope_kg,
        h2so4_bath_kg,
        wash_water_kg,
        cw.stretch_factor,
        extra_recovery_vats,
        wash_temp_k,
        t,
    )?;

    // Copper makeup: CuSO4·5H2O + 2 NaOH -> Cu(OH)2 + Na2SO4 + 5 H2O
    // Add the byproduct Na2SO4 and 5 H2O to waste_effluent so total input == total output.
    let mut waste_comps = spin.waste_effluent.components.clone();
    if cu_lost_mol > 1e-14 {
        waste_comps.push(super::comp(NA2SO4_SPECIES, Phase::Solid, cu_lost_mol));
        waste_comps.push(super::comp(WATER_SPECIES, Phase::Liquid, 5.0 * cu_lost_mol));
    }
    let spin_waste_h2o_mol = spin.waste_effluent.mol_of(WATER_SPECIES, Phase::Liquid);
    let waste_1 = make_lot(
        WATER_SPECIES,
        "poly1d:cupra_works_effluent",
        waste_comps,
        spin.waste_effluent.unidentified,
        Vec::new(),
        t,
    )?;

    // Net water drawn from river = total H2O in rayon + waste_effluent (less pulp moisture & 5*cu_lost from CuSO4.5H2O).
    let h2o_out_mol = spin.rayon.mol_of(WATER_SPECIES, Phase::Liquid)
        + waste_1.mol_of(WATER_SPECIES, Phase::Liquid);
    let pulp_h2o_mol = pulp_org.mol_of(WATER_SPECIES, Phase::Liquid);
    // Note: Cu(OH)2 lost reacts with H2SO4 -> CuSO4 + 2 H2O (2*cu_lost_mol formed), and CuSO4.5H2O + 2 NaOH -> Cu(OH)2 + Na2SO4 + 5 H2O
    // Total H entering from external feeds: pulp_h2o(2) + river_h2o(2) + cuso4_5h2o(10) + naoh(2) + nh3_lost(3) + h2so4(2)
    // Total H leaving: rayon_h2o(2) + waste_h2o(2) + nh4_2so4(8 * 0.5*nh3_lost = 4? wait: 0.5*nh3_lost * 8 = 4*nh3_lost, vs 3*nh3_lost + h2so4_used*2 = 4*nh3_lost) + excess_h2so4(2).
    // Let's compute exact river water moles by stoichiometry:
    // H2O in spin.rayon + spin.waste_effluent = (dope_water + wash_water + 2*cu_lost) * 0.60 share (since 0.40 stayed in recovered_liquor!).
    // Actually: recovered_liquor is recycled, so net external water needed = (rayon_water + spin.waste_effluent_water - 2*cu_lost - pulp_h2o).
    let river_water_mol = (spin.rayon.mol_of(WATER_SPECIES, Phase::Liquid) + spin_waste_h2o_mol
        - 2.0 * cu_lost_mol
        - pulp_h2o_mol)
        .max(0.0);

    let factor = total_pulp_kg / base_pulp_kg;
    let cuso4_5h2o_kg = cu_lost_mol * m_cuso4_5h2o * factor;
    let naoh_kg = 2.0 * cu_lost_mol * m_naoh * factor;
    let nh3_kg = nh3_lost_mol * m_nh3 * factor;
    let h2so4_kg = h2so4_bath_mol * m_h2so4 * factor;
    let process_water_kg = river_water_mol * m_h2o * factor;
    let _ = (m_cuoh2, h2o_out_mol);

    Ok(CupraRun {
        factor,
        rayon_1: spin.rayon,
        waste_1,
        cuso4_5h2o_kg,
        naoh_kg,
        nh3_kg,
        h2so4_kg,
        process_water_kg,
        cu_recovery_fraction: spin.cu_recovery_fraction,
        nh3_recovery_fraction: spin.nh3_recovery_fraction,
    })
}

pub fn cuprammonium_works_requirements(
    pulp: &Lot,
    extra_recovery_vats: bool,
    wash_temp_k: f64,
    t: &Tables,
) -> Result<CuprammoniumWorksRequirements, CelluloseError> {
    let pulp_kg = pulp
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let run = cupra_unit_run(pulp, extra_recovery_vats, wash_temp_k, t)?;
    Ok(CuprammoniumWorksRequirements {
        pulp_kg,
        cuso4_5h2o_kg: run.cuso4_5h2o_kg,
        naoh_kg: run.naoh_kg,
        nh3_kg: run.nh3_kg,
        h2so4_kg: run.h2so4_kg,
        process_water_kg: run.process_water_kg,
        cu_recovery_fraction: run.cu_recovery_fraction,
        nh3_recovery_fraction: run.nh3_recovery_fraction,
        expected_rayon_kg: t.mass_kg(&run.rayon_1)? * run.factor,
    })
}

pub fn run_cuprammonium_works(
    pulp: &Lot,
    extra_recovery_vats: bool,
    wash_temp_k: f64,
    t: &Tables,
) -> Result<CuprammoniumWorksBatch, CelluloseError> {
    let cw = &settings()?.cuprammonium_works;
    let CupraRun {
        factor,
        rayon_1,
        waste_1,
        cuso4_5h2o_kg,
        naoh_kg,
        nh3_kg,
        h2so4_kg,
        process_water_kg,
        cu_recovery_fraction,
        nh3_recovery_fraction,
    } = cupra_unit_run(pulp, extra_recovery_vats, wash_temp_k, t)?;

    let rayon_org = scale_organic_lot(&rayon_1, factor, t)?;
    let waste_org = scale_organic_lot(&waste_1, factor, t)?;
    let rayon = organic_to_works_lot(
        &rayon_org,
        CUPRAMMONIUM_RAYON_RECORD,
        "cuprammonium-works",
        t,
    )?;
    let waste_effluent =
        organic_to_works_lot(&waste_org, WATER_SPECIES, "cuprammonium-effluent", t)?;

    let feed_check = chem_lot(
        "material.cupra_feed",
        "cupra-feed",
        vec![
            (
                CHALCANTHITE_RECORD,
                "CuSO4·5H2O",
                "s",
                cuso4_5h2o_kg / t.molar_kg("CuSO4·5H2O")?,
            ),
            (NAOH_RECORD, "NaOH", "s", naoh_kg / t.molar_kg("NaOH")?),
            (AMMONIA_AQ_RECORD, "NH3", "aq", nh3_kg / t.molar_kg("NH3")?),
            (H2SO4_RECORD, "H2SO4", "aq", h2so4_kg / t.molar_kg("H2SO4")?),
            (
                WATER_SPECIES,
                "H2O",
                "l",
                process_water_kg / t.molar_kg("H2O")?,
            ),
        ],
    );
    check_works_balance(
        &[pulp, &feed_check],
        &[&rayon, &waste_effluent],
        &t.elements,
        "cuprammonium_works",
    )?;

    let pulp_kg = pulp
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let rayon_kg = rayon
        .mass_kg(&t.elements)
        .map_err(|e| CelluloseError::Data(e.to_string()))?;
    let cell_kg = lot_chemical_kg(&rayon, POLYMER_CELLULOSE, t)?;
    let extra = if extra_recovery_vats {
        cw.extra_vat_heat_j_per_kg_cell
    } else {
        0.0
    };
    let temp_factor = 1.0 + ((wash_temp_k - 313.15) / 200.0).max(-0.15);
    let fuel_heat_j =
        cell_kg * (cw.process_heat_j_per_kg_cell + extra) * temp_factor / cw.boiler_efficiency;

    Ok(CuprammoniumWorksBatch {
        rayon,
        waste_effluent,
        pulp_kg,
        rayon_kg,
        cu_recovery_fraction,
        nh3_recovery_fraction,
        kept_water_kg: process_water_kg,
        fuel_heat_j,
    })
}
