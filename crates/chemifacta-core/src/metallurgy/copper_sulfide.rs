//! MET2b-2: the copper sulfide route — the roast, the matte smelting in the
//! reverberatory furnace and the converter (docs/process/MET2b-2.md).
//!
//! Operating-value models, like the lead blast furnace (MET3a-2): USGS
//! Bulletin 2131 has only solid pure phases, so no equilibrium of the liquid
//! matte or slag is computed. The element destinations come from the sources'
//! operating values (`data/metallurgy/copper-sulfide.toml`, [史料]/[暫定]),
//! and every element balance closes by construction. The matte's grade and
//! the slag's composition are *results*, reported against the sourced ranges,
//! never fitted to them.
//!
//! - **Roast** (773.15-1000 K, the range every species of its heat has USGS
//!   rows in): the oxygen supplied burns the pyrite first, then the iron of
//!   the chalcopyrite (leaving Cu2S), and only with more oxygen the Cu2S to
//!   CuO (the sources: the iron sulfide oxidises before the copper sulfide).
//!   All the oxygen supplied is used [simplification: no kinetics]. The heat
//!   is computed where the printed rows allow and is `None` otherwise.
//! - **Matte smelting**: the roasted charge and its fluxes are melted; the
//!   copper goes to the matte as Cu2S, the sulfur left after the copper holds
//!   the iron as FeS, ferric oxide is reduced by FeS (3Fe2O3 + FeS = 7FeO +
//!   SO2), everything else goes to the slag as oxides. The slag keeps the
//!   sourced share of copper (as Cu2S). The smelter refuses a matte outside
//!   35-65 % Cu and a slag outside the sourced ranges: outside them the
//!   model's relations are not known to hold (not "impossible"). The flux
//!   plan searches the silica flux and limestone that bring the slag to the
//!   middle of the ranges, from the *analysed* lots only.
//! - **Converter**: the matte's iron goes to the first-stage slag as FeO
//!   (with the silica flux), the sulfur leaves as SO2, the copper is
//!   blown to blister (H p.324-326 Table 70). The second-stage slag is not
//!   modelled (only its composition is printed, not its mass).
//!
//! Deterministic: fixed orders, no randomness. No heat is reported for the
//! smelting and the converter [simplification: no liquid rows].

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, ledger::Ledger};

use super::{
    Error,
    lead::{LeadSpecies, LeadThermo},
    lot::{Component, Lot, species_molar_mass_formula},
    thermo::{Data, REFERENCE_K, Species, evaluate_data, load_data},
};

pub const VALUES_SOURCE: &str = include_str!("../../../../data/metallurgy/copper-sulfide.toml");
pub const ORE_SOURCE: &str = include_str!("../../../../data/metallurgy/copper-ores.toml");

/// Ledger records of the route's materials.
pub const ORE_RECORD: &str = "material.chalcopyrite_ore";
pub const CALCINE_RECORD: &str = "material.calcine_copper";
pub const MATTE_RECORD: &str = "material.copper_matte";
pub const MATTE_SLAG_RECORD: &str = "material.copper_matte_slag";
pub const CONVERTER_SLAG_RECORD: &str = "material.copper_converter_slag";
pub const BLISTER_RECORD: &str = "material.copper_blister";

/// Refusal keys (the screen words them; the crates upstream hold no text).
/// "Outside the model's validity", never "physically impossible".
pub const REFUSAL_ROAST_TEMPERATURE: &str = "refusal.copper_roast_temperature";
pub const REFUSAL_MATTE_GRADE: &str = "refusal.copper_matte_grade";
pub const REFUSAL_SLAG_RANGE: &str = "refusal.copper_slag_range";
pub const REFUSAL_FLUX_UNREACHABLE: &str = "refusal.copper_flux_unreachable";
pub const REFUSAL_FLUX_UNANALYSED: &str = "refusal.copper_flux_unanalysed";
pub const REFUSAL_CONVERTER_MATTE_GRADE: &str = "refusal.copper_converter_matte_grade";

/// One of the slag's printed ranges against the slag this charge made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlagCheck {
    pub oxide: String,
    /// Mass fraction of the slag.
    pub fraction: f64,
    pub min: f64,
    pub max: f64,
    pub within: bool,
}

/// Whether every printed range holds for a slag (the smelter runs only then).
pub fn slag_in_range(checks: &[SlagCheck]) -> bool {
    !checks.is_empty() && checks.iter().all(|c| c.within)
}

/// Species of the roast's heat balance that carry their own USGS rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CuSpecies {
    Chalcopyrite,
    Chalcocite,
    Tenorite,
}

impl CuSpecies {
    const ALL: [Self; 3] = [Self::Chalcopyrite, Self::Chalcocite, Self::Tenorite];

    const fn key(self) -> &'static str {
        match self {
            Self::Chalcopyrite => "chalcopyrite",
            Self::Chalcocite => "chalcocite",
            Self::Tenorite => "tenorite",
        }
    }
}

/// USGS rows of the copper sulfides and tenorite next to the lead system and
/// the MET1 thermochemistry (pyrite, SO2, hematite, oxygen, the inert solids).
#[derive(Debug, Clone)]
pub struct CopperThermo {
    own: BTreeMap<CuSpecies, Data>,
    lead: LeadThermo,
}

impl CopperThermo {
    pub fn builtin() -> Result<Self, Error> {
        let ledger = Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let mut own = BTreeMap::new();
        for s in CuSpecies::ALL {
            own.insert(s, load_data(&ledger, &[s.key()])?);
        }
        Ok(Self {
            own,
            lead: LeadThermo::from_ledger(&ledger)?,
        })
    }
}

/// A substance of the roast's heat balance.
#[derive(Debug, Clone, Copy)]
enum Sub {
    Cu(CuSpecies),
    Lead(LeadSpecies),
    Base(Species),
}

impl CopperThermo {
    /// Absolute enthalpy (formation enthalpy at 298.15 K plus the printed
    /// increment), J/mol; an error outside the printed rows.
    fn enthalpy(&self, sub: Sub, kelvin: f64) -> Result<f64, Error> {
        match sub {
            Sub::Cu(s) => Ok(evaluate_data(&self.own[&s], kelvin, false)?.enthalpy_j_per_mol),
            Sub::Lead(s) => self.lead.enthalpy_of(s, kelvin),
            Sub::Base(s) => self.lead.base_enthalpy_of(s, kelvin),
        }
    }
}

// ---------------------------------------------------------------------
// Operating values
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoastValues {
    pub temperature_min_k: f64,
    pub temperature_max_k: f64,
    pub air_ratio_max: f64,
    pub heat_up_s: f64,
    pub draw_s: f64,
    pub hold_max_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatteValues {
    pub sulfur_burnt_share: f64,
    pub silver_to_matte: f64,
    pub slag_copper_mass_fraction: f64,
    pub matte_grade_range: [f64; 2],
    pub slag_sio2_range: [f64; 2],
    pub slag_feo_range: [f64; 2],
    pub slag_cao_range: [f64; 2],
    pub slag_al2o3_range: [f64; 2],
    pub flux_search_max_kg_per_kg_ore: f64,
    pub heat_up_s: f64,
    pub tap_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConverterValues {
    pub sulfur_removed: f64,
    pub iron_removed: f64,
    pub slag1_copper_mass_fraction: f64,
    pub silver_to_blister: f64,
    pub matte_grade_range: [f64; 2],
    pub slag1_sio2_range: [f64; 2],
    pub slag1_feo_range: [f64; 2],
    pub silica_search_max_kg_per_kg_matte: f64,
    pub charge_s: f64,
    pub slag_blow_s: f64,
    pub skim_s: f64,
    pub copper_blow_s: f64,
    pub pour_s: f64,
}

/// MET2b-3: the furnace gases (leaks, the lead chamber's floor).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GasValues {
    pub roaster_leak_air_ratio: f64,
    pub converter_hood_leak_air_ratio: f64,
    pub furnace_excess_air_ratio: f64,
    pub chamber_so2_min_fraction: f64,
    pub air_oxygen_mole_fraction: f64,
}

/// MET2b-3: the fuel ratios of the roast and the matte furnace.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelValues {
    pub furnace_coal_kg_per_kg_charge: f64,
    pub roast_coal_rich_sulfur_fraction: f64,
    pub roast_coal_lean_sulfur_fraction: f64,
    pub roast_coal_kg_per_kg_ore_lean: f64,
}

/// The operating values of the route (data/metallurgy/copper-sulfide.toml).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Values {
    pub schema_version: u32,
    pub classification: String,
    pub roast: RoastValues,
    pub matte: MatteValues,
    pub converter: ConverterValues,
    pub gas: GasValues,
    pub fuel: FuelValues,
}

impl Values {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self = toml::from_str(VALUES_SOURCE)
            .map_err(|e| Error::Data(format!("copper sulfide values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let range = |r: &[f64; 2]| frac(r[0]) && frac(r[1]) && r[0] < r[1];
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let (r, m, c) = (&self.roast, &self.matte, &self.converter);
        let (g, f) = (&self.gas, &self.fuel);
        if self.schema_version != 1
            || !(g.roaster_leak_air_ratio.is_finite()
                && (0.0..=20.0).contains(&g.roaster_leak_air_ratio)
                && g.converter_hood_leak_air_ratio.is_finite()
                && (0.0..=20.0).contains(&g.converter_hood_leak_air_ratio)
                && g.furnace_excess_air_ratio.is_finite()
                && (0.0..=5.0).contains(&g.furnace_excess_air_ratio)
                && frac(g.chamber_so2_min_fraction)
                && g.air_oxygen_mole_fraction > 0.1
                && g.air_oxygen_mole_fraction < 0.3)
            || !(f.furnace_coal_kg_per_kg_charge.is_finite()
                && (0.0..=1.0).contains(&f.furnace_coal_kg_per_kg_charge)
                && frac(f.roast_coal_rich_sulfur_fraction)
                && frac(f.roast_coal_lean_sulfur_fraction)
                && f.roast_coal_lean_sulfur_fraction < f.roast_coal_rich_sulfur_fraction
                && frac(f.roast_coal_kg_per_kg_ore_lean))
            || self.schema_version != 1
            || !(pos(r.temperature_min_k)
                && r.temperature_min_k < r.temperature_max_k
                && r.temperature_max_k <= 1000.0)
            || !(pos(r.air_ratio_max) && r.air_ratio_max <= 3.0)
            || !(pos(r.heat_up_s) && pos(r.draw_s) && pos(r.hold_max_s))
            || !(frac(m.sulfur_burnt_share)
                && frac(m.silver_to_matte)
                && frac(m.slag_copper_mass_fraction)
                && m.slag_copper_mass_fraction < 0.1)
            || !(range(&m.matte_grade_range)
                && range(&m.slag_sio2_range)
                && range(&m.slag_feo_range)
                && range(&m.slag_cao_range)
                && range(&m.slag_al2o3_range))
            || !(pos(m.flux_search_max_kg_per_kg_ore) && m.flux_search_max_kg_per_kg_ore <= 10.0)
            || !(pos(m.heat_up_s) && pos(m.tap_s))
            || !(frac(c.sulfur_removed)
                && frac(c.iron_removed)
                && frac(c.slag1_copper_mass_fraction)
                && c.slag1_copper_mass_fraction < 0.1
                && frac(c.silver_to_blister))
            || !(range(&c.matte_grade_range)
                && range(&c.slag1_sio2_range)
                && range(&c.slag1_feo_range))
            || !(pos(c.silica_search_max_kg_per_kg_matte)
                && c.silica_search_max_kg_per_kg_matte <= 10.0)
            || !(pos(c.charge_s)
                && pos(c.slag_blow_s)
                && pos(c.skim_s)
                && pos(c.copper_blow_s)
                && pos(c.pour_s))
        {
            return Err(Error::Data("copper sulfide values are inconsistent".into()));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------
// Ore samples and bench lots
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct OreFile {
    schema_version: u32,
    ore: Vec<OreSample>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OreSample {
    pub id: String,
    pub chalcopyrite: f64,
    pub pyrite: f64,
    pub calcite: f64,
    pub kaolinite: f64,
    pub ag2s: f64,
}

pub fn ore_samples() -> Result<Vec<OreSample>, Error> {
    static S: OnceLock<Result<Vec<OreSample>, String>> = OnceLock::new();
    S.get_or_init(|| {
        let f: OreFile = toml::from_str(ORE_SOURCE).map_err(|e| e.to_string())?;
        if f.schema_version != 1 {
            return Err("unsupported schema".to_owned());
        }
        for o in &f.ore {
            let parts = [o.chalcopyrite, o.pyrite, o.calcite, o.kaolinite, o.ag2s];
            if parts.iter().any(|x| !(x.is_finite() && *x >= 0.0))
                || parts.iter().sum::<f64>() > 1.0
            {
                return Err(format!("ore sample {} is not valid", o.id));
            }
        }
        Ok(f.ore)
    })
    .clone()
    .map_err(|e| Error::Data(format!("copper ores: {e}")))
}

const CHALCOPYRITE: (&str, &str) = ("substance.chalcopyrite", "CuFeS2");
const PYRITE: (&str, &str) = ("species.legacy_071", "FeS2");
const CHALCOCITE: (&str, &str) = ("substance.chalcocite", "Cu2S");
const TENORITE: (&str, &str) = ("substance.tenorite", "CuO");
const TROILITE: (&str, &str) = ("substance.troilite", "FeS");
const SILVER_SULFIDE: (&str, &str) = ("substance.silver_sulfide", "Ag2S");
const CUPROUS_SULFIDE_FORMULA: &str = "Cu2S";

fn chem(rec: (&str, &str), phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: rec.0.into(),
        formula: rec.1.into(),
        phase: phase.into(),
        mol,
    }
}

/// Moles of the chemical components of `formula` in a lot.
fn chem_mol(lot: &Lot, formula: &str) -> f64 {
    lot.components
        .iter()
        .filter_map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => Some(*mol),
            _ => None,
        })
        .sum()
}

/// A lot of `mass_kg` of an ore sample: chalcopyrite, pyrite, calcite,
/// kaolinite and silver sulfide as definite components, quartz gangue the
/// rest.
pub fn ore_lot(id: &str, mass_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(Error::Input("lot mass must be positive"));
    }
    let s = ore_samples()?
        .into_iter()
        .find(|o| o.id == id)
        .ok_or(Error::Input("unknown copper ore sample"))?;
    let mol = |fraction: f64, formula: &str| -> Result<f64, Error> {
        Ok(fraction * mass_kg / species_molar_mass_formula(formula, e)?)
    };
    let quartz = 1.0 - s.chalcopyrite - s.pyrite - s.calcite - s.kaolinite - s.ag2s;
    let mut parts = vec![
        chem(CHALCOPYRITE, "s", mol(s.chalcopyrite, "CuFeS2")?),
        chem(PYRITE, "s", mol(s.pyrite, "FeS2")?),
        chem(SILVER_SULFIDE, "s", mol(s.ag2s, "Ag2S")?),
        Component::Phase {
            species: Species::Calcite,
            mol: mol(s.calcite, "CaCO3")?,
        },
        Component::Phase {
            species: Species::Kaolinite,
            mol: mol(s.kaolinite, "Al2Si2O5(OH)4")?,
        },
        Component::Phase {
            species: Species::Quartz,
            mol: mol(quartz, "SiO2")?,
        },
    ];
    parts.retain(|c| match c {
        Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol > 0.0,
        _ => true,
    });
    Ok(Lot::new(ORE_RECORD, &format!("copper-ore:{id}"), parts))
}

/// A lot of `mass_kg` of quartz (the silica flux: sand or crushed quartz).
pub fn silica_flux_lot(mass_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    pure_phase_lot("substance.quartz", Species::Quartz, mass_kg, e)
}

/// A lot of `mass_kg` of calcite (the limestone flux).
pub fn limestone_lot(mass_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    pure_phase_lot("species.legacy_023", Species::Calcite, mass_kg, e)
}

fn pure_phase_lot(
    record: &str,
    species: Species,
    mass_kg: f64,
    e: &ElementTable,
) -> Result<Lot, Error> {
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(Error::Input("lot mass must be positive"));
    }
    let mol = mass_kg / super::lot::species_molar_mass(species, e)?;
    Ok(Lot::new(
        record,
        "flux",
        vec![Component::Phase { species, mol }],
    ))
}

fn add(map: &mut BTreeMap<String, f64>, element: &str, mol: f64) {
    *map.entry(element.to_owned()).or_insert(0.0) += mol;
}

fn get(map: &BTreeMap<String, f64>, k: &str) -> f64 {
    map.get(k).copied().unwrap_or(0.0)
}

fn lot_of(material: &str, origin: &str, parts: Vec<Component>) -> Lot {
    let components = parts
        .into_iter()
        .filter(|c| match c {
            Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol > 0.0,
            _ => true,
        })
        .collect();
    Lot::new(material, origin, components)
}

/// The elements the step's lots took from the room (+) or gave to it (-):
/// the products' elements less the charge's (the gases that leave are in no
/// lot, so the sulfur of the SO2 shows as given, the air's oxygen as taken).
fn exchange(
    charge: &[&Lot],
    products: &[&Lot],
    e: &ElementTable,
) -> Result<BTreeMap<String, f64>, Error> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in products {
        for (k, v) in lot.element_mol(e)? {
            add(&mut out, &k, v);
        }
    }
    for lot in charge {
        for (k, v) in lot.element_mol(e)? {
            add(&mut out, &k, -v);
        }
    }
    out.retain(|_, v| v.abs() > 1e-12);
    Ok(out)
}

// ---------------------------------------------------------------------
// The roast
// ---------------------------------------------------------------------

/// What the player sets for the roast.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoastSettings {
    /// Roast temperature, K (773.15 to 1000).
    pub temperature_k: f64,
    /// Oxygen supplied as a fraction of what burns the pyrite and the iron
    /// of the chalcopyrite (0 to 1.5); above 1 the rest oxidises Cu2S.
    pub air_ratio: f64,
    /// Time held at the roast temperature, s.
    pub hold_s: f64,
}

impl RoastSettings {
    pub fn validate(&self, v: &Values) -> Result<(), Error> {
        let r = &v.roast;
        if !(self.temperature_k.is_finite()
            && (r.temperature_min_k..=r.temperature_max_k).contains(&self.temperature_k))
        {
            return Err(Error::Range(REFUSAL_ROAST_TEMPERATURE));
        }
        if !(self.air_ratio.is_finite() && (0.0..=r.air_ratio_max).contains(&self.air_ratio)) {
            return Err(Error::Input("air ratio must be between 0 and 1.5"));
        }
        if !(self.hold_s.is_finite() && (0.0..=r.hold_max_s).contains(&self.hold_s)) {
            return Err(Error::Input("hold time outside the bench's limit"));
        }
        Ok(())
    }

    /// Heating, holding and drawing the roast, s.
    pub fn seconds(&self, v: &Values) -> Result<f64, Error> {
        self.validate(v)?;
        Ok(v.roast.heat_up_s + self.hold_s + v.roast.draw_s)
    }
}

/// What the roast model leaves out; reported with every result.
pub const ROAST_UNMODELLED: [&str; 5] = [
    "reaction rates (all the oxygen supplied is used up in the order of the iron first)",
    "sulfate formation and the sulfation of the calcite",
    "the decomposition and the dehydroxylation of the calcite and the clay",
    "the heat of the silver sulfide trace and the furnace's shell losses",
    "the heating of the air and the SO2 to the roast temperature",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoastResult {
    pub calcine: Lot,
    /// SO2 made, mol (it leaves with the furnace gas).
    pub so2_mol: f64,
    /// Oxygen supplied by the air ratio, used, and left over, mol O2.
    pub o2_supplied_mol: f64,
    pub o2_consumed_mol: f64,
    pub o2_unreacted_mol: f64,
    /// The share burnt of the pyrite, of the chalcopyrite, and of the Cu2S
    /// (the Cu2S of the charge and the roast's).
    pub pyrite_burnt: f64,
    pub chalcopyrite_burnt: f64,
    pub cu2s_oxidised: f64,
    /// The sulfur that left as SO2 over the sulfur of the charge.
    pub sulfur_removed: f64,
    /// Enthalpy of the roast reactions at the roast temperature, J (negative
    /// = heat released); None where a species has no printed rows there.
    pub reaction_enthalpy_j: Option<f64>,
    /// Heat to be supplied: products at the roast temperature less the
    /// reactants at 298.15 K, J; None where a species of the lot has no
    /// printed rows at the temperature (kaolinite above 800 K, say).
    pub heat_requirement_j: Option<f64>,
    pub duration_s: f64,
    /// Elements the lots took from the room (+) or gave to it (-): the
    /// gases that leave are in no lot.
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
}

/// Roast a charge. Only the pyrite, the chalcopyrite and the Cu2S take part;
/// every other component passes unchanged.
pub fn roast(
    charge: &Lot,
    settings: &RoastSettings,
    thermo: &CopperThermo,
    values: &Values,
    e: &ElementTable,
) -> Result<RoastResult, Error> {
    values.validate()?;
    settings.validate(values)?;
    charge.validate(e)?;
    let (n_py, n_cp, n_cc) = (
        chem_mol(charge, "FeS2"),
        chem_mol(charge, "CuFeS2"),
        chem_mol(charge, CUPROUS_SULFIDE_FORMULA),
    );
    let (o2_py, o2_cp) = (2.75 * n_py, 2.25 * n_cp);
    let o2_ref = o2_py + o2_cp;
    if o2_ref.is_nan() || o2_ref <= 0.0 {
        return Err(Error::Input(
            "the roast needs pyrite or chalcopyrite in the charge",
        ));
    }
    let supplied = settings.air_ratio * o2_ref;
    // Pyrite first, then the iron of the chalcopyrite, then the copper.
    let used_py = supplied.min(o2_py);
    let used_cp = (supplied - used_py).min(o2_cp);
    let left = supplied - used_py - used_cp;
    let burnt_cp = if o2_cp > 0.0 {
        used_cp / o2_cp * n_cp
    } else {
        0.0
    };
    let cu2s_total = n_cc + burnt_cp / 2.0;
    let used_cu = left.min(2.0 * cu2s_total);
    let burnt_py = if o2_py > 0.0 {
        used_py / o2_py * n_py
    } else {
        0.0
    };
    let ox_cu2s = used_cu / 2.0;
    let consumed = used_py + used_cp + used_cu;

    let fe2o3 = burnt_py / 2.0 + burnt_cp / 2.0;
    let so2 = 2.0 * burnt_py + 1.5 * burnt_cp + ox_cu2s;
    let cu2s_new = burnt_cp / 2.0 - ox_cu2s;
    let cuo = 2.0 * ox_cu2s;

    // The calcine: the unburnt sulfides and the new phases; the rest as it
    // was. The first component of each sulfide formula carries its whole
    // new amount.
    let mut totals: BTreeMap<&str, f64> = BTreeMap::from([
        ("FeS2", n_py - burnt_py),
        ("CuFeS2", n_cp - burnt_cp),
        (CUPROUS_SULFIDE_FORMULA, (n_cc + cu2s_new).max(0.0)),
    ]);
    let mut hematite_pending = fe2o3;
    let mut parts: Vec<Component> = Vec::new();
    for c in &charge.components {
        match c {
            Component::Chemical {
                formula,
                record,
                phase,
                ..
            } if totals.contains_key(formula.as_str())
                || formula == "FeS2"
                || formula == "CuFeS2"
                || formula == CUPROUS_SULFIDE_FORMULA =>
            {
                let mol = totals.remove(formula.as_str()).unwrap_or(0.0);
                parts.push(Component::Chemical {
                    record: record.clone(),
                    formula: formula.clone(),
                    phase: phase.clone(),
                    mol,
                });
            }
            Component::Phase {
                species: Species::Hematite,
                mol,
            } => {
                parts.push(Component::Phase {
                    species: Species::Hematite,
                    mol: mol + std::mem::take(&mut hematite_pending),
                });
            }
            other => parts.push(other.clone()),
        }
    }
    if let Some(mol) = totals.remove(CUPROUS_SULFIDE_FORMULA) {
        parts.push(chem(CHALCOCITE, "s", mol));
    }
    if hematite_pending > 0.0 {
        parts.push(Component::Phase {
            species: Species::Hematite,
            mol: hematite_pending,
        });
    }
    if cuo > 0.0 {
        parts.push(chem(TENORITE, "s", cuo));
    }
    let calcine = lot_of(CALCINE_RECORD, "copper-roast", parts);
    let exchange = exchange(&[charge], &[&calcine], e)?;

    // Heat, where the printed rows reach.
    let t = settings.temperature_k;
    let h = |s: Sub, k: f64| thermo.enthalpy(s, k).ok();
    let reaction = (|| -> Option<f64> {
        let (py, cp, cc, cu) = (
            Sub::Lead(LeadSpecies::Pyrite),
            Sub::Cu(CuSpecies::Chalcopyrite),
            Sub::Cu(CuSpecies::Chalcocite),
            Sub::Cu(CuSpecies::Tenorite),
        );
        let (fe, o2, so) = (
            Sub::Base(Species::Hematite),
            Sub::Base(Species::Oxygen),
            Sub::Lead(LeadSpecies::SulfurDioxide),
        );
        // 4FeS2 + 11O2 = 2Fe2O3 + 8SO2; 4CuFeS2 + 9O2 = 2Cu2S + 2Fe2O3 +
        // 6SO2; Cu2S + 2O2 = 2CuO + SO2, all at the roast temperature.
        let pyrite_h = 0.5 * h(fe, t)? + 2.0 * h(so, t)? - h(py, t)? - 2.75 * h(o2, t)?;
        let chalco_h =
            0.5 * h(cc, t)? + 0.5 * h(fe, t)? + 1.5 * h(so, t)? - h(cp, t)? - 2.25 * h(o2, t)?;
        let cu2s_h = 2.0 * h(cu, t)? + h(so, t)? - h(cc, t)? - 2.0 * h(o2, t)?;
        Some(burnt_py * pyrite_h + burnt_cp * chalco_h + ox_cu2s * cu2s_h)
    })();
    let requirement = (|| -> Option<f64> {
        // Products at T less reactants at 298.15 K, over every component of
        // the charge and the calcine that has rows; None if one has not.
        let side = |lot: &Lot, kelvin: f64| -> Option<f64> {
            let mut sum = 0.0;
            for c in &lot.components {
                match c {
                    Component::Phase { species, mol } => {
                        sum += mol * h(Sub::Base(*species), kelvin)?;
                    }
                    Component::Chemical { formula, mol, .. } => {
                        let sub = match formula.as_str() {
                            "FeS2" => Sub::Lead(LeadSpecies::Pyrite),
                            "CuFeS2" => Sub::Cu(CuSpecies::Chalcopyrite),
                            "Cu2S" => Sub::Cu(CuSpecies::Chalcocite),
                            "CuO" => Sub::Cu(CuSpecies::Tenorite),
                            // The silver sulfide trace is left out of the
                            // heat [simplification, reported].
                            "Ag2S" => continue,
                            _ => return None,
                        };
                        sum += mol * h(sub, kelvin)?;
                    }
                    Component::Unresolved { .. } | Component::Matrix { .. } => return None,
                }
            }
            Some(sum)
        };
        let products = side(&calcine, t)? + so2 * h(Sub::Lead(LeadSpecies::SulfurDioxide), t)?;
        let reactants =
            side(charge, REFERENCE_K)? + consumed * h(Sub::Base(Species::Oxygen), REFERENCE_K)?;
        Some(products - reactants)
    })();

    let s_charge = charge.element_mol(e)?.get("S").copied().unwrap_or(0.0);
    Ok(RoastResult {
        calcine,
        so2_mol: so2,
        o2_supplied_mol: supplied,
        o2_consumed_mol: consumed,
        o2_unreacted_mol: supplied - consumed,
        pyrite_burnt: if n_py > 0.0 { burnt_py / n_py } else { 0.0 },
        chalcopyrite_burnt: if n_cp > 0.0 { burnt_cp / n_cp } else { 0.0 },
        cu2s_oxidised: if cu2s_total > 0.0 {
            ox_cu2s / cu2s_total
        } else {
            0.0
        },
        sulfur_removed: if s_charge > 0.0 { so2 / s_charge } else { 0.0 },
        reaction_enthalpy_j: reaction,
        heat_requirement_j: requirement,
        duration_s: settings.seconds(values)?,
        atmosphere_exchange_mol: exchange,
    })
}

// ---------------------------------------------------------------------
// The slag oxides and the charge as elements
// ---------------------------------------------------------------------

/// The slag oxides: (element, atoms of it per formula unit, formula, ledger
/// record, oxygen atoms per formula unit). Iron is FeO, the oxide of the
/// slag [simplification: ferric oxide stays only where no FeS reduces it].
const SLAG_OXIDES: [(&str, f64, &str, &str, f64); 11] = [
    ("Si", 1.0, "SiO2", "substance.quartz", 2.0),
    ("Fe", 1.0, "FeO", "substance.ferrous_oxide", 1.0),
    ("Ca", 1.0, "CaO", "species.legacy_024", 1.0),
    ("Al", 2.0, "Al2O3", "substance.alumina", 3.0),
    ("Mg", 1.0, "MgO", "substance.magnesia", 1.0),
    ("Mn", 1.0, "MnO", "substance.manganese_oxide", 1.0),
    ("Na", 2.0, "Na2O", "substance.sodium_oxide", 1.0),
    ("K", 2.0, "K2O", "substance.potassium_oxide", 1.0),
    ("Ti", 1.0, "TiO2", "substance.titania", 2.0),
    ("P", 2.0, "P2O5", "substance.phosphorus_pentoxide", 5.0),
    ("Zn", 1.0, "ZnO", "substance.zincite", 1.0),
];
const I_SI: usize = 0;
const I_FE: usize = 1;
const I_CA: usize = 2;
const I_AL: usize = 3;

/// Elements the furnace and the converter take in a charge; any other is
/// refused (outside the model).
const ALLOWED: [&str; 17] = [
    "Cu", "Ag", "S", "Fe", "Si", "Al", "Ca", "Mg", "Mn", "Na", "K", "Ti", "P", "Zn", "C", "H", "O",
];

/// The elements of a charge, with what the furnace needs of its phases.
#[derive(Debug, Clone, Default)]
struct Charge {
    el: BTreeMap<String, f64>,
    calcite_mol: f64,
    hematite_mol: f64,
    unresolved: BTreeMap<String, f64>,
}

impl Charge {
    fn of(lot: &Lot, e: &ElementTable) -> Result<Self, Error> {
        lot.validate(e)?;
        let el = lot.element_mol(e)?;
        if el.keys().any(|k| !ALLOWED.contains(&k.as_str())) {
            return Err(Error::Range(
                "charge element outside the copper smelting model",
            ));
        }
        Ok(Self {
            el,
            calcite_mol: lot.phase_mol(Species::Calcite),
            hematite_mol: lot.phase_mol(Species::Hematite),
            unresolved: lot.unresolved_kg(),
        })
    }

    fn add(&mut self, other: &Self, w: f64) {
        for (k, v) in &other.el {
            add(&mut self.el, k, w * v);
        }
        self.calcite_mol += w * other.calcite_mol;
        self.hematite_mol += w * other.hematite_mol;
        for (k, v) in &other.unresolved {
            *self.unresolved.entry(k.clone()).or_insert(0.0) += w * v;
        }
    }

    fn scaled(&self, w: f64) -> Self {
        let mut out = Self::default();
        out.add(self, w);
        out
    }
}

/// Molar masses the furnace needs, kg/mol.
struct Masses {
    oxide: [f64; 11],
    cu: f64,
    cu2s: f64,
    fes: f64,
    ag: f64,
    ag2s: f64,
    fe2o3: f64,
}

impl Masses {
    fn new(e: &ElementTable) -> Result<Self, Error> {
        let mut oxide = [0.0; 11];
        for (i, (_, _, formula, _, _)) in SLAG_OXIDES.iter().enumerate() {
            oxide[i] = species_molar_mass_formula(formula, e)?;
        }
        Ok(Self {
            oxide,
            cu: species_molar_mass_formula("Cu", e)?,
            cu2s: species_molar_mass_formula("Cu2S", e)?,
            fes: species_molar_mass_formula("FeS", e)?,
            ag: species_molar_mass_formula("Ag", e)?,
            ag2s: species_molar_mass_formula("Ag2S", e)?,
            fe2o3: species_molar_mass_formula("Fe2O3", e)?,
        })
    }
}

// ---------------------------------------------------------------------
// Matte smelting
// ---------------------------------------------------------------------

/// What the player sets for the matte smelting.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatteSettings {
    /// Time the charge is held molten, s.
    pub hold_s: f64,
}

impl MatteSettings {
    pub fn seconds(&self, v: &Values) -> Result<f64, Error> {
        if !(self.hold_s.is_finite() && (0.0..=v.roast.hold_max_s).contains(&self.hold_s)) {
            return Err(Error::Input("hold time outside the bench's limit"));
        }
        Ok(v.matte.heat_up_s + self.hold_s + v.matte.tap_s)
    }
}

/// What the matte smelting leaves out; reported with every result.
pub const MATTE_UNMODELLED: [&str; 5] = [
    "equilibrium of the liquid matte and slag (no printed rows above the solid phases)",
    "the fuel of the furnace and its ash",
    "the heat of the smelting",
    "copper dissolved in the slag as oxide (the slag's copper is entrained matte)",
    "reaction rates",
];

/// The elements, mol, the furnace's products hold, before they are made
/// lots.
struct Furnace {
    oxide_mol: [f64; 11],
    fe2o3_left: f64,
    cu2s_slag: f64,
    ag2s_slag: f64,
    cu2s_matte: f64,
    fes_matte: f64,
    ag2s_matte: f64,
    so2: f64,
    co2: f64,
    co: f64,
    h2o: f64,
    air_o2: f64,
    slag_kg: f64,
}

impl Furnace {
    fn matte_kg(&self, m: &Masses) -> f64 {
        self.cu2s_matte * m.cu2s + self.fes_matte * m.fes + self.ag2s_matte * m.ag2s
    }

    fn matte_grade(&self, m: &Masses) -> f64 {
        let kg = self.matte_kg(m);
        if kg > 0.0 {
            2.0 * self.cu2s_matte * m.cu / kg
        } else {
            0.0
        }
    }

    /// The slag's SiO2, FeO, CaO and Al2O3 fractions of the slag.
    fn fractions(&self, m: &Masses) -> [f64; 4] {
        if self.slag_kg <= 0.0 {
            return [0.0; 4];
        }
        let kg = |i: usize| self.oxide_mol[i] * m.oxide[i] / self.slag_kg;
        [kg(I_SI), kg(I_FE), kg(I_CA), kg(I_AL)]
    }
}

fn furnace(c: &Charge, v: &MatteValues, m: &Masses) -> Result<Furnace, Error> {
    let (cu, fe, s, ag) = (
        get(&c.el, "Cu"),
        get(&c.el, "Fe"),
        get(&c.el, "S"),
        get(&c.el, "Ag"),
    );
    if cu.is_nan() || cu <= 0.0 {
        return Err(Error::Input(
            "the matte smelting needs copper in the charge",
        ));
    }
    let s_air = v.sulfur_burnt_share * s;
    let s_rest = s - s_air;
    let (s_cu, s_ag) = (cu / 2.0, ag / 2.0);
    if s_rest < s_cu + s_ag - 1e-12 * (1.0 + s) {
        // Not sulfur enough to hold the copper: a matte of pure Cu2S, above
        // the grades the model's relations hold for.
        return Err(Error::Range(REFUSAL_MATTE_GRADE));
    }
    let fe2o3 = c.hematite_mol;
    let fe_sulfide = (fe - 2.0 * fe2o3).max(0.0);
    let fes0 = fe_sulfide.min(s_rest - s_cu - s_ag);
    let s_excess = s_rest - s_cu - s_ag - fes0;
    // 3Fe2O3 + FeS = 7FeO + SO2.
    let n_r = (fe2o3 / 3.0).min(fes0);
    let fes = fes0 - n_r;
    let fe2o3_left = fe2o3 - 3.0 * n_r;
    let feo = fe - fes - 2.0 * fe2o3_left;
    let so2 = s_air + s_excess + n_r;

    let mut oxide_mol = [0.0; 11];
    for (i, (element, atoms, _, _, _)) in SLAG_OXIDES.iter().enumerate() {
        oxide_mol[i] = if i == I_FE {
            feo
        } else {
            get(&c.el, element) / atoms
        };
    }
    let ag2s_matte = v.silver_to_matte * ag / 2.0;
    let ag2s_slag = ag / 2.0 - ag2s_matte;
    let unresolved_kg: f64 = c.unresolved.values().sum();
    let m_other: f64 = oxide_mol
        .iter()
        .zip(&m.oxide)
        .map(|(n, mm)| n * mm)
        .sum::<f64>()
        + fe2o3_left * m.fe2o3
        + ag2s_slag * m.ag2s
        + unresolved_kg;
    // The copper of the slag, as Cu2S, at the sourced share of the slag.
    let k = m.cu2s / (2.0 * m.cu);
    let x = v.slag_copper_mass_fraction * m_other / (1.0 - v.slag_copper_mass_fraction * k);
    let cu_slag = (x / m.cu).min(cu);
    let cu2s_slag = cu_slag / 2.0;
    let slag_kg = m_other + cu2s_slag * m.cu2s;

    let carbon = get(&c.el, "C");
    let co2 = c.calcite_mol.min(carbon);
    let co = carbon - co2;
    let h2o = get(&c.el, "H") / 2.0;
    let o_in = get(&c.el, "O");
    let other_oxide_o: f64 = SLAG_OXIDES
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != I_FE)
        .map(|(i, (_, _, _, _, o))| oxide_mol[i] * o)
        .sum();
    let o_out = 2.0 * so2 + feo + 3.0 * fe2o3_left + other_oxide_o + 2.0 * co2 + co + h2o;
    let o_air = o_out - o_in;
    if o_air < -1e-9 * (1.0 + o_out.abs()) {
        return Err(Error::Balance(
            "the charge gives more oxygen than the furnace takes".into(),
        ));
    }
    Ok(Furnace {
        oxide_mol,
        fe2o3_left,
        cu2s_slag,
        ag2s_slag,
        cu2s_matte: cu / 2.0 - cu2s_slag,
        fes_matte: fes,
        ag2s_matte,
        so2,
        co2,
        co,
        h2o,
        air_o2: o_air.max(0.0) / 2.0,
        slag_kg,
    })
}

fn slag_checks(fractions: &[f64; 4], v: &MatteValues) -> Vec<SlagCheck> {
    [
        ("SiO2", v.slag_sio2_range),
        ("FeO", v.slag_feo_range),
        ("CaO", v.slag_cao_range),
        ("Al2O3", v.slag_al2o3_range),
    ]
    .iter()
    .zip(fractions)
    .map(|((oxide, range), fraction)| SlagCheck {
        oxide: (*oxide).to_owned(),
        fraction: *fraction,
        min: range[0],
        max: range[1],
        within: *fraction >= range[0] && *fraction <= range[1],
    })
    .collect()
}

fn in_range(r: &[f64; 2], x: f64) -> bool {
    x >= r[0] && x <= r[1]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatteResult {
    pub matte: Lot,
    pub slag: Lot,
    /// Gases to the furnace gas: formula -> mol (SO2, CO2, CO, H2O).
    pub gas_mol: BTreeMap<String, f64>,
    /// Oxygen of the furnace air that the sulfur burnt to SO2 took, mol O2.
    pub air_o2_mol: f64,
    /// Cu of the matte over its mass.
    pub matte_grade: f64,
    /// The copper that went to the matte over the copper of the charge.
    pub copper_to_matte: f64,
    /// The silver that went to the matte over the silver of the charge.
    pub silver_to_matte: f64,
    /// The copper of the slag, mass fraction of the slag.
    pub slag_copper_fraction: f64,
    /// The slag against the printed ranges (SiO2, FeO, CaO, Al2O3).
    pub slag_checks: Vec<SlagCheck>,
    /// The matte's grade against the model's validity range.
    pub matte_grade_range: [f64; 2],
    pub heat_evaluated: bool,
    pub duration_s: f64,
    /// Elements the lots took from the room (+) or gave to it (-): the
    /// gases that leave are in no lot.
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
}

/// Smelt the roasted charge with its fluxes (lots as the warehouse holds
/// them: their real components) to a matte and a slag. Refuses a matte
/// outside the validity range and a slag outside the printed ranges.
pub fn matte_smelt(
    calcine: &Lot,
    fluxes: &[&Lot],
    settings: &MatteSettings,
    values: &Values,
    e: &ElementTable,
) -> Result<MatteResult, Error> {
    values.validate()?;
    let duration_s = settings.seconds(values)?;
    let v = &values.matte;
    let mut charge = Charge::of(calcine, e)?;
    for f in fluxes {
        charge.add(&Charge::of(f, e)?, 1.0);
    }
    let m = Masses::new(e)?;
    let f = furnace(&charge, v, &m)?;
    let grade = f.matte_grade(&m);
    if !in_range(&v.matte_grade_range, grade) {
        return Err(Error::Range(REFUSAL_MATTE_GRADE));
    }
    let checks = slag_checks(&f.fractions(&m), v);
    if !slag_in_range(&checks) {
        return Err(Error::Range(REFUSAL_SLAG_RANGE));
    }

    let matte = lot_of(
        MATTE_RECORD,
        "copper-matte-furnace",
        vec![
            chem(CHALCOCITE, "l", f.cu2s_matte),
            chem(TROILITE, "l", f.fes_matte),
            chem(SILVER_SULFIDE, "l", f.ag2s_matte),
        ],
    );
    let mut slag_parts: Vec<Component> = SLAG_OXIDES
        .iter()
        .enumerate()
        .filter(|(i, _)| f.oxide_mol[*i] > 0.0)
        .map(|(i, (_, _, formula, record, _))| Component::Chemical {
            record: (*record).into(),
            formula: (*formula).into(),
            phase: "l".into(),
            mol: f.oxide_mol[i],
        })
        .collect();
    slag_parts.push(Component::Phase {
        species: Species::Hematite,
        mol: f.fe2o3_left,
    });
    slag_parts.push(chem(CHALCOCITE, "l", f.cu2s_slag));
    slag_parts.push(chem(SILVER_SULFIDE, "l", f.ag2s_slag));
    let mut slag = lot_of(MATTE_SLAG_RECORD, "copper-matte-furnace", slag_parts);
    for (record, mass_kg) in &charge.unresolved {
        if *mass_kg > 0.0 {
            slag.components.push(Component::Unresolved {
                record: record.clone(),
                mass_kg: *mass_kg,
            });
        }
    }
    let mut gas_mol = BTreeMap::new();
    for (formula, mol) in [("SO2", f.so2), ("CO2", f.co2), ("CO", f.co), ("H2O", f.h2o)] {
        if mol > 0.0 {
            gas_mol.insert(formula.to_owned(), mol);
        }
    }
    let mut charge_lots: Vec<&Lot> = vec![calcine];
    charge_lots.extend(fluxes);
    let exchange = exchange(&charge_lots, &[&matte, &slag], e)?;
    let cu = get(&charge.el, "Cu");
    let ag = get(&charge.el, "Ag");
    Ok(MatteResult {
        matte,
        slag,
        gas_mol,
        air_o2_mol: f.air_o2,
        matte_grade: grade,
        copper_to_matte: 2.0 * f.cu2s_matte / cu,
        silver_to_matte: if ag > 0.0 {
            2.0 * f.ag2s_matte / ag
        } else {
            0.0
        },
        slag_copper_fraction: 2.0 * f.cu2s_slag * m.cu / f.slag_kg.max(f64::MIN_POSITIVE),
        slag_checks: checks,
        matte_grade_range: v.matte_grade_range,
        heat_evaluated: false,
        duration_s,
        atmosphere_exchange_mol: exchange,
    })
}

// ---------------------------------------------------------------------
// The flux calculation
// ---------------------------------------------------------------------

/// Why the flux ratios were not calculated.
#[derive(Debug, Clone, PartialEq)]
pub enum FluxError {
    /// A charge component has no analysed composition (`"calcine"`,
    /// `"iron_flux"`, `"silica_flux"` or `"limestone"`): nothing is calculated for a
    /// material that was not analysed.
    NotAnalysed(&'static str),
    /// No ratio within the search bound brings the slag into all four
    /// printed ranges; the nearest plan is carried for the report.
    OutOfReach(FluxPlan),
    /// The charge is outside the model (the matte grade, an element).
    Model(Error),
}

impl FluxError {
    /// The key of the reason (the screen words it).
    pub fn key(&self) -> &'static str {
        match self {
            Self::NotAnalysed(_) => REFUSAL_FLUX_UNANALYSED,
            Self::OutOfReach(_) => REFUSAL_FLUX_UNREACHABLE,
            Self::Model(Error::Range(k)) if k.starts_with("refusal.") => k,
            Self::Model(_) => REFUSAL_SLAG_RANGE,
        }
    }
}

/// The flux ratios of a charge and the slag they give.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FluxPlan {
    /// Kg of the iron flux, of the silica flux and of the limestone per kg of
    /// the calcine.
    pub iron_flux_kg_per_kg_calcine: f64,
    pub silica_kg_per_kg_calcine: f64,
    pub limestone_kg_per_kg_calcine: f64,
    /// The matte's grade with these fluxes (a ferric iron flux is reduced by
    /// the matte's FeS and raises it).
    pub matte_grade: f64,
    /// The calculated slag against the printed ranges.
    pub slag_checks: Vec<SlagCheck>,
    /// The worst distance of a slag oxide from the middle of its range, as a
    /// fraction of the half-width of the range (0 = at the middle, 1 = at
    /// the edge; above 1 = outside).
    pub worst_distance: f64,
}

fn distance(fractions: &[f64; 4], v: &MatteValues) -> f64 {
    [
        v.slag_sio2_range,
        v.slag_feo_range,
        v.slag_cao_range,
        v.slag_al2o3_range,
    ]
    .iter()
    .zip(fractions)
    .map(|(r, f)| {
        let (mid, half) = (0.5 * (r[0] + r[1]), 0.5 * (r[1] - r[0]));
        (f - mid).abs() / half
    })
    .fold(0.0, f64::max)
}

/// A ferruginous flux lot of `mass_kg`: an ironstone of 60 % Fe2O3, 35.2 %
/// quartz and 4.8 % kaolinite [provisional: the region's hematite ironstone
/// is 35-60 % Fe2O3 with 12 % of its gangue as clay].
pub fn iron_flux_lot(mass_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    if !(mass_kg.is_finite() && mass_kg > 0.0) {
        return Err(Error::Input("lot mass must be positive"));
    }
    let part = |species: Species, share: f64| -> Result<Component, Error> {
        Ok(Component::Phase {
            species,
            mol: share * mass_kg / super::lot::species_molar_mass(species, e)?,
        })
    };
    Ok(Lot::new(
        "material.hematite_ore",
        "flux",
        vec![
            part(Species::Hematite, 0.60)?,
            part(Species::Quartz, 0.352)?,
            part(Species::Kaolinite, 0.048)?,
        ],
    ))
}

/// The flux ratios that bring the slag to the middle of the printed ranges:
/// the iron flux, the silica flux and the limestone, per kg of the calcine,
/// that minimise the worst distance of SiO2, FeO, CaO and Al2O3 from the
/// middle of their ranges, over `0..=flux_search_max_kg_per_kg_ore` each,
/// with the matte inside its validity range.
///
/// Each component is the composition *as analysed*; `None` is a material
/// that was not analysed, and nothing is calculated for it. When no ratio
/// within the bound reaches all four ranges, the error carries the nearest
/// plan (a result for the report, never a charge to smelt). Deterministic: a
/// fixed grid, refined a fixed number of times.
pub fn matte_flux_plan(
    calcine: Option<&Lot>,
    iron_flux: Option<&Lot>,
    silica: Option<&Lot>,
    limestone: Option<&Lot>,
    values: &Values,
    e: &ElementTable,
) -> Result<FluxPlan, FluxError> {
    values.validate().map_err(FluxError::Model)?;
    let need = |lot: Option<&Lot>, name: &'static str| -> Result<Charge, FluxError> {
        let lot = lot.ok_or(FluxError::NotAnalysed(name))?;
        let mass = lot.mass_kg(e).map_err(FluxError::Model)?;
        if !(mass.is_finite() && mass > 0.0) {
            return Err(FluxError::Model(Error::Input(
                "a charge component without mass",
            )));
        }
        Ok(Charge::of(lot, e)
            .map_err(FluxError::Model)?
            .scaled(1.0 / mass))
    };
    let terms = [
        need(calcine, "calcine")?,
        need(iron_flux, "iron_flux")?,
        need(silica, "silica_flux")?,
        need(limestone, "limestone")?,
    ];
    let v = &values.matte;
    let m = Masses::new(e).map_err(FluxError::Model)?;
    let at = |w: [f64; 3]| -> Result<Furnace, Error> {
        let mut c = terms[0].clone();
        for (t, wi) in terms[1..].iter().zip(w) {
            c.add(t, wi);
        }
        furnace(&c, v, &m)
    };
    // Without a flux the matte must already be a matte (the copper must be
    // held by the sulfur) for the model to say anything.
    at([0.0; 3]).map_err(FluxError::Model)?;
    let max = v.flux_search_max_kg_per_kg_ore;
    let eval = |w: [f64; 3]| {
        at(w)
            .ok()
            .filter(|f| in_range(&v.matte_grade_range, f.matte_grade(&m)))
            .map(|f| distance(&f.fractions(&m), v))
            .unwrap_or(f64::INFINITY)
    };
    let mut best = ([0.0; 3], f64::INFINITY);
    let n = 24usize;
    for i in 0..=n {
        for j in 0..=n {
            for k in 0..=n {
                let w = [i, j, k].map(|q| max * q as f64 / n as f64);
                let d = eval(w);
                if d < best.1 {
                    best = (w, d);
                }
            }
        }
    }
    let mut step = max / n as f64;
    for _ in 0..4 {
        let centre = best.0;
        let q = 4i32;
        let h = step / f64::from(q);
        for i in -q..=q {
            for j in -q..=q {
                for k in -q..=q {
                    let w = [
                        (centre[0] + f64::from(i) * h).clamp(0.0, max),
                        (centre[1] + f64::from(j) * h).clamp(0.0, max),
                        (centre[2] + f64::from(k) * h).clamp(0.0, max),
                    ];
                    let d = eval(w);
                    if d < best.1 {
                        best = (w, d);
                    }
                }
            }
        }
        step = h;
    }
    if !best.1.is_finite() {
        // No flux ratio keeps the matte inside its validity range.
        return Err(FluxError::Model(Error::Range(REFUSAL_MATTE_GRADE)));
    }
    let f = at(best.0).map_err(FluxError::Model)?;
    let plan = FluxPlan {
        iron_flux_kg_per_kg_calcine: best.0[0],
        silica_kg_per_kg_calcine: best.0[1],
        limestone_kg_per_kg_calcine: best.0[2],
        matte_grade: f.matte_grade(&m),
        slag_checks: slag_checks(&f.fractions(&m), v),
        worst_distance: best.1,
    };
    if slag_in_range(&plan.slag_checks) {
        Ok(plan)
    } else {
        Err(FluxError::OutOfReach(plan))
    }
}

// ---------------------------------------------------------------------
// The converter
// ---------------------------------------------------------------------

/// What the converter leaves out; reported with every result.
pub const CONVERTER_UNMODELLED: [&str; 5] = [
    "the second-stage slag (only its composition is printed, not its mass)",
    "the lining and its wear",
    "the heat of the blow",
    "the oxygen of the blister copper",
    "impurity elements other than iron and sulfur (none are in the ore)",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConverterResult {
    pub blister: Lot,
    /// The first-stage slag, which goes back to the reverberatory furnace.
    pub slag: Lot,
    pub gas_mol: BTreeMap<String, f64>,
    /// Oxygen of the blast air the blow used (both stages), mol O2.
    pub air_o2_mol: f64,
    pub matte_grade: f64,
    pub matte_grade_range: [f64; 2],
    /// The copper that went to the blister over the copper of the matte.
    pub copper_to_blister: f64,
    pub silver_to_blister: f64,
    /// The blister's Cu, mass fraction.
    pub blister_copper_fraction: f64,
    /// The first-stage slag's copper, mass fraction of the slag.
    pub slag_copper_fraction: f64,
    /// The first-stage slag against the Great Falls average's ranges
    /// (SiO2, FeO): reported, not required.
    pub slag_checks: Vec<SlagCheck>,
    pub heat_evaluated: bool,
    pub duration_s: f64,
    pub atmosphere_exchange_mol: BTreeMap<String, f64>,
}

/// Seconds of one converter charge (the two blows, the skimming, the
/// pouring).
pub fn converter_seconds(values: &Values) -> f64 {
    let c = &values.converter;
    c.charge_s + c.slag_blow_s + c.skim_s + c.copper_blow_s + c.pour_s
}

/// The matte's Cu share, mass fraction.
fn lot_grade(matte: &Lot, e: &ElementTable) -> Result<f64, Error> {
    let kg = matte.mass_kg(e)?;
    if !(kg.is_finite() && kg > 0.0) {
        return Err(Error::Input("the converter needs matte"));
    }
    let cu = matte.element_mol(e)?.get("Cu").copied().unwrap_or(0.0);
    Ok(cu * species_molar_mass_formula("Cu", e)? / kg)
}

struct Blow {
    oxide_mol: [f64; 11],
    cu_slag: f64,
    ag_slag: f64,
    so2: f64,
    co2: f64,
    h2o: f64,
    air_o2: f64,
    slag_kg: f64,
    cu_blister: f64,
    fe_blister: f64,
    s_blister: f64,
    ag_blister: f64,
}

fn blow(c: &Charge, v: &ConverterValues, m: &Masses) -> Result<Blow, Error> {
    let (cu, fe, s, ag) = (
        get(&c.el, "Cu"),
        get(&c.el, "Fe"),
        get(&c.el, "S"),
        get(&c.el, "Ag"),
    );
    let fe_slag = v.iron_removed * fe;
    let fe_blister = fe - fe_slag;
    let ag_blister = v.silver_to_blister * ag;
    let ag_slag = ag - ag_blister;
    let s_blister = (1.0 - v.sulfur_removed) * s;
    let mut oxide_mol = [0.0; 11];
    for (i, (element, atoms, _, _, _)) in SLAG_OXIDES.iter().enumerate() {
        oxide_mol[i] = if i == I_FE {
            fe_slag
        } else {
            get(&c.el, element) / atoms
        };
    }
    let unresolved_kg: f64 = c.unresolved.values().sum();
    let m_other: f64 = oxide_mol
        .iter()
        .zip(&m.oxide)
        .map(|(n, mm)| n * mm)
        .sum::<f64>()
        + ag_slag * m.ag
        + unresolved_kg;
    let k = m.cu2s / (2.0 * m.cu);
    let x = v.slag1_copper_mass_fraction * m_other / (1.0 - v.slag1_copper_mass_fraction * k);
    let cu_slag = (x / m.cu).min(cu);
    let slag_kg = m_other + cu_slag / 2.0 * m.cu2s;
    let so2 = s - s_blister - cu_slag / 2.0;
    if so2 < -1e-9 * (1.0 + s) {
        return Err(Error::Balance(
            "the matte's sulfur does not cover the slag's copper sulfide".into(),
        ));
    }
    let so2 = so2.max(0.0);
    let co2 = get(&c.el, "C");
    let h2o = get(&c.el, "H") / 2.0;
    let other_oxide_o: f64 = SLAG_OXIDES
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != I_FE)
        .map(|(i, (_, _, _, _, o))| oxide_mol[i] * o)
        .sum();
    let o_out = 2.0 * so2 + fe_slag + other_oxide_o + 2.0 * co2 + h2o;
    let o_air = o_out - get(&c.el, "O");
    if o_air < -1e-9 * (1.0 + o_out.abs()) {
        return Err(Error::Balance(
            "the charge gives more oxygen than the converter takes".into(),
        ));
    }
    Ok(Blow {
        oxide_mol,
        cu_slag,
        ag_slag,
        so2,
        co2,
        h2o,
        air_o2: o_air.max(0.0) / 2.0,
        slag_kg,
        cu_blister: cu - cu_slag,
        fe_blister,
        s_blister,
        ag_blister,
    })
}

fn slag1_checks(b: &Blow, v: &ConverterValues, m: &Masses) -> Vec<SlagCheck> {
    let fraction = |i: usize| {
        if b.slag_kg > 0.0 {
            b.oxide_mol[i] * m.oxide[i] / b.slag_kg
        } else {
            0.0
        }
    };
    [
        ("SiO2", v.slag1_sio2_range, fraction(I_SI)),
        ("FeO", v.slag1_feo_range, fraction(I_FE)),
    ]
    .iter()
    .map(|(oxide, r, f)| SlagCheck {
        oxide: (*oxide).to_owned(),
        fraction: *f,
        min: r[0],
        max: r[1],
        within: *f >= r[0] && *f <= r[1],
    })
    .collect()
}

/// Blow a matte with its silica flux to blister copper and a first-stage
/// slag. Refuses a matte outside the validity range.
pub fn convert(
    matte: &Lot,
    fluxes: &[&Lot],
    values: &Values,
    e: &ElementTable,
) -> Result<ConverterResult, Error> {
    values.validate()?;
    let v = &values.converter;
    let grade = lot_grade(matte, e)?;
    if !in_range(&v.matte_grade_range, grade) {
        return Err(Error::Range(REFUSAL_CONVERTER_MATTE_GRADE));
    }
    let mut charge = Charge::of(matte, e)?;
    for f in fluxes {
        charge.add(&Charge::of(f, e)?, 1.0);
    }
    let m = Masses::new(e)?;
    let b = blow(&charge, v, &m)?;
    let checks = slag1_checks(&b, v, &m);

    let blister = lot_of(
        BLISTER_RECORD,
        "copper-converter",
        vec![
            Component::Chemical {
                record: "substance.copper".into(),
                formula: "Cu".into(),
                phase: "l".into(),
                mol: b.cu_blister,
            },
            Component::Chemical {
                record: "substance.silver".into(),
                formula: "Ag".into(),
                phase: "l".into(),
                mol: b.ag_blister,
            },
            Component::Chemical {
                record: "substance.iron".into(),
                formula: "Fe".into(),
                phase: "l".into(),
                mol: b.fe_blister,
            },
            Component::Chemical {
                record: "element.s".into(),
                formula: "S".into(),
                phase: "l".into(),
                mol: b.s_blister,
            },
        ],
    );
    let mut slag_parts: Vec<Component> = SLAG_OXIDES
        .iter()
        .enumerate()
        .filter(|(i, _)| b.oxide_mol[*i] > 0.0)
        .map(|(i, (_, _, formula, record, _))| Component::Chemical {
            record: (*record).into(),
            formula: (*formula).into(),
            phase: "l".into(),
            mol: b.oxide_mol[i],
        })
        .collect();
    slag_parts.push(chem(CHALCOCITE, "l", b.cu_slag / 2.0));
    slag_parts.push(Component::Chemical {
        record: "substance.silver".into(),
        formula: "Ag".into(),
        phase: "l".into(),
        mol: b.ag_slag,
    });
    let mut slag = lot_of(CONVERTER_SLAG_RECORD, "copper-converter", slag_parts);
    for (record, mass_kg) in &charge.unresolved {
        if *mass_kg > 0.0 {
            slag.components.push(Component::Unresolved {
                record: record.clone(),
                mass_kg: *mass_kg,
            });
        }
    }
    let mut gas_mol = BTreeMap::new();
    for (formula, mol) in [("SO2", b.so2), ("CO2", b.co2), ("H2O", b.h2o)] {
        if mol > 0.0 {
            gas_mol.insert(formula.to_owned(), mol);
        }
    }
    let mut charge_lots: Vec<&Lot> = vec![matte];
    charge_lots.extend(fluxes);
    let exchange = exchange(&charge_lots, &[&blister, &slag], e)?;
    let (cu, ag) = (get(&charge.el, "Cu"), get(&charge.el, "Ag"));
    let blister_kg = blister.mass_kg(e)?;
    Ok(ConverterResult {
        blister,
        slag,
        gas_mol,
        air_o2_mol: b.air_o2,
        matte_grade: grade,
        matte_grade_range: v.matte_grade_range,
        copper_to_blister: b.cu_blister / cu,
        silver_to_blister: if ag > 0.0 { b.ag_blister / ag } else { 0.0 },
        blister_copper_fraction: if blister_kg > 0.0 {
            b.cu_blister * m.cu / blister_kg
        } else {
            0.0
        },
        slag_copper_fraction: b.cu_slag * m.cu / b.slag_kg.max(f64::MIN_POSITIVE),
        slag_checks: checks,
        heat_evaluated: false,
        duration_s: converter_seconds(values),
        atmosphere_exchange_mol: exchange,
    })
}

/// The silica flux that brings the converter's first-stage slag to the
/// middle of its ranges: kg per kg of matte, searched over
/// `0..=silica_search_max_kg_per_kg_matte`. Each component is the
/// composition as analysed; the slag's ranges are comparisons, so this is a
/// plan for the report, not a refusal.
pub fn converter_silica_plan(
    matte: Option<&Lot>,
    silica: Option<&Lot>,
    values: &Values,
    e: &ElementTable,
) -> Result<(f64, Vec<SlagCheck>), FluxError> {
    values.validate().map_err(FluxError::Model)?;
    let need = |lot: Option<&Lot>, name: &'static str| -> Result<Charge, FluxError> {
        let lot = lot.ok_or(FluxError::NotAnalysed(name))?;
        let mass = lot.mass_kg(e).map_err(FluxError::Model)?;
        if !(mass.is_finite() && mass > 0.0) {
            return Err(FluxError::Model(Error::Input(
                "a charge component without mass",
            )));
        }
        Ok(Charge::of(lot, e)
            .map_err(FluxError::Model)?
            .scaled(1.0 / mass))
    };
    let matte_charge = need(matte, "matte")?;
    let silica_charge = need(silica, "silica_flux")?;
    let v = &values.converter;
    if let Some(lot) = matte {
        let grade = lot_grade(lot, e).map_err(FluxError::Model)?;
        if !in_range(&v.matte_grade_range, grade) {
            return Err(FluxError::Model(Error::Range(
                REFUSAL_CONVERTER_MATTE_GRADE,
            )));
        }
    }
    let m = Masses::new(e).map_err(FluxError::Model)?;
    let dist = |x: f64| -> (f64, Vec<SlagCheck>) {
        let mut c = matte_charge.clone();
        c.add(&silica_charge, x);
        match blow(&c, v, &m) {
            Ok(b) => {
                let checks = slag1_checks(&b, v, &m);
                let d = checks
                    .iter()
                    .map(|k| (k.fraction - 0.5 * (k.min + k.max)).abs() / (0.5 * (k.max - k.min)))
                    .fold(0.0, f64::max);
                (d, checks)
            }
            Err(_) => (f64::INFINITY, Vec::new()),
        }
    };
    let max = v.silica_search_max_kg_per_kg_matte;
    let (mut best, mut bd) = (0.0, f64::INFINITY);
    let n = 3000usize;
    for i in 0..=n {
        let x = max * i as f64 / n as f64;
        let (d, _) = dist(x);
        if d < bd {
            (best, bd) = (x, d);
        }
    }
    let (_, checks) = dist(best);
    if checks.is_empty() || !slag_in_range(&checks) {
        return Err(FluxError::Model(Error::Range(REFUSAL_SLAG_RANGE)));
    }
    Ok((best, checks))
}
