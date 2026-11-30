//! ORG1f: the tar distillery and the synthetic alizarin works
//! (docs/design/org1-organic.md 「ORG1f の質問への答え」,
//! docs/process/ORG1f.md).
//!
//! The tar distillery is ORG1c's measured aggregate (plan A) at works scale;
//! its anthracene oil is pressed to crude anthracene (40 %), the rest being
//! the mother liquor. The alizarin works runs the four verified reaction
//! records of `data/organic/alizarin-reactions.toml` in turn (oxidation,
//! sulphonation, alkali fusion, precipitation), with the neutralisations in
//! between by plain stoichiometry. Every element is carried: the paste, the
//! gypsum mud, the gases, the burnt residue and the liquors close the
//! balance. No heat of reaction is evaluated; the works' heat is a measured
//! or provisional figure.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::Deserialize;

use crate::{
    element::ElementTable,
    formula::Formula,
    ledger::Ledger,
    metallurgy::lot::{Component, Lot},
    organic::{
        OrganicComponent, OrganicLot, ReactionCatalogEntry, ReactionRunConditions, ReactionScale,
        UNIDENTIFIED_ORGANIC_RESIDUE_RECORD, VerifiedReactionRegistry,
    },
    organic_still::{
        binary::StillKind,
        data as still_data,
        tar::{self, COAL_TAR_RECORD, TarCharge, TarStillSettings},
    },
    species::Phase,
};

pub const CRUDE_ANTHRACENE_MATERIAL: &str = "material.crude_anthracene";
pub const MOTHER_LIQUOR_MATERIAL: &str = "material.anthracene_mother_liquor";
pub const PASTE_MATERIAL: &str = "material.alizarin_paste";
pub const ANTHRACENE: &str = "substance.anthracene";
pub const ALIZARIN: &str = "substance.alizarin";
const WATER_RECORD: &str = "species.legacy_001";

pub const OXIDATION: &str = "org1f.anthracene_oxidation";
pub const SULFONATION: &str = "org1f.anthraquinone_sulfonation";
pub const FUSION: &str = "org1f.silver_salt_alkali_fusion";
pub const PRECIPITATION: &str = "org1f.alizarin_precipitation";

const REACTIONS_SOURCE: &str = include_str!("../../../data/organic/alizarin-reactions.toml");
const SETTINGS_SOURCE: &str = include_str!("../../../data/organic/alizarin-works.toml");

/// The conditions each record is run at (inside its scope).
const OXIDATION_K: f64 = 373.15;
const SULFONATION_K: f64 = 453.15;
const SULFONATION_S: f64 = 32_400.0;
const FUSION_K: f64 = 458.15;
const FUSION_PA: f64 = 557_287.5;
const PRECIPITATION_K: f64 = 373.15;
const AMBIENT_PA: f64 = 101_325.0;
/// The bench charge the aggregate is read with, kg (it is linear in mass).
const AGGREGATE_CHARGE_KG: f64 = 1.0;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AlizarinError {
    #[error("alizarin works data: {0}")]
    Data(String),
    #[error("alizarin works input: {0}")]
    Input(String),
}

type Result<T> = std::result::Result<T, AlizarinError>;

fn data(e: impl std::fmt::Display) -> AlizarinError {
    AlizarinError::Data(e.to_string())
}

fn input(e: impl std::fmt::Display) -> AlizarinError {
    AlizarinError::Input(e.to_string())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarWorksSettings {
    pub crude_anthracene_fraction: f64,
    pub furnace_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub dichromate_per_anthracene_kg: f64,
    pub oxidation_acid_per_anthracene_kg: f64,
    pub oleum_so3_fraction: f64,
    pub quinone_charged_per_oleum_kg: f64,
    pub caustic_per_silver_salt_kg: f64,
    pub chlorate_per_silver_salt_kg: f64,
    pub paste_alizarin_fraction: f64,
    pub oxidation_water_per_anthracene_kg: f64,
    pub process_water_per_alizarin_kg: f64,
    pub process_heat_j_per_alizarin_kg: f64,
    pub furnace_efficiency: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub schema_version: u32,
    pub classification: String,
    pub tar_works: TarWorksSettings,
    pub alizarin_works: Recipe,
}

pub fn settings() -> Result<&'static Settings> {
    static S: OnceLock<Result<Settings>> = OnceLock::new();
    S.get_or_init(|| {
        let s: Settings = toml::from_str(SETTINGS_SOURCE).map_err(data)?;
        let r = &s.alizarin_works;
        let share = |v: f64| v > 0.0 && v < 1.0;
        let positive = |v: f64| v.is_finite() && v > 0.0;
        if s.schema_version != 1
            || s.classification != "provisional"
            || !share(s.tar_works.crude_anthracene_fraction)
            || !share(s.tar_works.furnace_efficiency)
            || !share(r.oleum_so3_fraction)
            || !share(r.paste_alizarin_fraction)
            || !share(r.furnace_efficiency)
            || ![
                r.dichromate_per_anthracene_kg,
                r.oxidation_acid_per_anthracene_kg,
                r.quinone_charged_per_oleum_kg,
                r.caustic_per_silver_salt_kg,
                r.chlorate_per_silver_salt_kg,
                r.oxidation_water_per_anthracene_kg,
                r.process_water_per_alizarin_kg,
                r.process_heat_j_per_alizarin_kg,
            ]
            .into_iter()
            .all(positive)
        {
            return Err(data("invalid alizarin works settings"));
        }
        Ok(s)
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn ledger() -> Result<&'static Ledger> {
    static L: OnceLock<Result<Ledger>> = OnceLock::new();
    L.get_or_init(|| Ledger::builtin().map_err(data))
        .as_ref()
        .map_err(Clone::clone)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    schema_version: u32,
    entries: Vec<ReactionCatalogEntry>,
}

/// The four verified records, validated against the ledger.
pub fn reactions(elements: &ElementTable) -> Result<&'static VerifiedReactionRegistry> {
    static R: OnceLock<Result<VerifiedReactionRegistry>> = OnceLock::new();
    R.get_or_init(|| {
        let catalog: Catalog = toml::from_str(REACTIONS_SOURCE).map_err(data)?;
        if catalog.schema_version != 1 {
            return Err(data("reaction catalog schema"));
        }
        let (registry, hypotheses) =
            VerifiedReactionRegistry::from_catalog(catalog.entries, ledger()?, elements)
                .map_err(data)?;
        if !hypotheses.is_empty()
            || registry.records().len() != 4
            || [OXIDATION, SULFONATION, FUSION, PRECIPITATION]
                .iter()
                .any(|id| registry.get(id).is_none())
        {
            return Err(data("the alizarin works needs its four records"));
        }
        Ok(registry)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The molar mass of a formula, kg/mol.
pub fn molar_mass(formula: &str, elements: &ElementTable) -> Result<f64> {
    Formula::parse(formula, elements)
        .map_err(data)?
        .molar_mass(elements)
        .map(|m| m.0)
        .map_err(data)
}

fn record_formula(record: &str) -> Result<String> {
    ledger()?
        .get(record)
        .and_then(|r| r.structure.as_ref())
        .and_then(|s| s.formula.clone())
        .ok_or_else(|| data(format!("no formula for {record}")))
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

/// A matrix of element amounts (None for nothing).
pub fn element_matrix(
    record: &str,
    element_mol: &BTreeMap<String, f64>,
    elements: &ElementTable,
) -> Result<Option<Component>> {
    let mut kg = BTreeMap::new();
    for (symbol, n) in element_mol {
        if *n > 0.0 {
            kg.insert(symbol.clone(), n * molar_mass(symbol, elements)?);
        }
    }
    let total: f64 = kg.values().sum();
    if total <= 0.0 {
        return Ok(None);
    }
    Ok(Some(Component::Matrix {
        record: record.into(),
        mass_kg: total,
        mass_fractions: kg.into_iter().map(|(e, m)| (e, m / total)).collect(),
    }))
}

/// An organic lot of the still as a lot of the works: the identified
/// components as chemicals (liquid) and the rest as a matrix of its elements
/// under `material`.
fn works_lot(
    lot: &OrganicLot,
    material: &str,
    scale: f64,
    elements: &ElementTable,
) -> Result<Vec<Component>> {
    let mut out = Vec::new();
    for c in &lot.components {
        if c.mol > 0.0 {
            out.push(chemical(
                &c.record,
                &record_formula(&c.record)?,
                &c.phase.to_string(),
                c.mol * scale,
            ));
        }
    }
    for u in &lot.unidentified {
        let scaled = u
            .element_mol
            .iter()
            .map(|(e, n)| (e.clone(), n * scale))
            .collect();
        out.extend(element_matrix(material, &scaled, elements)?);
    }
    Ok(out)
}

/// What a charge of the coke ovens' tar gives.
#[derive(Debug, Clone)]
pub struct TarCuts {
    /// The pressed cake: anthracene 40 %.
    pub crude: Lot,
    /// The rest of the anthracene oil.
    pub mother_liquor: Lot,
    /// With the gas-side light oil the ovens' tar lot carries.
    pub light_oil: Lot,
    pub middle_oil: Lot,
    pub heavy_oil: Lot,
    pub pitch: Lot,
    /// The measured loss of the run (to be burned).
    pub vent: Lot,
    /// Heat into the charge, J, and the condenser's heat, J.
    pub heat_j: f64,
    pub condenser_j: f64,
}

/// Distil `tar` (a lot of the works' tar) into the cuts of ORG1c's aggregate
/// and press the anthracene oil. The aggregate is linear in mass, so it is
/// read on a bench charge and scaled; the bench's holdup is given back to
/// the cuts it wets.
pub fn distill_tar(tar: &Lot, elements: &ElementTable) -> Result<TarCuts> {
    let ledger = ledger()?;
    let mut matrix_kg = 0.0;
    let mut element_kg: BTreeMap<String, f64> = BTreeMap::new();
    let mut others = Vec::new();
    for c in &tar.components {
        match c {
            Component::Matrix {
                record,
                mass_kg,
                mass_fractions,
            } if record == COAL_TAR_RECORD => {
                matrix_kg += mass_kg;
                for (e, x) in mass_fractions {
                    *element_kg.entry(e.clone()).or_default() += x * mass_kg;
                }
            }
            other => others.push(other.clone()),
        }
    }
    if !(matrix_kg.is_finite() && matrix_kg > 0.0) {
        return Err(input("no high-temperature coal tar in the charge"));
    }
    let charge = TarCharge {
        origin: tar.origin.clone(),
        mass_kg: AGGREGATE_CHARGE_KG,
        mass_fractions: element_kg
            .into_iter()
            .map(|(e, kg)| (e, kg / matrix_kg))
            .collect(),
    };
    let bench = still_data::settings().map_err(data)?;
    let run = tar::distill(
        &charge,
        &TarStillSettings {
            still: StillKind::SimpleRetort,
            cut_temperatures_k: tar::measured_cut_temperatures_k().map_err(data)?,
            pressure_pa: AMBIENT_PA,
        },
        ledger,
        elements,
    )
    .map_err(input)?;
    let scale = matrix_kg / AGGREGATE_CHARGE_KG;
    let held = 1.0 - bench.tar.holdup_fraction;
    if run.receivers.len() != 4 {
        return Err(data("the aggregate needs the four measured cuts"));
    }
    let mut cuts = Vec::with_capacity(4);
    for receiver in &run.receivers {
        let lot = receiver
            .lot
            .as_ref()
            .ok_or_else(|| data("an empty tar cut"))?;
        let material = lot.material.clone();
        cuts.push((lot, material));
    }
    let works_cut = |i: usize| -> Result<Lot> {
        let (lot, material) = &cuts[i];
        Ok(Lot::new(
            material,
            &tar.origin,
            works_lot(lot, material, scale / held, elements)?,
        ))
    };
    let mut light_oil = works_cut(0)?;
    light_oil.components.extend(others);
    let middle_oil = works_cut(1)?;
    let heavy_oil = works_cut(2)?;
    let anthracene_oil = works_cut(3)?;
    let part = |lot: &Option<OrganicLot>, what: &str| -> Result<Lot> {
        let lot = lot.as_ref().ok_or_else(|| data(what))?;
        Ok(Lot::new(
            &lot.material,
            &tar.origin,
            works_lot(lot, &lot.material, scale, elements)?,
        ))
    };
    let pitch = part(&run.residue, "no pitch")?;
    let vent = part(&run.vent, "no still loss")?;

    // The cake: all the anthracene with anthracene oil to make it 40 %.
    let (mut anthracene_mol, mut oil_kg, mut fractions) = (0.0, 0.0, BTreeMap::new());
    for c in &anthracene_oil.components {
        match c {
            Component::Chemical { record, mol, .. } if record == ANTHRACENE => {
                anthracene_mol += mol;
            }
            Component::Matrix {
                mass_kg,
                mass_fractions,
                ..
            } => {
                oil_kg += mass_kg;
                fractions = mass_fractions.clone();
            }
            _ => return Err(data("unexpected part of the anthracene oil")),
        }
    }
    let formula = record_formula(ANTHRACENE)?;
    let anthracene_kg = anthracene_mol * molar_mass(&formula, elements)?;
    let purity = settings()?.tar_works.crude_anthracene_fraction;
    let cake_oil_kg = anthracene_kg * (1.0 - purity) / purity;
    if !(anthracene_mol > 0.0 && cake_oil_kg < oil_kg) {
        return Err(data("the anthracene oil cannot make the cake"));
    }
    let matrix = |record: &str, mass_kg: f64| Component::Matrix {
        record: record.into(),
        mass_kg,
        mass_fractions: fractions.clone(),
    };
    let crude = Lot::new(
        CRUDE_ANTHRACENE_MATERIAL,
        &tar.origin,
        vec![
            chemical(ANTHRACENE, &formula, "s", anthracene_mol),
            matrix(CRUDE_ANTHRACENE_MATERIAL, cake_oil_kg),
        ],
    );
    let mother_liquor = Lot::new(
        MOTHER_LIQUOR_MATERIAL,
        &tar.origin,
        vec![matrix(MOTHER_LIQUOR_MATERIAL, oil_kg - cake_oil_kg)],
    );
    Ok(TarCuts {
        crude,
        mother_liquor,
        light_oil,
        middle_oil,
        heavy_oil,
        pitch,
        vent,
        heat_j: run.energy.heat_in_j * scale,
        condenser_j: run.energy.condenser_j * scale,
    })
}

/// The anthracene of a crude lot, mol, and the rest as element amounts.
pub fn crude_parts(crude: &Lot, elements: &ElementTable) -> Result<(f64, BTreeMap<String, f64>)> {
    let mut anthracene = 0.0;
    let mut rest = Lot::new(CRUDE_ANTHRACENE_MATERIAL, &crude.origin, Vec::new());
    for c in &crude.components {
        match c {
            Component::Chemical { record, mol, .. } if record == ANTHRACENE => anthracene += mol,
            other => rest.components.push(other.clone()),
        }
    }
    Ok((anthracene, rest.element_mol(elements).map_err(input)?))
}

/// The reagents a mole of anthracene takes by the recipe and the records,
/// with pure reagents (mol). The precipitation acid is the nominal one; the
/// water is the works' water, kg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Requirements {
    pub dichromate_mol: f64,
    pub oxidation_h2so4_mol: f64,
    pub oleum_so3_mol: f64,
    pub oleum_h2so4_mol: f64,
    pub chalk_mol: f64,
    pub soda_mol: f64,
    pub naoh_mol: f64,
    pub chlorate_mol: f64,
    pub precipitation_h2so4_mol: f64,
    pub water_kg: f64,
    /// What the records give: alizarin and the silver salt, mol.
    pub alizarin_mol: f64,
    pub silver_salt_mol: f64,
}

impl Requirements {
    pub fn times(&self, n: f64) -> Self {
        Self {
            dichromate_mol: self.dichromate_mol * n,
            oxidation_h2so4_mol: self.oxidation_h2so4_mol * n,
            oleum_so3_mol: self.oleum_so3_mol * n,
            oleum_h2so4_mol: self.oleum_h2so4_mol * n,
            chalk_mol: self.chalk_mol * n,
            soda_mol: self.soda_mol * n,
            naoh_mol: self.naoh_mol * n,
            chlorate_mol: self.chlorate_mol * n,
            precipitation_h2so4_mol: self.precipitation_h2so4_mol * n,
            water_kg: self.water_kg * n,
            alizarin_mol: self.alizarin_mol * n,
            silver_salt_mol: self.silver_salt_mol * n,
        }
    }
}

struct Figures {
    quinone: f64,
    conversion: f64,
    mono: f64,
    di: f64,
    fusion: f64,
}

fn figures(registry: &VerifiedReactionRegistry) -> Result<Figures> {
    let record = |id: &str| registry.get(id).ok_or_else(|| data(id));
    let selectivity = |id: &str, pathway: &str| -> Result<f64> {
        record(id)?
            .response
            .pathway_selectivities
            .iter()
            .find(|s| s.pathway_id == pathway)
            .map(|s| s.fraction)
            .ok_or_else(|| data(pathway))
    };
    Ok(Figures {
        quinone: record(OXIDATION)?.response.conversion.fraction
            * selectivity(OXIDATION, "anthraquinone")?,
        conversion: record(SULFONATION)?.response.conversion.fraction,
        mono: selectivity(SULFONATION, "monosulfonic")?,
        di: selectivity(SULFONATION, "disulfonic")?,
        fusion: record(FUSION)?.response.conversion.fraction,
    })
}

/// What a mole of anthracene takes (see [`Requirements`]).
pub fn requirements(elements: &ElementTable) -> Result<Requirements> {
    let registry = reactions(elements)?;
    let f = figures(registry)?;
    let r = &settings()?.alizarin_works;
    let m = |formula: &str| molar_mass(formula, elements);
    let anthracene_kg = m("C14H10")?;
    let quinone = f.quinone;
    let charged_kg = quinone / f.conversion * m("C14H8O2")?;
    let oleum_kg = charged_kg / r.quinone_charged_per_oleum_kg;
    let oleum_so3_mol = oleum_kg * r.oleum_so3_fraction / m("SO3")?;
    let oleum_h2so4_mol = oleum_kg * (1.0 - r.oleum_so3_fraction) / m("H2SO4")?;
    let mono = quinone * f.mono;
    let di = quinone * f.di;
    let left_so3 = oleum_so3_mol - mono - 2.0 * di;
    if left_so3 < 0.0 {
        return Err(data("the recipe's fuming acid cannot sulphonate"));
    }
    let silver_salt = mono;
    let salt_kg = silver_salt * m("C14H7NaO5S")?;
    let naoh_mol = r.caustic_per_silver_salt_kg * salt_kg / m("NaOH")?;
    let alizarin = silver_salt * f.fusion;
    let left_naoh = naoh_mol - 3.0 * alizarin;
    if left_naoh < 0.0 {
        return Err(data("the recipe's caustic soda cannot fuse the salt"));
    }
    Ok(Requirements {
        dichromate_mol: r.dichromate_per_anthracene_kg * anthracene_kg / m("K2Cr2O7")?,
        oxidation_h2so4_mol: r.oxidation_acid_per_anthracene_kg * anthracene_kg / m("H2SO4")?,
        oleum_so3_mol,
        oleum_h2so4_mol,
        chalk_mol: di + oleum_h2so4_mol + left_so3,
        soda_mol: mono / 2.0,
        naoh_mol,
        chlorate_mol: r.chlorate_per_silver_salt_kg * salt_kg / m("KClO3")?,
        // The alizarate, the sulphite and the left caustic soda.
        precipitation_h2so4_mol: 2.0 * alizarin + left_naoh / 2.0,
        water_kg: r.process_water_per_alizarin_kg * alizarin * m("C14H8O4")?,
        alizarin_mol: alizarin,
        silver_salt_mol: silver_salt,
    })
}

/// What goes into a day of the alizarin works, mol (water: kg). The caustic
/// soda is the NaOH taken from the lye the works was given; what else the
/// lye carried stays with the caller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainFeed {
    pub anthracene_mol: f64,
    pub dichromate_mol: f64,
    pub oxidation_h2so4_mol: f64,
    pub oleum_so3_mol: f64,
    pub oleum_h2so4_mol: f64,
    pub chalk_mol: f64,
    pub soda_mol: f64,
    pub naoh_mol: f64,
    pub chlorate_mol: f64,
    pub precipitation_h2so4_mol: f64,
    pub water_kg: f64,
}

/// A chemical leaving the chain: formula, phase code and ledger record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Species {
    pub formula: &'static str,
    pub phase: &'static str,
    pub record: &'static str,
}

macro_rules! species {
    ($name:ident, $formula:literal, $phase:literal, $record:literal) => {
        pub const $name: Species = Species {
            formula: $formula,
            phase: $phase,
            record: $record,
        };
    };
}

species!(WATER, "H2O", "l", "species.legacy_001");
species!(CO2, "CO2", "g", "species.legacy_015");
species!(SO2, "SO2", "g", "species.legacy_055");
species!(GYPSUM, "CaSO4·2H2O", "s", "species.legacy_035");
species!(CHALK, "CaCO3", "s", "species.legacy_023");
species!(SODA, "Na2CO3", "s", "species.legacy_027");
species!(H2SO4, "H2SO4", "aq", "species.legacy_060");
species!(NA2SO4, "Na2SO4", "aq", "species.legacy_036");
species!(KCL, "KCl", "aq", "species.legacy_033");
species!(KCLO3, "KClO3", "aq", "substance.potassium_chlorate");
species!(K2CR2O7, "K2Cr2O7", "aq", "substance.potassium_dichromate");
species!(K2SO4, "K2SO4", "aq", "substance.potassium_sulfate");
species!(CR2SO43, "Cr2(SO4)3", "aq", "substance.chromium_iii_sulfate");
species!(NAOH, "NaOH", "aq", "substance.sodium_hydroxide");
species!(NA2SO3, "Na2SO3", "aq", "substance.sodium_sulfite");
species!(
    MONO_ACID,
    "C14H8O5S",
    "aq",
    "substance.anthraquinone_2_sulfonic_acid"
);
species!(
    DI_ACID,
    "C14H8O8S2",
    "aq",
    "substance.anthraquinone_disulfonic_acid"
);
species!(
    CALCIUM_DISULFONATE,
    "C14H6CaO8S2",
    "aq",
    "substance.calcium_anthraquinone_disulfonate"
);
species!(
    SILVER_SALT,
    "C14H7NaO5S",
    "aq",
    "substance.sodium_anthraquinone_2_sulfonate"
);

pub type Pool = BTreeMap<Species, f64>;

fn add(pool: &mut Pool, species: Species, mol: f64) {
    if mol > 0.0 {
        *pool.entry(species).or_default() += mol;
    }
}

/// What comes out of a day of the alizarin works.
#[derive(Debug, Clone, PartialEq)]
pub struct ChainResult {
    pub alizarin_mol: f64,
    /// Water in the paste with the alizarin, mol.
    pub paste_water_mol: f64,
    /// Quinone newly charged and the silver salt fused, mol.
    pub quinone_mol: f64,
    pub silver_salt_mol: f64,
    /// To the air: carbon dioxide and sulphur dioxide.
    pub gas: Pool,
    /// The unidentified loss of the oxidation (elements, to be burned).
    pub residue: BTreeMap<String, f64>,
    /// The gypsum mud of the chalk neutralisation.
    pub mud: Pool,
    /// The chromium liquor of the oxidation.
    pub chrome_liquor: Pool,
    /// The other liquors and washings.
    pub liquor: Pool,
    /// Chalk and soda not used up (the caller keeps or dumps them).
    pub unused: Pool,
}

impl ChainResult {
    /// The paste's alizarin and water.
    pub fn paste(&self, origin: &str) -> Result<Lot> {
        Ok(Lot::new(
            PASTE_MATERIAL,
            origin,
            vec![
                chemical(ALIZARIN, "C14H8O4", "s", self.alizarin_mol),
                chemical(WATER_RECORD, "H2O", "l", self.paste_water_mol),
            ],
        ))
    }
}

/// A pool as a lot of the works.
pub fn pool_lot(pool: &Pool, material: &str, origin: &str) -> Lot {
    Lot::new(
        material,
        origin,
        pool.iter()
            .filter(|(_, mol)| **mol > 0.0)
            .map(|(s, mol)| chemical(s.record, s.formula, s.phase, *mol))
            .collect(),
    )
}

fn reactor(parts: &[(&str, Phase, f64)], elements: &ElementTable) -> Result<OrganicLot> {
    OrganicLot::new(
        UNIDENTIFIED_ORGANIC_RESIDUE_RECORD,
        "alizarin-works",
        parts
            .iter()
            .filter(|(_, _, mol)| *mol > 0.0)
            .map(|(record, phase, mol)| OrganicComponent {
                record: (*record).into(),
                phase: *phase,
                mol: *mol,
            })
            .collect(),
        Vec::new(),
        ledger()?,
        elements,
    )
    .map_err(input)
}

fn run_record(
    id: &str,
    lot: &OrganicLot,
    temperature_k: f64,
    pressure_pa: f64,
    residence_time_s: Option<f64>,
    elements: &ElementTable,
) -> Result<OrganicLot> {
    let registry = reactions(elements)?;
    let record = registry.get(id).ok_or_else(|| data(id))?;
    let conditions = ReactionRunConditions {
        temperature_k,
        pressure_pa,
        residence_time_s,
        composition_value: None,
        equipment_kind: record.scope.equipment_kind.clone(),
        scale: ReactionScale::Industrial,
        catalyst_state: None,
        max_limiting_reactant_mol: None,
        apply_isolation: false,
        require_thermochemistry: false,
    };
    registry
        .execute_reaction(id, lot, &conditions, ledger()?, elements)
        .map(|r| r.product_lot)
        .map_err(input)
}

/// Take all of a component of a reactor lot, mol.
fn taken(lot: &OrganicLot, record: &str) -> f64 {
    lot.components
        .iter()
        .filter(|c| c.record == record)
        .map(|c| c.mol)
        .sum()
}

/// Neutralise `acid` mol of H2SO4 (or less) with what `base` mol allows at
/// `per_acid` mol of base each; returns (acid used, base left).
fn pair(acid: f64, base: f64, per_acid: f64) -> (f64, f64) {
    let used = acid.min(base / per_acid).max(0.0);
    (used, (base - used * per_acid).max(0.0))
}

/// A day of the alizarin works (see the module notes).
pub fn run_chain(feed: &ChainFeed, elements: &ElementTable) -> Result<ChainResult> {
    let values = [
        feed.anthracene_mol,
        feed.dichromate_mol,
        feed.oxidation_h2so4_mol,
        feed.oleum_so3_mol,
        feed.oleum_h2so4_mol,
        feed.chalk_mol,
        feed.soda_mol,
        feed.naoh_mol,
        feed.chlorate_mol,
        feed.precipitation_h2so4_mol,
        feed.water_kg,
    ];
    if values.iter().any(|v| !(v.is_finite() && *v >= 0.0)) || feed.anthracene_mol <= 0.0 {
        return Err(input("the day's feed must be finite and nonnegative"));
    }
    let registry = reactions(elements)?;
    let f = figures(registry)?;
    let r = &settings()?.alizarin_works;
    let water_kg_mol = molar_mass("H2O", elements)?;
    let mut gas = Pool::new();
    let mut mud = Pool::new();
    let mut chrome = Pool::new();
    let mut liquor = Pool::new();
    let mut unused = Pool::new();
    // The works' water, mol: the water the steps take comes from it and the
    // water they form goes back to it.
    let mut water = feed.water_kg / water_kg_mol;

    // 1. Oxidation.
    let oxidised = run_record(
        OXIDATION,
        &reactor(
            &[
                (ANTHRACENE, Phase::Solid, feed.anthracene_mol),
                (K2CR2O7.record, Phase::Aqueous, feed.dichromate_mol),
                (H2SO4.record, Phase::Aqueous, feed.oxidation_h2so4_mol),
            ],
            elements,
        )?,
        OXIDATION_K,
        AMBIENT_PA,
        None,
        elements,
    )?;
    let quinone = taken(&oxidised, "substance.anthraquinone");
    add(&mut gas, CO2, taken(&oxidised, CO2.record));
    add(&mut chrome, K2SO4, taken(&oxidised, K2SO4.record));
    add(&mut chrome, CR2SO43, taken(&oxidised, CR2SO43.record));
    add(&mut chrome, H2SO4, taken(&oxidised, H2SO4.record));
    add(&mut chrome, K2CR2O7, taken(&oxidised, K2CR2O7.record));
    let formed_water = taken(&oxidised, WATER_RECORD);
    let dilution = (r.oxidation_water_per_anthracene_kg
        * feed.anthracene_mol
        * molar_mass("C14H10", elements)?
        / water_kg_mol)
        .min(water);
    water -= dilution;
    add(&mut chrome, WATER, formed_water + dilution);
    let mut residue: BTreeMap<String, f64> = BTreeMap::new();
    for u in &oxidised.unidentified {
        for (symbol, n) in &u.element_mol {
            *residue.entry(symbol.clone()).or_default() += n;
        }
    }
    let unconverted = taken(&oxidised, ANTHRACENE);
    if unconverted > 0.0 {
        *residue.entry("C".into()).or_default() += 14.0 * unconverted;
        *residue.entry("H".into()).or_default() += 10.0 * unconverted;
    }

    // 2. Sulphonation. The quinone that passes through unchanged goes round,
    // the same every day: it is charged with the new quinone and taken back.
    let charged = quinone / f.conversion;
    let sulfonated = run_record(
        SULFONATION,
        &reactor(
            &[
                ("substance.anthraquinone", Phase::Solid, charged),
                ("species.legacy_064", Phase::Liquid, feed.oleum_so3_mol),
            ],
            elements,
        )?,
        SULFONATION_K,
        AMBIENT_PA,
        Some(SULFONATION_S),
        elements,
    )?;
    let mut mono = taken(&sulfonated, MONO_ACID.record);
    let mut di = taken(&sulfonated, DI_ACID.record);
    let returned = charged - quinone;
    // A short day of fuming acid leaves more quinone than goes round.
    let extra = (taken(&sulfonated, "substance.anthraquinone") - returned).max(0.0);
    if extra > 1e-12 * charged {
        *residue.entry("C".into()).or_default() += 14.0 * extra;
        *residue.entry("H".into()).or_default() += 8.0 * extra;
        *residue.entry("O".into()).or_default() += 2.0 * extra;
    }
    let left_so3 = taken(&sulfonated, "species.legacy_064").min(water);
    water -= left_so3;
    let mut acid = feed.oleum_h2so4_mol + left_so3;

    // 3. Chalk: the disulphonic acids to their calcium salt (soluble) and
    // the sulphuric acid to gypsum.
    let (di_chalked, mut chalk) = pair(di, feed.chalk_mol, 1.0);
    add(&mut liquor, CALCIUM_DISULFONATE, di_chalked);
    add(&mut gas, CO2, di_chalked);
    water += di_chalked;
    di -= di_chalked;
    let (gypsum, chalk_left) = pair(acid.min(water), chalk, 1.0);
    chalk = chalk_left;
    water -= gypsum;
    add(&mut mud, GYPSUM, gypsum);
    add(&mut gas, CO2, gypsum);
    acid -= gypsum;
    add(&mut unused, CHALK, chalk);
    add(&mut liquor, H2SO4, acid);
    add(&mut liquor, DI_ACID, di);

    // 4. Soda: the silver salt.
    let salt = mono.min(2.0 * feed.soda_mol);
    mono -= salt;
    add(&mut gas, CO2, salt / 2.0);
    water += salt / 2.0;
    add(&mut unused, SODA, (feed.soda_mol - salt / 2.0).max(0.0));
    add(&mut liquor, MONO_ACID, mono);

    // 5. Alkali fusion.
    let fused = run_record(
        FUSION,
        &reactor(
            &[
                (SILVER_SALT.record, Phase::Solid, salt),
                (NAOH.record, Phase::Aqueous, feed.naoh_mol),
                (KCLO3.record, Phase::Aqueous, feed.chlorate_mol),
            ],
            elements,
        )?,
        FUSION_K,
        FUSION_PA,
        None,
        elements,
    )?;
    let alizarate = taken(&fused, "substance.sodium_alizarate");
    let mut sulfite = taken(&fused, NA2SO3.record);
    let mut caustic = taken(&fused, NAOH.record);
    add(&mut liquor, SILVER_SALT, taken(&fused, SILVER_SALT.record));
    add(&mut liquor, KCLO3, taken(&fused, KCLO3.record));
    add(&mut liquor, KCL, taken(&fused, KCL.record));
    water += taken(&fused, WATER_RECORD);

    // 6. Precipitation, then the sulphite and the left caustic soda.
    let precipitated = run_record(
        PRECIPITATION,
        &reactor(
            &[
                ("substance.sodium_alizarate", Phase::Aqueous, alizarate),
                (H2SO4.record, Phase::Aqueous, feed.precipitation_h2so4_mol),
            ],
            elements,
        )?,
        PRECIPITATION_K,
        AMBIENT_PA,
        None,
        elements,
    )?;
    let alizarin = taken(&precipitated, ALIZARIN);
    if alizarin <= 0.0 || taken(&precipitated, "substance.sodium_alizarate") > 1e-9 * alizarate {
        return Err(input("the precipitation acid does not set the dye free"));
    }
    add(&mut liquor, NA2SO4, taken(&precipitated, NA2SO4.record));
    let mut acid = taken(&precipitated, H2SO4.record);
    let (for_sulfite, sulfite_left) = pair(acid, sulfite, 1.0);
    sulfite = sulfite_left;
    acid -= for_sulfite;
    add(&mut liquor, NA2SO4, for_sulfite);
    add(&mut gas, SO2, for_sulfite);
    water += for_sulfite;
    let (for_caustic, caustic_left) = pair(acid, caustic, 2.0);
    caustic = caustic_left;
    acid -= for_caustic;
    add(&mut liquor, NA2SO4, for_caustic);
    water += 2.0 * for_caustic;
    add(&mut liquor, NA2SO3, sulfite);
    add(&mut liquor, NAOH, caustic);
    add(&mut liquor, H2SO4, acid);

    // 7. The paste, and the rest of the water to the liquors.
    let alizarin_kg = alizarin * molar_mass("C14H8O4", elements)?;
    let paste_water =
        alizarin_kg * (1.0 - r.paste_alizarin_fraction) / r.paste_alizarin_fraction / water_kg_mol;
    if paste_water > water {
        return Err(input("not enough water for the paste"));
    }
    water -= paste_water;
    add(&mut liquor, WATER, water);

    Ok(ChainResult {
        alizarin_mol: alizarin,
        paste_water_mol: paste_water,
        quinone_mol: quinone,
        silver_salt_mol: salt,
        gas,
        residue,
        mud,
        chrome_liquor: chrome,
        liquor,
        unused,
    })
}
