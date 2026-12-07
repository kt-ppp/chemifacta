//! ELEC4e: hydrofluoric acid, synthetic cryolite and aluminium fluoride
//! (docs/process/ELEC4-5.md).
//!
//! - [`generate`]: fluorspar heated with strong sulphuric acid gives hydrogen fluoride and leaves
//!   calcium sulfate; the spar's silica takes some of the fluorine as SiF4.
//! - [`absorb`]: water takes up the hydrogen fluoride; the rest goes up the vent.
//! - [`precipitate_cryolite`]: calcined alumina and soda ash in hydrofluoric acid give cryolite
//!   (Deville's way), filtered, washed and dried.
//! - [`fluorinate`]: hydrogen fluoride over hot alumina gives aluminium fluoride (Brunner's way)
//!   up to the equilibrium with the steam, which hot steam drives back.
//!
//! Every step keeps every element. Enthalpies and Gibbs energies are NBS values; the rates,
//! solubilities and efficiencies are provisional.
//!
//! Hydrogen fluoride is dangerous; the bench and the works say so by key.

pub mod params;
pub mod species;
pub mod works;

use serde::{Deserialize, Serialize};

use crate::{
    bayer::{extent, params::Rate},
    element::ElementTable,
    metallurgy::lot::Lot,
};
use params::params;
use species::{Inv, Sp};

pub const FLUORSPAR: &str = "material.acid_grade_fluorspar";
pub const ACID: &str = "material.hydrofluoric_acid";
pub const RESIDUE: &str = "material.fluoride_residue";
pub const LIQUOR: &str = "material.fluoride_liquor";
pub const GAS: &str = "material.fluoride_gas";
pub const CRYOLITE: &str = crate::electro::aluminium::species::CRYOLITE_POWDER;
pub const ALUMINIUM_FLUORIDE: &str = crate::electro::aluminium::species::ALF3_POWDER;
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
            Self::Material => write!(f, "a material outside the fluoride model"),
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

fn within(x: f64, low: f64, high: f64, what: &'static str) -> Result<(), Error> {
    if x.is_finite() && x >= low && x <= high {
        Ok(())
    } else {
        Err(Error::Range(what))
    }
}

fn times(rate: Rate, kelvin: f64, seconds: f64) -> f64 {
    extent(rate, kelvin, seconds)
}

/// The merchants' acid-grade fluorspar.
pub fn fluorspar(kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    if !(kg.is_finite() && kg > 0.0) {
        return Err(Error::Input("an amount must be positive"));
    }
    let f = &params()?.fluorspar;
    let mut inv = Inv::default();
    for (sp, share) in [
        (Sp::Fluorite, 1.0 - f.silica - f.calcite),
        (Sp::Quartz, f.silica),
        (Sp::Calcite, f.calcite),
    ] {
        inv.add(sp, kg * share / sp.kg_per_mol(e)?);
    }
    Ok(inv.lot(FLUORSPAR, ""))
}

/// Sulphuric acid of `strength` (mass fraction of H2SO4).
pub fn sulfuric_acid(kg: f64, strength: f64, e: &ElementTable) -> Result<Lot, Error> {
    if !(kg.is_finite() && kg > 0.0 && strength > 0.0 && strength <= 1.0) {
        return Err(Error::Input("an amount must be positive"));
    }
    let mut inv = Inv::default();
    inv.add(
        Sp::SulfuricAcid,
        kg * strength / Sp::SulfuricAcid.kg_per_mol(e)?,
    );
    inv.add(Sp::Water, kg * (1.0 - strength) / Sp::Water.kg_per_mol(e)?);
    Ok(inv.lot("material.sulfuric_acid", ""))
}

/// Mass fraction of H2SO4 in an acid.
pub fn acid_strength(acid: &Lot, e: &ElementTable) -> Result<f64, Error> {
    let inv = Inv::from_lot(acid)?;
    let total = inv.mass_kg(e)?;
    if total <= 0.0 {
        return Err(Error::Input("an empty sample"));
    }
    Ok(inv.kg_of(Sp::SulfuricAcid, e)? / total)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerationReport {
    pub temperature_k: f64,
    pub seconds: f64,
    /// Share of the fluorite decomposed.
    pub decomposed: f64,
    /// Hydrogen fluoride leaving with the gas, mol.
    pub hydrogen_fluoride_mol: f64,
    /// Fluorine the silica took, mol of SiF4.
    pub silicon_tetrafluoride_mol: f64,
    /// Heat of the reactions at 298 K (positive: taken up), J.
    pub reaction_j: f64,
    /// Heat of the fire, J.
    pub fuel_j: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Generation {
    /// HF, SiF4, steam and CO2.
    pub gas: Lot,
    /// Calcium sulfate with the spar left over and the excess acid.
    pub residue: Lot,
    pub report: GenerationReport,
}

/// Heat `spar` with `acid` in the retort. The water goes off with the gas [simplification].
pub fn generate(
    spar: &Lot,
    acid: &Lot,
    kelvin: f64,
    seconds: f64,
    e: &ElementTable,
) -> Result<Generation, Error> {
    let p = params()?;
    let v = &p.validity;
    within(
        kelvin,
        v.generator_min_k,
        v.generator_max_k,
        "temperature of the retort",
    )?;
    within(seconds, v.minimum_s, v.maximum_s, "time in the retort")?;
    let mut solid = Inv::from_lot(spar)?;
    if solid
        .mol
        .keys()
        .any(|s| !matches!(s, Sp::Fluorite | Sp::Quartz | Sp::Calcite))
        || solid.get(Sp::Fluorite) <= 0.0
    {
        return Err(Error::Input("the retort is charged with fluorspar"));
    }
    let mut liquid = Inv::from_lot(acid)?;
    if liquid
        .mol
        .keys()
        .any(|s| !matches!(s, Sp::SulfuricAcid | Sp::Water))
    {
        return Err(Error::Input("the retort takes sulphuric acid"));
    }
    // Strength of the acid itself (its unnamed impurities aside).
    let named = liquid.kg_of(Sp::SulfuricAcid, e)? + liquid.kg_of(Sp::Water, e)?;
    if !(named > 0.0 && liquid.kg_of(Sp::SulfuricAcid, e)? / named >= v.acid_min - 1e-9) {
        return Err(Error::Range("strength of the sulphuric acid"));
    }
    let sensible = (kelvin - ROOM_K)
        * (p.heat.solid_j_per_kg_k * solid.mass_kg(e)?
            + p.heat.acid_j_per_kg_k * liquid.mass_kg(e)?);
    let solid_kg = solid.mass_kg(e)?;
    let free_water = liquid.take(Sp::Water);
    let mut h2so4 = liquid.take(Sp::SulfuricAcid);
    let h = &p.enthalpy;
    let mut gas = Inv::default();

    // CaCO3 + H2SO4 -> CaSO4 + CO2 + H2O (at once).
    let carbonate = solid.get(Sp::Calcite).min(h2so4);
    h2so4 -= carbonate;
    solid.add(Sp::Calcite, -carbonate);
    solid.add(Sp::Anhydrite, carbonate);
    gas.add(Sp::CarbonDioxide, carbonate);
    let mut water = carbonate;

    // CaF2 + H2SO4 -> CaSO4 + 2 HF.
    let spar_mol = solid.get(Sp::Fluorite);
    let reacted = (spar_mol * times(p.kinetics.generation, kelvin, seconds)).min(h2so4);
    h2so4 -= reacted;
    solid.add(Sp::Fluorite, -reacted);
    solid.add(Sp::Anhydrite, reacted);
    let mut hf = 2.0 * reacted;

    // SiO2 + 4 HF -> SiF4 + 2 H2O.
    let silica = solid.get(Sp::Quartz).min(hf / 4.0);
    solid.add(Sp::Quartz, -silica);
    hf -= 4.0 * silica;
    water += 2.0 * silica;
    gas.add(Sp::SiliconTetrafluoride, silica);
    gas.add(Sp::HydrogenFluoride, hf);
    gas.add(Sp::Steam, water + free_water);

    let reaction_j = carbonate
        * (h.anhydrite_j + h.carbon_dioxide_j + h.water_gas_j
            - h.calcite_j
            - h.sulfuric_acid_liquid_j)
        + reacted
            * (h.anhydrite_j + 2.0 * h.hydrogen_fluoride_gas_j
                - h.fluorite_j
                - h.sulfuric_acid_liquid_j)
        + silica
            * (h.silicon_tetrafluoride_j + 2.0 * h.water_gas_j
                - h.silica_j
                - 4.0 * h.hydrogen_fluoride_gas_j);
    let boiling = free_water * (h.water_gas_j - h.water_liquid_j);
    let heat = sensible + reaction_j + boiling;
    let fuel_j =
        heat.max(0.0) / p.heat.furnace_efficiency + p.heat.hold_w_per_kg * solid_kg * seconds;

    let mut residue = solid;
    residue.add(Sp::SulfuricAcid, h2so4);
    for (record, kg) in liquid.other {
        *residue.other.entry(record).or_default() += kg;
    }
    Ok(Generation {
        gas: gas.lot(GAS, ""),
        residue: residue.lot(RESIDUE, &spar.origin),
        report: GenerationReport {
            temperature_k: kelvin,
            seconds,
            decomposed: reacted / spar_mol,
            hydrogen_fluoride_mol: hf,
            silicon_tetrafluoride_mol: silica,
            reaction_j,
            fuel_j,
        },
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Absorption {
    pub acid: Lot,
    /// What the water did not take.
    pub vent: Lot,
    /// Mass fraction of HF in the acid.
    pub strength: f64,
}

/// Lead the retort's gas through `water`. The SiF4 and CO2 pass on [simplification: in water SiF4
/// would partly hydrolyse].
pub fn absorb(gas: &Lot, water: &Lot, e: &ElementTable) -> Result<Absorption, Error> {
    let p = params()?;
    let mut g = Inv::from_lot(gas)?;
    if !g.only(&[
        Sp::HydrogenFluoride,
        Sp::SiliconTetrafluoride,
        Sp::Steam,
        Sp::CarbonDioxide,
    ]) {
        return Err(Error::Input("the absorber takes the retort's gas"));
    }
    let mut liquid = Inv::from_lot(water)?;
    if liquid
        .mol
        .keys()
        .any(|s| !matches!(s, Sp::Water | Sp::HydrofluoricAcid))
        || liquid.get(Sp::Water) <= 0.0
    {
        return Err(Error::Input("the absorber is filled with water"));
    }
    let hf = g.take(Sp::HydrogenFluoride);
    let taken = hf * p.process.absorber_efficiency;
    liquid.add(Sp::HydrofluoricAcid, taken);
    liquid.add(Sp::Water, g.take(Sp::Steam));
    g.add(Sp::HydrogenFluoride, hf - taken);
    let strength = liquid.kg_of(Sp::HydrofluoricAcid, e)? / liquid.mass_kg(e)?;
    if strength > p.validity.product_acid_max {
        return Err(Error::Range("the acid would be stronger than the model's"));
    }
    Ok(Absorption {
        acid: liquid.lot(ACID, ""),
        vent: g.lot(GAS, ""),
        strength,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrecipitationReport {
    /// Cryolite in the dried product, mol, and the share of the product's mass.
    pub cryolite_mol: f64,
    pub cryolite_fraction: f64,
    /// Share of the acid's fluorine that ends in the product.
    pub fluorine_recovered: f64,
    /// Heat to dry the cake, J.
    pub drying_j: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Precipitation {
    /// The dried cryolite, with the alumina the acid did not dissolve.
    pub cryolite: Lot,
    /// Mother liquor and washings.
    pub liquor: Lot,
    /// Carbon dioxide and the dryer's steam.
    pub gas: Lot,
    /// Wash water taken from the tap, kg.
    pub wash_water_kg: f64,
    pub report: PrecipitationReport,
}

/// `Al2O3 + 3 Na2CO3 + 12 HF -> 2 Na3AlF6 + 3 CO2 + 6 H2O` in the acid, then filter, wash, dry.
/// What soda is left over meets what acid is left over as sodium fluoride in the liquor.
pub fn precipitate_cryolite(
    acid: &Lot,
    alumina: &Lot,
    soda: &Lot,
    e: &ElementTable,
) -> Result<Precipitation, Error> {
    let p = params()?;
    let mut wet = Inv::from_lot(acid)?;
    if wet
        .mol
        .keys()
        .any(|s| !matches!(s, Sp::Water | Sp::HydrofluoricAcid))
        || wet.get(Sp::HydrofluoricAcid) <= 0.0
        || wet.get(Sp::Water) <= 0.0
    {
        return Err(Error::Input("the vat holds hydrofluoric acid"));
    }
    let strength = wet.kg_of(Sp::HydrofluoricAcid, e)? / wet.mass_kg(e)?;
    if strength > p.validity.product_acid_max + 1e-9 {
        return Err(Error::Range("strength of the hydrofluoric acid"));
    }
    let mut al = Inv::from_lot(alumina)?;
    if !al.only(&[Sp::Alumina]) {
        return Err(Error::Input("the charge is calcined alumina"));
    }
    let mut na = Inv::from_lot(soda)?;
    if na.mol.keys().any(|s| !matches!(s, Sp::SodaAsh | Sp::Water)) || na.get(Sp::SodaAsh) <= 0.0 {
        return Err(Error::Input("the charge is soda ash"));
    }
    let fluorine = wet.get(Sp::HydrofluoricAcid);
    wet.add(Sp::Water, na.take(Sp::Water));
    for (record, kg) in std::mem::take(&mut na.other) {
        *wet.other.entry(record).or_default() += kg;
    }

    let alumina_mol = al.get(Sp::Alumina);
    let soda_mol = na.get(Sp::SodaAsh);
    let mut hf = wet.take(Sp::HydrofluoricAcid);
    let x = (alumina_mol * p.process.alumina_dissolved)
        .min(soda_mol / 3.0)
        .min(hf / 12.0);
    al.add(Sp::Alumina, -x);
    hf -= 12.0 * x;
    let mut soda_left = soda_mol - 3.0 * x;
    let cryolite = 2.0 * x;
    let mut water = 6.0 * x;
    let mut co2 = 3.0 * x;
    // Na2CO3 + 2 HF -> 2 NaF + CO2 + H2O.
    let y = soda_left.min(hf / 2.0).max(0.0);
    soda_left -= y;
    hf -= 2.0 * y;
    water += y;
    co2 += y;
    let sodium_fluoride = 2.0 * y;

    wet.add(Sp::Water, water);
    let water_kg = wet.kg_of(Sp::Water, e)?;
    let dissolved =
        (p.process.cryolite_solubility * water_kg / Sp::Cryolite.kg_per_mol(e)?).min(cryolite);
    wet.add(Sp::CryoliteDissolved, dissolved);
    wet.add(Sp::SodiumFluorideDissolved, sodium_fluoride);
    wet.add(Sp::SodaDissolved, soda_left.max(0.0));
    wet.add(Sp::HydrofluoricAcid, hf.max(0.0));

    let mut product = Inv::default();
    product.add(Sp::Cryolite, cryolite - dissolved);
    product.add(Sp::Alumina, al.get(Sp::Alumina));
    let product_kg = product.mass_kg(e)?;
    if product_kg <= 0.0 {
        return Err(Error::Input("nothing settles from so little"));
    }
    let wash_water_kg = p.process.wash_water_per_kg * product_kg;
    wet.add(Sp::Water, wash_water_kg / Sp::Water.kg_per_mol(e)?);
    if sodium_fluoride * Sp::SodiumFluorideDissolved.kg_per_mol(e)?
        > p.process.sodium_fluoride_solubility * wet.kg_of(Sp::Water, e)?
    {
        return Err(Error::Range(
            "sodium fluoride would settle with the cryolite",
        ));
    }
    let moisture =
        (p.process.cake_moisture * product_kg / Sp::Water.kg_per_mol(e)?).min(wet.get(Sp::Water));
    wet.add(Sp::Water, -moisture);
    let mut gas = Inv::default();
    gas.add(Sp::CarbonDioxide, co2);
    gas.add(Sp::Steam, moisture);
    let drying_j = moisture * Sp::Water.kg_per_mol(e)? * p.heat.water_latent_j_per_kg;
    let fraction = product.kg_of(Sp::Cryolite, e)? / product_kg;
    Ok(Precipitation {
        cryolite: product.lot(CRYOLITE, ""),
        liquor: wet.lot(LIQUOR, ""),
        gas: gas.lot(GAS, ""),
        wash_water_kg,
        report: PrecipitationReport {
            cryolite_mol: cryolite - dissolved,
            cryolite_fraction: fraction,
            fluorine_recovered: 6.0 * (cryolite - dissolved) / fluorine,
            drying_j,
        },
    })
}

/// Gibbs energy of `Al2O3 + 6 HF(g) -> 2 AlF3 + 3 H2O(g)` at `kelvin`, J
/// [estimate: enthalpy and entropy of 298 K].
pub fn fluorination_gibbs_j(kelvin: f64) -> Result<f64, Error> {
    let h = &params()?.enthalpy;
    let dh = fluorination_enthalpy_j()?;
    let dg = 2.0 * h.aluminium_fluoride_g_j + 3.0 * h.water_gas_g_j
        - h.alumina_g_j
        - 6.0 * h.hydrogen_fluoride_gas_g_j;
    let ds = (dh - dg) / ROOM_K;
    Ok(dh - kelvin * ds)
}

fn fluorination_enthalpy_j() -> Result<f64, Error> {
    let h = &params()?.enthalpy;
    Ok(2.0 * h.aluminium_fluoride_j + 3.0 * h.water_gas_j
        - h.alumina_j
        - 6.0 * h.hydrogen_fluoride_gas_j)
}

/// The turns of `Al2O3 + 6 HF <-> 2 AlF3 + 3 H2O` (negative: backwards) at which the gas, at
/// 1 bar, is in equilibrium with the two solids; limited by what is there.
fn equilibrium_turns(
    alumina: f64,
    aluminium_fluoride: f64,
    hf: f64,
    steam: f64,
    inert: f64,
    kelvin: f64,
) -> Result<f64, Error> {
    let ln_k = -fluorination_gibbs_j(kelvin)? / (GAS_CONSTANT * kelvin);
    let low = -(aluminium_fluoride / 2.0).min(steam / 3.0);
    let high = alumina.min(hf / 6.0);
    // ln Q rises with the turns: +inf when the HF is used up, -inf without steam.
    let ln_q = |x: f64| {
        let n = hf + steam + inert - 3.0 * x;
        let h = ((hf - 6.0 * x) / n).max(0.0);
        let w = ((steam + 3.0 * x) / n).max(0.0);
        3.0 * w.ln() - 6.0 * h.ln()
    };
    let (mut a, mut b) = (low, high);
    for _ in 0..200 {
        let mid = 0.5 * (a + b);
        if ln_q(mid) < ln_k {
            a = mid;
        } else {
            b = mid;
        }
    }
    Ok(0.5 * (a + b))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FluorinationReport {
    pub temperature_k: f64,
    pub seconds: f64,
    /// Share of the aluminium that ends as fluoride.
    pub converted: f64,
    /// The share the equilibrium with this gas would allow.
    pub equilibrium_share: f64,
    /// Heat of the reaction at 298 K (negative: given off), J.
    pub reaction_j: f64,
    /// Heat of the fire, J.
    pub fuel_j: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fluorination {
    /// Aluminium fluoride with the alumina left over.
    pub solid: Lot,
    /// The gas leaving the tube.
    pub gas: Lot,
    pub report: FluorinationReport,
}

/// Pass `gas` (HF, with whatever steam it carries) over hot `solid` (alumina or a part-made
/// fluoride) at `kelvin` for `seconds`. The gas is met as one batch [simplification].
pub fn fluorinate(
    solid: &Lot,
    gas: &Lot,
    kelvin: f64,
    seconds: f64,
    e: &ElementTable,
) -> Result<Fluorination, Error> {
    let p = params()?;
    let v = &p.validity;
    within(
        kelvin,
        v.tube_min_k,
        v.tube_max_k,
        "temperature of the tube",
    )?;
    within(seconds, v.minimum_s, v.maximum_s, "time in the tube")?;
    let mut s = Inv::from_lot(solid)?;
    if !s.only(&[Sp::Alumina, Sp::AluminiumFluoride]) {
        return Err(Error::Input("the boat holds alumina"));
    }
    let mut g = Inv::from_lot(gas)?;
    if !g.only(&[
        Sp::HydrogenFluoride,
        Sp::SiliconTetrafluoride,
        Sp::Steam,
        Sp::CarbonDioxide,
    ]) {
        return Err(Error::Input("the tube takes hydrogen fluoride and steam"));
    }
    let (alumina, fluoride) = (s.get(Sp::Alumina), s.get(Sp::AluminiumFluoride));
    let aluminium = 2.0 * alumina + fluoride;
    let (hf, steam) = (g.get(Sp::HydrogenFluoride), g.get(Sp::Steam));
    if aluminium <= 0.0 || hf + steam <= 0.0 {
        return Err(Error::Input("the tube needs a charge and a gas"));
    }
    let inert = g.get(Sp::SiliconTetrafluoride) + g.get(Sp::CarbonDioxide);
    let sensible = (kelvin - ROOM_K)
        * (p.heat.solid_j_per_kg_k * s.mass_kg(e)? + p.heat.gas_j_per_kg_k * g.mass_kg(e)?);
    let solid_kg = s.mass_kg(e)?;
    let full = equilibrium_turns(alumina, fluoride, hf, steam, inert, kelvin)?;
    let turns = full * times(p.kinetics.fluorination, kelvin, seconds);
    s.add(Sp::Alumina, -turns);
    s.add(Sp::AluminiumFluoride, 2.0 * turns);
    g.add(Sp::HydrogenFluoride, -6.0 * turns);
    g.add(Sp::Steam, 3.0 * turns);
    for x in s.mol.values_mut().chain(g.mol.values_mut()) {
        // Rounding at a used-up reactant.
        if *x < 0.0 && *x > -1e-9 {
            *x = 0.0;
        }
    }
    Ok(Fluorination {
        solid: s.lot(ALUMINIUM_FLUORIDE, &solid.origin),
        gas: g.lot(GAS, ""),
        report: FluorinationReport {
            temperature_k: kelvin,
            seconds,
            converted: s.get(Sp::AluminiumFluoride) / aluminium,
            equilibrium_share: (fluoride + 2.0 * full) / aluminium,
            reaction_j: turns * fluorination_enthalpy_j()?,
            fuel_j: sensible / p.heat.furnace_efficiency
                + p.heat.hold_w_per_kg * solid_kg * seconds,
        },
    })
}

/// What the analysis of a fluoride product reports, mass fractions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolidAssay {
    pub cryolite: f64,
    pub aluminium_fluoride: f64,
    pub alumina: f64,
}

pub fn assay_solid(lot: &Lot, e: &ElementTable) -> Result<SolidAssay, Error> {
    let inv = Inv::from_lot(lot)?;
    let total = inv.mass_kg(e)?;
    if total <= 0.0 {
        return Err(Error::Input("an empty sample"));
    }
    Ok(SolidAssay {
        cryolite: inv.kg_of(Sp::Cryolite, e)? / total,
        aluminium_fluoride: inv.kg_of(Sp::AluminiumFluoride, e)? / total,
        alumina: inv.kg_of(Sp::Alumina, e)? / total,
    })
}

/// Mass fraction of HF in a hydrofluoric acid.
pub fn assay_acid(lot: &Lot, e: &ElementTable) -> Result<f64, Error> {
    let inv = Inv::from_lot(lot)?;
    let total = inv.mass_kg(e)?;
    if total <= 0.0 {
        return Err(Error::Input("an empty sample"));
    }
    Ok(inv.kg_of(Sp::HydrofluoricAcid, e)? / total)
}

/// What a lot of this process looks like (keys only; no screen text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FluorideAppearance {
    /// Greenish or purple crystalline grains.
    Fluorspar,
    /// A colourless oily liquid.
    SulfuricAcid,
    /// A colourless fuming liquid in a lead or wax bottle.
    HydrofluoricAcid,
    /// A grey-white pasty cake in the retort.
    Residue,
    /// A cloudy liquor.
    Liquor,
    /// White powder of cryolite.
    Cryolite,
    /// White powder of aluminium fluoride.
    AluminiumFluoride,
}

pub fn view_lot(lot: &Lot) -> Option<FluorideAppearance> {
    Some(match lot.material.as_str() {
        FLUORSPAR => FluorideAppearance::Fluorspar,
        "material.sulfuric_acid" => FluorideAppearance::SulfuricAcid,
        ACID => FluorideAppearance::HydrofluoricAcid,
        RESIDUE => FluorideAppearance::Residue,
        LIQUOR => FluorideAppearance::Liquor,
        CRYOLITE => FluorideAppearance::Cryolite,
        ALUMINIUM_FLUORIDE => FluorideAppearance::AluminiumFluoride,
        _ => return None,
    })
}
