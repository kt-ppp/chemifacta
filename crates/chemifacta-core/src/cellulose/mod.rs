//! POLY1d regenerated cellulose chemistry: sulfite & soda wood pulping,
//! dissolving pulp purification, carbon disulfide synthesis (retort & electric),
//! viscose mercerization / xanthation / ripening / spinning / cellophane casting,
//! and cuprammonium dissolution & stretch spinning.
//!
//! No nitrocellulose fiber or reaction is modeled (Decision 4).
//! Every operation is deterministic and strictly conserves elements C, H, O, N,
//! S, Na, Cu, Zn, Ca, Cl.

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
    polymer::{Ends, Link, Measure, PolymerComponent, Topology},
    species::Phase,
};

// ------------------------------------------------------------------ Record IDs

pub use crate::resin::{
    AMMONIA_AQ_RECORD, BROADLEAF_WOOD_RECORD, CACO3_SPECIES, CHARCOAL_RECORD, CO2_SPECIES,
    CONIFER_WOOD_RECORD, H2SO4_LIQUID_SPECIES, H2SO4_RECORD, NA2SO4_SPECIES, NAOH_RECORD,
    WATER_SPECIES, WATER_VAPOR_SPECIES,
};

pub const CS2_RECORD: &str = "substance.carbon_disulfide";
pub const CA_BISULFITE_RECORD: &str = "substance.calcium_bisulfite";
pub const NA2S_RECORD: &str = "substance.sodium_sulfide";
pub const CUOH2_RECORD: &str = "substance.copper_hydroxide";
pub const CUSO4_RECORD: &str = "substance.chalcocyanite";
pub const ZNSO4_RECORD: &str = "substance.zinkosite";
pub const GLUCOSE_RECORD: &str = "substance.glucose";
pub const GLYCEROL_RECORD: &str = "substance.glycerol";
pub const BLEACH_COMPOUND_RECORD: &str = "substance.bleaching_powder_compound";
pub const CACL2_RECORD: &str = "species.legacy_026";
pub const SO2_GAS_SPECIES: &str = "species.legacy_055";
pub const SO2_AQ_SPECIES: &str = "species.legacy_073";
pub const SULFUR_SPECIES: &str = "species.legacy_063";
pub const H2S_RECORD: &str = "substance.hydrogen_sulfide";
pub const AMMONIUM_SULFATE_RECORD: &str = "substance.mascagnite";
pub const GRAPHITE_CARBON_SPECIES: &str = "species.legacy_056";

pub const POLYMER_CELLULOSE: &str = "polymer.cellulose";
pub const ANHYDROGLUCOSE_UNIT: &str = "unit.beta_1_4_anhydroglucose";
pub const XANTHIC_SUBSTITUENT: &str = "substituent.xanthic_acid";

pub const SULFITE_PULP_RECORD: &str = "material.sulfite_pulp";
pub const SODA_PULP_RECORD: &str = "material.soda_pulp";
pub const DISSOLVING_PULP_RECORD: &str = "material.dissolving_pulp";
pub const ALKALI_CELLULOSE_RECORD: &str = "material.alkali_cellulose";
pub const CELLULOSE_XANTHATE_RECORD: &str = "material.cellulose_xanthate";
pub const VISCOSE_RECORD: &str = "material.viscose";
pub const CUPRAMMONIUM_CELLULOSE_RECORD: &str = "material.cuprammonium_cellulose";
pub const VISCOSE_RAYON_RECORD: &str = "material.viscose_rayon";
pub const CELLOPHANE_RECORD: &str = "material.cellophane";
pub const CUPRAMMONIUM_RAYON_RECORD: &str = "material.cuprammonium_rayon";

// Remainder labels for wood, charcoal, bleach/liquor residues
pub const WOOD_LIGNIN_LABEL: &str = "poly1d:wood_lignin_organic";
pub const WOOD_RESIN_LABEL: &str = "poly1d:wood_resin_extractive";
pub const WOOD_ASH_LABEL: &str = "poly1d:wood_ash";
pub const CHARCOAL_ORG_LABEL: &str = "poly1d:charcoal_organic";
pub const SPENT_LIQUOR_SOLIDS_LABEL: &str = "poly1d:spent_liquor_solids";

// ------------------------------------------------------------------ Error & Tables

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CelluloseError {
    #[error("cellulose data error: {0}")]
    Data(String),
    #[error("organic error: {0}")]
    Organic(String),
    #[error("cellulose operation refused: {0}")]
    Refused(&'static str),
}

impl From<OrganicError> for CelluloseError {
    fn from(value: OrganicError) -> Self {
        Self::Organic(value.to_string())
    }
}

pub(crate) fn require(ok: bool, code: &'static str) -> Result<(), CelluloseError> {
    if ok {
        Ok(())
    } else {
        Err(CelluloseError::Refused(code))
    }
}

pub struct Tables {
    pub ledger: Ledger,
    pub elements: ElementTable,
    pub sourced: data::SourcedData,
    pub settings: &'static data::Settings,
}

impl Tables {
    pub fn builtin() -> Result<Self, CelluloseError> {
        let ledger = Ledger::builtin().map_err(|e| CelluloseError::Data(e.to_string()))?;
        let elements = ElementTable::builtin().map_err(|e| CelluloseError::Data(e.to_string()))?;
        let sourced = data::sourced(&ledger)?;
        let settings = data::settings()?;
        Ok(Self {
            ledger,
            elements,
            sourced,
            settings,
        })
    }

    pub fn molar_kg(&self, formula: &str) -> Result<f64, CelluloseError> {
        let f = Formula::parse(formula, &self.elements)
            .map_err(|e| CelluloseError::Data(e.to_string()))?;
        f.molar_mass(&self.elements)
            .map(|m| m.0)
            .map_err(|e| CelluloseError::Data(e.to_string()))
    }

    pub fn atomic_kg(&self, symbol: &str) -> Result<f64, CelluloseError> {
        self.molar_kg(symbol)
    }

    pub fn mass_kg(&self, lot: &OrganicLot) -> Result<f64, CelluloseError> {
        Ok(lot.mass_kg(&self.ledger, &self.elements)?)
    }
}

// ------------------------------------------------------------------ Common helpers

fn comp(record: &str, phase: Phase, mol: f64) -> OrganicComponent {
    OrganicComponent {
        record: record.into(),
        phase,
        mol,
    }
}

fn make_lot(
    material: &str,
    origin: &str,
    components: Vec<OrganicComponent>,
    unidentified: Vec<UnidentifiedComposition>,
    polymers: Vec<PolymerComponent>,
    t: &Tables,
) -> Result<OrganicLot, CelluloseError> {
    let mut cleaned: BTreeMap<(String, Phase), f64> = BTreeMap::new();
    for c in components {
        if c.mol > 1e-14 {
            *cleaned.entry((c.record, c.phase)).or_default() += c.mol;
        }
    }
    let comps = cleaned
        .into_iter()
        .map(|((record, phase), mol)| OrganicComponent { record, phase, mol })
        .collect();
    let unid: Vec<UnidentifiedComposition> = unidentified
        .into_iter()
        .filter(|u| u.mass_kg > 1e-14 || u.element_mol.values().any(|&v| v > 1e-14))
        .collect();
    Ok(
        OrganicLot::new(material, origin, comps, unid, &t.ledger, &t.elements)?.with_polymers(
            polymers,
            &t.ledger,
            &t.elements,
        )?,
    )
}

fn cellulose_polymer(units_mol: f64, dp: f64, xanthate_ds: f64, gelled: bool) -> PolymerComponent {
    let mut units = BTreeMap::new();
    units.insert(ANHYDROGLUCOSE_UNIT.to_owned(), units_mol);
    let topology = if gelled {
        Topology::Network {
            soluble_fraction: Measure::Known(0.0),
        }
    } else {
        let chains = units_mol / dp.max(1.0);
        let dp_square_sum = units_mol * dp.max(1.0);
        Topology::Chains {
            chains: Measure::Known(chains),
            dp_square_sum: Measure::Known(dp_square_sum),
        }
    };
    let mut links = Vec::new();
    if xanthate_ds > 1e-12 {
        let count = units_mol * xanthate_ds;
        let mut atoms = BTreeMap::new();
        atoms.insert("C".to_owned(), count);
        atoms.insert("H".to_owned(), count);
        atoms.insert("S".to_owned(), 2.0 * count);
        links.push(Link {
            record: XANTHIC_SUBSTITUENT.to_owned(),
            count: Measure::Known(count),
            atoms,
            hydrogen_removed_mol: count,
        });
    }
    PolymerComponent {
        record: POLYMER_CELLULOSE.to_owned(),
        units,
        topology,
        ends: Ends::default(),
        links,
        bound_atoms: BTreeMap::new(),
    }
}

fn unid_from_elements(
    label: &str,
    els: BTreeMap<String, f64>,
    t: &Tables,
) -> Result<UnidentifiedComposition, CelluloseError> {
    if els.is_empty() || els.values().all(|&v| v <= 1e-14) {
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

fn scale_unid(
    u: &UnidentifiedComposition,
    factor: f64,
    label_override: Option<&str>,
    t: &Tables,
) -> Result<UnidentifiedComposition, CelluloseError> {
    let label = label_override.unwrap_or(&u.label);
    if u.element_mol.is_empty() {
        Ok(UnidentifiedComposition::from_unresolved_mass(
            label,
            u.mass_kg * factor,
        )?)
    } else {
        let scaled_els: BTreeMap<String, f64> = u
            .element_mol
            .iter()
            .map(|(k, v)| (k.clone(), v * factor))
            .collect();
        Ok(UnidentifiedComposition::from_element_mol(
            label,
            u.phase,
            u.original_formula.clone(),
            scaled_els,
            u.charge_mol * factor,
            &t.elements,
        )?)
    }
}

fn scale_all_unid(
    unid: &[UnidentifiedComposition],
    factor: f64,
    t: &Tables,
) -> Result<Vec<UnidentifiedComposition>, CelluloseError> {
    unid.iter()
        .map(|u| scale_unid(u, factor, None, t))
        .collect()
}

fn cho_unidentified(
    label: &str,
    mass_kg: f64,
    c_pct: f64,
    h_pct: f64,
    o_pct: f64,
    t: &Tables,
) -> Result<UnidentifiedComposition, CelluloseError> {
    let mut els = BTreeMap::new();
    els.insert(
        "C".to_owned(),
        (mass_kg * c_pct / 100.0) / t.atomic_kg("C")?,
    );
    els.insert(
        "H".to_owned(),
        (mass_kg * h_pct / 100.0) / t.atomic_kg("H")?,
    );
    els.insert(
        "O".to_owned(),
        (mass_kg * o_pct / 100.0) / t.atomic_kg("O")?,
    );
    unid_from_elements(label, els, t)
}

fn extract_polymer_units_and_ds(lot: &OrganicLot) -> (f64, f64, f64, bool) {
    let Some(p) = lot.polymers.iter().find(|p| p.record == POLYMER_CELLULOSE) else {
        return (0.0, 780.0, 0.0, false);
    };
    let units = p.units_mol();
    let dp = match p.topology {
        Topology::Chains {
            chains: Measure::Known(c),
            ..
        } if c > 1e-12 => units / c,
        _ => 780.0,
    };
    let gelled = matches!(p.topology, Topology::Network { .. });
    let ds = if units > 1e-12 {
        view::xanthate_ds(lot)
    } else {
        0.0
    };
    (units, dp, ds, gelled)
}

pub fn totals(lots: &[&OrganicLot], t: &Tables) -> Result<BTreeMap<String, f64>, CelluloseError> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in lots {
        for (el, mol) in lot.element_mol(&t.ledger, &t.elements)? {
            *out.entry(el).or_default() += mol;
        }
    }
    Ok(out)
}

pub fn check_charge_kg(kg: f64, s: &data::RangeSettings) -> Result<(), CelluloseError> {
    require(
        kg.is_finite() && kg >= s.charge_kg[0] && kg <= s.charge_kg[1],
        "charge_out_of_range",
    )
}

pub fn take_kg(
    source: &OrganicLot,
    kg: f64,
    t: &Tables,
) -> Result<(OrganicLot, Option<OrganicLot>), CelluloseError> {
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

pub fn pours_together(onto: &OrganicLot, taken: &OrganicLot) -> bool {
    onto.material == taken.material
        && [
            WATER_SPECIES,
            NAOH_RECORD,
            H2SO4_RECORD,
            AMMONIA_AQ_RECORD,
            CS2_RECORD,
            VISCOSE_RECORD,
            CUPRAMMONIUM_CELLULOSE_RECORD,
            GLYCEROL_RECORD,
            CUSO4_RECORD,
            NA2SO4_SPECIES,
        ]
        .contains(&onto.material.as_str())
}

// ------------------------------------------------------------------ Feedstock lot constructors

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WoodKind {
    Broadleaf,
    Conifer,
}

pub fn wood_lot(
    kind: WoodKind,
    kg: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, CelluloseError> {
    require(kg.is_finite() && kg > 0.0, "charge_out_of_range")?;
    let w = match kind {
        WoodKind::Broadleaf => &t.settings.wood.broadleaf,
        WoodKind::Conifer => &t.settings.wood.conifer,
    };
    let material = match kind {
        WoodKind::Broadleaf => BROADLEAF_WOOD_RECORD,
        WoodKind::Conifer => CONIFER_WOOD_RECORD,
    };
    let dry_kg = kg * (1.0 - w.moisture_fraction);
    let cell_kg = dry_kg * w.cellulose_fraction_dry;
    let agu_kg_mol = t.molar_kg("C6H10O5")?;
    let agu_mol = cell_kg / agu_kg_mol;
    let lignin_kg = dry_kg * w.lignin_hemicellulose_fraction_dry;
    let resin_kg = dry_kg * w.resin_extractives_dry;
    let ash_kg = dry_kg * w.ash_fraction_dry;
    let water_mol = (kg * w.moisture_fraction) / t.molar_kg("H2O")?;

    let mut unid = vec![cho_unidentified(
        WOOD_LIGNIN_LABEL,
        lignin_kg,
        w.lignin_c_wt_pct,
        w.lignin_h_wt_pct,
        w.lignin_o_wt_pct,
        t,
    )?];
    if resin_kg > 1e-12 {
        unid.push(cho_unidentified(
            WOOD_RESIN_LABEL,
            resin_kg,
            76.0,
            10.0,
            14.0,
            t,
        )?);
    }
    if ash_kg > 1e-12 {
        unid.push(UnidentifiedComposition::from_unresolved_mass(
            WOOD_ASH_LABEL,
            ash_kg,
        )?);
    }
    make_lot(
        material,
        origin,
        vec![comp(WATER_SPECIES, Phase::Liquid, water_mol)],
        unid,
        vec![cellulose_polymer(agu_mol, 1200.0, 0.0, false)],
        t,
    )
}

pub fn dissolving_pulp_lot(
    kg: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, CelluloseError> {
    require(kg.is_finite() && kg > 0.0, "charge_out_of_range")?;
    let p = &t.settings.pulp;
    let dry_kg = kg * (1.0 - p.dissolving_moisture_fraction);
    let cell_kg = dry_kg * p.dissolving_alpha_cellulose_purity;
    let rem_kg = dry_kg * (1.0 - p.dissolving_alpha_cellulose_purity);
    let agu_mol = cell_kg / t.molar_kg("C6H10O5")?;
    let water_mol = (kg * p.dissolving_moisture_fraction) / t.molar_kg("H2O")?;
    make_lot(
        DISSOLVING_PULP_RECORD,
        origin,
        vec![comp(WATER_SPECIES, Phase::Liquid, water_mol)],
        vec![cho_unidentified(
            WOOD_LIGNIN_LABEL,
            rem_kg,
            44.4,
            6.2,
            49.4,
            t,
        )?],
        vec![cellulose_polymer(agu_mol, p.dissolving_dp, 0.0, false)],
        t,
    )
}

pub fn charcoal_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, CelluloseError> {
    require(kg.is_finite() && kg > 0.0, "charge_out_of_range")?;
    let c_kg = kg * 0.85;
    let rem_kg = kg * 0.14;
    let ash_kg = kg * 0.01;
    let c_mol = c_kg / t.atomic_kg("C")?;
    make_lot(
        CHARCOAL_RECORD,
        origin,
        vec![comp(GRAPHITE_CARBON_SPECIES, Phase::Solid, c_mol)],
        vec![
            cho_unidentified(CHARCOAL_ORG_LABEL, rem_kg, 55.0, 15.0, 30.0, t)?,
            UnidentifiedComposition::from_unresolved_mass(WOOD_ASH_LABEL, ash_kg)?,
        ],
        Vec::new(),
        t,
    )
}

// ------------------------------------------------------------------ 1. Carbon disulfide synthesis

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cs2Route {
    Retort,
    ElectricFurnace,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cs2Result {
    pub cs2: OrganicLot,
    pub residue: OrganicLot,
    pub cs2_yield_on_sulfur: f64,
    pub electric_kwh: f64,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

pub fn make_cs2(
    charcoal_lot: &OrganicLot,
    charcoal_kg: f64,
    sulfur_kg: f64,
    route: Cs2Route,
    temperature_k: f64,
    t: &Tables,
) -> Result<Cs2Result, CelluloseError> {
    let st = t.settings;
    check_charge_kg(charcoal_kg, &st.ranges)?;
    check_charge_kg(sulfur_kg, &st.ranges)?;
    require(
        temperature_k >= st.cs2.retort_min_temp_k && temperature_k <= st.cs2.retort_max_temp_k,
        "temperature_out_of_range",
    )?;
    let total_char_kg = t.mass_kg(charcoal_lot)?;
    require(
        total_char_kg >= charcoal_kg - 1e-12,
        "insufficient_material",
    )?;
    let frac = (charcoal_kg / total_char_kg).min(1.0);

    let c_mol_in = charcoal_lot.mol_of(GRAPHITE_CARBON_SPECIES, Phase::Solid) * frac;
    let s_mol_in = sulfur_kg / t.atomic_kg("S")?;
    require(c_mol_in > 1e-12 && s_mol_in > 1e-12, "wrong_material")?;

    let (s_yield, c_eff, kwh_per_kg) = match route {
        Cs2Route::Retort => (st.cs2.retort_s_yield, st.cs2.retort_c_efficiency, 0.0),
        Cs2Route::ElectricFurnace => (
            st.cs2.electric_s_yield,
            st.cs2.electric_c_efficiency,
            st.cs2.electric_kwh_per_kg,
        ),
    };
    let cs2_by_s = (s_mol_in / 2.0) * s_yield;
    let cs2_by_c = c_mol_in * c_eff;
    let cs2_mol = cs2_by_s.min(cs2_by_c);
    require(cs2_mol > 1e-12, "insufficient_reagent")?;

    let rem_c = (c_mol_in - cs2_mol).max(0.0);
    let rem_s = (s_mol_in - 2.0 * cs2_mol).max(0.0);

    let mut res_comps = Vec::new();
    if rem_c > 1e-14 {
        res_comps.push(comp(GRAPHITE_CARBON_SPECIES, Phase::Solid, rem_c));
    }
    if rem_s > 1e-14 {
        res_comps.push(comp(SULFUR_SPECIES, Phase::Solid, rem_s));
    }
    let res_unid = scale_all_unid(&charcoal_lot.unidentified, frac, t)?;

    let cs2_lot = make_lot(
        CS2_RECORD,
        match route {
            Cs2Route::Retort => "poly1d:cs2_retort",
            Cs2Route::ElectricFurnace => "poly1d:cs2_electric",
        },
        vec![comp(CS2_RECORD, Phase::Liquid, cs2_mol)],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let residue = make_lot(
        "material.charcoal",
        "poly1d:cs2_residue",
        res_comps,
        res_unid,
        Vec::new(),
        t,
    )?;
    let cs2_mass_kg = cs2_mol * t.molar_kg("CS2")?;
    let mut fed_reagent_elements = BTreeMap::new();
    fed_reagent_elements.insert("S".to_owned(), s_mol_in);
    Ok(Cs2Result {
        cs2: cs2_lot,
        residue,
        cs2_yield_on_sulfur: (2.0 * cs2_mol) / s_mol_in,
        electric_kwh: cs2_mass_kg * kwh_per_kg,
        fed_reagent_elements,
    })
}

// ------------------------------------------------------------------ 2. Wood pulping & purification

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PulpMethod {
    Sulfite,
    Soda,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PulpCookResult {
    pub pulp: OrganicLot,
    pub spent_liquor: OrganicLot,
    pub offgas: Option<OrganicLot>,
    pub dry_yield_fraction: f64,
    pub residual_lignin_fraction: f64,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

/// Cook air-dried wood chips by Sulfite (`S + CaCO3 + H2O + O2(air)`) or Soda (`NaOH + H2O`).
#[allow(clippy::too_many_arguments)]
pub fn cook_pulp(
    wood_lot: &OrganicLot,
    wood_kg: f64,
    method: PulpMethod,
    primary_reagent_kg: f64, // Sulfur for Sulfite, NaOH for Soda
    limestone_kg: f64,       // Limestone for Sulfite, 0 for Soda
    water_kg: f64,
    temperature_k: f64,
    hours: f64,
    t: &Tables,
) -> Result<PulpCookResult, CelluloseError> {
    let st = t.settings;
    check_charge_kg(wood_kg, &st.ranges)?;
    require(
        water_kg >= wood_kg * 2.0 && water_kg <= wood_kg * 12.0,
        "liquor_ratio_out_of_range",
    )?;
    require(
        (393.15..=463.15).contains(&temperature_k) && (2.0..=14.0).contains(&hours),
        "cook_condition_out_of_range",
    )?;
    let total_wood_kg = t.mass_kg(wood_lot)?;
    require(total_wood_kg >= wood_kg - 1e-12, "insufficient_material")?;
    let frac = (wood_kg / total_wood_kg).min(1.0);

    let (agu_mol, _dp, _ds, _gel) = extract_polymer_units_and_ds(wood_lot);
    let agu_in = agu_mol * frac;
    require(agu_in > 1e-12, "wrong_material")?;

    let is_conifer = wood_lot.material == CONIFER_WOOD_RECORD;
    let is_broadleaf = wood_lot.material == BROADLEAF_WOOD_RECORD;
    require(is_conifer || is_broadleaf, "wrong_material")?;

    let mut total_unid_els: BTreeMap<String, f64> = BTreeMap::new();
    let mut lignin_mass_in = 0.0;
    let mut ash_mass_in = 0.0;
    for u in &wood_lot.unidentified {
        let scaled = scale_unid(u, frac, None, t)?;
        if scaled.label == WOOD_ASH_LABEL {
            ash_mass_in += scaled.mass_kg;
        } else {
            lignin_mass_in += scaled.mass_kg;
            for (k, v) in &scaled.element_mol {
                *total_unid_els.entry(k.clone()).or_default() += *v;
            }
        }
    }
    let moisture_in_mol = wood_lot.mol_of(WATER_SPECIES, Phase::Liquid) * frac;
    let m_h2o = t.molar_kg("H2O")?;
    let m_agu = t.molar_kg("C6H10O5")?;
    let dry_wood_kg = (agu_in * m_agu) + lignin_mass_in + ash_mass_in;

    let (cell_keep_frac, lignin_keep_frac, pulp_mat, liquor_comps, offgas, fed_reagent_elements) =
        match method {
            PulpMethod::Sulfite => {
                require(
                    primary_reagent_kg > 0.0 && limestone_kg > 0.0,
                    "insufficient_reagent",
                )?;
                let s_mol = primary_reagent_kg / t.atomic_kg("S")?;
                let ca_mol = limestone_kg / t.molar_kg("CaCO3")?;
                let water_fed_mol = water_kg / m_h2o;
                let ca_bisulfite_mol = ca_mol.min(s_mol * 0.5).min(water_fed_mol);
                // USDA Bull. 620: combined SO2 >= 1% liquor; each Ca(HSO3)2 represents 2 SO2.
                let combined_so2_kg = ca_bisulfite_mol * 2.0 * t.molar_kg("SO2")?;
                require(
                    combined_so2_kg / water_kg >= st.pulp.sulfite_combined_so2_min_wt_pct,
                    "insufficient_combined_so2",
                )?;
                let temp_ok = (403.15..=423.15).contains(&temperature_k) && hours >= 6.0;
                let cell_frac = if is_conifer && temp_ok {
                    0.93
                } else if is_conifer {
                    0.86
                } else {
                    0.78
                };
                let lig_frac = if is_conifer && temp_ok { 0.05 } else { 0.12 };
                let free_so2_mol = (s_mol - 2.0 * ca_bisulfite_mol).max(0.0);
                let rem_ca_mol = (ca_mol - ca_bisulfite_mol).max(0.0);
                let water_after_bisulfite =
                    (moisture_in_mol + water_fed_mol - ca_bisulfite_mol).max(0.0);
                let mut comps = vec![comp(WATER_SPECIES, Phase::Liquid, water_after_bisulfite)];
                if ca_bisulfite_mol > 1e-14 {
                    comps.push(comp(CA_BISULFITE_RECORD, Phase::Aqueous, ca_bisulfite_mol));
                }
                if free_so2_mol > 1e-14 {
                    comps.push(comp(SO2_AQ_SPECIES, Phase::Aqueous, free_so2_mol));
                }
                if rem_ca_mol > 1e-14 {
                    comps.push(comp(CACO3_SPECIES, Phase::Solid, rem_ca_mol));
                }
                // Input feed accounting: S + CaCO3 + H2O + O2(air, 1 mol per S burnt to SO2).
                let feed_lot = make_lot(
                    WATER_SPECIES,
                    "poly1d:sulfite_feed",
                    vec![
                        comp(SULFUR_SPECIES, Phase::Solid, s_mol),
                        comp(CACO3_SPECIES, Phase::Solid, ca_mol),
                        comp(WATER_SPECIES, Phase::Liquid, water_fed_mol),
                    ],
                    Vec::new(),
                    Vec::new(),
                    t,
                )?;
                let mut fed = totals(&[&feed_lot], t)?;
                *fed.entry("O".to_owned()).or_default() += 2.0 * s_mol;
                let gas = if ca_bisulfite_mol > 1e-14 {
                    Some(make_lot(
                        CO2_SPECIES,
                        "poly1d:sulfite_co2",
                        vec![comp(CO2_SPECIES, Phase::Gas, ca_bisulfite_mol)],
                        Vec::new(),
                        Vec::new(),
                        t,
                    )?)
                } else {
                    None
                };
                (cell_frac, lig_frac, SULFITE_PULP_RECORD, comps, gas, fed)
            }
            PulpMethod::Soda => {
                require(primary_reagent_kg > 0.0, "insufficient_reagent")?;
                let naoh_mol = primary_reagent_kg / t.molar_kg("NaOH")?;
                require(
                    primary_reagent_kg >= dry_wood_kg * 0.14,
                    "insufficient_reagent",
                )?;
                let temp_ok = (430.15..=455.15).contains(&temperature_k) && hours >= 4.5;
                let cell_frac = if is_broadleaf && temp_ok {
                    0.94
                } else if is_broadleaf {
                    0.86
                } else {
                    0.84
                };
                let lig_frac = if is_broadleaf && temp_ok { 0.05 } else { 0.11 };
                let water_fed_mol = water_kg / m_h2o;
                let feed_lot = make_lot(
                    WATER_SPECIES,
                    "poly1d:soda_feed",
                    vec![
                        comp(NAOH_RECORD, Phase::Solid, naoh_mol),
                        comp(WATER_SPECIES, Phase::Liquid, water_fed_mol),
                    ],
                    Vec::new(),
                    Vec::new(),
                    t,
                )?;
                let fed = totals(&[&feed_lot], t)?;
                let comps = vec![
                    comp(
                        WATER_SPECIES,
                        Phase::Liquid,
                        moisture_in_mol + water_fed_mol,
                    ),
                    comp(NAOH_RECORD, Phase::Solid, naoh_mol),
                ];
                (cell_frac, lig_frac, SODA_PULP_RECORD, comps, None, fed)
            }
        };

    let kept_agu_mol = agu_in * cell_keep_frac;
    let lost_agu_mol = agu_in - kept_agu_mol;
    let kept_lignin_kg = lignin_mass_in * lignin_keep_frac;
    let lost_lignin_kg = lignin_mass_in - kept_lignin_kg;

    let mut kept_els = BTreeMap::new();
    let mut lost_els = BTreeMap::new();
    for (el, mol) in &total_unid_els {
        kept_els.insert(el.clone(), mol * lignin_keep_frac);
        lost_els.insert(el.clone(), mol * (1.0 - lignin_keep_frac));
    }

    let kept_cellulose_kg = kept_agu_mol * m_agu;
    let moist_frac = st.pulp.unbleached_moisture_fraction;
    let pulp_dry_kg = kept_cellulose_kg + kept_lignin_kg;
    let mut liq_comps = liquor_comps;
    let avail_liq_water = liq_comps
        .iter()
        .filter(|c| c.record == WATER_SPECIES && c.phase == Phase::Liquid)
        .map(|c| c.mol)
        .sum::<f64>();
    let pulp_water_mol =
        ((pulp_dry_kg * moist_frac / (1.0 - moist_frac)) / m_h2o).min(avail_liq_water);

    // Subtract water taken up by moist pulp.
    let mut sub = pulp_water_mol;
    for c in &mut liq_comps {
        if c.record == WATER_SPECIES && c.phase == Phase::Liquid {
            let take = c.mol.min(sub);
            c.mol -= take;
            sub -= take;
        }
    }

    let mut pulp_unid = Vec::new();
    if kept_lignin_kg > 1e-14 {
        pulp_unid.push(unid_from_elements(WOOD_LIGNIN_LABEL, kept_els, t)?);
    }

    let mut liq_unid = Vec::new();
    if lost_lignin_kg > 1e-14 {
        liq_unid.push(unid_from_elements(WOOD_LIGNIN_LABEL, lost_els, t)?);
    }
    if ash_mass_in > 1e-14 {
        liq_unid.push(UnidentifiedComposition::from_unresolved_mass(
            WOOD_ASH_LABEL,
            ash_mass_in,
        )?);
    }
    let liq_polymers = if lost_agu_mol > 1e-14 {
        vec![cellulose_polymer(lost_agu_mol, 120.0, 0.0, false)]
    } else {
        Vec::new()
    };

    let pulp = make_lot(
        pulp_mat,
        "poly1d:cook_pulp",
        vec![comp(WATER_SPECIES, Phase::Liquid, pulp_water_mol)],
        pulp_unid,
        vec![cellulose_polymer(
            kept_agu_mol,
            st.pulp.unbleached_dp,
            0.0,
            false,
        )],
        t,
    )?;
    let spent_liquor = make_lot(
        WATER_SPECIES,
        "poly1d:spent_liquor",
        liq_comps,
        liq_unid,
        liq_polymers,
        t,
    )?;
    Ok(PulpCookResult {
        pulp,
        spent_liquor,
        offgas,
        dry_yield_fraction: pulp_dry_kg / dry_wood_kg,
        residual_lignin_fraction: kept_lignin_kg / pulp_dry_kg.max(1e-12),
        fed_reagent_elements,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PurifyPulpResult {
    pub dissolving_pulp: OrganicLot,
    pub wash_effluent: OrganicLot,
    pub alpha_cellulose_fraction: f64,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

/// Bleach and hot-alkali refine unbleached sulfite or soda pulp to dissolving grade.
pub fn purify_pulp(
    pulp_lot: &OrganicLot,
    pulp_kg: f64,
    bleach_powder_kg: f64,
    naoh_kg: f64,
    water_kg: f64,
    t: &Tables,
) -> Result<PurifyPulpResult, CelluloseError> {
    let st = t.settings;
    check_charge_kg(pulp_kg, &st.ranges)?;
    require(
        pulp_lot.material == SULFITE_PULP_RECORD || pulp_lot.material == SODA_PULP_RECORD,
        "wrong_material",
    )?;
    require(
        bleach_powder_kg >= pulp_kg * 0.08
            && naoh_kg >= pulp_kg * 0.03
            && water_kg >= pulp_kg * 4.0,
        "insufficient_reagent",
    )?;
    let total_kg = t.mass_kg(pulp_lot)?;
    require(total_kg >= pulp_kg - 1e-12, "insufficient_material")?;
    let frac = (pulp_kg / total_kg).min(1.0);

    let (agu_in, _dp, _ds, _gel) = extract_polymer_units_and_ds(pulp_lot);
    let agu_frac = agu_in * frac;
    let m_h2o = t.molar_kg("H2O")?;
    let m_agu = t.molar_kg("C6H10O5")?;
    let water_in_mol = pulp_lot.mol_of(WATER_SPECIES, Phase::Liquid) * frac + water_kg / m_h2o;

    // Hot alkali extracts ~12% low-DP beta/gamma hemicellulose and removes ~90% residual lignin.
    let extract = st.pulp.dissolving_alkali_extract_fraction;
    let kept_agu = agu_frac * (1.0 - extract);
    let lost_agu = agu_frac - kept_agu;

    let mut kept_unid = Vec::new();
    let mut lost_unid = Vec::new();
    let mut kept_other_kg = 0.0;
    for u in &pulp_lot.unidentified {
        let keep_ratio = 0.15;
        let k_u = scale_unid(u, frac * keep_ratio, None, t)?;
        let l_u = scale_unid(
            u,
            frac * (1.0 - keep_ratio),
            Some(SPENT_LIQUOR_SOLIDS_LABEL),
            t,
        )?;
        kept_other_kg += k_u.mass_kg;
        kept_unid.push(k_u);
        lost_unid.push(l_u);
    }

    let kept_cell_kg = kept_agu * m_agu;
    let dry_out_kg = kept_cell_kg + kept_other_kg;
    let moist = st.pulp.dissolving_moisture_fraction;
    let out_water_mol = ((dry_out_kg * moist / (1.0 - moist)) / m_h2o).min(water_in_mol);

    let bleach_mol = bleach_powder_kg / t.molar_kg("CaCl2O.H2O")?;
    let naoh_mol = naoh_kg / t.molar_kg("NaOH")?;

    let dissolving_pulp = make_lot(
        DISSOLVING_PULP_RECORD,
        "poly1d:purify_pulp",
        vec![comp(WATER_SPECIES, Phase::Liquid, out_water_mol)],
        kept_unid,
        vec![cellulose_polymer(
            kept_agu,
            st.pulp.dissolving_dp,
            0.0,
            false,
        )],
        t,
    )?;
    let wash_effluent = make_lot(
        WATER_SPECIES,
        "poly1d:purify_wash",
        vec![
            comp(
                WATER_SPECIES,
                Phase::Liquid,
                (water_in_mol - out_water_mol).max(0.0),
            ),
            comp(BLEACH_COMPOUND_RECORD, Phase::Solid, bleach_mol),
            comp(NAOH_RECORD, Phase::Solid, naoh_mol),
        ],
        lost_unid,
        vec![cellulose_polymer(lost_agu, 80.0, 0.0, false)],
        t,
    )?;
    let feed_lot = make_lot(
        WATER_SPECIES,
        "poly1d:purify_feed",
        vec![
            comp(BLEACH_COMPOUND_RECORD, Phase::Solid, bleach_mol),
            comp(NAOH_RECORD, Phase::Solid, naoh_mol),
            comp(WATER_SPECIES, Phase::Liquid, water_kg / m_h2o),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    Ok(PurifyPulpResult {
        dissolving_pulp,
        wash_effluent,
        alpha_cellulose_fraction: kept_cell_kg / dry_out_kg.max(1e-12),
        fed_reagent_elements: totals(&[&feed_lot], t)?,
    })
}

// ------------------------------------------------------------------ 3. Viscose path

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteepAgeResult {
    pub alkali_cellulose: OrganicLot,
    pub press_liquor: OrganicLot,
    pub aged_dp: f64,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

/// Steep dissolving pulp in ~18 wt% NaOH, press to ~3x crumb weight, and age DP.
pub fn steep_and_age(
    pulp_lot: &OrganicLot,
    pulp_kg: f64,
    naoh_wt_pct: f64,
    steep_liquor_kg: f64,
    aging_temp_k: f64,
    aging_hours: f64,
    t: &Tables,
) -> Result<SteepAgeResult, CelluloseError> {
    let st = t.settings;
    check_charge_kg(pulp_kg, &st.ranges)?;
    require(
        pulp_lot.material == DISSOLVING_PULP_RECORD
            || pulp_lot.material == SULFITE_PULP_RECORD
            || pulp_lot.material == SODA_PULP_RECORD,
        "wrong_material",
    )?;
    require(
        (0.12..=0.25).contains(&naoh_wt_pct) && steep_liquor_kg >= pulp_kg * 5.0,
        "steep_condition_out_of_range",
    )?;
    require(
        (283.15..=318.15).contains(&aging_temp_k) && (0.0..=120.0).contains(&aging_hours),
        "aging_out_of_range",
    )?;
    let total_kg = t.mass_kg(pulp_lot)?;
    require(total_kg >= pulp_kg - 1e-12, "insufficient_material")?;
    let frac = (pulp_kg / total_kg).min(1.0);

    let (agu_mol, dp0, _ds, _gel) = extract_polymer_units_and_ds(pulp_lot);
    let agu_in = agu_mol * frac;
    let m_h2o = t.molar_kg("H2O")?;
    let m_naoh = t.molar_kg("NaOH")?;
    let m_agu = t.molar_kg("C6H10O5")?;

    let cell_in_kg = agu_in * m_agu;
    let total_naoh_mol = (steep_liquor_kg * naoh_wt_pct) / m_naoh;
    let steep_h2o_mol = (steep_liquor_kg * (1.0 - naoh_wt_pct)) / m_h2o;
    let total_h2o_mol = steep_h2o_mol + pulp_lot.mol_of(WATER_SPECIES, Phase::Liquid) * frac;

    // Pressed crumbs carry ~3.0x dry cellulose mass: 31.5% cellulose, 15.5% NaOH, 53% H2O.
    let target_crumb_kg = cell_in_kg / st.viscose.pressed_cellulose_wt_pct;
    let kept_naoh_mol =
        ((target_crumb_kg * st.viscose.pressed_naoh_wt_pct) / m_naoh).min(total_naoh_mol);
    let kept_h2o_mol = ((target_crumb_kg
        * (1.0 - st.viscose.pressed_cellulose_wt_pct - st.viscose.pressed_naoh_wt_pct))
        / m_h2o)
        .min(total_h2o_mol);

    // Aging rate roughly doubles every 8 K around reference 295.15 K [provisional].
    let k_age = st.viscose.aging_rate_per_hour
        * 2.0_f64.powf((aging_temp_k - st.viscose.aging_ref_temp_k) / 8.0);
    let aged_dp = (dp0 / (1.0 + k_age * aging_hours)).max(120.0);

    let mut kept_unid = Vec::new();
    let mut press_unid = Vec::new();
    for u in &pulp_lot.unidentified {
        // Pressing removes ~50% soluble beta/gamma hemicellulose with press lye.
        kept_unid.push(scale_unid(u, frac * 0.5, None, t)?);
        press_unid.push(scale_unid(
            u,
            frac * 0.5,
            Some(SPENT_LIQUOR_SOLIDS_LABEL),
            t,
        )?);
    }

    let alkali_cellulose = make_lot(
        ALKALI_CELLULOSE_RECORD,
        "poly1d:steep_age",
        vec![
            comp(NAOH_RECORD, Phase::Solid, kept_naoh_mol),
            comp(WATER_SPECIES, Phase::Liquid, kept_h2o_mol),
        ],
        kept_unid,
        vec![cellulose_polymer(agu_in, aged_dp, 0.0, false)],
        t,
    )?;
    let press_liquor = make_lot(
        WATER_SPECIES,
        "poly1d:steep_press",
        vec![
            comp(
                NAOH_RECORD,
                Phase::Solid,
                (total_naoh_mol - kept_naoh_mol).max(0.0),
            ),
            comp(
                WATER_SPECIES,
                Phase::Liquid,
                (total_h2o_mol - kept_h2o_mol).max(0.0),
            ),
        ],
        press_unid,
        Vec::new(),
        t,
    )?;
    let feed_lot = make_lot(
        WATER_SPECIES,
        "poly1d:steep_feed",
        vec![
            comp(NAOH_RECORD, Phase::Solid, total_naoh_mol),
            comp(WATER_SPECIES, Phase::Liquid, steep_h2o_mol),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    Ok(SteepAgeResult {
        alkali_cellulose,
        press_liquor,
        aged_dp,
        fed_reagent_elements: totals(&[&feed_lot], t)?,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XanthateResult {
    pub xanthate: OrganicLot,
    pub ds: f64,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

/// React alkali cellulose crumbs with CS2 in a closed churn to cellulose xanthate.
pub fn xanthate(
    alkali_lot: &OrganicLot,
    crumb_kg: f64,
    cs2_kg: f64,
    temperature_k: f64,
    t: &Tables,
) -> Result<XanthateResult, CelluloseError> {
    let st = t.settings;
    check_charge_kg(crumb_kg, &st.ranges)?;
    require(
        alkali_lot.material == ALKALI_CELLULOSE_RECORD,
        "wrong_material",
    )?;
    require(
        (285.15..=315.15).contains(&temperature_k),
        "temperature_out_of_range",
    )?;
    let total_kg = t.mass_kg(alkali_lot)?;
    require(total_kg >= crumb_kg - 1e-12, "insufficient_material")?;
    let frac = (crumb_kg / total_kg).min(1.0);

    let (agu_mol, dp, _ds0, _gel) = extract_polymer_units_and_ds(alkali_lot);
    let agu_in = agu_mol * frac;
    let m_agu = t.molar_kg("C6H10O5")?;
    let m_cs2 = t.molar_kg("CS2")?;
    let cell_kg = agu_in * m_agu;
    require(
        cs2_kg >= cell_kg * st.viscose.cs2_charge_min_ratio_cell,
        "insufficient_reagent",
    )?;
    let cs2_mol_in = cs2_kg / m_cs2;

    // At CS2/cellulose = 0.33 (USGS WSP 1330-D 1:10 crumbs), DS ~ 0.55; scales smoothly up to 0.85.
    let ratio = cs2_kg / cell_kg;
    let max_ds_by_cs2 = (cs2_mol_in / agu_in).min(0.95);
    let target_ds = (st.viscose.xanthate_initial_ds_at_opt
        * (ratio / st.viscose.cs2_charge_opt_ratio_cell).powf(0.8))
    .clamp(0.18, 0.85);
    let ds = target_ds.min(max_ds_by_cs2);
    let reacted_cs2_mol = ds * agu_in;
    let free_cs2_mol = (cs2_mol_in - reacted_cs2_mol).max(0.0);

    let mut comps = vec![
        comp(
            NAOH_RECORD,
            Phase::Solid,
            alkali_lot.mol_of(NAOH_RECORD, Phase::Solid) * frac,
        ),
        comp(
            WATER_SPECIES,
            Phase::Liquid,
            alkali_lot.mol_of(WATER_SPECIES, Phase::Liquid) * frac,
        ),
    ];
    if free_cs2_mol > 1e-14 {
        comps.push(comp(CS2_RECORD, Phase::Liquid, free_cs2_mol));
    }
    let unid = scale_all_unid(&alkali_lot.unidentified, frac, t)?;

    let xanthate = make_lot(
        CELLULOSE_XANTHATE_RECORD,
        "poly1d:xanthate",
        comps,
        unid,
        vec![cellulose_polymer(agu_in, dp, ds, false)],
        t,
    )?;
    let mut fed_reagent_elements = BTreeMap::new();
    fed_reagent_elements.insert("C".to_owned(), cs2_mol_in);
    fed_reagent_elements.insert("S".to_owned(), 2.0 * cs2_mol_in);
    Ok(XanthateResult {
        xanthate,
        ds,
        fed_reagent_elements,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RipenResult {
    pub viscose: OrganicLot,
    pub ds: f64,
    pub gelled: bool,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

/// Dissolve cellulose xanthate in dilute NaOH and ripen over time & temperature.
pub fn dissolve_and_ripen(
    xanthate_lot: &OrganicLot,
    xanthate_kg: f64,
    naoh_kg: f64,
    water_kg: f64,
    ripening_temp_k: f64,
    ripening_hours: f64,
    t: &Tables,
) -> Result<RipenResult, CelluloseError> {
    let st = t.settings;
    check_charge_kg(xanthate_kg, &st.ranges)?;
    require(
        xanthate_lot.material == CELLULOSE_XANTHATE_RECORD,
        "wrong_material",
    )?;
    require(
        (278.15..=313.15).contains(&ripening_temp_k) && (0.0..=240.0).contains(&ripening_hours),
        "ripening_out_of_range",
    )?;
    require(water_kg >= xanthate_kg * 1.5, "insufficient_reagent")?;

    let total_kg = t.mass_kg(xanthate_lot)?;
    require(total_kg >= xanthate_kg - 1e-12, "insufficient_material")?;
    let frac = (xanthate_kg / total_kg).min(1.0);

    let (agu_mol, dp, ds0, _) = extract_polymer_units_and_ds(xanthate_lot);
    let agu_in = agu_mol * frac;
    let m_h2o = t.molar_kg("H2O")?;
    let m_naoh = t.molar_kg("NaOH")?;

    // Cross & Bevan (1906): continuous loss of xanthate groups; rate ~doubles per 7 K.
    let k_ripen = st.viscose.ripen_rate_per_hour
        * 2.0_f64.powf((ripening_temp_k - st.viscose.ripen_ref_temp_k) / 7.0);
    let ds_after = ds0 * (-k_ripen * ripening_hours).exp();
    let gelled = ds_after < st.viscose.gel_ds_threshold;
    let released_cs2_mol = ((ds0 - ds_after) * agu_in).max(0.0);

    let feed_naoh_mol = naoh_kg / m_naoh;
    let feed_water_mol = water_kg / m_h2o;
    let comps = vec![
        comp(
            NAOH_RECORD,
            Phase::Solid,
            xanthate_lot.mol_of(NAOH_RECORD, Phase::Solid) * frac + feed_naoh_mol,
        ),
        comp(
            WATER_SPECIES,
            Phase::Liquid,
            xanthate_lot.mol_of(WATER_SPECIES, Phase::Liquid) * frac + feed_water_mol,
        ),
        comp(
            CS2_RECORD,
            Phase::Liquid,
            xanthate_lot.mol_of(CS2_RECORD, Phase::Liquid) * frac + released_cs2_mol,
        ),
    ];
    let unid = scale_all_unid(&xanthate_lot.unidentified, frac, t)?;

    let viscose = make_lot(
        VISCOSE_RECORD,
        "poly1d:viscose",
        comps,
        unid,
        vec![cellulose_polymer(agu_in, dp, ds_after, gelled)],
        t,
    )?;
    let feed_lot = make_lot(
        WATER_SPECIES,
        "poly1d:viscose_feed",
        vec![
            comp(NAOH_RECORD, Phase::Solid, feed_naoh_mol),
            comp(WATER_SPECIES, Phase::Liquid, feed_water_mol),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    Ok(RipenResult {
        viscose,
        ds: ds_after,
        gelled,
        fed_reagent_elements: totals(&[&feed_lot], t)?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpinningBathSpec {
    pub h2so4_wt_pct: f64,
    pub na2so4_wt_pct: f64,
    pub znso4_wt_pct: f64,
    pub glucose_wt_pct: f64,
    pub temperature_k: f64,
    pub bath_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegeneratedViscoseResult {
    pub product: OrganicLot,
    pub offgas: OrganicLot,
    pub spent_bath: OrganicLot,
    /// Exact elemental input moles added by the bath & finishing washes for bench audit.
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

fn validate_viscose_for_forming(
    viscose_lot: &OrganicLot,
    bath: &SpinningBathSpec,
    t: &Tables,
) -> Result<(f64, f64, f64), CelluloseError> {
    let st = t.settings;
    require(viscose_lot.material == VISCOSE_RECORD, "wrong_material")?;
    let (agu_mol, dp, ds, gelled) = extract_polymer_units_and_ds(viscose_lot);
    require(
        !gelled && ds >= st.viscose.gel_ds_threshold,
        "viscose_gelled",
    )?;
    require(ds >= st.viscose.spinnable_ds_min, "over_ripened")?;
    require(ds <= st.viscose.spinnable_ds_max, "unripened")?;
    require(
        bath.h2so4_wt_pct >= st.viscose.spin_h2so4_min_wt_pct
            && bath.na2so4_wt_pct >= st.viscose.spin_na2so4_min_wt_pct
            && bath.h2so4_wt_pct + bath.na2so4_wt_pct + bath.znso4_wt_pct + bath.glucose_wt_pct
                < 0.55
            && (293.15..=343.15).contains(&bath.temperature_k),
        "bath_out_of_range",
    )?;
    Ok((agu_mol, dp, ds))
}

struct FormingProduct<'a> {
    material: &'a str,
    origin: &'a str,
    retained_glycerol_kg: f64,
    moisture_fraction: f64,
}

/// Shared regeneration & neutralization mass-balance core for viscose rayon and cellophane.
fn regenerate_viscose_core(
    viscose_lot: &OrganicLot,
    viscose_kg: f64,
    bath: &SpinningBathSpec,
    desulfur_na2s_kg: f64,
    spec: FormingProduct<'_>,
    t: &Tables,
) -> Result<RegeneratedViscoseResult, CelluloseError> {
    let st = t.settings;
    check_charge_kg(viscose_kg, &st.ranges)?;
    let (agu_tot, dp, ds) = validate_viscose_for_forming(viscose_lot, bath, t)?;
    let total_v_kg = t.mass_kg(viscose_lot)?;
    require(total_v_kg >= viscose_kg - 1e-12, "insufficient_material")?;
    let frac = (viscose_kg / total_v_kg).min(1.0);

    let agu_mol = agu_tot * frac;
    let m_h2o = t.molar_kg("H2O")?;
    let m_agu = t.molar_kg("C6H10O5")?;
    let m_h2so4 = t.molar_kg("H2SO4")?;
    let m_na2so4 = t.molar_kg("Na2SO4")?;
    let m_znso4 = t.molar_kg("ZnSO4")?;
    let m_glucose = t.molar_kg("C6H12O6")?;
    let m_na2s = t.molar_kg("Na2S")?;
    let m_glyc = t.molar_kg("C3H8O3")?;

    let bath_water_frac =
        1.0 - bath.h2so4_wt_pct - bath.na2so4_wt_pct - bath.znso4_wt_pct - bath.glucose_wt_pct;
    let h2so4_fed = (bath.bath_kg * bath.h2so4_wt_pct) / m_h2so4;
    let na2so4_fed = (bath.bath_kg * bath.na2so4_wt_pct) / m_na2so4;
    let znso4_fed = (bath.bath_kg * bath.znso4_wt_pct) / m_znso4;
    let glucose_fed = (bath.bath_kg * bath.glucose_wt_pct) / m_glucose;
    let water_fed = (bath.bath_kg * bath_water_frac) / m_h2o;
    let na2s_fed = desulfur_na2s_kg / m_na2s;
    let glyc_fed = spec.retained_glycerol_kg / m_glyc;

    let naoh_in = viscose_lot.mol_of(NAOH_RECORD, Phase::Solid) * frac;
    // Neutralization: 2 NaOH + H2SO4 -> Na2SO4 + 2 H2O
    let neut_h2so4 = (naoh_in * 0.5).min(h2so4_fed);
    require(neut_h2so4 + 1e-12 >= naoh_in * 0.5, "insufficient_reagent")?;

    let rem_h2so4 = (h2so4_fed - neut_h2so4).max(0.0);
    let formed_na2so4 = neut_h2so4;
    let formed_water = 2.0 * neut_h2so4;

    // Xanthate cleavage: substituent CHS2 (-H) -> free CS2; partial hydrolysis with bath H2O -> CO2 + 2 H2S.
    let freed_cs2_from_ds = ds * agu_mol;
    let total_cs2_in = viscose_lot.mol_of(CS2_RECORD, Phase::Liquid) * frac + freed_cs2_from_ds;
    let h2s_hydrolysis_cs2 = (total_cs2_in * 0.30).min((water_fed + formed_water) * 0.25);
    let vented_cs2 = (total_cs2_in - h2s_hydrolysis_cs2).max(0.0);
    let co2_formed = h2s_hydrolysis_cs2;
    let h2s_formed = 2.0 * h2s_hydrolysis_cs2;
    let water_after =
        (viscose_lot.mol_of(WATER_SPECIES, Phase::Liquid) * frac + water_fed + formed_water
            - 2.0 * h2s_hydrolysis_cs2)
            .max(0.0);

    let poly_dry_kg = agu_mol * m_agu;
    let target_product_water_mol =
        ((poly_dry_kg * spec.moisture_fraction / (1.0 - spec.moisture_fraction)) / m_h2o)
            .min(water_after);

    let mut prod_comps = vec![comp(WATER_SPECIES, Phase::Liquid, target_product_water_mol)];
    if glyc_fed > 1e-14 {
        prod_comps.push(comp(GLYCEROL_RECORD, Phase::Liquid, glyc_fed));
    }
    let prod_unid = scale_all_unid(&viscose_lot.unidentified, frac, t)?;

    let product = make_lot(
        spec.material,
        spec.origin,
        prod_comps,
        prod_unid,
        vec![cellulose_polymer(agu_mol, dp, 0.0, false)],
        t,
    )?;

    let offgas = make_lot(
        CS2_RECORD,
        "poly1d:viscose_offgas",
        vec![
            comp(CS2_RECORD, Phase::Gas, vented_cs2),
            comp(H2S_RECORD, Phase::Gas, h2s_formed),
            comp(CO2_SPECIES, Phase::Gas, co2_formed),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;

    let mut bath_comps = vec![
        comp(
            WATER_SPECIES,
            Phase::Liquid,
            (water_after - target_product_water_mol).max(0.0),
        ),
        comp(H2SO4_RECORD, Phase::Aqueous, rem_h2so4),
        comp(NA2SO4_SPECIES, Phase::Solid, na2so4_fed + formed_na2so4),
    ];
    if znso4_fed > 1e-14 {
        bath_comps.push(comp(ZNSO4_RECORD, Phase::Solid, znso4_fed));
    }
    if glucose_fed > 1e-14 {
        bath_comps.push(comp(GLUCOSE_RECORD, Phase::Solid, glucose_fed));
    }
    if na2s_fed > 1e-14 {
        bath_comps.push(comp(NA2S_RECORD, Phase::Solid, na2s_fed));
    }
    let spent_bath = make_lot(
        WATER_SPECIES,
        "poly1d:spent_bath",
        bath_comps,
        Vec::new(),
        Vec::new(),
        t,
    )?;

    // Exact sum of external reagent feeds added on top of `viscose_lot` fraction.
    let feed_lot = make_lot(
        WATER_SPECIES,
        "poly1d:bath_feed",
        vec![
            comp(H2SO4_RECORD, Phase::Aqueous, h2so4_fed),
            comp(NA2SO4_SPECIES, Phase::Solid, na2so4_fed),
            comp(ZNSO4_RECORD, Phase::Solid, znso4_fed),
            comp(GLUCOSE_RECORD, Phase::Solid, glucose_fed),
            comp(NA2S_RECORD, Phase::Solid, na2s_fed),
            comp(GLYCEROL_RECORD, Phase::Liquid, glyc_fed),
            comp(WATER_SPECIES, Phase::Liquid, water_fed),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let fed_reagent_elements = totals(&[&feed_lot], t)?;
    Ok(RegeneratedViscoseResult {
        product,
        offgas,
        spent_bath,
        fed_reagent_elements,
    })
}

pub fn spin_viscose_rayon(
    viscose_lot: &OrganicLot,
    viscose_kg: f64,
    bath: &SpinningBathSpec,
    stretch_pct: f64,
    desulfur_na2s_kg: f64,
    t: &Tables,
) -> Result<RegeneratedViscoseResult, CelluloseError> {
    let st = t.settings;
    require(
        (st.viscose.spin_stretch_min_pct..=st.viscose.spin_stretch_max_pct).contains(&stretch_pct),
        "stretch_out_of_range",
    )?;
    let origin = if bath.znso4_wt_pct >= 0.02 && stretch_pct >= 60.0 {
        "poly1d:viscose_rayon:high_stretch"
    } else {
        "poly1d:viscose_rayon:standard"
    };
    regenerate_viscose_core(
        viscose_lot,
        viscose_kg,
        bath,
        desulfur_na2s_kg,
        FormingProduct {
            material: VISCOSE_RAYON_RECORD,
            origin,
            retained_glycerol_kg: 0.0,
            moisture_fraction: st.viscose.rayon_moisture_fraction,
        },
        t,
    )
}

pub fn cast_cellophane(
    viscose_lot: &OrganicLot,
    viscose_kg: f64,
    bath: &SpinningBathSpec,
    glycerin_bath_wt_pct: f64,
    desulfur_na2s_kg: f64,
    t: &Tables,
) -> Result<RegeneratedViscoseResult, CelluloseError> {
    let st = t.settings;
    require(
        (0.0..=0.20).contains(&glycerin_bath_wt_pct),
        "glycerin_out_of_range",
    )?;
    let (agu_tot, _, _, _) = extract_polymer_units_and_ds(viscose_lot);
    let total_v_kg = t.mass_kg(viscose_lot)?;
    let frac = (viscose_kg / total_v_kg.max(1e-12)).min(1.0);
    let dry_cell_kg = agu_tot * frac * t.molar_kg("C6H10O5")?;
    let glyc_kg = if glycerin_bath_wt_pct >= 0.01 {
        let scale =
            (glycerin_bath_wt_pct / st.viscose.cellophane_glycerin_bath_wt_pct).clamp(0.4, 1.5);
        dry_cell_kg * st.viscose.cellophane_retained_glycerin_dry * scale
    } else {
        0.0
    };
    regenerate_viscose_core(
        viscose_lot,
        viscose_kg,
        bath,
        desulfur_na2s_kg,
        FormingProduct {
            material: CELLOPHANE_RECORD,
            origin: "poly1d:cellophane",
            retained_glycerol_kg: glyc_kg,
            moisture_fraction: st.viscose.cellophane_moisture_fraction,
        },
        t,
    )
}

// ------------------------------------------------------------------ 4. Cuprammonium process

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CuprammoniumPrepResult {
    pub dope: OrganicLot,
    pub cu_to_cellulose_ratio: f64,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

/// Dissolve purified cellulose in ammoniacal copper(II) hydroxide (Hartmann 1929 ratio).
pub fn prepare_cuprammonium(
    pulp_lot: &OrganicLot,
    pulp_kg: f64,
    cuoh2_kg: f64,
    nh3_aq_kg: f64,
    nh3_wt_pct: f64,
    t: &Tables,
) -> Result<CuprammoniumPrepResult, CelluloseError> {
    let st = t.settings;
    check_charge_kg(pulp_kg, &st.ranges)?;
    require(
        pulp_lot.material == DISSOLVING_PULP_RECORD,
        "wrong_material",
    )?;
    require((0.15..=0.35).contains(&nh3_wt_pct), "ammonia_out_of_range")?;

    let total_kg = t.mass_kg(pulp_lot)?;
    require(total_kg >= pulp_kg - 1e-12, "insufficient_material")?;
    let frac = (pulp_kg / total_kg).min(1.0);

    let (agu_mol, dp, _ds, _) = extract_polymer_units_and_ds(pulp_lot);
    let agu_in = agu_mol * frac;
    let m_agu = t.molar_kg("C6H10O5")?;
    let cell_kg = agu_in * m_agu;
    require(
        cuoh2_kg >= cell_kg * 0.38 && nh3_aq_kg * nh3_wt_pct >= cell_kg * 0.45,
        "insufficient_reagent",
    )?;

    let m_cuoh2 = t.molar_kg("Cu(OH)2")?;
    let m_nh3 = t.molar_kg("NH3")?;
    let m_h2o = t.molar_kg("H2O")?;
    let cuoh2_mol = cuoh2_kg / m_cuoh2;
    let nh3_mol = (nh3_aq_kg * nh3_wt_pct) / m_nh3;
    let feed_water_mol = (nh3_aq_kg * (1.0 - nh3_wt_pct)) / m_h2o;
    let water_mol = pulp_lot.mol_of(WATER_SPECIES, Phase::Liquid) * frac + feed_water_mol;

    let unid = scale_all_unid(&pulp_lot.unidentified, frac, t)?;

    let dope = make_lot(
        CUPRAMMONIUM_CELLULOSE_RECORD,
        "poly1d:cuoxam_prep",
        vec![
            comp(CUOH2_RECORD, Phase::Solid, cuoh2_mol),
            comp(AMMONIA_AQ_RECORD, Phase::Aqueous, nh3_mol),
            comp(WATER_SPECIES, Phase::Liquid, water_mol),
        ],
        unid,
        vec![cellulose_polymer(agu_in, dp * 0.72, 0.0, false)],
        t,
    )?;
    let feed_lot = make_lot(
        WATER_SPECIES,
        "poly1d:cuoxam_feed",
        vec![
            comp(CUOH2_RECORD, Phase::Solid, cuoh2_mol),
            comp(AMMONIA_AQ_RECORD, Phase::Aqueous, nh3_mol),
            comp(WATER_SPECIES, Phase::Liquid, feed_water_mol),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let cu_kg = cuoh2_mol * t.atomic_kg("Cu")?;
    Ok(CuprammoniumPrepResult {
        dope,
        cu_to_cellulose_ratio: cu_kg / cell_kg.max(1e-12),
        fed_reagent_elements: totals(&[&feed_lot], t)?,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpinCuprammoniumResult {
    pub rayon: OrganicLot,
    pub recovered_liquor: OrganicLot,
    pub waste_effluent: OrganicLot,
    pub cu_recovery_fraction: f64,
    pub nh3_recovery_fraction: f64,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

/// Stretch-spin cuprammonium dope into water funnel + dilute H2SO4 bath,
/// recovering copper and ammonia strictly by equipment choice (`extra_recovery_vats`)
/// and operating conditions (`wash_temp_k`) with no research lock (AGENTS.md 3.2).
#[allow(clippy::too_many_arguments)]
pub fn spin_cuprammonium(
    cuoxam_lot: &OrganicLot,
    dope_kg: f64,
    h2so4_bath_kg: f64,
    wash_water_kg: f64,
    stretch_factor: f64,
    extra_recovery_vats: bool,
    wash_temp_k: f64,
    t: &Tables,
) -> Result<SpinCuprammoniumResult, CelluloseError> {
    let st = t.settings;
    check_charge_kg(dope_kg, &st.ranges)?;
    require(
        cuoxam_lot.material == CUPRAMMONIUM_CELLULOSE_RECORD,
        "wrong_material",
    )?;
    require(
        (st.cuprammonium.stretch_factor_min..=st.cuprammonium.stretch_factor_max)
            .contains(&stretch_factor)
            && (288.15..=363.15).contains(&wash_temp_k)
            && wash_water_kg >= dope_kg * 0.5,
        "spin_condition_out_of_range",
    )?;

    let total_kg = t.mass_kg(cuoxam_lot)?;
    require(total_kg >= dope_kg - 1e-12, "insufficient_material")?;
    let frac = (dope_kg / total_kg).min(1.0);

    let (agu_tot, dp, _ds, _) = extract_polymer_units_and_ds(cuoxam_lot);
    let agu_mol = agu_tot * frac;
    let cuoh2_in = cuoxam_lot.mol_of(CUOH2_RECORD, Phase::Solid) * frac;
    let nh3_in = cuoxam_lot.mol_of(AMMONIA_AQ_RECORD, Phase::Aqueous) * frac;
    let water_in = cuoxam_lot.mol_of(WATER_SPECIES, Phase::Liquid) * frac;

    let m_h2o = t.molar_kg("H2O")?;
    let m_h2so4 = t.molar_kg("H2SO4")?;
    let m_agu = t.molar_kg("C6H10O5")?;
    let h2so4_in = h2so4_bath_kg / m_h2so4;
    let wash_water_mol = wash_water_kg / m_h2o;

    // Warm stripping improves NH3 recovery; extra recovery vats raise both Cu and NH3 capture.
    let temp_bonus = ((wash_temp_k - 313.15) / 100.0).clamp(-0.04, 0.04);
    let cu_rec = if extra_recovery_vats {
        (st.cuprammonium.extra_vat_cu_recovery + 0.5 * temp_bonus).clamp(0.60, 0.92)
    } else {
        st.cuprammonium.base_cu_recovery
    };
    let nh3_rec = if extra_recovery_vats {
        (st.cuprammonium.extra_vat_nh3_recovery + temp_bonus).clamp(0.55, 0.88)
    } else {
        (st.cuprammonium.base_nh3_recovery + 0.5 * temp_bonus).clamp(0.50, 0.72)
    };

    let cu_recovered_mol = cuoh2_in * cu_rec;
    let cu_lost_mol = cuoh2_in - cu_recovered_mol;
    let nh3_recovered_mol = nh3_in * nh3_rec;
    let nh3_lost_mol = nh3_in - nh3_recovered_mol;

    // Dilute H2SO4 converts non-recovered Cu(OH)2 -> CuSO4 + 2 H2O and NH3 -> 0.5 (NH4)2SO4.
    let acid_need = cu_lost_mol + 0.5 * nh3_lost_mol;
    require(h2so4_in >= acid_need - 1e-12, "insufficient_reagent")?;
    let cuso4_formed = cu_lost_mol;
    let ammsulf_formed = 0.5 * nh3_lost_mol;
    let water_formed = 2.0 * cu_lost_mol;
    let excess_acid = (h2so4_in - acid_need).max(0.0);

    let total_water = water_in + wash_water_mol + water_formed;
    let moist = st.viscose.rayon_moisture_fraction;
    let dry_cell_kg = agu_mol * m_agu;
    let rayon_water_mol = ((dry_cell_kg * moist / (1.0 - moist)) / m_h2o).min(total_water);
    let rem_water = (total_water - rayon_water_mol).max(0.0);

    let unid = scale_all_unid(&cuoxam_lot.unidentified, frac, t)?;

    let rayon = make_lot(
        CUPRAMMONIUM_RAYON_RECORD,
        "poly1d:cuprammonium_rayon",
        vec![comp(WATER_SPECIES, Phase::Liquid, rayon_water_mol)],
        unid,
        vec![cellulose_polymer(agu_mol, dp, 0.0, false)],
        t,
    )?;
    let recovered_liquor = make_lot(
        AMMONIA_AQ_RECORD,
        "poly1d:cupra_recovery",
        vec![
            comp(CUOH2_RECORD, Phase::Solid, cu_recovered_mol),
            comp(AMMONIA_AQ_RECORD, Phase::Aqueous, nh3_recovered_mol),
            comp(WATER_SPECIES, Phase::Liquid, rem_water * 0.40),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let waste_effluent = make_lot(
        WATER_SPECIES,
        "poly1d:cupra_effluent",
        vec![
            comp(CUSO4_RECORD, Phase::Solid, cuso4_formed),
            comp(AMMONIUM_SULFATE_RECORD, Phase::Solid, ammsulf_formed),
            comp(H2SO4_RECORD, Phase::Aqueous, excess_acid),
            comp(WATER_SPECIES, Phase::Liquid, rem_water * 0.60),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;

    let feed_lot = make_lot(
        WATER_SPECIES,
        "poly1d:cupra_bath_feed",
        vec![
            comp(H2SO4_RECORD, Phase::Aqueous, h2so4_in),
            comp(WATER_SPECIES, Phase::Liquid, wash_water_mol),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    Ok(SpinCuprammoniumResult {
        rayon,
        recovered_liquor,
        waste_effluent,
        cu_recovery_fraction: cu_rec,
        nh3_recovery_fraction: nh3_rec,
        fed_reagent_elements: totals(&[&feed_lot], t)?,
    })
}
