//! POLY1c-2: industrial works chemistry for the six resin-chain plants
//! (docs/process/POLY1c.md Q1-Q8 Option A, docs/core/POLY1c-1.md):
//! - wood distillation (broadleaf vs conifer yields, strict C/H/O balance in wood tar)
//! - methanol oxidation to commercial formalin (~37.3% CH2O, ~12.4% CH3OH stabilizer)
//! - coal-tar middle oil phenol extraction & acidification
//! - synthetic phenol from coal-tar light-oil benzene (no research unlock)
//! - one-stage resol & two-stage novolak+hexa phenolic resin (Bakelite)
//! - milk casein coagulation & 20% formalin bath hardening (Galalith)
//!
//! Every routine returns `chemifacta_core::metallurgy::lot::Lot` streams ready for
//! `chemifacta_economy::regional::works` and verifies elemental/unresolved-mass
//! conservation to 1e-9 relative tolerance.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use super::{
    ACETIC_ACID_RECORD, ACETONE_RECORD, AMMONIA_GAS_SPECIES, BENZENE_RECORD, CACO3_SPECIES,
    CAOH2_SPECIES, CASEIN_PLASTIC_RECORD, CHARCOAL_RECORD, CO_SPECIES, CO2_SPECIES,
    CURED_PHENOLIC_RECORD, FORMALDEHYDE_RECORD, FORMALIN_RECORD, H2SO4_AQ_SPECIES,
    H2SO4_LIQUID_SPECIES, H2SO4_RECORD, HYDROGEN_RECORD, METHANE_RECORD, METHANOL_RECORD,
    NA2CO3_SPECIES, NA2SO3_RECORD, NA2SO4_SPECIES, NAOH_RECORD, O2_SPECIES, PHENOL_RECORD,
    PfCatalyst, SKIM_MILK_RECORD, SULFONATE_GYPSUM_LABEL, Tables, WATER_SPECIES, WOOD_FLOUR_LABEL,
    WOOD_TAR_LABEL, WOOD_TAR_RECORD, acidify_phenoxide, cho_element_mol, coagulate_milk,
    compound_phenolic, condense_phenolic, cure_phenolic, data, extract_tar_phenol, harden_casein,
    make_hexa, oxidize_methanol, require, skim_milk_lot, synthesize_phenol_from_benzene,
};
use crate::{
    element::ElementTable,
    formula::Formula,
    kiln,
    ledger::Ledger,
    metallurgy::lot::{Component, Lot, WOOD_ASH_RECORD},
    organic::{OrganicComponent, OrganicLot, UnidentifiedComposition},
    resin::ResinError,
    species::{Phase, Species},
};

const WORKS_TOML: &str = include_str!("../../../../data/resin/resin-works.toml");
const CELSIUS_K: f64 = 273.15;
const AUDIT_TOL: f64 = 1e-9;

/// Broadleaf sample ID assigned to humid regions (Regions 2 & 5 in `forest.toml`).
pub const BROADLEAF_FOREST_SAMPLE: &str = "usgs-sir2004-5292-poplar";
/// Conifer sample ID assigned to drier regions (Regions 1, 3, 4 & 6 in `forest.toml`).
pub const CONIFER_FOREST_SAMPLE: &str = "usgs-sir2004-5292-pine";

/// Warehouse/works fuel matrix record for non-condensable wood distillation gas.
pub const WOOD_GAS_FUEL_RECORD: &str = "material.wood_distillation_gas";
/// Unidentified coal-tar neutral oil matrix record shared with `organic_still::tar`.
pub const TAR_UNIDENTIFIED_RECORD: &str = "material.unidentified_organic_residue";
pub const NAPHTHALENE_RECORD: &str = "substance.naphthalene";
pub const TOLUENE_RECORD: &str = "substance.toluene";
pub const TAR_HEAVY_OIL_RECORD: &str = "material.tar_heavy_oil";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodDistilleryChemSettings {
    pub retort_temperature_c: f64,
    pub process_heat_j_per_kg_wood: f64,
    pub furnace_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormalinWorksChemSettings {
    pub catalyst_temperature_c: f64,
    pub o2_per_meoh_mol: f64,
    pub scrubber_water_per_meoh_kg: f64,
    pub process_heat_j_per_kg_meoh: f64,
    pub boiler_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarPhenolWorksChemSettings {
    pub naoh_per_phenol_mol: f64,
    pub naoh_solution_wt_fraction: f64,
    pub h2so4_excess_factor: f64,
    pub process_heat_j_per_kg_phenol: f64,
    pub boiler_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyntheticPhenolWorksChemSettings {
    pub fusion_temperature_c: f64,
    pub fusion_pressure_pa: f64,
    pub min_acid_fraction: f64,
    pub process_heat_j_per_kg_benzene: f64,
    pub furnace_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhenolicResinWorksChemSettings {
    pub condensation_temperature_c: f64,
    pub cure_temperature_c: f64,
    pub cure_pressure_pa: f64,
    pub cure_minutes: f64,
    pub resol_ch2o_per_phenol_mol: f64,
    pub novolak_ch2o_per_phenol_mol: f64,
    pub novolak_phenol_per_hexa_mol: f64,
    pub wood_flour_per_phenol_kg: f64,
    pub process_heat_j_per_kg_phenol: f64,
    pub boiler_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseinPlasticWorksChemSettings {
    pub coagulation_temperature_c: f64,
    pub h2so4_per_milk_kg: f64,
    pub hardening_temperature_c: f64,
    pub hardening_days: f64,
    pub hardening_bath_ch2o_wt_fraction: f64,
    pub formalin_per_dry_casein_kg: f64,
    pub process_heat_j_per_kg_milk: f64,
    pub boiler_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksChemSettings {
    schema_version: u32,
    pub classification: String,
    pub wood_distillery: WoodDistilleryChemSettings,
    pub formalin_works: FormalinWorksChemSettings,
    pub tar_phenol_works: TarPhenolWorksChemSettings,
    pub synthetic_phenol_works: SyntheticPhenolWorksChemSettings,
    pub phenolic_resin_works: PhenolicResinWorksChemSettings,
    pub casein_plastic_works: CaseinPlasticWorksChemSettings,
}

impl WorksChemSettings {
    fn check(self) -> Result<Self, ResinError> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let eff = |x: f64| x.is_finite() && x > 0.0 && x <= 1.0;
        let wd = &self.wood_distillery;
        let fw = &self.formalin_works;
        let tp = &self.tar_phenol_works;
        let sp = &self.synthetic_phenol_works;
        let pf = &self.phenolic_resin_works;
        let cp = &self.casein_plastic_works;
        if self.schema_version != 1
            || self.classification != "provisional"
            || !(320.0..=445.0).contains(&wd.retort_temperature_c)
            || !pos(wd.process_heat_j_per_kg_wood)
            || !eff(wd.furnace_efficiency)
            || !(350.0..=450.0).contains(&fw.catalyst_temperature_c)
            || fw.o2_per_meoh_mol < 0.48
            || !pos(fw.scrubber_water_per_meoh_kg)
            || !pos(fw.process_heat_j_per_kg_meoh)
            || !eff(fw.boiler_efficiency)
            || tp.naoh_per_phenol_mol < 1.0
            || !(0.05..=0.35).contains(&tp.naoh_solution_wt_fraction)
            || tp.h2so4_excess_factor < 1.0
            || !pos(tp.process_heat_j_per_kg_phenol)
            || !eff(tp.boiler_efficiency)
            || !(310.0..=340.0).contains(&sp.fusion_temperature_c)
            || !(95_000.0..=1_200_000.0).contains(&sp.fusion_pressure_pa)
            || !(0.50..=1.0).contains(&sp.min_acid_fraction)
            || !pos(sp.process_heat_j_per_kg_benzene)
            || !eff(sp.furnace_efficiency)
            || !(80.0..=102.0).contains(&pf.condensation_temperature_c)
            || !(110.0..=140.0).contains(&pf.cure_temperature_c)
            || pf.cure_pressure_pa < 300_000.0
            || !pos(pf.cure_minutes)
            || !(0.95..=2.0).contains(&pf.resol_ch2o_per_phenol_mol)
            || !(0.45..=0.88).contains(&pf.novolak_ch2o_per_phenol_mol)
            || pf.novolak_phenol_per_hexa_mol <= 4.8
            || !pos(pf.wood_flour_per_phenol_kg)
            || !pos(pf.process_heat_j_per_kg_phenol)
            || !eff(pf.boiler_efficiency)
            || !(20.0..=65.0).contains(&cp.coagulation_temperature_c)
            || !(0.001..=0.004).contains(&cp.h2so4_per_milk_kg)
            || !(10.0..=40.0).contains(&cp.hardening_temperature_c)
            || cp.hardening_days < 7.0
            || !(0.15..=0.25).contains(&cp.hardening_bath_ch2o_wt_fraction)
            || !pos(cp.formalin_per_dry_casein_kg)
            || !pos(cp.process_heat_j_per_kg_milk)
            || !eff(cp.boiler_efficiency)
        {
            return Err(ResinError::Data("invalid resin works settings".into()));
        }
        Ok(self)
    }
}

pub fn settings() -> Result<&'static WorksChemSettings, ResinError> {
    static S: OnceLock<Result<WorksChemSettings, String>> = OnceLock::new();
    match S.get_or_init(|| {
        toml::from_str::<WorksChemSettings>(WORKS_TOML)
            .map_err(|e| e.to_string())
            .and_then(|s| s.check().map_err(|e| e.to_string()))
    }) {
        Ok(s) => Ok(s),
        Err(e) => Err(ResinError::Data(e.clone())),
    }
}

// ------------------------------------------------------------------ Helpers: OrganicLot <-> Lot

fn record_formula(ledger: &Ledger, record: &str) -> Result<String, ResinError> {
    ledger
        .get(record)
        .and_then(|r| r.structure.as_ref())
        .and_then(|s| s.formula.clone())
        .ok_or_else(|| ResinError::Data(format!("missing formula for {record}")))
}

fn element_matrix(
    record: &str,
    element_mol: &BTreeMap<String, f64>,
    elements: &ElementTable,
) -> Result<Option<Component>, ResinError> {
    let mut kg = BTreeMap::new();
    for (sym, n) in element_mol {
        if *n > 0.0 {
            let f = Formula::parse(sym, elements)
                .map_err(|e| ResinError::Data(e.to_string()))?
                .molar_mass(elements)
                .map_err(|e| ResinError::Data(e.to_string()))?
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

/// Convert an `OrganicLot` (including identified species, unidentified
/// matrices/masses, and polymers) into a `metallurgy::lot::Lot` for regional
/// warehouses while preserving 100% of element moles and unresolved masses.
pub fn organic_to_works_lot(
    lot: &OrganicLot,
    material: &str,
    origin: &str,
    t: &Tables,
) -> Result<Lot, ResinError> {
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
        if !u.element_mol.is_empty() {
            if let Some(m) = element_matrix(&u.label, &u.element_mol, &t.elements)? {
                components.push(m);
            }
        } else if u.mass_kg > 1e-14 {
            components.push(Component::Unresolved {
                record: u.label.clone(),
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

/// Convert a `metallurgy::lot::Lot` (containing `Chemical`, `Matrix`, or
/// `Unresolved`) into an `OrganicLot` with exact element and unresolved mass
/// preservation.
pub fn works_lot_to_organic(lot: &Lot, t: &Tables) -> Result<OrganicLot, ResinError> {
    let mut comps = Vec::new();
    let mut unids = Vec::new();
    for c in &lot.components {
        match c {
            Component::Chemical {
                record, phase, mol, ..
            } => {
                if *mol > 1e-14 {
                    let ph = match phase.as_str() {
                        "s" => Phase::Solid,
                        "l" => Phase::Liquid,
                        "g" => Phase::Gas,
                        "aq" => Phase::Aqueous,
                        _ => return Err(ResinError::Data(format!("unknown phase {phase}"))),
                    };
                    comps.push(OrganicComponent {
                        record: record.clone(),
                        phase: ph,
                        mol: *mol,
                    });
                }
            }
            Component::Matrix {
                record,
                mass_kg,
                mass_fractions,
            } => {
                if *mass_kg > 1e-14 {
                    let mut mols = BTreeMap::new();
                    for (sym, frac) in mass_fractions {
                        let m = *mass_kg * *frac / t.atomic_kg(sym)?;
                        if m > 0.0 {
                            mols.insert(sym.clone(), m);
                        }
                    }
                    unids.push(UnidentifiedComposition::from_element_mol(
                        record,
                        None,
                        None,
                        mols,
                        0.0,
                        &t.elements,
                    )?);
                }
            }
            Component::Unresolved { record, mass_kg } => {
                if *mass_kg > 1e-14 {
                    unids.push(UnidentifiedComposition::from_unresolved_mass(
                        record, *mass_kg,
                    )?);
                }
            }
            Component::Phase { species, mol } => {
                if *mol > 1e-14 {
                    let ph = if species.is_gas() {
                        Phase::Gas
                    } else {
                        Phase::Solid
                    };
                    let sp = Species::parse(species.formula(), ph, &t.elements)
                        .map_err(|e| ResinError::Data(e.to_string()))?;
                    if let Some(r) = t.ledger.legacy_species(&sp) {
                        comps.push(OrganicComponent {
                            record: r.id.clone(),
                            phase: ph,
                            mol: *mol,
                        });
                    } else {
                        let mut el_mol = BTreeMap::new();
                        for (sym, count) in species.composition() {
                            el_mol.insert((*sym).to_owned(), count * *mol);
                        }
                        unids.push(UnidentifiedComposition::from_element_mol(
                            format!("metallurgy_phase:{species:?}"),
                            Some(ph),
                            None,
                            el_mol,
                            0.0,
                            &t.elements,
                        )?);
                    }
                }
            }
        }
    }
    super::make_lot(&lot.material, &lot.origin, comps, unids, Vec::new(), t)
}

/// Element mol and unresolved kg of lots together.
type WorksBalance = (BTreeMap<String, f64>, BTreeMap<String, f64>);

fn works_balance(lots: &[&Lot], elements: &ElementTable) -> Result<WorksBalance, ResinError> {
    let mut el = BTreeMap::new();
    let mut un = BTreeMap::new();
    for lot in lots {
        for (sym, n) in lot
            .element_mol(elements)
            .map_err(|e| ResinError::Data(e.to_string()))?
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
) -> Result<(), ResinError> {
    let (eb, ub) = works_balance(before, elements)?;
    let (ea, ua) = works_balance(after, elements)?;
    let scale = eb.values().fold(0.0_f64, |a, b| a.max(*b)).max(1e-9);
    for sym in eb.keys().chain(ea.keys()) {
        let a = eb.get(sym).copied().unwrap_or(0.0);
        let b = ea.get(sym).copied().unwrap_or(0.0);
        if (a - b).abs() > AUDIT_TOL * scale {
            return Err(ResinError::Data(format!(
                "{label} element balance {sym}: {a} -> {b}"
            )));
        }
    }
    for rec in ub.keys().chain(ua.keys()) {
        let a = ub.get(rec).copied().unwrap_or(0.0);
        let b = ua.get(rec).copied().unwrap_or(0.0);
        if (a - b).abs() > AUDIT_TOL * a.max(b).max(1e-9) {
            return Err(ResinError::Data(format!(
                "{label} unresolved balance {rec}: {a} -> {b}"
            )));
        }
    }
    Ok(())
}

/// Mass of `record` (`Chemical`) in a works `Lot`, kg.
pub fn lot_chemical_kg(lot: &Lot, record: &str, t: &Tables) -> Result<f64, ResinError> {
    let mut kg = 0.0;
    for c in &lot.components {
        if let Component::Chemical {
            record: r,
            formula,
            mol,
            ..
        } = c
            && r == record
        {
            kg += *mol * t.molar_kg(formula)?;
        }
    }
    Ok(kg)
}

/// Extract `mol` of `record` from a works `Lot`, returning `(extracted_mol, remaining_lot)`.
pub fn split_chemical_record(lot: &Lot, record: &str, fraction: f64) -> (f64, Lot) {
    let mut extracted_mol = 0.0;
    let mut rest_comps = Vec::new();
    for c in &lot.components {
        match c {
            Component::Chemical {
                record: r,
                formula,
                phase,
                mol,
            } if r == record => {
                let take = *mol * fraction.clamp(0.0, 1.0);
                extracted_mol += take;
                let left = *mol - take;
                if left > 1e-14 {
                    rest_comps.push(Component::Chemical {
                        record: r.clone(),
                        formula: formula.clone(),
                        phase: phase.clone(),
                        mol: left,
                    });
                }
            }
            other => rest_comps.push(other.clone()),
        }
    }
    (
        extracted_mol,
        Lot::new(&lot.material, &lot.origin, rest_comps),
    )
}

/// Create a pure `SKIM_MILK` works lot (used by dairy supply deliveries).
pub fn skim_milk_works_lot(kg: f64, origin: &str, t: &Tables) -> Result<Lot, ResinError> {
    let org = skim_milk_lot(kg, origin, t)?;
    organic_to_works_lot(&org, SKIM_MILK_RECORD, origin, t)
}

/// Create a pure `FORMALIN` works lot (used for location studies & tests).
pub fn formalin_works_lot(kg: f64, origin: &str, t: &Tables) -> Result<Lot, ResinError> {
    let tbl = data::sourced(&t.ledger)?;
    let f = &tbl.formalin;
    let org = super::formalin_lot(
        kg,
        f.grade_ch2o_wt_percent / 100.0,
        f.grade_meoh_wt_percent / 100.0,
        origin,
        t,
    )?;
    organic_to_works_lot(&org, FORMALIN_RECORD, origin, t)
}

/// Create a pure `PHENOL` works lot.
pub fn phenol_works_lot(kg: f64, origin: &str, t: &Tables) -> Result<Lot, ResinError> {
    let org = super::phenol_lot(kg, origin, t)?;
    organic_to_works_lot(&org, PHENOL_RECORD, origin, t)
}

/// Create a pure `METHANOL` works lot.
pub fn methanol_works_lot(kg: f64, origin: &str, t: &Tables) -> Result<Lot, ResinError> {
    let org = super::methanol_lot(kg, origin, t)?;
    organic_to_works_lot(&org, METHANOL_RECORD, origin, t)
}

// ------------------------------------------------------------------ 1. Wood Distillery

#[derive(Debug, Clone, PartialEq)]
pub struct WoodDistilleryBatch {
    pub broadleaf: bool,
    pub dry_wood_kg: f64,
    pub charcoal: Lot,
    pub methanol: Lot,
    pub acetic_acid: Lot,
    pub wood_tar: Lot,
    /// Uncondensed wood gas + trace acetone burned under the retorts.
    pub fuel_gas_elements: BTreeMap<String, f64>,
    pub fuel_gas_heat_j: f64,
    /// Decomposition water (condensate liquor to river).
    pub decomp_water: Lot,
    /// Additional coal/wood heat duty required beyond the wood gas, J (at furnace input).
    pub net_fuel_heat_j: f64,
}

/// Determine whether a `WOOD` lot is broadleaf or conifer from its `wood_analysis`.
pub fn is_broadleaf_wood(wood: &Lot) -> Result<bool, ResinError> {
    let analysis = wood
        .wood_analysis
        .as_ref()
        .ok_or(ResinError::Refused("kind"))?;
    match analysis.sample.as_str() {
        BROADLEAF_FOREST_SAMPLE => Ok(true),
        CONIFER_FOREST_SAMPLE => Ok(false),
        _ => Err(ResinError::Refused("kind")),
    }
}

/// Distill a dry warehouse `WOOD` lot in the Wood Distillery (Q1/Q2 Option A).
/// Closes C, H, O and ash strictly against the actual input `wood` lot.
pub fn run_wood_distillery(wood: &Lot, t: &Tables) -> Result<WoodDistilleryBatch, ResinError> {
    let broadleaf = is_broadleaf_wood(wood)?;
    let s = data::settings()?;
    let cs = &settings()?.wood_distillery;
    let w = if broadleaf {
        &s.wood.broadleaf
    } else {
        &s.wood.conifer
    };

    let dry_kg = wood
        .mass_kg(&t.elements)
        .map_err(|e| ResinError::Data(e.to_string()))?;
    require(dry_kg.is_finite() && dry_kg > 1e-9, "short")?;

    let wood_elements = wood
        .element_mol(&t.elements)
        .map_err(|e| ResinError::Data(e.to_string()))?;
    let ash_comps = wood.ash_components();
    let ash_kg: f64 = ash_comps
        .iter()
        .filter_map(|c| match c {
            Component::Unresolved { mass_kg, .. } => Some(*mass_kg),
            _ => None,
        })
        .sum();
    let ash_el = {
        let ash_lot = Lot::new(WOOD_ASH_RECORD, "ash", ash_comps.clone());
        ash_lot
            .element_mol(&t.elements)
            .map_err(|e| ResinError::Data(e.to_string()))?
    };

    // Charcoal: target dry charcoal minus ash goes to charcoal matrix; ash rides along.
    let char_org_kg = (dry_kg * w.charcoal_yield_dry - ash_kg).max(1e-9);
    let char_org_mol = cho_element_mol(
        w.charcoal_organic_c_wt_pct,
        w.charcoal_organic_h_wt_pct,
        w.charcoal_organic_o_wt_pct,
        char_org_kg,
        t,
    )?;
    let mut char_comps = Vec::new();
    if let Some(m) = element_matrix(CHARCOAL_RECORD, &char_org_mol, &t.elements)? {
        char_comps.push(m);
    }
    char_comps.extend(ash_comps);
    let mut charcoal = Lot::new(CHARCOAL_RECORD, "wood-distillery", char_comps);
    charcoal.ash_analysis = wood.ash_analysis.clone();

    let meoh_mol = dry_kg * w.methanol_yield_dry / t.molar_kg("CH4O")?;
    let acoh_mol = dry_kg * w.acetic_acid_yield_dry / t.molar_kg("C2H4O2")?;
    let acet_mol = dry_kg * w.acetone_yield_dry / t.molar_kg("C3H6O")?;
    let h2o_mol = dry_kg * w.decomp_water_yield_dry / t.molar_kg("H2O")?;

    let methanol = Lot::new(
        METHANOL_RECORD,
        "wood-distillery",
        vec![Component::Chemical {
            record: METHANOL_RECORD.into(),
            formula: "CH4O".into(),
            phase: "l".into(),
            mol: meoh_mol,
        }],
    );
    let acetic_acid = Lot::new(
        ACETIC_ACID_RECORD,
        "wood-distillery",
        vec![Component::Chemical {
            record: ACETIC_ACID_RECORD.into(),
            formula: "C2H4O2".into(),
            phase: "l".into(),
            mol: acoh_mol,
        }],
    );
    let decomp_water = Lot::new(
        WATER_SPECIES,
        "wood-distillery",
        vec![Component::Chemical {
            record: WATER_SPECIES.into(),
            formula: "H2O".into(),
            phase: "l".into(),
            mol: h2o_mol,
        }],
    );

    // Non-condensable wood gas (CO2, CO, CH4, H2) + trace acetone burned under retorts.
    let gas_kg = dry_kg * w.gas_yield_dry;
    let [f_co2, f_co, f_ch4, f_h2] = w.gas_mass_fractions;
    let gas_lot = Lot::new(
        WOOD_GAS_FUEL_RECORD,
        "wood-distillery",
        vec![
            Component::Chemical {
                record: CO2_SPECIES.into(),
                formula: "CO2".into(),
                phase: "g".into(),
                mol: gas_kg * f_co2 / t.molar_kg("CO2")?,
            },
            Component::Chemical {
                record: CO_SPECIES.into(),
                formula: "CO".into(),
                phase: "g".into(),
                mol: gas_kg * f_co / t.molar_kg("CO")?,
            },
            Component::Chemical {
                record: METHANE_RECORD.into(),
                formula: "CH4".into(),
                phase: "g".into(),
                mol: gas_kg * f_ch4 / t.molar_kg("CH4")?,
            },
            Component::Chemical {
                record: HYDROGEN_RECORD.into(),
                formula: "H2".into(),
                phase: "g".into(),
                mol: gas_kg * f_h2 / t.molar_kg("H2")?,
            },
            Component::Chemical {
                record: ACETONE_RECORD.into(),
                formula: "C3H6O".into(),
                phase: "l".into(),
                mol: acet_mol,
            },
        ],
    );
    let fuel_gas_elements = gas_lot
        .element_mol(&t.elements)
        .map_err(|e| ResinError::Data(e.to_string()))?;
    // Non-combustible CO2 does not enter `kiln::fuel` (which requires O <= C on the
    // combustible fraction); burnable CO, CH4, H2, and acetone supply the heating value.
    let combustible_comps: Vec<Component> = gas_lot
        .components
        .iter()
        .filter(|c| !matches!(c, Component::Chemical { record, .. } if record == CO2_SPECIES))
        .cloned()
        .collect();
    let combustible_lot = Lot::new(WOOD_GAS_FUEL_RECORD, "wood-distillery", combustible_comps);
    let combustible_elements = combustible_lot
        .element_mol(&t.elements)
        .map_err(|e| ResinError::Data(e.to_string()))?;
    let combustible_mass = combustible_lot
        .mass_kg(&t.elements)
        .map_err(|e| ResinError::Data(e.to_string()))?;
    let fuel_gas_heat_j = if combustible_mass > 1e-12 {
        let gas_matrix = element_matrix(WOOD_GAS_FUEL_RECORD, &combustible_elements, &t.elements)?
            .ok_or_else(|| ResinError::Data("empty combustible wood gas".into()))?;
        let fuel_props = kiln::fuel(
            &Lot::new(WOOD_GAS_FUEL_RECORD, "wood-distillery", vec![gas_matrix]),
            &t.elements,
        )
        .map_err(|e| ResinError::Data(e.to_string()))?;
        combustible_mass * fuel_props.combustion_j_per_kg
    } else {
        0.0
    };

    // Trace phenol in wood tar (<= 1% creosote bound per Thorpe Vol. V p. 787)
    let trace_phenol_mol =
        (dry_kg * w.total_tar_yield_dry * w.tar_phenol_fraction) / t.molar_kg("C6H6O")?;
    let trace_phenol_lot = Lot::new(
        WOOD_TAR_RECORD,
        "wood-distillery",
        vec![Component::Chemical {
            record: PHENOL_RECORD.into(),
            formula: "C6H6O".into(),
            phase: "l".into(),
            mol: trace_phenol_mol,
        }],
    );

    let (accounted_el, _) = works_balance(
        &[
            &charcoal,
            &methanol,
            &acetic_acid,
            &decomp_water,
            &gas_lot,
            &trace_phenol_lot,
        ],
        &t.elements,
    )?;
    let _ = ash_el;
    let mut tar_rem = BTreeMap::new();
    for (sym, fed) in &wood_elements {
        let used = accounted_el.get(sym).copied().unwrap_or(0.0);
        let left = fed - used;
        if left < -1e-9 * fed.abs().max(1.0) {
            return Err(ResinError::Data(format!(
                "wood distillery element {sym} over-accounted: {left}"
            )));
        }
        if left > 1e-12 {
            tar_rem.insert(sym.clone(), left);
        }
    }
    let mut tar_comps = vec![Component::Chemical {
        record: PHENOL_RECORD.into(),
        formula: "C6H6O".into(),
        phase: "l".into(),
        mol: trace_phenol_mol,
    }];
    if let Some(m) = element_matrix(WOOD_TAR_LABEL, &tar_rem, &t.elements)? {
        tar_comps.push(m);
    }
    let wood_tar = Lot::new(WOOD_TAR_RECORD, "wood-distillery", tar_comps);

    check_works_balance(
        &[wood],
        &[
            &charcoal,
            &methanol,
            &acetic_acid,
            &decomp_water,
            &gas_lot,
            &wood_tar,
        ],
        &t.elements,
        "wood_distillery",
    )?;

    let gross_heat_j = dry_kg * cs.process_heat_j_per_kg_wood / cs.furnace_efficiency;
    let net_fuel_heat_j = (gross_heat_j - fuel_gas_heat_j).max(0.0);

    Ok(WoodDistilleryBatch {
        broadleaf,
        dry_wood_kg: dry_kg,
        charcoal,
        methanol,
        acetic_acid,
        wood_tar,
        fuel_gas_elements,
        fuel_gas_heat_j,
        decomp_water,
        net_fuel_heat_j,
    })
}

// ------------------------------------------------------------------ 2. Formalin Works

#[derive(Debug, Clone, PartialEq)]
pub struct FormalinWorksBatch {
    pub methanol_kg: f64,
    pub o2_in: Lot,
    pub scrubber_water_kg: f64,
    pub formalin: Lot,
    pub offgas: Lot,
    pub fuel_heat_j: f64,
}

pub fn run_formalin_works(methanol: &Lot, t: &Tables) -> Result<FormalinWorksBatch, ResinError> {
    let cs = &settings()?.formalin_works;
    let org_meoh = works_lot_to_organic(methanol, t)?;
    let meoh_kg = t.mass_kg(&org_meoh)?;
    require(meoh_kg > 1e-9, "short")?;

    let meoh_mol = org_meoh.mol_of(METHANOL_RECORD, Phase::Liquid);
    require(meoh_mol > 1e-9, "kind")?;

    let o2_kg = meoh_mol * cs.o2_per_meoh_mol * t.molar_kg("O2")?;
    let scrubber_water_kg = meoh_kg * cs.scrubber_water_per_meoh_kg;
    let o2_org = super::oxygen_lot(o2_kg, "formalin-air", t)?;
    let w_org = super::water_lot(scrubber_water_kg, "formalin-scrubber-water", t)?;

    let batch = oxidize_methanol(
        (&org_meoh, meoh_kg),
        (&o2_org, o2_kg),
        Some((&w_org, scrubber_water_kg)),
        true,
        cs.catalyst_temperature_c + CELSIUS_K,
        t,
    )?;

    let o2_in = organic_to_works_lot(&o2_org, O2_SPECIES, "formalin-air", t)?;
    let water_in = organic_to_works_lot(&w_org, WATER_SPECIES, "formalin-scrubber-water", t)?;
    let formalin = organic_to_works_lot(&batch.formalin, FORMALIN_RECORD, "formalin-works", t)?;
    let offgas = organic_to_works_lot(&batch.offgas, CO2_SPECIES, "formalin-works", t)?;

    check_works_balance(
        &[methanol, &o2_in, &water_in],
        &[&formalin, &offgas],
        &t.elements,
        "formalin_works",
    )?;

    Ok(FormalinWorksBatch {
        methanol_kg: meoh_kg,
        o2_in,
        scrubber_water_kg,
        formalin,
        offgas,
        fuel_heat_j: meoh_kg * cs.process_heat_j_per_kg_meoh / cs.boiler_efficiency,
    })
}

// ------------------------------------------------------------------ 3. Tar Phenol Extraction Works

#[derive(Debug, Clone, PartialEq)]
pub struct TarPhenolRequirements {
    pub middle_oil_kg: f64,
    pub phenol_in_oil_kg: f64,
    pub naoh_mol: f64,
    pub h2so4_mol: f64,
}

pub fn tar_phenol_requirements(
    middle_oil: &Lot,
    t: &Tables,
) -> Result<TarPhenolRequirements, ResinError> {
    let cs = &settings()?.tar_phenol_works;
    let middle_oil_kg = middle_oil
        .mass_kg(&t.elements)
        .map_err(|e| ResinError::Data(e.to_string()))?;
    let phenol_mol = middle_oil
        .components
        .iter()
        .filter_map(|c| match c {
            Component::Chemical { record, mol, .. } if record == PHENOL_RECORD => Some(*mol),
            _ => None,
        })
        .sum::<f64>();
    require(phenol_mol > 1e-9, "short")?;
    let naoh_mol = phenol_mol * cs.naoh_per_phenol_mol;
    // Excess NaOH (~(naoh_per_phenol_mol - 0.98)*ph) + 0.98*ph phenoxide -> 0.5 * naoh_mol H2SO4
    let h2so4_mol = 0.5 * naoh_mol * cs.h2so4_excess_factor;
    Ok(TarPhenolRequirements {
        middle_oil_kg,
        phenol_in_oil_kg: phenol_mol * t.molar_kg("C6H6O")?,
        naoh_mol,
        h2so4_mol,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct TarPhenolBatch {
    pub phenol: Lot,
    pub dephenolated_oil: Lot,
    pub spent_liquor: Lot,
    pub fuel_heat_j: f64,
}

/// Extract phenol from `TAR_MIDDLE_OIL` using NaOH and H2SO4 (Q4 Option A).
/// Non-phenol components of `middle_oil` (naphthalene, neutral oil matrix) pass
/// unchanged into `dephenolated_oil` (stored as `TAR_HEAVY_OIL`).
pub fn run_tar_phenol_works(
    middle_oil: &Lot,
    naoh_mol: f64,
    naoh_water_kg: f64,
    h2so4_mol: f64,
    acid_water_kg: f64,
    t: &Tables,
) -> Result<TarPhenolBatch, ResinError> {
    let cs = &settings()?.tar_phenol_works;
    let (phenol_mol, non_phenol_oil) = split_chemical_record(middle_oil, PHENOL_RECORD, 1.0);
    require(phenol_mol > 1e-9, "short")?;
    require(naoh_mol >= phenol_mol, "ratio")?;
    require(h2so4_mol >= 0.5 * naoh_mol, "ratio")?;

    // Build an organic lot carrying the phenol + dummy coal-tar-oil tag for `extract_tar_phenol`.
    let ph_org = super::make_lot(
        super::COAL_TAR_OIL_RECORD,
        "tar-middle-oil",
        vec![OrganicComponent {
            record: PHENOL_RECORD.into(),
            phase: Phase::Liquid,
            mol: phenol_mol,
        }],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let naoh_kg_pure = naoh_mol * t.molar_kg("NaOH")?;
    let naoh_sol_water_kg =
        naoh_water_kg.max(naoh_kg_pure * (1.0 / cs.naoh_solution_wt_fraction - 1.0));
    let extra_wash_water_kg = (naoh_sol_water_kg - naoh_water_kg).max(0.0);
    let naoh_org = super::make_lot(
        NAOH_RECORD,
        "tar-phenol-naoh",
        vec![
            OrganicComponent {
                record: NAOH_RECORD.into(),
                phase: Phase::Aqueous,
                mol: naoh_mol,
            },
            OrganicComponent {
                record: WATER_SPECIES.into(),
                phase: Phase::Liquid,
                mol: naoh_sol_water_kg / t.molar_kg("H2O")?,
            },
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let ext = extract_tar_phenol(
        &ph_org,
        t.mass_kg(&ph_org)?,
        &naoh_org,
        t.mass_kg(&naoh_org)?,
        t,
    )?;

    let h2so4_org = super::make_lot(
        H2SO4_RECORD,
        "tar-phenol-acid",
        vec![
            OrganicComponent {
                record: H2SO4_AQ_SPECIES.into(),
                phase: Phase::Aqueous,
                mol: h2so4_mol,
            },
            OrganicComponent {
                record: WATER_SPECIES.into(),
                phase: Phase::Liquid,
                mol: acid_water_kg / t.molar_kg("H2O")?,
            },
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let rec = acidify_phenoxide(
        &ext.phenoxide_liquor,
        t.mass_kg(&ext.phenoxide_liquor)?,
        &h2so4_org,
        t.mass_kg(&h2so4_org)?,
        t,
    )?;

    let phenol = organic_to_works_lot(&rec.phenol, PHENOL_RECORD, "tar-phenol-works", t)?;
    let mut dephenolated_oil = Lot::new(
        TAR_HEAVY_OIL_RECORD,
        "tar-phenol-works",
        non_phenol_oil.components,
    );
    let raff_works =
        organic_to_works_lot(&ext.raffinate, TAR_HEAVY_OIL_RECORD, "tar-phenol-works", t)?;
    dephenolated_oil.components.extend(raff_works.components);
    let spent_liquor = organic_to_works_lot(
        &rec.spent_liquor,
        WATER_SPECIES,
        "tar-phenol-spent-liquor",
        t,
    )?;

    let naoh_in = Lot::new(
        NAOH_RECORD,
        "naoh",
        vec![
            Component::Chemical {
                record: NAOH_RECORD.into(),
                formula: "NaOH".into(),
                phase: "aq".into(),
                mol: naoh_mol,
            },
            Component::Chemical {
                record: WATER_SPECIES.into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: (naoh_water_kg + extra_wash_water_kg) / t.molar_kg("H2O")?,
            },
        ],
    );
    let acid_in = Lot::new(
        H2SO4_RECORD,
        "h2so4",
        vec![
            Component::Chemical {
                record: H2SO4_AQ_SPECIES.into(),
                formula: "H2SO4".into(),
                phase: "aq".into(),
                mol: h2so4_mol,
            },
            Component::Chemical {
                record: WATER_SPECIES.into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: acid_water_kg / t.molar_kg("H2O")?,
            },
        ],
    );
    check_works_balance(
        &[middle_oil, &naoh_in, &acid_in],
        &[&phenol, &dephenolated_oil, &spent_liquor],
        &t.elements,
        "tar_phenol_works",
    )?;

    let phenol_kg = lot_chemical_kg(&phenol, PHENOL_RECORD, t)?;
    Ok(TarPhenolBatch {
        phenol,
        dephenolated_oil,
        spent_liquor,
        fuel_heat_j: phenol_kg * cs.process_heat_j_per_kg_phenol / cs.boiler_efficiency,
    })
}

// ------------------------------------------------------------------ 4. Synthetic Phenol Works

#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticPhenolRequirements {
    pub benzene_kg: f64,
    pub benzene_mol: f64,
    pub h2so4_sulf_mol: f64,
    pub h2so4_acid_mol: f64,
    pub h2so4_total_mol: f64,
    pub cao_lime_mol: f64,
    pub soda_ash_mol: f64,
    pub naoh_mol: f64,
}

pub fn synthetic_phenol_requirements(
    benzene_kg: f64,
    t: &Tables,
) -> Result<SyntheticPhenolRequirements, ResinError> {
    require(benzene_kg.is_finite() && benzene_kg > 1e-9, "short")?;
    let b_mol = benzene_kg / t.molar_kg("C6H6")?;
    let h2so4_sulf_mol = 1.2 * b_mol;
    let h2so4_acid_mol = 1.05 * b_mol;
    Ok(SyntheticPhenolRequirements {
        benzene_kg,
        benzene_mol: b_mol,
        h2so4_sulf_mol,
        h2so4_acid_mol,
        h2so4_total_mol: h2so4_sulf_mol + h2so4_acid_mol,
        cao_lime_mol: 0.78 * b_mol,
        soda_ash_mol: 0.55 * b_mol,
        naoh_mol: 2.1 * b_mol,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticPhenolWorksBatch {
    pub benzene_kg: f64,
    pub phenol: Lot,
    pub residual_oil: Lot,
    pub solid_cake: Lot,
    pub spent_liquor: Lot,
    pub fuel_heat_j: f64,
}

/// Synthesize phenol from the `substance.benzene` inside `light_oil_or_benzene`
/// (from `TAR_LIGHT_OIL` or pure benzene) via sulfonation -> lime neutralization
/// -> soda ash metathesis -> caustic fusion (>310 C) -> acidification.
/// Always open with NO research unlock.
pub fn run_synthetic_phenol_works(
    light_oil_or_benzene: &Lot,
    benzene_fraction: f64,
    acid_water_kg: f64,
    naoh_water_kg: f64,
    t: &Tables,
) -> Result<SyntheticPhenolWorksBatch, ResinError> {
    let cs = &settings()?.synthetic_phenol_works;
    let (b_mol, residual_oil_parts) =
        split_chemical_record(light_oil_or_benzene, BENZENE_RECORD, benzene_fraction);
    require(b_mol > 1e-9, "short")?;
    let benzene_kg = b_mol * t.molar_kg("C6H6")?;
    let bz_org = super::benzene_lot(benzene_kg, "synthetic-phenol-works", t)?;
    let syn = synthesize_phenol_from_benzene(
        &bz_org,
        benzene_kg,
        cs.fusion_temperature_c + CELSIUS_K,
        cs.fusion_pressure_pa,
        t,
    )?;

    let phenol = organic_to_works_lot(&syn.phenol, PHENOL_RECORD, "synthetic-phenol-works", t)?;
    let residual_oil = Lot::new(
        TAR_HEAVY_OIL_RECORD,
        "synthetic-phenol-works",
        residual_oil_parts.components,
    );

    // Split byproduct_cake_and_liquor into solid cake (Land) and aqueous salt liquor (River).
    let mut cake_comps = Vec::new();
    let mut cake_unid = Vec::new();
    let mut liq_comps = Vec::new();
    for c in &syn.byproduct_cake_and_liquor.components {
        match c.phase {
            Phase::Solid => cake_comps.push(c.clone()),
            _ => liq_comps.push(c.clone()),
        }
    }
    for u in &syn.byproduct_cake_and_liquor.unidentified {
        cake_unid.push(u.clone());
    }
    // Carry any extra water brought by warehouse lead-chamber acid and caustic lye into spent_liquor.
    if acid_water_kg + naoh_water_kg > 0.0 {
        liq_comps.push(OrganicComponent {
            record: WATER_SPECIES.into(),
            phase: Phase::Liquid,
            mol: (acid_water_kg + naoh_water_kg) / t.molar_kg("H2O")?,
        });
    }
    let cake_org = super::make_lot(
        CACO3_SPECIES,
        "synthetic-phenol-cake",
        cake_comps,
        cake_unid,
        Vec::new(),
        t,
    )?;
    let liq_org = super::make_lot(
        WATER_SPECIES,
        "synthetic-phenol-liquor",
        liq_comps,
        Vec::new(),
        Vec::new(),
        t,
    )?;

    let solid_cake = organic_to_works_lot(&cake_org, CACO3_SPECIES, "synthetic-phenol-cake", t)?;
    let spent_liquor = organic_to_works_lot(&liq_org, WATER_SPECIES, "synthetic-phenol-liquor", t)?;

    // Build equivalent input reagent lots for element conservation check:
    // Note: syn.reagents_fed carries `0.78 * b_mol` Ca(OH)2, which came from `0.78 * b_mol` CaO +
    // `0.78 * b_mol` slaking river water.
    let mut reg_lot = organic_to_works_lot(
        &syn.reagents_fed,
        BENZENE_RECORD,
        "synthetic-phenol-reagents",
        t,
    )?;
    if acid_water_kg + naoh_water_kg > 0.0 {
        reg_lot.components.push(Component::Chemical {
            record: WATER_SPECIES.into(),
            formula: "H2O".into(),
            phase: "l".into(),
            mol: (acid_water_kg + naoh_water_kg) / t.molar_kg("H2O")?,
        });
    }
    let _ = (
        NA2SO3_RECORD,
        NA2SO4_SPECIES,
        CAOH2_SPECIES,
        NA2CO3_SPECIES,
        SULFONATE_GYPSUM_LABEL,
        H2SO4_LIQUID_SPECIES,
    );

    check_works_balance(
        &[light_oil_or_benzene, &reg_lot],
        &[&phenol, &residual_oil, &solid_cake, &spent_liquor],
        &t.elements,
        "synthetic_phenol_works",
    )?;

    Ok(SyntheticPhenolWorksBatch {
        benzene_kg,
        phenol,
        residual_oil,
        solid_cake,
        spent_liquor,
        fuel_heat_j: benzene_kg * cs.process_heat_j_per_kg_benzene / cs.furnace_efficiency,
    })
}

// ------------------------------------------------------------------ 5. Phenolic Resin Works

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhenolicMethod {
    /// One-stage Bakelite Heat & Pressure resol (`CH2O/phenol = 1.25`).
    #[default]
    Resol,
    /// Two-stage acid novolak + hexamethylenetetramine (`CH2O/phenol = 0.75`, `5.5:1` phenol:hexa).
    NovolakHexa,
}

impl PhenolicMethod {
    pub const ALL: [Self; 2] = [Self::Resol, Self::NovolakHexa];
    pub fn code(self) -> &'static str {
        match self {
            Self::Resol => "resol",
            Self::NovolakHexa => "novolak_hexa",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.code() == code)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhenolicRequirements {
    pub phenol_kg: f64,
    pub condensation_formalin_kg: f64,
    pub hexa_formalin_kg: f64,
    pub total_formalin_kg: f64,
    pub nh3_mol: f64,
    pub wood_flour_kg: f64,
}

pub fn phenolic_requirements(
    phenol_kg: f64,
    method: PhenolicMethod,
    filled: bool,
    t: &Tables,
) -> Result<PhenolicRequirements, ResinError> {
    require(phenol_kg.is_finite() && phenol_kg > 1e-9, "short")?;
    let cs = &settings()?.phenolic_resin_works;
    let tbl = data::sourced(&t.ledger)?;
    let ch2o_wt = tbl.formalin.grade_ch2o_wt_percent / 100.0;
    let ph_mol = phenol_kg / t.molar_kg("C6H6O")?;
    let m_ch2o = t.molar_kg("CH2O")?;

    let cond_ch2o_mol = match method {
        PhenolicMethod::Resol => ph_mol * cs.resol_ch2o_per_phenol_mol,
        PhenolicMethod::NovolakHexa => ph_mol * cs.novolak_ch2o_per_phenol_mol,
    };
    let condensation_formalin_kg = cond_ch2o_mol * m_ch2o / ch2o_wt;

    let (hexa_formalin_kg, nh3_mol) = match method {
        PhenolicMethod::Resol => (0.0, 0.0),
        PhenolicMethod::NovolakHexa => {
            // 1 mol hexa = 6 mol CH2O (and make_hexa has 96% conversion on CH2O fed).
            let target_hexa_mol = ph_mol / cs.novolak_phenol_per_hexa_mol;
            let needed_ch2o_mol = (target_hexa_mol * 6.0) / 0.96;
            let f_kg = needed_ch2o_mol * m_ch2o / ch2o_wt;
            let nh3 = needed_ch2o_mol * (4.0 / 6.0) * 1.02;
            (f_kg, nh3)
        }
    };
    let wood_flour_kg = if filled {
        phenol_kg * cs.wood_flour_per_phenol_kg
    } else {
        0.0
    };
    Ok(PhenolicRequirements {
        phenol_kg,
        condensation_formalin_kg,
        hexa_formalin_kg,
        total_formalin_kg: condensation_formalin_kg + hexa_formalin_kg,
        nh3_mol,
        wood_flour_kg,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhenolicResinBatch {
    pub product: Lot,
    pub condensate_liquor: Lot,
    pub cure_offgas: Lot,
    pub fuel_heat_j: f64,
}

pub fn run_phenolic_resin_works(
    phenol: &Lot,
    formalin: &Lot,
    ammonia: Option<&Lot>,
    wood: Option<&Lot>,
    method: PhenolicMethod,
    filled: bool,
    t: &Tables,
) -> Result<PhenolicResinBatch, ResinError> {
    let cs = &settings()?.phenolic_resin_works;
    let ph_org = works_lot_to_organic(phenol, t)?;
    let fm_org = works_lot_to_organic(formalin, t)?;
    let ph_kg = t.mass_kg(&ph_org)?;
    let req = phenolic_requirements(ph_kg, method, filled, t)?;

    let cond_fm_kg = req.condensation_formalin_kg;
    let fm_total_kg = t.mass_kg(&fm_org)?;
    require(fm_total_kg + 1e-9 >= req.total_formalin_kg, "short")?;

    let (catalyst, mut extra_liq_comps, mut extra_unid) = match method {
        PhenolicMethod::Resol => (PfCatalyst::Base, Vec::new(), Vec::new()),
        PhenolicMethod::NovolakHexa => (PfCatalyst::Acid, Vec::new(), Vec::new()),
    };

    let cond = condense_phenolic(
        &ph_org,
        ph_kg,
        &fm_org,
        cond_fm_kg.min(fm_total_kg),
        catalyst,
        cs.condensation_temperature_c + CELSIUS_K,
        t,
    )?;

    let mut resin_for_compound = cond.resin;
    let hexa_lot_opt = if method == PhenolicMethod::NovolakHexa {
        let rem_fm_kg = (fm_total_kg - cond_fm_kg).max(0.0);
        let (_, fm_for_hexa_opt) = super::take_kg(&fm_org, cond_fm_kg.min(fm_total_kg), t)?;
        let fm_for_hexa = fm_for_hexa_opt.ok_or(ResinError::Refused("short"))?;
        let am_lot = ammonia.ok_or(ResinError::Refused("short"))?;
        let am_org = works_lot_to_organic(am_lot, t)?;
        let am_kg = t.mass_kg(&am_org)?;
        let hx = make_hexa(&fm_for_hexa, rem_fm_kg, &am_org, am_kg, t)?;
        extra_liq_comps.extend(hx.mother_liquor.components);
        extra_unid.extend(hx.mother_liquor.unidentified);
        Some(hx.hexa)
    } else {
        None
    };

    let wood_flour_opt = if filled {
        let w_lot = wood.ok_or(ResinError::Refused("short"))?;
        let w_org = works_lot_to_organic(w_lot, t)?;
        // Convert wood's C/H/O organic matrix to WOOD_FLOUR_LABEL while keeping ash unchanged.
        let mut wf_el = BTreeMap::new();
        let mut wf_ash = Vec::new();
        for u in &w_org.unidentified {
            if !u.element_mol.is_empty() {
                for (sym, mol) in &u.element_mol {
                    *wf_el.entry(sym.clone()).or_default() += mol;
                }
            } else {
                wf_ash.push(u.clone());
            }
        }
        let mut wf_unid = vec![UnidentifiedComposition::from_element_mol(
            WOOD_FLOUR_LABEL,
            Some(Phase::Solid),
            None,
            wf_el,
            0.0,
            &t.elements,
        )?];
        wf_unid.extend(wf_ash);
        let wf_org = super::make_lot(
            super::WOOD_FLOUR_RECORD,
            "wood-flour",
            w_org.components,
            wf_unid,
            Vec::new(),
            t,
        )?;
        Some(wf_org)
    } else {
        None
    };

    if wood_flour_opt.is_some() || hexa_lot_opt.is_some() {
        let r_kg = t.mass_kg(&resin_for_compound)?;
        let wf_arg = wood_flour_opt
            .as_ref()
            .map(|l| Ok::<_, ResinError>((l, t.mass_kg(l)?)))
            .transpose()?;
        let hx_arg = hexa_lot_opt
            .as_ref()
            .map(|l| Ok::<_, ResinError>((l, t.mass_kg(l)?)))
            .transpose()?;
        resin_for_compound = compound_phenolic(&resin_for_compound, r_kg, wf_arg, hx_arg, t)?;
    }

    let cured = cure_phenolic(
        &resin_for_compound,
        cs.cure_temperature_c + CELSIUS_K,
        cs.cure_pressure_pa,
        cs.cure_minutes,
        t,
    )?;

    let product = organic_to_works_lot(
        &cured.product,
        CURED_PHENOLIC_RECORD,
        "phenolic-resin-works",
        t,
    )?;

    let mut liq_comps = cond.condensate_liquor.components;
    liq_comps.extend(extra_liq_comps);
    // Liquid water in cure_phenolic offgas goes into condensate_liquor; gas NH3 goes to cure_offgas.
    let mut gas_comps = Vec::new();
    for c in cured.offgas_or_condensate.components {
        match c.phase {
            Phase::Gas => gas_comps.push(c),
            _ => liq_comps.push(c),
        }
    }
    let liq_org = super::make_lot(
        WATER_SPECIES,
        "phenolic-condensate",
        liq_comps,
        extra_unid,
        Vec::new(),
        t,
    )?;
    let gas_org = super::make_lot(
        AMMONIA_GAS_SPECIES,
        "phenolic-cure-gas",
        gas_comps,
        Vec::new(),
        Vec::new(),
        t,
    )?;

    let condensate_liquor =
        organic_to_works_lot(&liq_org, WATER_SPECIES, "phenolic-condensate", t)?;
    let cure_offgas = organic_to_works_lot(&gas_org, AMMONIA_GAS_SPECIES, "phenolic-cure-gas", t)?;

    let mut before_lots: Vec<&Lot> = vec![phenol, formalin];
    if let Some(a) = ammonia {
        before_lots.push(a);
    }
    if let Some(w) = wood {
        before_lots.push(w);
    }
    check_works_balance(
        &before_lots,
        &[&product, &condensate_liquor, &cure_offgas],
        &t.elements,
        "phenolic_resin_works",
    )?;

    Ok(PhenolicResinBatch {
        product,
        condensate_liquor,
        cure_offgas,
        fuel_heat_j: ph_kg * cs.process_heat_j_per_kg_phenol / cs.boiler_efficiency,
    })
}

// ------------------------------------------------------------------ 6. Casein Plastic Works

#[derive(Debug, Clone, PartialEq)]
pub struct CaseinPlasticRequirements {
    pub milk_kg: f64,
    pub h2so4_kg: f64,
    pub expected_dry_casein_kg: f64,
    pub formalin_kg: f64,
    pub bath_dilution_water_kg: f64,
}

pub fn casein_plastic_requirements(
    milk_kg: f64,
    t: &Tables,
) -> Result<CaseinPlasticRequirements, ResinError> {
    require(milk_kg.is_finite() && milk_kg > 1e-9, "short")?;
    let cs = &settings()?.casein_plastic_works;
    let ms = &data::settings()?.milk;
    let tbl = data::sourced(&t.ledger)?;
    let h2so4_kg = milk_kg * cs.h2so4_per_milk_kg;
    let expected_dry_casein_kg = milk_kg * ms.casein_fraction
        / (1.0 - ms.dried_moisture_fraction - ms.dried_residual_ash_fraction);
    let formalin_kg = expected_dry_casein_kg * cs.formalin_per_dry_casein_kg;
    let ch2o_kg = formalin_kg * (tbl.formalin.grade_ch2o_wt_percent / 100.0);
    let target_bath_kg = ch2o_kg / cs.hardening_bath_ch2o_wt_fraction;
    let bath_dilution_water_kg = (target_bath_kg - formalin_kg).max(0.0);
    Ok(CaseinPlasticRequirements {
        milk_kg,
        h2so4_kg,
        expected_dry_casein_kg,
        formalin_kg,
        bath_dilution_water_kg,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaseinPlasticWorksBatch {
    pub milk_kg: f64,
    pub dry_casein_kg: f64,
    pub dilution_water_kg: f64,
    pub plastic: Lot,
    pub whey: Lot,
    pub spent_bath: Lot,
    pub fuel_heat_j: f64,
}

pub fn run_casein_plastic_works(
    milk: &Lot,
    acid_h2so4_kg: f64,
    acid_water_kg: f64,
    formalin: &Lot,
    t: &Tables,
) -> Result<CaseinPlasticWorksBatch, ResinError> {
    let cs = &settings()?.casein_plastic_works;
    let milk_kg = milk
        .mass_kg(&t.elements)
        .map_err(|e| ResinError::Data(e.to_string()))?;
    require(milk_kg > 1e-9, "short")?;

    // Reconstruct the exact `skim_milk_lot` and verify its element/unresolved match against `milk`.
    let milk_org = skim_milk_lot(milk_kg, "casein-works", t)?;
    let milk_check = organic_to_works_lot(&milk_org, SKIM_MILK_RECORD, "casein-works", t)?;
    check_works_balance(&[milk], &[&milk_check], &t.elements, "skim_milk_identity")?;

    let acid_org = super::make_lot(
        H2SO4_RECORD,
        "casein-acid",
        vec![
            OrganicComponent {
                record: H2SO4_AQ_SPECIES.into(),
                phase: Phase::Aqueous,
                mol: acid_h2so4_kg / t.molar_kg("H2SO4")?,
            },
            OrganicComponent {
                record: WATER_SPECIES.into(),
                phase: Phase::Liquid,
                mol: acid_water_kg / t.molar_kg("H2O")?,
            },
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;

    let curd = coagulate_milk(
        &milk_org,
        milk_kg,
        super::MilkCoagulant::SulfuricAcid,
        Some((&acid_org, acid_h2so4_kg + acid_water_kg)),
        cs.coagulation_temperature_c + CELSIUS_K,
        t,
    )?;

    let dry_casein_kg = t.mass_kg(&curd.dry_casein)?;
    let fm_org = works_lot_to_organic(formalin, t)?;
    let fm_kg = t.mass_kg(&fm_org)?;
    let ch2o_kg = fm_org.mol_of(FORMALDEHYDE_RECORD, Phase::Aqueous) * t.molar_kg("CH2O")?;
    let target_bath_kg = ch2o_kg / cs.hardening_bath_ch2o_wt_fraction;
    let dilution_water_kg = (target_bath_kg - fm_kg).max(0.0);
    let dil_water_org = super::water_lot(dilution_water_kg, "casein-bath-dilution", t)?;
    let bath_org = super::combine_lots(
        FORMALIN_RECORD,
        "casein-hardening-bath",
        &[&fm_org, &dil_water_org],
        t,
    )?;
    let bath_kg = t.mass_kg(&bath_org)?;

    let hardened = harden_casein(
        &curd.dry_casein,
        dry_casein_kg,
        &bath_org,
        bath_kg,
        cs.hardening_days,
        cs.hardening_temperature_c + CELSIUS_K,
        t,
    )?;

    let plastic = organic_to_works_lot(
        &hardened.plastic,
        CASEIN_PLASTIC_RECORD,
        "casein-plastic-works",
        t,
    )?;
    let whey = organic_to_works_lot(&curd.whey, super::WHEY_RECORD, "casein-whey", t)?;
    let spent_bath = organic_to_works_lot(
        &hardened.spent_bath,
        FORMALIN_RECORD,
        "casein-spent-bath",
        t,
    )?;

    let acid_in = organic_to_works_lot(&acid_org, H2SO4_RECORD, "casein-acid", t)?;
    let dil_in = organic_to_works_lot(&dil_water_org, WATER_SPECIES, "casein-bath-dilution", t)?;
    check_works_balance(
        &[milk, &acid_in, formalin, &dil_in],
        &[&plastic, &whey, &spent_bath],
        &t.elements,
        "casein_plastic_works",
    )?;

    Ok(CaseinPlasticWorksBatch {
        milk_kg,
        dry_casein_kg,
        dilution_water_kg,
        plastic,
        whey,
        spent_bath,
        fuel_heat_j: milk_kg * cs.process_heat_j_per_kg_milk / cs.boiler_efficiency,
    })
}
