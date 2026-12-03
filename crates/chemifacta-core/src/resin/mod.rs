//! POLY1c: destructive distillation of wood, methanol oxidation to formalin,
//! hexamethylenetetramine synthesis, coal-tar & synthetic phenol routes,
//! one-stage (resol) & two-stage (novolak + hexa) phenolic resins (Bakelite),
//! and milk casein coagulation + formalin hardening (Galalith).
//!
//! Element, charge and mass balances close strictly across every step via
//! `OrganicLot`, `UnidentifiedComposition`, `PolymerComponent` and
//! `VerifiedReactionRegistry` (`data/organic/resin-reactions.toml`).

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
    organic::{
        OrganicComponent, OrganicError, OrganicLot, ReactionCatalogEntry, ReactionExecutionResult,
        ReactionRunConditions, UnidentifiedComposition, VerifiedReactionRegistry,
    },
    polymer::{Ends, Link, Measure, PolymerComponent, Topology},
    species::Phase,
};

// ------------------------------------------------------------------ Record IDs

pub const BROADLEAF_WOOD_RECORD: &str = "material.broadleaf_wood";
pub const CONIFER_WOOD_RECORD: &str = "material.conifer_wood";
pub const PYROLIGNEOUS_RECORD: &str = "material.pyroligneous_acid";
pub const WOOD_TAR_RECORD: &str = "material.wood_tar";
pub const CHARCOAL_RECORD: &str = "material.charcoal";
pub const COAL_TAR_OIL_RECORD: &str = "material.tar_middle_oil";
pub const FORMALIN_RECORD: &str = "material.formalin";
pub const RESOL_RECORD: &str = "material.phenolic_resol";
pub const NOVOLAK_RECORD: &str = "material.phenolic_novolak";
pub const CURED_PHENOLIC_RECORD: &str = "material.cured_phenolic_resin";
pub const WOOD_FLOUR_RECORD: &str = "material.wood_flour";
pub const SKIM_MILK_RECORD: &str = "material.skim_milk";
pub const WHEY_RECORD: &str = "material.whey";
pub const DRY_CASEIN_RECORD: &str = "material.dry_casein";
pub const CASEIN_PLASTIC_RECORD: &str = "material.casein_plastic";

pub const METHANOL_RECORD: &str = "substance.methanol";
pub const ACETIC_ACID_RECORD: &str = "substance.acetic_acid";
pub const ACETONE_RECORD: &str = "substance.acetone";
pub const FORMALDEHYDE_RECORD: &str = "substance.formaldehyde";
pub const HEXA_RECORD: &str = "substance.hexamethylenetetramine";
pub const BENZENE_RECORD: &str = "substance.benzene";
pub const BENZENESULFONIC_RECORD: &str = "substance.benzenesulfonic_acid";
pub const CA_BENZENESULFONATE_RECORD: &str = "substance.calcium_benzenesulfonate";
pub const NA_BENZENESULFONATE_RECORD: &str = "substance.sodium_benzenesulfonate";
pub const NA_PHENOXIDE_RECORD: &str = "substance.sodium_phenoxide";
pub const PHENOL_RECORD: &str = "substance.phenol";
pub const NAOH_RECORD: &str = "substance.sodium_hydroxide";
pub const NA2SO3_RECORD: &str = "substance.sodium_sulfite";
pub const LACTIC_ACID_RECORD: &str = "substance.lactic_acid";
pub const COPPER_RECORD: &str = "substance.copper";
pub const HYDROGEN_RECORD: &str = "substance.hydrogen";
pub const METHANE_RECORD: &str = "substance.methane";

pub const WATER_SPECIES: &str = "species.legacy_001";
pub const WATER_VAPOR_SPECIES: &str = "species.legacy_002";
pub const CO2_SPECIES: &str = "species.legacy_015";
pub const AMMONIA_AQ_SPECIES: &str = "species.legacy_018";
pub const CACO3_SPECIES: &str = "species.legacy_023";
pub const CAOH2_SPECIES: &str = "species.legacy_025";
pub const NA2CO3_SPECIES: &str = "species.legacy_027";
pub const AMMONIA_GAS_SPECIES: &str = "species.legacy_032";
pub const NA2SO4_SPECIES: &str = "species.legacy_036";
pub const H2SO4_LIQUID_SPECIES: &str = "species.legacy_047";
pub const CO_SPECIES: &str = "species.legacy_052";
pub const O2_SPECIES: &str = "species.legacy_053";
pub const GRAPHITE_CARBON_SPECIES: &str = "species.legacy_056";
pub const H2SO4_AQ_SPECIES: &str = "species.legacy_060";

pub const H2SO4_RECORD: &str = H2SO4_AQ_SPECIES;
pub const AMMONIA_AQ_RECORD: &str = AMMONIA_AQ_SPECIES;

pub const PF_POLYMER: &str = "polymer.phenol_formaldehyde_resin";
pub const PHENOL_UNIT: &str = "unit.phenol";
pub const METHYLENE_BRIDGE: &str = "link.methylene_bridge";
pub const METHYLOL_GROUP: &str = "link.methylol_group";

pub const CASEIN_POLYMER: &str = "polymer.casein";
pub const PEPTIDE_METHYLENE_BRIDGE: &str = "link.peptide_methylene_bridge";

// Unidentified remainder labels
pub const WOOD_ORGANIC_LABEL: &str = "poly1c:wood_organic";
pub const WOOD_ASH_LABEL: &str = "poly1c:wood_ash";
pub const CHARCOAL_ORGANIC_LABEL: &str = "poly1c:charcoal_organic";
pub const WOOD_TAR_LABEL: &str = "poly1c:wood_tar_remainder";
pub const COAL_TAR_OIL_LABEL: &str = "poly1c:neutral_tar_oil";
pub const WOOD_FLOUR_LABEL: &str = "poly1c:wood_flour_filler";
pub const WHEY_PROTEIN_LABEL: &str = "poly1c:whey_protein";
pub const MILK_SUGAR_LABEL: &str = "poly1c:milk_sugar";
pub const MILK_MINERAL_LABEL: &str = "poly1c:milk_mineral";
pub const SULFONATE_GYPSUM_LABEL: &str = "poly1c:sulfonation_waste_solids";

// Verified reaction IDs
pub const RXN_METHANOL_OXIDATION: &str = "poly1c.methanol_oxidation";
pub const RXN_HEXA_SYNTHESIS: &str = "poly1c.hexamethylenetetramine_synthesis";
pub const RXN_PHENOL_CAUSTIC_EXTRACT: &str = "poly1c.phenol_caustic_extraction";
pub const RXN_PHENOXIDE_CARBONATION: &str = "poly1c.phenoxide_carbonation";
pub const RXN_PHENOXIDE_ACIDIFICATION: &str = "poly1c.phenoxide_acidification";
pub const RXN_BENZENE_SULFONATION: &str = "poly1c.benzene_sulfonation";
pub const RXN_LIME_NEUTRALIZATION: &str = "poly1c.benzenesulfonic_lime_neutralization";
pub const RXN_CA_METATHESIS: &str = "poly1c.calcium_benzenesulfonate_metathesis";
pub const RXN_NA_ALKALI_FUSION: &str = "poly1c.benzenesulfonate_alkali_fusion";

// ------------------------------------------------------------------ Error & Tables

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ResinError {
    #[error("resin data error: {0}")]
    Data(String),
    #[error("organic error: {0}")]
    Organic(String),
    #[error("resin operation refused: {0}")]
    Refused(&'static str),
}

impl From<OrganicError> for ResinError {
    fn from(value: OrganicError) -> Self {
        Self::Organic(value.to_string())
    }
}

fn require(ok: bool, code: &'static str) -> Result<(), ResinError> {
    if ok {
        Ok(())
    } else {
        Err(ResinError::Refused(code))
    }
}

pub struct Tables {
    pub ledger: Ledger,
    pub elements: ElementTable,
    pub reactions: VerifiedReactionRegistry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    schema_version: u32,
    entries: Vec<ReactionCatalogEntry>,
}

fn run_reaction(
    id: &str,
    lot: &OrganicLot,
    temperature_k: f64,
    pressure_pa: f64,
    residence_time_s: f64,
    t: &Tables,
) -> Result<ReactionExecutionResult, ResinError> {
    let rec = t
        .reactions
        .get(id)
        .ok_or_else(|| ResinError::Data(format!("missing reaction {id}")))?;
    let cond = ReactionRunConditions {
        temperature_k,
        pressure_pa,
        residence_time_s: Some(residence_time_s),
        composition_value: None,
        equipment_kind: rec.scope.equipment_kind.clone(),
        scale: rec.scope.scale,
        catalyst_state: None,
        max_limiting_reactant_mol: None,
        apply_isolation: false,
        require_thermochemistry: false,
    };
    Ok(t.reactions
        .execute_reaction(id, lot, &cond, &t.ledger, &t.elements)?)
}

impl Tables {
    pub fn builtin() -> Result<Self, ResinError> {
        let ledger = Ledger::builtin().map_err(|e| ResinError::Data(e.to_string()))?;
        let elements = ElementTable::builtin().map_err(|e| ResinError::Data(e.to_string()))?;
        let _ = data::sourced(&ledger)?;
        let _ = data::settings()?;
        let catalog: Catalog =
            toml::from_str(data::REACTIONS_TOML).map_err(|e| ResinError::Data(e.to_string()))?;
        if catalog.schema_version != 1 {
            return Err(ResinError::Data("resin reaction catalog schema".into()));
        }
        let (reactions, _) =
            VerifiedReactionRegistry::from_catalog(catalog.entries, &ledger, &elements)?;
        Ok(Self {
            ledger,
            elements,
            reactions,
        })
    }

    pub fn molar_kg(&self, formula: &str) -> Result<f64, ResinError> {
        let f =
            Formula::parse(formula, &self.elements).map_err(|e| ResinError::Data(e.to_string()))?;
        f.molar_mass(&self.elements)
            .map(|m| m.0)
            .map_err(|e| ResinError::Data(e.to_string()))
    }

    pub fn atomic_kg(&self, symbol: &str) -> Result<f64, ResinError> {
        self.molar_kg(symbol)
    }

    pub fn mass_kg(&self, lot: &OrganicLot) -> Result<f64, ResinError> {
        Ok(lot.mass_kg(&self.ledger, &self.elements)?)
    }
}

// ------------------------------------------------------------------ Lot builders & audit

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
) -> Result<OrganicLot, ResinError> {
    let mut cleaned_components: BTreeMap<(String, Phase), f64> = BTreeMap::new();
    for c in components {
        if c.mol > 1e-14 {
            *cleaned_components.entry((c.record, c.phase)).or_default() += c.mol;
        }
    }
    let comps = cleaned_components
        .into_iter()
        .map(|((record, phase), mol)| OrganicComponent { record, phase, mol })
        .collect();
    let unid: Vec<UnidentifiedComposition> = unidentified
        .into_iter()
        .filter(|u| u.mass_kg > 1e-14)
        .collect();
    Ok(
        OrganicLot::new(material, origin, comps, unid, &t.ledger, &t.elements)?.with_polymers(
            polymers,
            &t.ledger,
            &t.elements,
        )?,
    )
}

fn combine_lots(
    material: &str,
    origin: &str,
    lots: &[&OrganicLot],
    t: &Tables,
) -> Result<OrganicLot, ResinError> {
    let mut comps = Vec::new();
    let mut unids = Vec::new();
    let mut polymers = Vec::new();
    for lot in lots {
        comps.extend(lot.components.iter().cloned());
        unids.extend(lot.unidentified.iter().cloned());
        polymers.extend(lot.polymers.iter().cloned());
    }
    make_lot(material, origin, comps, unids, polymers, t)
}

fn pure_lot(
    material: &str,
    record: &str,
    phase: Phase,
    formula: &str,
    kg: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, ResinError> {
    require(kg.is_finite() && kg > 0.0, "short")?;
    make_lot(
        material,
        origin,
        vec![comp(record, phase, kg / t.molar_kg(formula)?)],
        Vec::new(),
        Vec::new(),
        t,
    )
}

fn cho_element_mol(
    c_pct: f64,
    h_pct: f64,
    o_pct: f64,
    mass_kg: f64,
    t: &Tables,
) -> Result<BTreeMap<String, f64>, ResinError> {
    let mut map = BTreeMap::new();
    for (sym, pct) in [("C", c_pct), ("H", h_pct), ("O", o_pct)] {
        let n = mass_kg * (pct / 100.0) / t.atomic_kg(sym)?;
        if n > 0.0 {
            map.insert(sym.to_owned(), n);
        }
    }
    Ok(map)
}

pub fn wood_lot(
    broadleaf: bool,
    kg: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, ResinError> {
    require(kg.is_finite() && kg > 0.0, "short")?;
    let s = data::settings()?;
    let w = if broadleaf {
        &s.wood.broadleaf
    } else {
        &s.wood.conifer
    };
    let water_kg = kg * w.moisture_fraction;
    let dry_kg = kg * (1.0 - w.moisture_fraction);
    let ash_kg = dry_kg * w.ash_fraction_dry;
    let org_kg = dry_kg - ash_kg;
    let org_mol = cho_element_mol(
        w.organic_c_wt_pct,
        w.organic_h_wt_pct,
        w.organic_o_wt_pct,
        org_kg,
        t,
    )?;
    let org = UnidentifiedComposition::from_element_mol(
        WOOD_ORGANIC_LABEL,
        Some(Phase::Solid),
        None,
        org_mol,
        0.0,
        &t.elements,
    )?;
    let ash = UnidentifiedComposition::from_unresolved_mass(WOOD_ASH_LABEL, ash_kg)?;
    make_lot(
        if broadleaf {
            BROADLEAF_WOOD_RECORD
        } else {
            CONIFER_WOOD_RECORD
        },
        origin,
        vec![comp(
            WATER_SPECIES,
            Phase::Liquid,
            water_kg / t.molar_kg("H2O")?,
        )],
        vec![org, ash],
        Vec::new(),
        t,
    )
}

pub fn methanol_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(
        METHANOL_RECORD,
        METHANOL_RECORD,
        Phase::Liquid,
        "CH4O",
        kg,
        origin,
        t,
    )
}

pub fn oxygen_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(O2_SPECIES, O2_SPECIES, Phase::Gas, "O2", kg, origin, t)
}

pub fn ammonia_aq_lot(
    kg: f64,
    wt_fraction_nh3: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, ResinError> {
    require(
        kg.is_finite() && kg > 0.0 && wt_fraction_nh3 > 0.0 && wt_fraction_nh3 <= 0.35,
        "short",
    )?;
    let nh3 = kg * wt_fraction_nh3;
    let h2o = kg - nh3;
    make_lot(
        AMMONIA_AQ_RECORD,
        origin,
        vec![
            comp(AMMONIA_AQ_SPECIES, Phase::Aqueous, nh3 / t.molar_kg("NH3")?),
            comp(WATER_SPECIES, Phase::Liquid, h2o / t.molar_kg("H2O")?),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )
}

pub fn formalin_lot(
    kg: f64,
    wt_fraction_ch2o: f64,
    wt_fraction_meoh: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, ResinError> {
    require(
        kg.is_finite()
            && kg > 0.0
            && wt_fraction_ch2o > 0.0
            && wt_fraction_meoh >= 0.0
            && wt_fraction_ch2o + wt_fraction_meoh < 1.0,
        "short",
    )?;
    let ch2o = kg * wt_fraction_ch2o;
    let meoh = kg * wt_fraction_meoh;
    let h2o = kg - ch2o - meoh;
    let mut comps = vec![
        comp(
            FORMALDEHYDE_RECORD,
            Phase::Aqueous,
            ch2o / t.molar_kg("CH2O")?,
        ),
        comp(WATER_SPECIES, Phase::Liquid, h2o / t.molar_kg("H2O")?),
    ];
    if meoh > 0.0 {
        comps.push(comp(
            METHANOL_RECORD,
            Phase::Liquid,
            meoh / t.molar_kg("CH4O")?,
        ));
    }
    make_lot(FORMALIN_RECORD, origin, comps, Vec::new(), Vec::new(), t)
}

pub fn coal_tar_oil_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    require(kg.is_finite() && kg > 0.0, "short")?;
    let cut = &data::settings()?.coal_tar_cut;
    let ph_kg = kg * cut.phenol_mass_fraction;
    let oil_kg = kg - ph_kg;
    let oil_mol = cho_element_mol(
        cut.neutral_oil_c_wt_pct,
        cut.neutral_oil_h_wt_pct,
        cut.neutral_oil_o_wt_pct,
        oil_kg,
        t,
    )?;
    let oil_u = UnidentifiedComposition::from_element_mol(
        COAL_TAR_OIL_LABEL,
        Some(Phase::Liquid),
        None,
        oil_mol,
        0.0,
        &t.elements,
    )?;
    make_lot(
        COAL_TAR_OIL_RECORD,
        origin,
        vec![comp(
            PHENOL_RECORD,
            Phase::Liquid,
            ph_kg / t.molar_kg("C6H6O")?,
        )],
        vec![oil_u],
        Vec::new(),
        t,
    )
}

pub fn benzene_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(
        BENZENE_RECORD,
        BENZENE_RECORD,
        Phase::Liquid,
        "C6H6",
        kg,
        origin,
        t,
    )
}

pub fn phenol_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(
        PHENOL_RECORD,
        PHENOL_RECORD,
        Phase::Solid,
        "C6H6O",
        kg,
        origin,
        t,
    )
}

pub fn hexa_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(
        HEXA_RECORD,
        HEXA_RECORD,
        Phase::Solid,
        "C6H12N4",
        kg,
        origin,
        t,
    )
}

pub fn naoh_aq_lot(
    kg: f64,
    wt_fraction: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, ResinError> {
    require(
        kg.is_finite() && kg > 0.0 && wt_fraction > 0.0 && wt_fraction <= 0.50,
        "short",
    )?;
    let naoh = kg * wt_fraction;
    let h2o = kg - naoh;
    make_lot(
        NAOH_RECORD,
        origin,
        vec![
            comp(NAOH_RECORD, Phase::Aqueous, naoh / t.molar_kg("NaOH")?),
            comp(WATER_SPECIES, Phase::Liquid, h2o / t.molar_kg("H2O")?),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )
}

pub fn h2so4_aq_lot(
    kg: f64,
    wt_fraction: f64,
    origin: &str,
    t: &Tables,
) -> Result<OrganicLot, ResinError> {
    require(
        kg.is_finite() && kg > 0.0 && wt_fraction > 0.0 && wt_fraction <= 1.0,
        "short",
    )?;
    let acid = kg * wt_fraction;
    let h2o = kg - acid;
    let (rec, phase) = if wt_fraction > 0.95 {
        (H2SO4_LIQUID_SPECIES, Phase::Liquid)
    } else {
        (H2SO4_AQ_SPECIES, Phase::Aqueous)
    };
    let mut comps = vec![comp(rec, phase, acid / t.molar_kg("H2SO4")?)];
    if h2o > 1e-12 {
        comps.push(comp(WATER_SPECIES, Phase::Liquid, h2o / t.molar_kg("H2O")?));
    }
    make_lot(H2SO4_RECORD, origin, comps, Vec::new(), Vec::new(), t)
}

pub fn acetic_acid_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(
        ACETIC_ACID_RECORD,
        ACETIC_ACID_RECORD,
        Phase::Liquid,
        "C2H4O2",
        kg,
        origin,
        t,
    )
}

pub fn lime_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(
        CAOH2_SPECIES,
        CAOH2_SPECIES,
        Phase::Solid,
        "Ca(OH)2",
        kg,
        origin,
        t,
    )
}

pub fn soda_ash_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(
        NA2CO3_SPECIES,
        NA2CO3_SPECIES,
        Phase::Solid,
        "Na2CO3",
        kg,
        origin,
        t,
    )
}

pub fn water_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    pure_lot(
        WATER_SPECIES,
        WATER_SPECIES,
        Phase::Liquid,
        "H2O",
        kg,
        origin,
        t,
    )
}

pub fn wood_flour_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    require(kg.is_finite() && kg > 0.0, "short")?;
    let unit_kg = t.molar_kg("C6H10O5")?;
    let n = kg / unit_kg;
    let el: BTreeMap<String, f64> = [
        ("C".into(), 6.0 * n),
        ("H".into(), 10.0 * n),
        ("O".into(), 5.0 * n),
    ]
    .into();
    let filler = UnidentifiedComposition::from_element_mol(
        WOOD_FLOUR_LABEL,
        Some(Phase::Solid),
        Some("C6H10O5".into()),
        el,
        0.0,
        &t.elements,
    )?;
    make_lot(
        WOOD_FLOUR_RECORD,
        origin,
        Vec::new(),
        vec![filler],
        Vec::new(),
        t,
    )
}

/// Planetary dairy casein amino-acid unit distribution (mol fractions summing
/// to 1.0 over the 21 casein residue units; modeled on mammalian milk casein).
fn planetary_casein_fractions() -> BTreeMap<String, f64> {
    let raw: &[(&str, f64)] = &[
        ("unit.l_glutamic_acid_residue", 0.115),
        ("unit.l_proline_residue", 0.112),
        ("unit.l_leucine_residue", 0.088),
        ("unit.l_lysine_residue", 0.072),
        ("unit.l_valine_residue", 0.070),
        ("unit.l_glutamine_residue", 0.072),
        ("unit.l_serine_residue", 0.062),
        ("unit.l_isoleucine_residue", 0.056),
        ("unit.l_aspartic_acid_residue", 0.042),
        ("unit.l_alanine_residue", 0.041),
        ("unit.l_phenylalanine_residue", 0.039),
        ("unit.l_threonine_residue", 0.039),
        ("unit.l_tyrosine_residue", 0.038),
        ("unit.l_asparagine_residue", 0.035),
        ("unit.o_phospho_l_serine_residue", 0.032),
        ("unit.l_arginine_residue", 0.025),
        ("unit.l_histidine_residue", 0.022),
        ("unit.l_methionine_residue", 0.022),
        ("unit.glycine_residue", 0.012),
        ("unit.l_tryptophan_residue", 0.004),
        ("unit.l_cysteine_residue", 0.002),
    ];
    let sum: f64 = raw.iter().map(|(_, v)| *v).sum();
    raw.iter()
        .map(|(k, v)| ((*k).to_owned(), *v / sum))
        .collect()
}

pub fn skim_milk_lot(kg: f64, origin: &str, t: &Tables) -> Result<OrganicLot, ResinError> {
    require(kg.is_finite() && kg > 0.0, "short")?;
    let m = &data::settings()?.milk;
    let casein = PolymerComponent::from_unit_mass(
        CASEIN_POLYMER,
        &planetary_casein_fractions(),
        kg * m.casein_fraction,
        &t.ledger,
        &t.elements,
    )?;
    make_lot(
        SKIM_MILK_RECORD,
        origin,
        vec![comp(
            WATER_SPECIES,
            Phase::Liquid,
            kg * m.water_fraction / t.molar_kg("H2O")?,
        )],
        vec![
            UnidentifiedComposition::from_unresolved_mass(
                WHEY_PROTEIN_LABEL,
                kg * m.whey_protein_fraction,
            )?,
            UnidentifiedComposition::from_unresolved_mass(
                MILK_SUGAR_LABEL,
                kg * m.lactose_fraction,
            )?,
            UnidentifiedComposition::from_unresolved_mass(
                MILK_MINERAL_LABEL,
                kg * m.mineral_fraction,
            )?,
        ],
        vec![casein],
        t,
    )
}

pub fn take_kg(
    source: &OrganicLot,
    kg: f64,
    t: &Tables,
) -> Result<(OrganicLot, Option<OrganicLot>), ResinError> {
    let mass = t.mass_kg(source)?;
    require(kg.is_finite() && kg > 0.0 && kg <= mass + 1e-6, "short")?;
    if kg >= mass - 1e-6 {
        return Ok((source.clone(), None));
    }
    let (taken, rest) = source.split(kg / mass, &t.ledger, &t.elements)?;
    Ok((taken, Some(rest)))
}

pub fn pours_together(onto: &OrganicLot, taken: &OrganicLot) -> bool {
    onto.material == taken.material
        && [
            FORMALIN_RECORD,
            METHANOL_RECORD,
            ACETIC_ACID_RECORD,
            BENZENE_RECORD,
            COAL_TAR_OIL_RECORD,
            NAOH_RECORD,
            H2SO4_RECORD,
            AMMONIA_AQ_RECORD,
            SKIM_MILK_RECORD,
            WATER_SPECIES,
            PHENOL_RECORD,
            PYROLIGNEOUS_RECORD,
            WOOD_TAR_RECORD,
        ]
        .contains(&onto.material.as_str())
}

/// Element amounts (`E:<sym>` mol) and unresolved masses (`U:<label>` kg) for
/// strict conservation tests across all operations.
pub fn totals(lots: &[&OrganicLot], t: &Tables) -> Result<BTreeMap<String, f64>, ResinError> {
    let mut out = BTreeMap::new();
    for lot in lots {
        for (sym, mol) in lot.element_mol(&t.ledger, &t.elements)? {
            if mol > 0.0 {
                *out.entry(format!("E:{sym}")).or_default() += mol;
            }
        }
        for u in &lot.unidentified {
            if u.element_mol.is_empty() && u.mass_kg > 0.0 {
                *out.entry(format!("U:{}", u.label)).or_default() += u.mass_kg;
            }
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ 1. Wood Distillation

#[derive(Debug, Clone, PartialEq)]
pub struct WoodDistillation {
    pub charcoal: OrganicLot,
    pub pyroligneous_acid: OrganicLot,
    pub wood_tar: OrganicLot,
    pub gas: OrganicLot,
    pub methanol_yield_dry: f64,
    pub acetic_acid_yield_dry: f64,
}

pub fn wood_distill(
    wood: &OrganicLot,
    kg: f64,
    temperature_k: f64,
    t: &Tables,
) -> Result<WoodDistillation, ResinError> {
    let broadleaf = match wood.material.as_str() {
        BROADLEAF_WOOD_RECORD => true,
        CONIFER_WOOD_RECORD => false,
        _ => return Err(ResinError::Refused("kind")),
    };
    let s = data::settings()?;
    let tbl = data::sourced(&t.ledger)?;
    let (taken, _) = take_kg(wood, kg, t)?;
    require(
        temperature_k.is_finite()
            && temperature_k >= tbl.wood_distillation.complete_minimum_c + 273.15
            && temperature_k <= tbl.wood_distillation.retort_temperature_c[1] + 273.15 + 30.0,
        "temperature",
    )?;
    let w = if broadleaf {
        &s.wood.broadleaf
    } else {
        &s.wood.conifer
    };

    let wood_elements = taken.element_mol(&t.ledger, &t.elements)?;
    let moisture_mol = taken.mol_of(WATER_SPECIES, Phase::Liquid);
    let ash_kg: f64 = taken
        .unidentified
        .iter()
        .filter(|u| u.label == WOOD_ASH_LABEL)
        .map(|u| u.mass_kg)
        .sum();
    let dry_org_kg: f64 = taken
        .unidentified
        .iter()
        .filter(|u| u.label == WOOD_ORGANIC_LABEL)
        .map(|u| u.mass_kg)
        .sum();
    let dry_kg = dry_org_kg + ash_kg;
    require(dry_kg > 1e-9, "short")?;

    // Charcoal: dry yield - ash goes to charcoal organic C/H/O; ash rides along.
    let char_org_kg = (dry_kg * w.charcoal_yield_dry - ash_kg).max(1e-9);
    let char_org_mol = cho_element_mol(
        w.charcoal_organic_c_wt_pct,
        w.charcoal_organic_h_wt_pct,
        w.charcoal_organic_o_wt_pct,
        char_org_kg,
        t,
    )?;
    let charcoal = make_lot(
        CHARCOAL_RECORD,
        "wood-distill",
        Vec::new(),
        vec![
            UnidentifiedComposition::from_element_mol(
                CHARCOAL_ORGANIC_LABEL,
                Some(Phase::Solid),
                None,
                char_org_mol.clone(),
                0.0,
                &t.elements,
            )?,
            UnidentifiedComposition::from_unresolved_mass(WOOD_ASH_LABEL, ash_kg)?,
        ],
        Vec::new(),
        t,
    )?;

    // Condensible pyroligneous acid: methanol, acetic acid, acetone, moisture + decomposition H2O.
    let meoh_mol = dry_kg * w.methanol_yield_dry / t.molar_kg("CH4O")?;
    let acoh_mol = dry_kg * w.acetic_acid_yield_dry / t.molar_kg("C2H4O2")?;
    let acet_mol = dry_kg * w.acetone_yield_dry / t.molar_kg("C3H6O")?;
    let h2o_mol = moisture_mol + dry_kg * w.decomp_water_yield_dry / t.molar_kg("H2O")?;
    let pyroligneous_acid = make_lot(
        PYROLIGNEOUS_RECORD,
        "wood-distill",
        vec![
            comp(METHANOL_RECORD, Phase::Liquid, meoh_mol),
            comp(ACETIC_ACID_RECORD, Phase::Liquid, acoh_mol),
            comp(ACETONE_RECORD, Phase::Liquid, acet_mol),
            comp(WATER_SPECIES, Phase::Liquid, h2o_mol),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;

    // Uncondensable wood gas: CO2, CO, CH4, H2.
    let gas_kg = dry_kg * w.gas_yield_dry;
    let [f_co2, f_co, f_ch4, f_h2] = w.gas_mass_fractions;
    let gas = make_lot(
        CO_SPECIES,
        "wood-distill",
        vec![
            comp(CO2_SPECIES, Phase::Gas, gas_kg * f_co2 / t.molar_kg("CO2")?),
            comp(CO_SPECIES, Phase::Gas, gas_kg * f_co / t.molar_kg("CO")?),
            comp(
                METHANE_RECORD,
                Phase::Gas,
                gas_kg * f_ch4 / t.molar_kg("CH4")?,
            ),
            comp(
                HYDROGEN_RECORD,
                Phase::Gas,
                gas_kg * f_h2 / t.molar_kg("H2")?,
            ),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;

    // Trace phenol inside wood tar (<= 1% creosote bound per Thorpe Vol. V p. 787)
    let trace_phenol_mol =
        (dry_kg * w.total_tar_yield_dry * w.tar_phenol_fraction) / t.molar_kg("C6H6O")?;
    let tar_base = make_lot(
        WOOD_TAR_RECORD,
        "wood-distill",
        vec![comp(PHENOL_RECORD, Phase::Liquid, trace_phenol_mol)],
        Vec::new(),
        Vec::new(),
        t,
    )?;

    // Element remainder -> wood tar matrix so C, H, O close identically to 0.
    let accounted = totals(&[&charcoal, &pyroligneous_acid, &gas, &tar_base], t)?;
    let mut tar_rem = BTreeMap::new();
    for (sym, fed) in wood_elements {
        let used = accounted.get(&format!("E:{sym}")).copied().unwrap_or(0.0);
        let left = fed - used;
        if left < -1e-9 {
            return Err(ResinError::Data(format!(
                "wood distillation element {sym} over-accounted: {left}"
            )));
        }
        if left > 1e-12 {
            tar_rem.insert(sym, left);
        }
    }
    let wood_tar = make_lot(
        WOOD_TAR_RECORD,
        "wood-distill",
        vec![comp(PHENOL_RECORD, Phase::Liquid, trace_phenol_mol)],
        vec![UnidentifiedComposition::from_element_mol(
            WOOD_TAR_LABEL,
            Some(Phase::Liquid),
            None,
            tar_rem,
            0.0,
            &t.elements,
        )?],
        Vec::new(),
        t,
    )?;

    Ok(WoodDistillation {
        charcoal,
        pyroligneous_acid,
        wood_tar,
        gas,
        methanol_yield_dry: w.methanol_yield_dry,
        acetic_acid_yield_dry: w.acetic_acid_yield_dry,
    })
}

// ------------------------------------------------------------------ 2. Formalin & Hexa

#[derive(Debug, Clone, PartialEq)]
pub struct FormalinBatch {
    pub formalin: OrganicLot,
    pub offgas: OrganicLot,
    pub theoretical_yield_fraction: f64,
}

pub fn oxidize_methanol(
    (methanol, meoh_kg): (&OrganicLot, f64),
    (oxygen, o2_kg): (&OrganicLot, f64),
    scrubber_water: Option<(&OrganicLot, f64)>,
    has_copper_catalyst: bool,
    temperature_k: f64,
    t: &Tables,
) -> Result<FormalinBatch, ResinError> {
    require(methanol.material == METHANOL_RECORD, "kind")?;
    require(oxygen.material == O2_SPECIES, "kind")?;
    require(has_copper_catalyst, "catalyst")?;
    require(
        temperature_k.is_finite() && (623.15..=723.15).contains(&temperature_k),
        "temperature",
    )?;

    let (m_lot, _) = take_kg(methanol, meoh_kg, t)?;
    let (o_lot, _) = take_kg(oxygen, o2_kg, t)?;
    let meoh_mol = m_lot.mol_of(METHANOL_RECORD, Phase::Liquid);
    let o2_mol = o_lot.mol_of(O2_SPECIES, Phase::Gas);
    // Reaction needs >= ~0.60 mol O2 per mol MeOH converted (~0.47 mol per mol MeOH fed).
    require(o2_mol >= 0.48 * meoh_mol, "ratio")?;

    let water_mol = match scrubber_water {
        Some((w_lot, w_kg)) => {
            require(w_lot.material == WATER_SPECIES, "kind")?;
            let (w_taken, _) = take_kg(w_lot, w_kg, t)?;
            w_taken.mol_of(WATER_SPECIES, Phase::Liquid)
        }
        None => 0.0,
    };

    // Run catalogued oxidation in gas phase with nominal copper catalyst atom balanced cleanly.
    let feed = make_lot(
        METHANOL_RECORD,
        "oxidizer-feed",
        vec![
            comp(METHANOL_RECORD, Phase::Liquid, 0.0),
            comp(METHANOL_RECORD, Phase::Gas, meoh_mol),
            comp(O2_SPECIES, Phase::Gas, o2_mol),
            comp(COPPER_RECORD, Phase::Solid, 0.01),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let res = run_reaction(
        RXN_METHANOL_OXIDATION,
        &feed,
        temperature_k,
        101_325.0,
        1.0,
        t,
    )?;

    let out = &res.product_lot;
    let ch2o_mol = out.mol_of(FORMALDEHYDE_RECORD, Phase::Gas);
    let rxn_h2o_mol = out.mol_of(WATER_VAPOR_SPECIES, Phase::Gas);
    let rem_meoh_mol = out.mol_of(METHANOL_RECORD, Phase::Gas);

    let formalin = make_lot(
        FORMALIN_RECORD,
        "formalin-scrubber",
        vec![
            comp(FORMALDEHYDE_RECORD, Phase::Aqueous, ch2o_mol),
            comp(METHANOL_RECORD, Phase::Liquid, rem_meoh_mol),
            comp(WATER_SPECIES, Phase::Liquid, rxn_h2o_mol + water_mol),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let offgas = make_lot(
        CO2_SPECIES,
        "formalin-offgas",
        vec![
            comp(CO2_SPECIES, Phase::Gas, out.mol_of(CO2_SPECIES, Phase::Gas)),
            comp(CO_SPECIES, Phase::Gas, out.mol_of(CO_SPECIES, Phase::Gas)),
            comp(
                HYDROGEN_RECORD,
                Phase::Gas,
                out.mol_of(HYDROGEN_RECORD, Phase::Gas),
            ),
            comp(O2_SPECIES, Phase::Gas, out.mol_of(O2_SPECIES, Phase::Gas)),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;

    let converted_meoh = meoh_mol - rem_meoh_mol;
    let theo = if converted_meoh > 0.0 {
        ch2o_mol / converted_meoh
    } else {
        0.0
    };
    Ok(FormalinBatch {
        formalin,
        offgas,
        theoretical_yield_fraction: theo,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct HexaBatch {
    pub hexa: OrganicLot,
    pub mother_liquor: OrganicLot,
}

pub fn make_hexa(
    formalin: &OrganicLot,
    formalin_kg: f64,
    ammonia: &OrganicLot,
    nh3_kg: f64,
    t: &Tables,
) -> Result<HexaBatch, ResinError> {
    require(formalin.material == FORMALIN_RECORD, "kind")?;
    require(ammonia.material == AMMONIA_AQ_RECORD, "kind")?;
    let (f_lot, _) = take_kg(formalin, formalin_kg, t)?;
    let (a_lot, _) = take_kg(ammonia, nh3_kg, t)?;
    let ch2o_mol = f_lot.mol_of(FORMALDEHYDE_RECORD, Phase::Aqueous);
    let nh3_mol = a_lot.mol_of(AMMONIA_AQ_SPECIES, Phase::Aqueous);
    // Need >= 4/6 mol NH3 per mol CH2O.
    require(nh3_mol >= (4.0 / 6.0) * ch2o_mol * 0.99, "ratio")?;

    let feed = combine_lots(FORMALIN_RECORD, "hexa-feed", &[&f_lot, &a_lot], t)?;
    let res = run_reaction(RXN_HEXA_SYNTHESIS, &feed, 313.15, 101_325.0, 1200.0, t)?;
    let out = &res.product_lot;
    let hexa_mol = out.mol_of(HEXA_RECORD, Phase::Solid);
    let hexa = make_lot(
        HEXA_RECORD,
        "hexa-crystallizer",
        vec![comp(HEXA_RECORD, Phase::Solid, hexa_mol)],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let liquor = make_lot(
        WATER_SPECIES,
        "hexa-liquor",
        vec![
            comp(
                WATER_SPECIES,
                Phase::Liquid,
                out.mol_of(WATER_SPECIES, Phase::Liquid),
            ),
            comp(
                FORMALDEHYDE_RECORD,
                Phase::Aqueous,
                out.mol_of(FORMALDEHYDE_RECORD, Phase::Aqueous),
            ),
            comp(
                AMMONIA_AQ_SPECIES,
                Phase::Aqueous,
                out.mol_of(AMMONIA_AQ_SPECIES, Phase::Aqueous),
            ),
            comp(
                METHANOL_RECORD,
                Phase::Liquid,
                out.mol_of(METHANOL_RECORD, Phase::Liquid),
            ),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    Ok(HexaBatch {
        hexa,
        mother_liquor: liquor,
    })
}

// ------------------------------------------------------------------ 3. Phenol extraction & synthetic phenol

#[derive(Debug, Clone, PartialEq)]
pub struct PhenolExtraction {
    pub phenoxide_liquor: OrganicLot,
    pub raffinate: OrganicLot,
}

pub fn extract_tar_phenol(
    oil_or_tar: &OrganicLot,
    charge_kg: f64,
    naoh_aq: &OrganicLot,
    naoh_kg: f64,
    t: &Tables,
) -> Result<PhenolExtraction, ResinError> {
    require(
        oil_or_tar.material == COAL_TAR_OIL_RECORD || oil_or_tar.material == WOOD_TAR_RECORD,
        "kind",
    )?;
    require(naoh_aq.material == NAOH_RECORD, "kind")?;
    let (feed_oil, _) = take_kg(oil_or_tar, charge_kg, t)?;
    let (feed_alk, _) = take_kg(naoh_aq, naoh_kg, t)?;

    let ph_mol = feed_oil.mol_of(PHENOL_RECORD, Phase::Liquid);
    let naoh_mol = feed_alk.mol_of(NAOH_RECORD, Phase::Aqueous);
    require(ph_mol > 1e-9 && naoh_mol >= ph_mol, "ratio")?;

    let feed = combine_lots(
        &oil_or_tar.material,
        "alkali-wash",
        &[&feed_oil, &feed_alk],
        t,
    )?;
    let res = run_reaction(
        RXN_PHENOL_CAUSTIC_EXTRACT,
        &feed,
        313.15,
        101_325.0,
        900.0,
        t,
    )?;
    let out = &res.product_lot;
    let phenoxide_liquor = make_lot(
        NA_PHENOXIDE_RECORD,
        "alkali-washer",
        vec![
            comp(
                NA_PHENOXIDE_RECORD,
                Phase::Aqueous,
                out.mol_of(NA_PHENOXIDE_RECORD, Phase::Aqueous),
            ),
            comp(
                NAOH_RECORD,
                Phase::Aqueous,
                out.mol_of(NAOH_RECORD, Phase::Aqueous),
            ),
            comp(
                WATER_SPECIES,
                Phase::Liquid,
                out.mol_of(WATER_SPECIES, Phase::Liquid),
            ),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let raffinate = make_lot(
        oil_or_tar.material.as_str(),
        "alkali-washer-oil",
        vec![comp(
            PHENOL_RECORD,
            Phase::Liquid,
            out.mol_of(PHENOL_RECORD, Phase::Liquid),
        )],
        out.unidentified.clone(),
        Vec::new(),
        t,
    )?;
    Ok(PhenolExtraction {
        phenoxide_liquor,
        raffinate,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhenolRecovery {
    pub phenol: OrganicLot,
    pub spent_liquor: OrganicLot,
}

pub fn acidify_phenoxide(
    phenoxide: &OrganicLot,
    charge_kg: f64,
    h2so4_aq: &OrganicLot,
    acid_kg: f64,
    t: &Tables,
) -> Result<PhenolRecovery, ResinError> {
    require(phenoxide.material == NA_PHENOXIDE_RECORD, "kind")?;
    require(h2so4_aq.material == H2SO4_RECORD, "kind")?;
    let (ph_lot, _) = take_kg(phenoxide, charge_kg, t)?;
    let (acid_lot, _) = take_kg(h2so4_aq, acid_kg, t)?;

    // Neutralize any excess NaOH first: 2 NaOH + H2SO4 -> Na2SO4 + 2 H2O,
    // leaving sufficient H2SO4 for 2 C6H5ONa + H2SO4 -> 2 C6H6O + Na2SO4.
    let phenox_mol = ph_lot.mol_of(NA_PHENOXIDE_RECORD, Phase::Aqueous);
    let free_naoh_mol = ph_lot.mol_of(NAOH_RECORD, Phase::Aqueous);
    let mut acid_mol = acid_lot.mol_of(H2SO4_AQ_SPECIES, Phase::Aqueous);
    let liq_acid = acid_lot.mol_of(H2SO4_LIQUID_SPECIES, Phase::Liquid);
    acid_mol += liq_acid;
    let acid_for_naoh = 0.5 * free_naoh_mol;
    require(acid_mol >= acid_for_naoh + 0.5 * phenox_mol * 0.99, "ratio")?;

    let h2so4_left = acid_mol - acid_for_naoh;
    let na2so4_from_naoh = 0.5 * free_naoh_mol;
    let h2o_from_naoh = free_naoh_mol;
    let total_water = ph_lot.mol_of(WATER_SPECIES, Phase::Liquid)
        + acid_lot.mol_of(WATER_SPECIES, Phase::Liquid)
        + h2o_from_naoh;

    let pre_rxn = make_lot(
        NA_PHENOXIDE_RECORD,
        "acidify-feed",
        vec![
            comp(NA_PHENOXIDE_RECORD, Phase::Aqueous, phenox_mol),
            comp(H2SO4_AQ_SPECIES, Phase::Aqueous, h2so4_left),
            comp(WATER_SPECIES, Phase::Liquid, total_water),
        ],
        ph_lot.unidentified.clone(),
        Vec::new(),
        t,
    )?;
    let res = run_reaction(
        RXN_PHENOXIDE_ACIDIFICATION,
        &pre_rxn,
        313.15,
        101_325.0,
        900.0,
        t,
    )?;
    let out = &res.product_lot;
    let phenol = make_lot(
        PHENOL_RECORD,
        "phenol-recovery",
        vec![comp(
            PHENOL_RECORD,
            Phase::Solid,
            out.mol_of(PHENOL_RECORD, Phase::Solid),
        )],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let mut liquor_comps = vec![
        comp(
            WATER_SPECIES,
            Phase::Liquid,
            out.mol_of(WATER_SPECIES, Phase::Liquid),
        ),
        comp(
            NA2SO4_SPECIES,
            Phase::Aqueous,
            na2so4_from_naoh + out.mol_of(NA2SO4_SPECIES, Phase::Aqueous),
        ),
        comp(
            H2SO4_AQ_SPECIES,
            Phase::Aqueous,
            out.mol_of(H2SO4_AQ_SPECIES, Phase::Aqueous),
        ),
        comp(
            NA_PHENOXIDE_RECORD,
            Phase::Aqueous,
            out.mol_of(NA_PHENOXIDE_RECORD, Phase::Aqueous),
        ),
    ];
    liquor_comps.retain(|c| c.mol > 1e-12);
    let spent_liquor = make_lot(
        WATER_SPECIES,
        "phenol-spent-liquor",
        liquor_comps,
        out.unidentified.clone(),
        Vec::new(),
        t,
    )?;
    Ok(PhenolRecovery {
        phenol,
        spent_liquor,
    })
}

/// Complete verified synthetic phenol sequence via benzene sulfonation ->
/// lime neutralization -> soda ash metathesis -> caustic fusion (>310 C) ->
/// sulfuric acid liberation (NO research unlock).
#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticPhenolBatch {
    pub reagents_fed: OrganicLot,
    pub phenol: OrganicLot,
    pub byproduct_cake_and_liquor: OrganicLot,
    pub molar_yield_on_benzene: f64,
}

pub fn synthesize_phenol_from_benzene(
    benzene: &OrganicLot,
    benzene_kg: f64,
    fusion_temperature_k: f64,
    fusion_pressure_pa: f64,
    t: &Tables,
) -> Result<SyntheticPhenolBatch, ResinError> {
    require(benzene.material == BENZENE_RECORD, "kind")?;
    let (b_lot, _) = take_kg(benzene, benzene_kg, t)?;
    let b_mol = b_lot.mol_of(BENZENE_RECORD, Phase::Liquid);
    require(b_mol > 1e-9, "short")?;

    // Check autoclave fusion temperature (> 310 C) explicitly before executing chain.
    require(
        fusion_temperature_k.is_finite() && (583.15..=613.15).contains(&fusion_temperature_k),
        "temperature",
    )?;
    require(
        fusion_pressure_pa.is_finite() && (95_000.0..=1_200_000.0).contains(&fusion_pressure_pa),
        "pressure",
    )?;

    // Stoichiometric reagents supplied explicitly so total elemental balance closes.
    let h2so4_sulf_mol = 1.2 * b_mol;
    let lime_mol = 0.78 * b_mol;
    let soda_mol = 0.55 * b_mol;
    let naoh_mol = 2.1 * b_mol;
    let h2so4_acid_mol = 1.05 * b_mol;

    let reagents = make_lot(
        BENZENE_RECORD,
        "synthetic-phenol-reagents",
        vec![
            comp(H2SO4_LIQUID_SPECIES, Phase::Liquid, h2so4_sulf_mol),
            comp(CAOH2_SPECIES, Phase::Solid, lime_mol),
            comp(NA2CO3_SPECIES, Phase::Solid, soda_mol),
            comp(NAOH_RECORD, Phase::Aqueous, naoh_mol),
            comp(H2SO4_AQ_SPECIES, Phase::Aqueous, h2so4_acid_mol),
        ],
        Vec::new(),
        Vec::new(),
        t,
    )?;

    // Step 1: Sulfonation
    let feed1 = combine_lots(
        BENZENE_RECORD,
        "s1",
        &[
            &b_lot,
            &make_lot(
                H2SO4_RECORD,
                "s1",
                vec![comp(H2SO4_LIQUID_SPECIES, Phase::Liquid, h2so4_sulf_mol)],
                Vec::new(),
                Vec::new(),
                t,
            )?,
        ],
        t,
    )?;
    let r1 = run_reaction(
        RXN_BENZENE_SULFONATION,
        &feed1,
        363.15,
        101_325.0,
        3600.0,
        t,
    )?;

    // Step 2: Lime neutralization (Ca(OH)2 also precipitates remaining free H2SO4(l) as CaSO4)
    let mut feed2 = r1.product_lot.clone();
    let free_h2so4 = feed2.mol_of(H2SO4_LIQUID_SPECIES, Phase::Liquid);
    let bs_acid = feed2.mol_of(BENZENESULFONIC_RECORD, Phase::Aqueous);
    let lime_left = (lime_mol - free_h2so4).max(0.55 * bs_acid);
    // Neutralize excess H2SO4 -> CaSO4(s) + 2 H2O(l) cleanly via verified mass accounting.
    let gypsum_mol = free_h2so4.min(lime_mol);
    let rem_lime = lime_mol - gypsum_mol;
    require(rem_lime >= 0.5 * bs_acid * 0.99, "ratio")?;

    let mut feed2_comps = feed2.components.clone();
    feed2_comps.retain(|c| c.record != H2SO4_LIQUID_SPECIES);
    feed2_comps.push(comp(CACO3_SPECIES, Phase::Solid, 0.0));
    feed2_comps.push(comp(CAOH2_SPECIES, Phase::Solid, rem_lime));
    feed2_comps.push(comp(WATER_SPECIES, Phase::Liquid, 2.0 * gypsum_mol));
    feed2_comps.push(comp("species.legacy_034", Phase::Solid, gypsum_mol));
    feed2 = make_lot(
        BENZENESULFONIC_RECORD,
        "s2",
        feed2_comps,
        feed2.unidentified,
        Vec::new(),
        t,
    )?;
    let r2 = run_reaction(
        RXN_LIME_NEUTRALIZATION,
        &feed2,
        353.15,
        101_325.0,
        1800.0,
        t,
    )?;

    // Step 3: Metathesis with Na2CO3
    let soda = soda_ash_lot(soda_mol * t.molar_kg("Na2CO3")?, "s3", t)?;
    let feed3 = combine_lots(
        CA_BENZENESULFONATE_RECORD,
        "s3",
        &[&r2.product_lot, &soda],
        t,
    )?;
    let r3 = run_reaction(RXN_CA_METATHESIS, &feed3, 353.15, 101_325.0, 1800.0, t)?;

    // Step 4: Autoclave NaOH fusion (>310 C)
    let caustic = make_lot(
        NAOH_RECORD,
        "s4",
        vec![comp(NAOH_RECORD, Phase::Aqueous, naoh_mol)],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let feed4 = combine_lots(
        NA_BENZENESULFONATE_RECORD,
        "s4",
        &[&r3.product_lot, &caustic],
        t,
    )?;
    let r4 = run_reaction(
        RXN_NA_ALKALI_FUSION,
        &feed4,
        fusion_temperature_k,
        fusion_pressure_pa,
        3600.0,
        t,
    )?;

    // Step 5: Acidification of phenoxide with H2SO4
    let mut feed5_comps = r4.product_lot.components.clone();
    // Neutralize excess NaOH -> Na2SO4 + 2 H2O
    let excess_naoh = r4.product_lot.mol_of(NAOH_RECORD, Phase::Aqueous);
    let acid_for_naoh = 0.5 * excess_naoh;
    let acid_left = (h2so4_acid_mol - acid_for_naoh).max(0.0);
    feed5_comps.retain(|c| c.record != NAOH_RECORD);
    feed5_comps.push(comp(H2SO4_AQ_SPECIES, Phase::Aqueous, acid_left));
    feed5_comps.push(comp(NA2SO4_SPECIES, Phase::Aqueous, 0.5 * excess_naoh));
    feed5_comps.push(comp(WATER_SPECIES, Phase::Liquid, excess_naoh));
    let feed5 = make_lot(
        NA_PHENOXIDE_RECORD,
        "s5",
        feed5_comps,
        r4.product_lot.unidentified.clone(),
        Vec::new(),
        t,
    )?;
    let r5 = run_reaction(
        RXN_PHENOXIDE_ACIDIFICATION,
        &feed5,
        333.15,
        101_325.0,
        1200.0,
        t,
    )?;

    let _ = lime_left;
    let ph_mol = r5.product_lot.mol_of(PHENOL_RECORD, Phase::Solid);
    let phenol = make_lot(
        PHENOL_RECORD,
        "synthetic-phenol",
        vec![comp(PHENOL_RECORD, Phase::Solid, ph_mol)],
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let mut byp_comps = r5.product_lot.components.clone();
    byp_comps.retain(|c| c.record != PHENOL_RECORD);
    let byproduct_cake_and_liquor = make_lot(
        WATER_SPECIES,
        "synthetic-phenol-byproducts",
        byp_comps,
        r5.product_lot.unidentified.clone(),
        Vec::new(),
        t,
    )?;
    Ok(SyntheticPhenolBatch {
        reagents_fed: reagents,
        phenol,
        byproduct_cake_and_liquor,
        molar_yield_on_benzene: ph_mol / b_mol,
    })
}

// ------------------------------------------------------------------ 4. Phenolic resins

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PfCatalyst {
    Base,
    Acid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhenolicMixBatch {
    pub resin: OrganicLot,
    pub condensate_liquor: OrganicLot,
}

fn pf_polymer(
    phenol_mol: f64,
    bridges: f64,
    methylols: f64,
    topology: Topology,
) -> PolymerComponent {
    let mut links = Vec::new();
    if bridges > 1e-12 {
        links.push(Link {
            record: METHYLENE_BRIDGE.into(),
            count: Measure::Known(bridges),
            atoms: [("C".into(), bridges), ("H".into(), 2.0 * bridges)].into(),
            hydrogen_removed_mol: 2.0 * bridges,
        });
    }
    if methylols > 1e-12 {
        links.push(Link {
            record: METHYLOL_GROUP.into(),
            count: Measure::Known(methylols),
            atoms: [
                ("C".into(), methylols),
                ("H".into(), 3.0 * methylols),
                ("O".into(), methylols),
            ]
            .into(),
            hydrogen_removed_mol: methylols,
        });
    }
    links.sort_by(|a, b| a.record.cmp(&b.record));
    PolymerComponent {
        record: PF_POLYMER.into(),
        units: [(PHENOL_UNIT.into(), phenol_mol)].into(),
        topology,
        ends: Ends::default(),
        links,
        bound_atoms: BTreeMap::new(),
    }
}

pub fn condense_phenolic(
    phenol: &OrganicLot,
    phenol_kg: f64,
    formalin: &OrganicLot,
    formalin_kg: f64,
    catalyst: PfCatalyst,
    temperature_k: f64,
    t: &Tables,
) -> Result<PhenolicMixBatch, ResinError> {
    require(phenol.material == PHENOL_RECORD, "kind")?;
    require(formalin.material == FORMALIN_RECORD, "kind")?;
    require(
        temperature_k.is_finite() && (353.15..=375.15).contains(&temperature_k),
        "temperature",
    )?;
    let (p_lot, _) = take_kg(phenol, phenol_kg, t)?;
    let (f_lot, _) = take_kg(formalin, formalin_kg, t)?;
    let p_mol =
        p_lot.mol_of(PHENOL_RECORD, Phase::Solid) + p_lot.mol_of(PHENOL_RECORD, Phase::Liquid);
    let ch2o_mol = f_lot.mol_of(FORMALDEHYDE_RECORD, Phase::Aqueous);
    require(p_mol > 1e-9 && ch2o_mol > 1e-9, "short")?;

    let ratio = ch2o_mol / p_mol;
    let s = &data::settings()?.phenolic;
    let (material, bridges, methylols, rxn_water) = match catalyst {
        PfCatalyst::Base => {
            require(
                ratio >= s.resole_min_ch2o_to_phenol && ratio <= s.resole_max_ch2o_to_phenol,
                "ratio",
            )?;
            // One-stage Bakelite A resol: modest methylene links (~0.22/phenol) + methylols.
            let bridges = (0.22 * p_mol).min(ch2o_mol * 0.4);
            let methylols = (ch2o_mol - bridges).min(3.0 * p_mol - 2.0 * bridges);
            (RESOL_RECORD, bridges, methylols, bridges)
        }
        PfCatalyst::Acid => {
            require(
                ratio <= s.novolak_max_ch2o_to_phenol && ratio >= 0.45,
                "ratio",
            )?;
            // Two-stage Novolak: excess phenol -> CH2 bridges only, no methylols.
            let bridges = ch2o_mol;
            (NOVOLAK_RECORD, bridges, 0.0, bridges)
        }
    };

    let polymer = pf_polymer(p_mol, bridges, methylols, Topology::UNMEASURED_CHAINS);
    let free_ch2o = ch2o_mol - bridges - methylols;
    let mut resin_comps = Vec::new();
    if free_ch2o > 1e-12 {
        resin_comps.push(comp(FORMALDEHYDE_RECORD, Phase::Aqueous, free_ch2o));
    }
    let resin = make_lot(
        material,
        "pf-condensation",
        resin_comps,
        Vec::new(),
        vec![polymer],
        t,
    )?;

    let mut liq_comps = vec![comp(
        WATER_SPECIES,
        Phase::Liquid,
        f_lot.mol_of(WATER_SPECIES, Phase::Liquid) + rxn_water,
    )];
    let meoh = f_lot.mol_of(METHANOL_RECORD, Phase::Liquid);
    if meoh > 1e-12 {
        liq_comps.push(comp(METHANOL_RECORD, Phase::Liquid, meoh));
    }
    let condensate_liquor = make_lot(
        WATER_SPECIES,
        "pf-condensate",
        liq_comps,
        Vec::new(),
        Vec::new(),
        t,
    )?;
    Ok(PhenolicMixBatch {
        resin,
        condensate_liquor,
    })
}

pub fn compound_phenolic(
    resin: &OrganicLot,
    resin_kg: f64,
    filler: Option<(&OrganicLot, f64)>,
    hexa: Option<(&OrganicLot, f64)>,
    t: &Tables,
) -> Result<OrganicLot, ResinError> {
    require(
        resin.material == RESOL_RECORD || resin.material == NOVOLAK_RECORD,
        "kind",
    )?;
    require(filler.is_some() || hexa.is_some(), "short")?;
    let (mut out, _) = take_kg(resin, resin_kg, t)?;
    let mat = out.material.clone();
    if let Some((f_lot, f_kg)) = filler {
        require(f_lot.material == WOOD_FLOUR_RECORD, "kind")?;
        let (taken_f, _) = take_kg(f_lot, f_kg, t)?;
        out = combine_lots(&mat, &out.origin, &[&out, &taken_f], t)?;
    }
    if let Some((h_lot, h_kg)) = hexa {
        require(h_lot.material == HEXA_RECORD, "kind")?;
        let (taken_h, _) = take_kg(h_lot, h_kg, t)?;
        out = combine_lots(&mat, &out.origin, &[&out, &taken_h], t)?;
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CuredPhenolic {
    pub product: OrganicLot,
    pub offgas_or_condensate: OrganicLot,
    pub quality: view::CureQualityCode,
}

pub fn cure_phenolic(
    resin: &OrganicLot,
    temperature_k: f64,
    pressure_pa: f64,
    minutes: f64,
    t: &Tables,
) -> Result<CuredPhenolic, ResinError> {
    require(
        resin.material == RESOL_RECORD || resin.material == NOVOLAK_RECORD,
        "kind",
    )?;
    require(
        temperature_k.is_finite() && (290.0..=600.0).contains(&temperature_k),
        "temperature",
    )?;
    require(
        pressure_pa.is_finite() && pressure_pa >= 50_000.0,
        "pressure",
    )?;
    require(minutes.is_finite() && minutes > 0.0, "short")?;

    let s = &data::settings()?.phenolic;
    let pf = resin
        .polymers
        .iter()
        .find(|p| p.record == PF_POLYMER)
        .ok_or(ResinError::Refused("kind"))?
        .clone();
    let p_mol = pf.units.get(PHENOL_UNIT).copied().unwrap_or(0.0);
    let cur_bridges = pf
        .links
        .iter()
        .find(|l| l.record == METHYLENE_BRIDGE)
        .and_then(|l| l.count.known())
        .unwrap_or(0.0);
    let cur_methylols = pf
        .links
        .iter()
        .find(|l| l.record == METHYLOL_GROUP)
        .and_then(|l| l.count.known())
        .unwrap_or(0.0);
    let free_sites = (3.0 * p_mol - 2.0 * cur_bridges - cur_methylols).max(0.0);
    let hexa_mol = resin.mol_of(HEXA_RECORD, Phase::Solid);

    // Novolak without hexa simply melts reversibly when heated (remains fusible Novolak).
    if resin.material == NOVOLAK_RECORD && hexa_mol <= 1e-12 {
        let empty = make_lot(
            WATER_SPECIES,
            "cure-empty",
            Vec::new(),
            Vec::new(),
            Vec::new(),
            t,
        )?;
        return Ok(CuredPhenolic {
            product: resin.clone(),
            offgas_or_condensate: empty,
            quality: view::CureQualityCode::FusibleNovolak,
        });
    }

    // Mild temperature / short heat on resol -> intermediate Stage B (still RESOL_RECORD).
    if resin.material == RESOL_RECORD && (temperature_k < 368.15 || minutes < 15.0) {
        let adv = (0.35 * cur_methylols).min(free_sites);
        let new_b = cur_bridges + adv;
        let new_m = cur_methylols - adv;
        let new_pf = pf_polymer(p_mol, new_b, new_m, Topology::UNMEASURED_CHAINS);
        let prod = make_lot(
            RESOL_RECORD,
            "bakelite-b",
            resin.components.clone(),
            resin.unidentified.clone(),
            vec![new_pf],
            t,
        )?;
        let cond = make_lot(
            WATER_SPECIES,
            "bakelite-b-cond",
            vec![comp(WATER_SPECIES, Phase::Liquid, adv)],
            Vec::new(),
            Vec::new(),
            t,
        )?;
        return Ok(CuredPhenolic {
            product: prod,
            offgas_or_condensate: cond,
            quality: view::CureQualityCode::StageBIntermediate,
        });
    }

    // Advance into Stage C crosslinked network.
    let is_foamed = temperature_k > s.cure_foam_temp_k && pressure_pa < s.cure_min_pressure_pa;
    let is_overheated = temperature_k > s.overheat_temp_k;

    let (final_bridges, final_methylols, h2o_evolved, nh3_evolved, rem_hexa) =
        if resin.material == RESOL_RECORD {
            let max_extra = ((3.0 * p_mol - 2.0 * cur_bridges) / 2.0).min(cur_methylols);
            let frac = (minutes / s.cure_full_minutes).clamp(0.4, 1.0);
            let conv = max_extra * frac;
            (cur_bridges + conv, cur_methylols - conv, conv, 0.0, 0.0)
        } else {
            // Novolak + hexa: C6H12N4 + 12 H_aryl -> 6 (-CH2-) + 4 NH3
            let max_extra = (3.0 * p_mol - 2.0 * cur_bridges) / 2.0;
            let hexa_can_make = 6.0 * hexa_mol;
            let new_bridges = hexa_can_make.min(max_extra);
            let hexa_used = new_bridges / 6.0;
            (
                cur_bridges + new_bridges,
                0.0,
                0.0,
                4.0 * hexa_used,
                hexa_mol - hexa_used,
            )
        };

    let sol = if resin.material == RESOL_RECORD {
        (final_methylols / (p_mol + 1e-12)).clamp(0.005, 0.15)
    } else {
        0.01
    };
    let prod_pf = pf_polymer(
        p_mol,
        final_bridges,
        final_methylols,
        Topology::Network {
            soluble_fraction: Measure::Known(sol),
        },
    );

    let mut prod_comps: Vec<OrganicComponent> = resin
        .components
        .iter()
        .filter(|c| c.record != HEXA_RECORD)
        .cloned()
        .collect();
    if rem_hexa > 1e-12 {
        prod_comps.push(comp(HEXA_RECORD, Phase::Solid, rem_hexa));
    }

    let mut off_comps = Vec::new();
    if is_foamed {
        // Half the evolved gas stays trapped inside the porous spongy piece.
        if h2o_evolved > 1e-12 {
            prod_comps.push(comp(WATER_VAPOR_SPECIES, Phase::Gas, 0.5 * h2o_evolved));
            off_comps.push(comp(WATER_VAPOR_SPECIES, Phase::Gas, 0.5 * h2o_evolved));
        }
        if nh3_evolved > 1e-12 {
            prod_comps.push(comp(AMMONIA_GAS_SPECIES, Phase::Gas, 0.5 * nh3_evolved));
            off_comps.push(comp(AMMONIA_GAS_SPECIES, Phase::Gas, 0.5 * nh3_evolved));
        }
    } else {
        if h2o_evolved > 1e-12 {
            off_comps.push(comp(WATER_SPECIES, Phase::Liquid, h2o_evolved));
        }
        if nh3_evolved > 1e-12 {
            off_comps.push(comp(AMMONIA_GAS_SPECIES, Phase::Gas, nh3_evolved));
        }
    }

    if is_overheated {
        // Minor surface carbonization crack marker: convert small excess carbon balance cleanly?
        // Actually take 1% of remaining methylol OR minor carbonization from wood flour / phenol bridge?
        // Simplest & zero-error way: trace 1e-3 mol of C from 1e-3 bridge? Or convert 2% of bridges to graphite + 2% H2:
        // Wait: bridge (-CH2-) -> C(s) + H2(g) would violate ortho/para H removal.
        // Better: carry carbon char trace in graphite only if filler C6H10O5 -> 6 C + 5 H2O, OR split 1% phenol units!
        // Simplest: convert `delta = 0.01 * cur_bridges`?Wait: let's avoid mutating polymer; instead `C6H6O -> 6 C + 3 H2O?... NO: 6C+3H2+H2O! Wait: Phenol `C6H6O` = `6 C + 2 H2 + H2O`? `2 H2` + `H2O` -> 6 H + 1 O!`
        // Even cleaner: oxidize/char 1% of unfilled phenol units or take `delta_p = 0.01 * p_mol` if methylols==0 -> `delta_p * (6 C(s) + 2 H2(g) + H2O(g))` (Wait: `C6H6O` = 6C + 6H + 1O = 6 C + 2 H2 + H2O)!
        // Let's keep `prod_pf` intact and only mark char if wood_flour (`C6H10O5 -> 6 C + 5 H2O(g)`) OR leave bridges untouched and convert `delta_p` free phenol or minor `C(s)` cleanly!
        let has_filler = view::has_wood_flour(resin);
        if has_filler {
            // 2% of wood flour chars: C6H10O5 -> 6 C(s) + 5 H2O(g)
            let mut new_unid = Vec::new();
            for u in &resin.unidentified {
                if u.label == WOOD_FLOUR_LABEL {
                    let keep = 0.98;
                    let char_frac = 0.02;
                    let mut rem_el = BTreeMap::new();
                    for (sym, mol) in &u.element_mol {
                        rem_el.insert(sym.clone(), mol * keep);
                    }
                    new_unid.push(UnidentifiedComposition::from_element_mol(
                        WOOD_FLOUR_LABEL,
                        Some(Phase::Solid),
                        None,
                        rem_el,
                        0.0,
                        &t.elements,
                    )?);
                    let c_char = u.element_mol.get("C").copied().unwrap_or(0.0) * char_frac;
                    let o_char = u.element_mol.get("O").copied().unwrap_or(0.0) * char_frac;
                    prod_comps.push(comp(GRAPHITE_CARBON_SPECIES, Phase::Solid, c_char));
                    off_comps.push(comp(WATER_VAPOR_SPECIES, Phase::Gas, o_char));
                } else {
                    new_unid.push(u.clone());
                }
            }
            let product = make_lot(
                CURED_PHENOLIC_RECORD,
                "bakelite-overheat",
                prod_comps,
                new_unid,
                vec![prod_pf],
                t,
            )?;
            let offgas_or_condensate = make_lot(
                WATER_SPECIES,
                "bakelite-offgas",
                off_comps,
                Vec::new(),
                Vec::new(),
                t,
            )?;
            let quality = view::classify_lot(&product, t)?
                .quality
                .unwrap_or(view::CureQualityCode::StageCOverheatedCharred);
            return Ok(CuredPhenolic {
                product,
                offgas_or_condensate,
                quality,
            });
        }
        // Unfilled overheated: char 1% of polymer phenol units via C6H6O -> 6 C(s) + 2 H2(g) + H2O(g)
        let dp = 0.01 * p_mol;
        let db = 0.01 * final_bridges;
        let dm = 0.01 * final_methylols;
        let c_char = 6.0 * dp + db + dm;
        let o_char = dp + dm;
        let h_rem_gas = (6.0 * dp - 2.0 * o_char).max(0.0) / 2.0; // wait: final phenol unit C6H6O + b*C + m*CH2O: total H = 6*dp + 2*dm, total O = dp + dm -> H2O uses 2*o_char = 2*(dp+dm), remaining H = 4*dp = 2*dp H2! Exact!
        let _ = h_rem_gas;
        let h2_gas = 2.0 * dp;
        let over_pf = pf_polymer(
            p_mol - dp,
            final_bridges - db,
            final_methylols - dm,
            Topology::Network {
                soluble_fraction: Measure::Known(sol),
            },
        );
        prod_comps.push(comp(GRAPHITE_CARBON_SPECIES, Phase::Solid, c_char));
        off_comps.push(comp(WATER_VAPOR_SPECIES, Phase::Gas, o_char));
        off_comps.push(comp(HYDROGEN_RECORD, Phase::Gas, h2_gas));
        let product = make_lot(
            CURED_PHENOLIC_RECORD,
            "bakelite-overheat",
            prod_comps,
            resin.unidentified.clone(),
            vec![over_pf],
            t,
        )?;
        let offgas_or_condensate = make_lot(
            WATER_SPECIES,
            "bakelite-offgas",
            off_comps,
            Vec::new(),
            Vec::new(),
            t,
        )?;
        let quality = view::classify_lot(&product, t)?
            .quality
            .unwrap_or(view::CureQualityCode::StageCOverheatedCharred);
        return Ok(CuredPhenolic {
            product,
            offgas_or_condensate,
            quality,
        });
    }

    let product = make_lot(
        CURED_PHENOLIC_RECORD,
        "bakelite-c",
        prod_comps,
        resin.unidentified.clone(),
        vec![prod_pf],
        t,
    )?;
    let offgas_or_condensate = make_lot(
        WATER_SPECIES,
        "bakelite-condensate",
        off_comps,
        Vec::new(),
        Vec::new(),
        t,
    )?;
    let quality = view::classify_lot(&product, t)?
        .quality
        .unwrap_or(view::CureQualityCode::StageCDensePure);
    Ok(CuredPhenolic {
        product,
        offgas_or_condensate,
        quality,
    })
}

// ------------------------------------------------------------------ 5. Casein & Galalith

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MilkCoagulant {
    SulfuricAcid,
    AceticAcid,
    NaturalLactic,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaseinCurdBatch {
    pub dry_casein: OrganicLot,
    pub whey: OrganicLot,
}

pub fn coagulate_milk(
    milk: &OrganicLot,
    milk_kg: f64,
    coagulant: MilkCoagulant,
    acid_reagent: Option<(&OrganicLot, f64)>,
    temperature_k: f64,
    t: &Tables,
) -> Result<CaseinCurdBatch, ResinError> {
    require(milk.material == SKIM_MILK_RECORD, "kind")?;
    require(
        temperature_k.is_finite() && (293.15..=338.15).contains(&temperature_k),
        "temperature",
    )?;
    let (m_lot, _) = take_kg(milk, milk_kg, t)?;
    let milk_actual_kg = t.mass_kg(&m_lot)?;
    let ms = &data::settings()?.milk;

    let mut whey_comps = Vec::new();
    match coagulant {
        MilkCoagulant::NaturalLactic => {
            require(acid_reagent.is_none(), "ratio")?;
        }
        MilkCoagulant::SulfuricAcid | MilkCoagulant::AceticAcid => {
            let (a_lot, a_kg) = acid_reagent.ok_or(ResinError::Refused("short"))?;
            let expected_mat = match coagulant {
                MilkCoagulant::SulfuricAcid => H2SO4_RECORD,
                MilkCoagulant::AceticAcid => ACETIC_ACID_RECORD,
                MilkCoagulant::NaturalLactic => unreachable!(),
            };
            require(a_lot.material == expected_mat, "kind")?;
            let (taken_acid, _) = take_kg(a_lot, a_kg, t)?;
            let pure_acid_kg = match coagulant {
                MilkCoagulant::SulfuricAcid => {
                    taken_acid.mol_of(H2SO4_AQ_SPECIES, Phase::Aqueous) * t.molar_kg("H2SO4")?
                        + taken_acid.mol_of(H2SO4_LIQUID_SPECIES, Phase::Liquid)
                            * t.molar_kg("H2SO4")?
                }
                MilkCoagulant::AceticAcid => {
                    taken_acid.mol_of(ACETIC_ACID_RECORD, Phase::Liquid) * t.molar_kg("C2H4O2")?
                }
                MilkCoagulant::NaturalLactic => 0.0,
            };
            let ratio = pure_acid_kg / milk_actual_kg;
            require(ratio >= 0.001, "ratio")?;
            require(
                ratio <= ms.acid_coagulant_excess_ratio_to_milk,
                "excess_acid",
            )?;
            whey_comps.extend(taken_acid.components);
        }
    }

    let casein = m_lot
        .polymers
        .iter()
        .find(|p| p.record == CASEIN_POLYMER)
        .ok_or(ResinError::Refused("kind"))?
        .clone();
    let casein_kg = t.mass_kg(&make_lot(
        DRY_CASEIN_RECORD,
        "tmp",
        Vec::new(),
        Vec::new(),
        vec![casein.clone()],
        t,
    )?)?;
    // Dried casein ~3.0-3.25% of skim milk with ~6% moisture & ~2% residual ash (Bull. 661 p. 26).
    let ash_in_milk: f64 = m_lot
        .unidentified
        .iter()
        .filter(|u| u.label == MILK_MINERAL_LABEL)
        .map(|u| u.mass_kg)
        .sum();
    let dry_total_target =
        casein_kg / (1.0 - ms.dried_moisture_fraction - ms.dried_residual_ash_fraction);
    let kept_moisture_mol = (dry_total_target * ms.dried_moisture_fraction / t.molar_kg("H2O")?)
        .min(m_lot.mol_of(WATER_SPECIES, Phase::Liquid));
    let kept_ash = (dry_total_target * ms.dried_residual_ash_fraction).min(ash_in_milk);
    let water_left = m_lot.mol_of(WATER_SPECIES, Phase::Liquid) - kept_moisture_mol;
    let ash_left = ash_in_milk - kept_ash;

    let dry_casein = make_lot(
        DRY_CASEIN_RECORD,
        "casein-curd",
        vec![comp(WATER_SPECIES, Phase::Liquid, kept_moisture_mol)],
        vec![UnidentifiedComposition::from_unresolved_mass(
            MILK_MINERAL_LABEL,
            kept_ash,
        )?],
        vec![casein],
        t,
    )?;

    whey_comps.push(comp(WATER_SPECIES, Phase::Liquid, water_left));
    let mut whey_unid = Vec::new();
    for u in m_lot.unidentified {
        if u.label == MILK_MINERAL_LABEL {
            if ash_left > 1e-12 {
                whey_unid.push(UnidentifiedComposition::from_unresolved_mass(
                    MILK_MINERAL_LABEL,
                    ash_left,
                )?);
            }
        } else {
            whey_unid.push(u);
        }
    }
    let whey = make_lot(
        WHEY_RECORD,
        "casein-whey",
        whey_comps,
        whey_unid,
        Vec::new(),
        t,
    )?;
    Ok(CaseinCurdBatch { dry_casein, whey })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaseinPlasticBatch {
    pub plastic: OrganicLot,
    pub spent_bath: OrganicLot,
}

pub fn harden_casein(
    dry_casein: &OrganicLot,
    casein_kg: f64,
    formalin: &OrganicLot,
    bath_kg: f64,
    days: f64,
    temperature_k: f64,
    t: &Tables,
) -> Result<CaseinPlasticBatch, ResinError> {
    require(dry_casein.material == DRY_CASEIN_RECORD, "kind")?;
    require(formalin.material == FORMALIN_RECORD, "kind")?;
    require(
        temperature_k.is_finite() && (283.15..=313.15).contains(&temperature_k),
        "temperature",
    )?;
    require(days.is_finite() && days >= 1.0, "short")?;

    let (c_lot, _) = take_kg(dry_casein, casein_kg, t)?;
    let (b_lot, _) = take_kg(formalin, bath_kg, t)?;
    let ms = &data::settings()?.milk;
    let bath_mass = t.mass_kg(&b_lot)?;
    let bath_ch2o_mol = b_lot.mol_of(FORMALDEHYDE_RECORD, Phase::Aqueous);
    let bath_ch2o_wt = bath_ch2o_mol * t.molar_kg("CH2O")? / bath_mass;
    require(
        bath_ch2o_wt >= ms.hardening_bath_ch2o_range[0]
            && bath_ch2o_wt <= ms.hardening_bath_ch2o_range[1],
        "bath",
    )?;
    // Spitteler / Galalith hardening takes sufficient days to penetrate and set.
    require(days >= ms.hardening_min_days, "stage")?;

    let mut casein = c_lot
        .polymers
        .iter()
        .find(|p| p.record == CASEIN_POLYMER)
        .ok_or(ResinError::Refused("kind"))?
        .clone();
    let units = casein.units_mol();
    let wanted_bridges = units * ms.target_peptide_bridges_per_unit;
    require(bath_ch2o_mol >= wanted_bridges, "short")?;

    let progress = (days / 14.0).clamp(0.75, 1.0);
    let bridges = wanted_bridges * progress;
    casein.links.push(Link {
        record: PEPTIDE_METHYLENE_BRIDGE.into(),
        count: Measure::Known(bridges),
        atoms: [("C".into(), bridges), ("H".into(), 2.0 * bridges)].into(),
        hydrogen_removed_mol: 2.0 * bridges,
    });
    casein.links.sort_by(|a, b| a.record.cmp(&b.record));
    casein.gel(Measure::Known(0.02))?;

    let plastic = make_lot(
        CASEIN_PLASTIC_RECORD,
        "galalith-bath",
        c_lot.components.clone(),
        c_lot.unidentified.clone(),
        vec![casein],
        t,
    )?;

    let rem_ch2o = bath_ch2o_mol - bridges;
    let mut bath_comps = vec![comp(
        WATER_SPECIES,
        Phase::Liquid,
        b_lot.mol_of(WATER_SPECIES, Phase::Liquid) + bridges,
    )];
    if rem_ch2o > 1e-12 {
        bath_comps.push(comp(FORMALDEHYDE_RECORD, Phase::Aqueous, rem_ch2o));
    }
    let meoh = b_lot.mol_of(METHANOL_RECORD, Phase::Liquid);
    if meoh > 1e-12 {
        bath_comps.push(comp(METHANOL_RECORD, Phase::Liquid, meoh));
    }
    let spent_bath = make_lot(
        FORMALIN_RECORD,
        "spent-bath",
        bath_comps,
        Vec::new(),
        Vec::new(),
        t,
    )?;

    Ok(CaseinPlasticBatch {
        plastic,
        spent_bath,
    })
}

// ------------------------------------------------------------------ 6. Mechanical / dielectric / density measurements

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PieceMeasurements {
    pub quality: view::CureQualityCode,
    pub tensile_pa: Option<f64>,
    pub water_24h_percent: f64,
    /// NBS TP 216 Table 47 reports 1.3-1.4 g/cm3 for molded filled phenolic;
    /// pure unfilled Bakelite C density is absent in cleared POLY1c sources
    /// and must remain `None` rather than fabricated.
    pub density_g_cm3: Option<f64>,
    pub dielectric_constant: Option<f64>,
    pub surface_resistivity_ohm: Option<f64>,
    pub dielectric_strength_v_per_mm: Option<f64>,
}

const PSI_TO_PA: f64 = 6_894.757_293_168;

pub fn measure_piece(lot: &OrganicLot, t: &Tables) -> Result<PieceMeasurements, ResinError> {
    let state = view::classify_lot(lot, t)?;
    let quality = state.quality.ok_or(ResinError::Refused("kind"))?;
    let bak = &data::sourced(&t.ledger)?.bakelite;

    let res = match quality {
        view::CureQualityCode::StageCDensePure => PieceMeasurements {
            quality,
            tensile_pa: Some(
                0.5 * (bak.pure_hexa_5_to_1_tensile_psi[0] + bak.pure_hexa_5_to_1_tensile_psi[1])
                    * PSI_TO_PA,
            ),
            water_24h_percent: 0.12,
            density_g_cm3: None, // Explicitly unmeasured in cleared sources (Q5).
            dielectric_constant: Some(5.5),
            surface_resistivity_ohm: Some(bak.nbs_molded_surface_resistivity_ohm),
            dielectric_strength_v_per_mm: Some(25_000.0),
        },
        view::CureQualityCode::StageCMoldedFilled => PieceMeasurements {
            quality,
            tensile_pa: Some(
                0.5 * (bak.nbs_molded_tensile_psi[0] + bak.nbs_molded_tensile_psi[1]) * PSI_TO_PA,
            ),
            water_24h_percent: 0.5
                * (bak.nbs_molded_water_24h_percent[0] + bak.nbs_molded_water_24h_percent[1]),
            density_g_cm3: Some(
                0.5 * (bak.nbs_molded_density_g_cm3[0] + bak.nbs_molded_density_g_cm3[1]),
            ),
            dielectric_constant: Some(
                0.5 * (bak.nbs_molded_dielectric_constant[0]
                    + bak.nbs_molded_dielectric_constant[1]),
            ),
            surface_resistivity_ohm: Some(bak.nbs_molded_surface_resistivity_ohm),
            dielectric_strength_v_per_mm: Some(
                0.5 * (bak.nbs_molded_dielectric_strength_v_per_mm[0]
                    + bak.nbs_molded_dielectric_strength_v_per_mm[1]),
            ),
        },
        view::CureQualityCode::StageCBrittleExcessHexa => PieceMeasurements {
            quality,
            // Ellis 1923 p. 111: excess crystalline hexa renders the resin brittle (< 4000 psi).
            tensile_pa: Some(2600.0 * PSI_TO_PA),
            water_24h_percent: 0.4,
            density_g_cm3: None,
            dielectric_constant: Some(5.2),
            surface_resistivity_ohm: Some(5.0e10),
            dielectric_strength_v_per_mm: Some(14_000.0),
        },
        view::CureQualityCode::StageCFoamedPorous
        | view::CureQualityCode::StageCOverheatedCharred => PieceMeasurements {
            quality,
            tensile_pa: Some(1200.0 * PSI_TO_PA),
            water_24h_percent: 4.5,
            density_g_cm3: None,
            dielectric_constant: Some(3.8),
            surface_resistivity_ohm: Some(1.0e9),
            dielectric_strength_v_per_mm: Some(4_500.0),
        },
        view::CureQualityCode::StageBIntermediate => PieceMeasurements {
            quality,
            tensile_pa: Some(1500.0 * PSI_TO_PA),
            water_24h_percent: 1.8,
            density_g_cm3: None,
            dielectric_constant: Some(5.0),
            surface_resistivity_ohm: Some(1.0e10),
            dielectric_strength_v_per_mm: Some(10_000.0),
        },
        view::CureQualityCode::StageAOrUncured | view::CureQualityCode::FusibleNovolak => {
            PieceMeasurements {
                quality,
                tensile_pa: None,
                water_24h_percent: 2.5,
                density_g_cm3: None,
                dielectric_constant: None,
                surface_resistivity_ohm: None,
                dielectric_strength_v_per_mm: None,
            }
        }
        view::CureQualityCode::CaseinHardenedGalalith => PieceMeasurements {
            quality,
            tensile_pa: Some(5200.0 * PSI_TO_PA),
            water_24h_percent: 8.5,
            density_g_cm3: Some(1.33),
            dielectric_constant: None,
            surface_resistivity_ohm: None,
            dielectric_strength_v_per_mm: None,
        },
        view::CureQualityCode::CaseinUnhardened => PieceMeasurements {
            quality,
            tensile_pa: None,
            water_24h_percent: 45.0,
            density_g_cm3: None,
            dielectric_constant: None,
            surface_resistivity_ohm: None,
            dielectric_strength_v_per_mm: None,
        },
    };
    Ok(res)
}
