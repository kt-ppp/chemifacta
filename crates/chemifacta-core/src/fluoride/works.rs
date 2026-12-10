//! A day of the fluoride works: boil the sulphuric acid strong, decompose fluorspar with it, and
//! either take the hydrogen fluoride into water and precipitate cryolite, or lead the hot gas over
//! alumina for aluminium fluoride (the tube's exit gas is scrubbed with water).

use super::{
    Error, GAS, absorb, acid_strength, fluorinate, fluorspar, generate,
    params::params,
    precipitate_cryolite,
    species::{Inv, Sp},
    sulfuric_acid,
};
use crate::{
    element::ElementTable,
    metallurgy::lot::Lot,
    works_bridge::{Output, Waste},
};

/// The warehouse items.
pub const CRYOLITE_ITEM: &str = "cryolite";
pub const ALUMINIUM_FLUORIDE_ITEM: &str = "aluminium_fluoride";
/// The merchants' chemicals (codes of `data/economy/fermentation-works.toml`).
pub const FLUORSPAR_CODE: &str = "fluorspar";
pub const RESIDUE_PORT: &str = "fluoride-residue";
pub const LIQUOR_PORT: &str = "fluoride-liquor";
pub const VENT_PORT: &str = "fluoride-vent";
pub const VAPOUR_PORT: &str = "fluoride-vapour";
/// ENV2: the retort gas that leaked before the absorber.
pub const LEAK_PORT: &str = "fluoride-leak";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    Cryolite,
    AluminiumFluoride,
}

/// What the player sets of the works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    pub product: Product,
    /// Temperature of the aluminium fluoride tubes, K.
    pub tube_k: f64,
}

impl Setting {
    pub fn standard(product: Product) -> Result<Self, Error> {
        Ok(Self {
            product,
            tube_k: params()?.works.tube_k,
        })
    }

    pub fn check(&self) -> Result<(), Error> {
        let w = &params()?.works;
        if !(self.tube_k >= w.tube_min_k && self.tube_k <= w.tube_max_k) {
            return Err(Error::Range("temperature of the works' tubes"));
        }
        Ok(())
    }
}

/// What a charge of `spar_kg` of fluorspar needs besides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Needs {
    /// H2SO4 as such, kg.
    pub sulfuric_acid_kg: f64,
    pub alumina_kg: f64,
    /// Na2CO3 as such, kg (none for aluminium fluoride).
    pub soda_kg: f64,
}

fn reference_acid(spar: &Lot, e: &ElementTable) -> Result<Lot, Error> {
    let w = &params()?.works;
    let s = Inv::from_lot(spar)?;
    let h2so4 = s.get(Sp::Fluorite) * w.acid_excess + s.get(Sp::Calcite);
    let kg = h2so4 * Sp::SulfuricAcid.kg_per_mol(e)? / w.acid_strength;
    sulfuric_acid(kg, w.acid_strength, e)
}

pub fn needs(spar_kg: f64, setting: Setting, e: &ElementTable) -> Result<Needs, Error> {
    setting.check()?;
    let p = params()?;
    let w = &p.works;
    let spar = fluorspar(spar_kg, e)?;
    let acid = reference_acid(&spar, e)?;
    let g = generate(&spar, &acid, w.generator_k, w.generator_s, e)?;
    let hf = g.report.hydrogen_fluoride_mol;
    let (alumina_mol, soda_mol) = match setting.product {
        Product::Cryolite => {
            let taken = hf * p.process.absorber_efficiency;
            (taken / 12.0 / p.process.alumina_dissolved, taken / 4.0)
        }
        Product::AluminiumFluoride => (hf / 6.0, 0.0),
    };
    Ok(Needs {
        sulfuric_acid_kg: Inv::from_lot(&acid)?.kg_of(Sp::SulfuricAcid, e)?,
        alumina_kg: alumina_mol * Sp::Alumina.kg_per_mol(e)?,
        soda_kg: soda_mol * Sp::SodaAsh.kg_per_mol(e)?,
    })
}

#[derive(Debug, Clone)]
pub struct Day {
    pub item: &'static str,
    pub product: Lot,
    pub wastes: Vec<Output>,
    /// Fresh water of the absorbers, scrubbers and washing, kg.
    pub water_kg: f64,
    /// Heat of the fuel, J.
    pub fuel_j: f64,
    /// Share of the product that is the fluoride named, by mass.
    pub purity: f64,
    /// Fluorine leaving to the air, kg.
    pub vented_fluorine_kg: f64,
}

fn water_lot(kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    let mut inv = Inv::default();
    inv.add(Sp::Water, kg / Sp::Water.kg_per_mol(e)?);
    Ok(inv.lot("material.water", ""))
}

/// The merchants' oil of vitriol holding `h2so4_kg`, at the strength the works runs on.
pub fn merchant_acid(h2so4_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    let strength = params()?.works.acid_strength;
    sulfuric_acid(h2so4_kg / strength, strength, e)
}

/// The merchants' calcined alumina.
pub fn merchant_alumina(kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    let mut inv = Inv::default();
    inv.add(Sp::Alumina, kg / Sp::Alumina.kg_per_mol(e)?);
    Ok(inv.lot(super::ALUMINA, "merchant"))
}

/// The merchants' soda ash, as pure Na2CO3.
pub fn merchant_soda(na2co3_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    let mut inv = Inv::default();
    inv.add(Sp::SodaAsh, na2co3_kg / Sp::SodaAsh.kg_per_mol(e)?);
    Ok(inv.lot("material.soda_ash", "merchant"))
}

fn fluorine_kg(lot: &Lot, e: &ElementTable) -> Result<f64, Error> {
    let f = lot.element_mol(e)?.get("F").copied().unwrap_or_default();
    Ok(f * crate::metallurgy::lot::species_molar_mass_formula("F", e)?)
}

/// The day that decomposes `spar_kg` of the merchants' fluorspar with `acid` (any strength; the
/// works boils off the surplus water), `alumina` and, for cryolite, `soda` ash.
pub fn run_day(
    spar_kg: f64,
    acid: &Lot,
    alumina: &Lot,
    soda: Option<&Lot>,
    setting: Setting,
    e: &ElementTable,
) -> Result<Day, Error> {
    run_day_leaking(spar_kg, acid, alumina, soda, setting, 0.0, e)
}

/// ENV2: a day in which the retort's gas leaks before the absorber: `leak` (0 to 1) of
/// the generator's gas goes to the air at the `LEAK_PORT` as it is (the hydrogen
/// fluoride, the silicon tetrafluoride, the steam), and the rest goes on to the absorber
/// or the tubes. Nothing is made or lost: the day's elements are those of `run_day`.
pub fn run_day_leaking(
    spar_kg: f64,
    acid: &Lot,
    alumina: &Lot,
    soda: Option<&Lot>,
    setting: Setting,
    leak: f64,
    e: &ElementTable,
) -> Result<Day, Error> {
    if !(leak.is_finite() && (0.0..1.0).contains(&leak)) {
        return Err(Error::Input("the leak is a share of the gas below 1"));
    }
    setting.check()?;
    let p = params()?;
    let w = &p.works;
    let spar = fluorspar(spar_kg, e)?;

    // Boil the acid strong.
    let mut liquid = Inv::from_lot(acid)?;
    let h2so4_kg = liquid.kg_of(Sp::SulfuricAcid, e)?;
    if h2so4_kg <= 0.0 {
        return Err(Error::Input("the works takes sulphuric acid"));
    }
    let keep_kg = h2so4_kg * (1.0 / w.acid_strength - 1.0);
    let mut surplus_kg = liquid.kg_of(Sp::Water, e)? - keep_kg;
    if surplus_kg <= h2so4_kg * 1e-12 {
        // Rounding of an acid already at strength is no water to boil off.
        surplus_kg = 0.0;
    }
    liquid.add(Sp::Water, -surplus_kg / Sp::Water.kg_per_mol(e)?);
    let strong = liquid.lot("material.sulfuric_acid", "");
    debug_assert!(acid_strength(&strong, e)? > 0.0);
    let mut fuel_j = surplus_kg * p.heat.water_latent_j_per_kg / p.heat.furnace_efficiency;
    let mut vapour = Inv::default();
    vapour.add(Sp::Steam, surplus_kg / Sp::Water.kg_per_mol(e)?);

    let mut g = generate(&spar, &strong, w.generator_k, w.generator_s, e)?;
    fuel_j += g.report.fuel_j;
    let leaked = if leak > 0.0 {
        let (gone, rest) = g.gas.split(leak).map_err(|_| Error::Input("the leak"))?;
        g.gas = rest;
        Some(gone)
    } else {
        None
    };
    let mut water_kg = w.absorber_water_per_kg_spar * spar_kg;
    let (item, product, liquor, vent, purity) = match setting.product {
        Product::Cryolite => {
            let soda = soda.ok_or(Error::Input("cryolite needs soda ash"))?;
            let a = absorb(&g.gas, &water_lot(water_kg, e)?, e)?;
            let c = precipitate_cryolite(&a.acid, alumina, soda, e)?;
            water_kg += c.wash_water_kg;
            fuel_j += c.report.drying_j / p.heat.furnace_efficiency;
            let off = Inv::from_lot(&c.gas)?;
            vapour.add(Sp::Steam, off.get(Sp::Steam));
            vapour.add(Sp::CarbonDioxide, off.get(Sp::CarbonDioxide));
            (
                CRYOLITE_ITEM,
                c.cryolite,
                c.liquor,
                a.vent,
                c.report.cryolite_fraction,
            )
        }
        Product::AluminiumFluoride => {
            let t = fluorinate(alumina, &g.gas, setting.tube_k, w.tube_s, e)?;
            fuel_j += t.report.fuel_j;
            let a = absorb(&t.gas, &water_lot(water_kg, e)?, e)?;
            let purity = super::assay_solid(&t.solid, e)?.aluminium_fluoride;
            (ALUMINIUM_FLUORIDE_ITEM, t.solid, a.acid, a.vent, purity)
        }
    };
    let vented_fluorine_kg = fluorine_kg(&vent, e)?;
    let wastes = [
        (RESIDUE_PORT, Waste::Land, g.residue),
        (LIQUOR_PORT, Waste::River, liquor),
        (VENT_PORT, Waste::Air, vent),
        (VAPOUR_PORT, Waste::Air, vapour.lot(GAS, "")),
        (
            LEAK_PORT,
            Waste::Air,
            leaked.unwrap_or_else(|| Inv::default().lot(GAS, "")),
        ),
    ]
    .into_iter()
    .filter(|(_, _, lot)| !lot.components.is_empty())
    .map(|(port, to, lot)| Output {
        port: port.into(),
        to,
        lot,
    })
    .collect();
    Ok(Day {
        item,
        product,
        wastes,
        water_kg,
        fuel_j,
        purity,
        vented_fluorine_kg,
    })
}
