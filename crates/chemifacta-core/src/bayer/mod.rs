//! ELEC4d: the Bayer process (docs/process/ELEC4-4.md).
//!
//! - [`digest`]: bauxite in caustic soda. Gibbsite and boehmite dissolve as aluminate up to
//!   saturation; the clay's silica becomes a sodium aluminosilicate, taking alumina and soda
//!   with it; iron and titanium oxides stay.
//! - [`separate_and_wash`]: the settled mud holds liquor; washing it wins part back.
//! - [`precipitate`]: on seed a cooled liquor gives its aluminium hydrate back down to
//!   saturation.
//! - [`calcine`]: the hydrate is burnt to alumina.
//!
//! Every step keeps every element. Saturation is USGS PHREEQC's gibbsite equilibrium
//! [estimate beyond its data]; the rates are provisional.

pub mod params;
pub mod species;
pub mod view;
pub mod works;

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    metallurgy::{
        lot::Lot,
        thermo::{Species, Thermochemistry},
    },
};
use params::{Rate, params};
use species::{Inv, Sp};

pub const BAUXITE: &str = "material.bauxite";
pub const LIQUOR: &str = "material.aluminate_liquor";
pub const RED_MUD: &str = "material.red_mud";
pub const HYDRATE: &str = "material.aluminium_hydrate";
pub const ALUMINA: &str = crate::electro::aluminium::species::ALUMINA_POWDER;

const GAS_CONSTANT: f64 = 8.314_462_618;
const ROOM_K: f64 = 298.15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A lot holds something the process model does not know.
    Material,
    Input(&'static str),
    /// Outside the range of the model.
    Range(&'static str),
    Data(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Material => write!(f, "a material outside the Bayer process model"),
            Self::Input(s) | Self::Range(s) => f.write_str(s),
            Self::Data(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for Error {}

impl From<crate::metallurgy::Error> for Error {
    fn from(e: crate::metallurgy::Error) -> Self {
        Self::Data(e.to_string())
    }
}

/// `K = [Al(OH)4-] / [OH-]` of a liquor saturated with gibbsite.
pub fn saturation_quotient(kelvin: f64) -> Result<f64, Error> {
    let s = &params()?.solubility;
    let t = kelvin;
    let log_t = t.log10();
    let gibbsite = s.gibbsite_log_k
        + s.gibbsite_delta_h_kcal * 4184.0 / (std::f64::consts::LN_10 * GAS_CONSTANT)
            * (1.0 / ROOM_K - 1.0 / t);
    let a = s.aluminate_analytic;
    let aluminate = a[0] + a[1] * t + a[2] / t + a[3] * log_t;
    let w = s.water_analytic;
    let water = w[0] + w[1] * t + w[2] / t + w[3] * log_t + w[4] / (t * t) + w[5] * t * t;
    Ok(10f64.powf(gibbsite + aluminate - water))
}

/// Al/Na (mol) of a saturated liquor.
pub fn saturation_ratio(kelvin: f64) -> Result<f64, Error> {
    let k = saturation_quotient(kelvin)?;
    Ok(k / (1.0 + k))
}

/// The share of a first-order change done after `seconds` at `kelvin`.
pub(crate) fn extent(rate: Rate, kelvin: f64, seconds: f64) -> f64 {
    let k =
        (rate.activation_j / GAS_CONSTANT * (1.0 / rate.at_k - 1.0 / kelvin)).exp() / rate.time_s;
    -(-k * seconds).exp_m1()
}

fn within(x: f64, low: f64, high: f64, what: &'static str) -> Result<(), Error> {
    if x.is_finite() && x >= low && x <= high {
        Ok(())
    } else {
        Err(Error::Range(what))
    }
}

/// A fresh liquor from solid caustic soda and water.
pub fn make_liquor(naoh_kg: f64, water_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    if !(naoh_kg > 0.0 && water_kg > 0.0 && naoh_kg.is_finite() && water_kg.is_finite()) {
        return Err(Error::Input("a liquor needs caustic soda and water"));
    }
    let naoh = naoh_kg / crate::metallurgy::lot::species_molar_mass_formula("NaOH", e)?;
    let mut inv = Inv::default();
    inv.add(Sp::Na, naoh);
    inv.add(Sp::Hydroxide, naoh);
    inv.add(Sp::Water, water_kg / Sp::Water.kg_per_mol(e)?);
    Ok(inv.lot(LIQUOR, ""))
}

/// What a digestion did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DigestReport {
    pub temperature_k: f64,
    pub seconds: f64,
    /// Shares of the charged minerals that reacted.
    pub gibbsite_dissolved: f64,
    pub boehmite_dissolved: f64,
    pub clay_reacted: f64,
    /// Al/Na of the liquor before and after, and at saturation.
    pub ratio_start: f64,
    pub ratio_end: f64,
    pub ratio_saturation: f64,
    /// Soda taken into the desilication product, mol.
    pub soda_in_silicate_mol: f64,
    /// Heat to warm the charge from room temperature and dissolve what dissolved, J.
    pub heat_j: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Digestion {
    pub liquor: Lot,
    /// The solids left in the liquor.
    pub residue: Lot,
    pub report: DigestReport,
}

/// Digest the solids of `ore` in `liquor` at `kelvin` for `seconds`.
pub fn digest(
    ore: &Lot,
    liquor: &Lot,
    kelvin: f64,
    seconds: f64,
    e: &ElementTable,
) -> Result<Digestion, Error> {
    let p = params()?;
    let v = &p.validity;
    within(
        kelvin,
        v.digestion_min_k,
        v.digestion_max_k,
        "digestion temperature",
    )?;
    within(seconds, 1.0, v.digestion_max_s, "digestion time")?;
    let mut solid = Inv::from_lot(ore)?;
    if solid.0.keys().any(|s| !s.is_solid()) || solid.0.is_empty() {
        return Err(Error::Input("the charge is a dry ore"));
    }
    let mut wet = Inv::liquor(liquor)?;
    let water_kg = wet.water_kg(e)?;
    if water_kg <= 0.0 {
        return Err(Error::Input("the liquor has no water"));
    }
    within(
        wet.caustic_mol() / water_kg,
        v.caustic_min_molal,
        v.caustic_max_molal,
        "strength of the caustic liquor",
    )?;
    let sensible = (kelvin - ROOM_K)
        * (p.heat.liquor_j_per_kg_k * wet.mass_kg(e)?
            + p.heat.solid_j_per_kg_k * solid.mass_kg(e)?);
    let ratio_start = wet.ratio();

    // 3 Al2Si2O5(OH)4 + 8 NaOH -> Na8Al6Si6O24(OH)2.2H2O + 7 H2O.
    let clay = solid.get(Sp::Kaolinite);
    let silicate = (extent(p.kinetics.kaolinite, kelvin, seconds) * clay / 3.0)
        .min(wet.get(Sp::Hydroxide) / 8.0);
    solid.add(Sp::Kaolinite, -3.0 * silicate);
    solid.add(Sp::Dsp, silicate);
    wet.add(Sp::Hydroxide, -8.0 * silicate);
    wet.add(Sp::Na, -8.0 * silicate);
    wet.add(Sp::Water, 7.0 * silicate);

    // Al(OH)3 + OH- -> Al(OH)4-;  AlO(OH) + OH- + H2O -> Al(OH)4-.
    let ratio_saturation = saturation_ratio(kelvin)?;
    let (gibbsite, boehmite) = (solid.get(Sp::Gibbsite), solid.get(Sp::Boehmite));
    let mut g = gibbsite * extent(p.kinetics.gibbsite, kelvin, seconds);
    let mut b = boehmite * extent(p.kinetics.boehmite, kelvin, seconds);
    let room = (ratio_saturation * wet.caustic_mol() - wet.get(Sp::Aluminate)).max(0.0);
    if g + b > room {
        let share = room / (g + b);
        g *= share;
        b *= share;
    }
    solid.add(Sp::Gibbsite, -g);
    solid.add(Sp::Boehmite, -b);
    wet.add(Sp::Hydroxide, -(g + b));
    wet.add(Sp::Water, -b);
    wet.add(Sp::Aluminate, g + b);

    let h = &p.enthalpy;
    let heat_gibbsite = h.aluminate_j - h.gibbsite_j - h.hydroxide_j;
    let heat_boehmite = h.aluminate_j - h.boehmite_j - h.water_liquid_j - h.hydroxide_j;
    let share = |done: f64, of: f64| if of > 0.0 { done / of } else { 0.0 };
    Ok(Digestion {
        liquor: wet.lot(LIQUOR, ""),
        residue: solid.lot(RED_MUD, &ore.origin),
        report: DigestReport {
            temperature_k: kelvin,
            seconds,
            gibbsite_dissolved: share(g, gibbsite),
            boehmite_dissolved: share(b, boehmite),
            clay_reacted: share(3.0 * silicate, clay),
            ratio_start,
            ratio_end: wet.ratio(),
            ratio_saturation,
            soda_in_silicate_mol: 8.0 * silicate,
            heat_j: sensible + g * heat_gibbsite + b * heat_boehmite,
        },
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Washing {
    /// The clear liquor and the washings together.
    pub liquor: Lot,
    /// The washed mud with the liquor it holds.
    pub mud: Lot,
    pub wash_water_kg: f64,
    /// Caustic leaving with the mud, mol.
    pub caustic_lost_mol: f64,
}

/// The share of the held solutes still in the mud after `stages` washings.
pub fn held_share(stages: u8) -> Result<f64, Error> {
    let e = params()?.mud.wash_water_per_held;
    Ok((1.0 / (1.0 + e)).powi(i32::from(stages)))
}

/// Settle the mud out of the liquor and wash it `stages` times with fresh water.
pub fn separate_and_wash(
    liquor: &Lot,
    residue: &Lot,
    stages: u8,
    e: &ElementTable,
) -> Result<Washing, Error> {
    let p = params()?;
    if stages > p.validity.wash_stages_max {
        return Err(Error::Range("number of washings"));
    }
    let wet = Inv::liquor(liquor)?;
    let solid = Inv::from_lot(residue)?;
    if solid.0.keys().any(|s| !s.is_solid()) {
        return Err(Error::Input("the residue is the settled solids"));
    }
    let water_kg = wet.water_kg(e)?;
    if water_kg <= 0.0 {
        return Err(Error::Input("the liquor has no water"));
    }
    let held_kg = (p.mud.held_water_per_kg_solid * solid.mass_kg(e)?).min(water_kg);
    let held = held_kg / water_kg;
    let stays = held * held_share(stages)?;
    let wash_kg = f64::from(stages) * p.mud.wash_water_per_held * held_kg;
    let mut mud = solid;
    let mut clear = Inv::default();
    for (sp, mol) in &wet.0 {
        if *sp == Sp::Water {
            continue;
        }
        mud.add(*sp, mol * stays);
        clear.add(*sp, mol * (1.0 - stays));
    }
    let water_mol = wet.get(Sp::Water);
    let kg_per_mol = Sp::Water.kg_per_mol(e)?;
    mud.add(Sp::Water, water_mol * held);
    clear.add(Sp::Water, water_mol * (1.0 - held) + wash_kg / kg_per_mol);
    let caustic_lost_mol = mud.caustic_mol();
    Ok(Washing {
        liquor: clear.lot(LIQUOR, ""),
        mud: mud.lot(RED_MUD, &residue.origin),
        wash_water_kg: wash_kg,
        caustic_lost_mol,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrecipitationReport {
    pub temperature_k: f64,
    pub seconds: f64,
    pub ratio_start: f64,
    pub ratio_end: f64,
    pub ratio_saturation: f64,
    /// Hydrate gained on the seed, mol.
    pub precipitated_mol: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Precipitation {
    pub liquor: Lot,
    /// The seed and what grew on it.
    pub hydrate: Lot,
    pub report: PrecipitationReport,
}

/// Stir `liquor` with the `seed` hydrate at `kelvin` for `seconds`. Without seed nothing
/// precipitates in these times; a liquor under saturation leaves the seed as it is
/// [simplification: the seed does not dissolve].
pub fn precipitate(
    liquor: &Lot,
    seed: Option<&Lot>,
    kelvin: f64,
    seconds: f64,
    e: &ElementTable,
) -> Result<Precipitation, Error> {
    let p = params()?;
    let v = &p.validity;
    within(
        kelvin,
        v.precipitation_min_k,
        v.precipitation_max_k,
        "precipitation temperature",
    )?;
    within(seconds, 1.0, v.precipitation_max_s, "precipitation time")?;
    let mut wet = Inv::liquor(liquor)?;
    let water_kg = wet.water_kg(e)?;
    if water_kg <= 0.0 {
        return Err(Error::Input("the liquor has no water"));
    }
    let mut hydrate = match seed {
        Some(lot) => Inv::from_lot(lot)?,
        None => Inv::default(),
    };
    if hydrate.0.keys().any(|s| *s != Sp::Gibbsite) {
        return Err(Error::Input("the seed is aluminium hydrate"));
    }
    let seed_per_kg = hydrate.mass_kg(e)? / water_kg;
    let ratio_start = wet.ratio();
    let ratio_saturation = saturation_ratio(kelvin)?;
    let done = extent(
        p.kinetics.precipitation,
        kelvin,
        seconds * seed_per_kg / p.kinetics.reference_seed,
    );
    let precipitated =
        ((ratio_start - ratio_saturation).max(0.0) * done * wet.caustic_mol()).max(0.0);
    wet.add(Sp::Aluminate, -precipitated);
    wet.add(Sp::Hydroxide, precipitated);
    hydrate.add(Sp::Gibbsite, precipitated);
    Ok(Precipitation {
        liquor: wet.lot(LIQUOR, ""),
        hydrate: hydrate.lot(HYDRATE, ""),
        report: PrecipitationReport {
            temperature_k: kelvin,
            seconds,
            ratio_start,
            ratio_end: wet.ratio(),
            ratio_saturation,
            precipitated_mol: precipitated,
        },
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Calcination {
    /// Alumina, with the hydrate the heat did not reach.
    pub alumina: Lot,
    pub vapour: Lot,
    /// Share of the hydrate burnt.
    pub converted: f64,
    /// Heat taken in from room temperature to the products at the kiln's temperature, J.
    pub heat_j: f64,
}

/// Enthalpy of corundum and of steam at `kelvin`, J/mol (USGS B2131 rows).
fn hot(kelvin: f64) -> Result<(f64, f64), Error> {
    use std::sync::OnceLock;
    static T: OnceLock<Result<Thermochemistry, crate::metallurgy::Error>> = OnceLock::new();
    let t = T
        .get_or_init(Thermochemistry::builtin)
        .as_ref()
        .map_err(|e| Error::Data(e.to_string()))?;
    Ok((
        t.at(Species::Corundum, kelvin)?.enthalpy_j_per_mol,
        t.at(Species::Steam, kelvin)?.enthalpy_j_per_mol,
    ))
}

/// Burn a hydrate (or boehmite) at `kelvin` for `seconds`:
/// `2 Al(OH)3 -> Al2O3 + 3 H2O`, `2 AlO(OH) -> Al2O3 + H2O`.
pub fn calcine(
    hydrate: &Lot,
    kelvin: f64,
    seconds: f64,
    e: &ElementTable,
) -> Result<Calcination, Error> {
    let p = params()?;
    let v = &p.validity;
    within(
        kelvin,
        v.calcination_min_k,
        v.calcination_max_k,
        "calcination temperature",
    )?;
    within(seconds, 1.0, v.calcination_max_s, "calcination time")?;
    let mut inv = Inv::from_lot(hydrate)?;
    if inv
        .0
        .keys()
        .any(|s| !matches!(s, Sp::Gibbsite | Sp::Boehmite | Sp::Alumina | Sp::Water))
    {
        return Err(Error::Input("the kiln takes aluminium hydrate"));
    }
    let mut converted = extent(p.kinetics.calcination, kelvin, seconds);
    if converted > 1.0 - 1e-9 {
        converted = 1.0;
    }
    let (gibbsite, boehmite) = (inv.get(Sp::Gibbsite), inv.get(Sp::Boehmite));
    let (g, b) = (gibbsite * converted, boehmite * converted);
    let free = inv.0.remove(&Sp::Water).unwrap_or(0.0);
    inv.add(Sp::Gibbsite, -g);
    inv.add(Sp::Boehmite, -b);
    inv.add(Sp::Alumina, (g + b) / 2.0);
    let mut vapour = Inv::default();
    vapour.add(Sp::Vapour, 1.5 * g + 0.5 * b + free);

    let h = &p.enthalpy;
    let (alumina_hot, steam_hot) = hot(kelvin)?;
    let heat_gibbsite = alumina_hot / 2.0 + 1.5 * steam_hot - h.gibbsite_j;
    let heat_boehmite = alumina_hot / 2.0 + 0.5 * steam_hot - h.boehmite_j;
    let heat_water = steam_hot - h.water_liquid_j;
    let unburnt = inv.mass_kg(e)? - (g + b) / 2.0 * Sp::Alumina.kg_per_mol(e)?;
    let warm = p.heat.solid_j_per_kg_k * unburnt.max(0.0) * (kelvin - ROOM_K);
    Ok(Calcination {
        alumina: inv.lot(ALUMINA, ""),
        vapour: vapour.lot("material.steam", ""),
        converted,
        heat_j: g * heat_gibbsite + b * heat_boehmite + free * heat_water + warm,
    })
}

/// What the assay of an ore or a mud reports, mass fractions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolidAssay {
    /// All the aluminium, as Al2O3.
    pub alumina: f64,
    /// The silica of the clay (which the caustic takes up), as SiO2.
    pub reactive_silica: f64,
    /// Iron, as Fe2O3.
    pub iron_oxide: f64,
}

pub fn assay_solid(lot: &Lot, e: &ElementTable) -> Result<SolidAssay, Error> {
    let inv = Inv::from_lot(lot)?;
    let total = inv.mass_kg(e)?;
    if total <= 0.0 {
        return Err(Error::Input("an empty sample"));
    }
    let al = lot.element_mol(e)?.get("Al").copied().unwrap_or_default();
    Ok(SolidAssay {
        alumina: al / 2.0 * Sp::Alumina.kg_per_mol(e)? / total,
        reactive_silica: 2.0 * inv.get(Sp::Kaolinite) * Sp::Quartz.kg_per_mol(e)? / total,
        iron_oxide: inv.get(Sp::Hematite) * Sp::Hematite.kg_per_mol(e)? / total,
    })
}

/// What the titration of a liquor reports.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LiquorAssay {
    /// Caustic soda (free and as aluminate), mol per kg of water.
    pub caustic_molal: f64,
    /// Al/Na of that caustic, mol per mol.
    pub ratio: f64,
}

pub fn assay_liquor(lot: &Lot, e: &ElementTable) -> Result<LiquorAssay, Error> {
    let inv = Inv::liquor(lot)?;
    let water = inv.water_kg(e)?;
    if water <= 0.0 {
        return Err(Error::Input("an empty sample"));
    }
    Ok(LiquorAssay {
        caustic_molal: inv.caustic_mol() / water,
        ratio: inv.ratio(),
    })
}
