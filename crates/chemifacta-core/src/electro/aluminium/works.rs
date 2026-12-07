//! ELEC4-3: the chemistry of a day of the aluminium works (docs/process/ELEC4-3.md).
//!
//! A potline is `n` equal pots, each the reference pot of `data/elec/aluminium-works.toml` `[works]`:
//! the bench cell's model run for a day at the works' current with no furnace. The pot is
//! steady (its bath and temperature at the end of the day are those of the start, within
//! `max_drift_k`): the day buys the alumina it used, the fluoride its fume took (as cryolite
//! and aluminium fluoride, which keeps the ratio) and the carbon of the anode it burnt.
//! The day's lots are the pot's, `n` times [simplification: proportional].

use std::collections::BTreeMap;

use crate::{
    anode,
    electro::{
        Error,
        aluminium::{
            SmelterCell, lots,
            params::params,
            species::{ALUMINIUM_INGOT, Inv, Sp},
        },
    },
    element::ElementTable,
    fluoride,
    metallurgy::lot::{Component, Lot},
    works_bridge::{Output, Waste},
};

/// The warehouse item of the metal.
pub const ALUMINIUM: &str = "aluminium";
/// The merchants' chemicals of the works (the codes of `data/economy/fermentation-works.toml`).
pub const ALUMINA_CODE: &str = "alumina";
pub const CRYOLITE_CODE: &str = "cryolite";
pub const ALUMINIUM_FLUORIDE_CODE: &str = "aluminium_fluoride";
pub const CARBON_ANODE_CODE: &str = "carbon_anode";

/// The buyers' standard of the ingot: the share of aluminium in its mass.
pub const INGOT_AL_MIN: f64 = 0.99;

/// Aluminium's share of the mass of an ingot lot (iron, silicon and titanium of an anode's ash
/// count against it).
pub fn ingot_aluminium_share(lot: &Lot, e: &ElementTable) -> Result<f64, Error> {
    let total = lot.mass_kg(e)?;
    if total <= 0.0 {
        return Ok(0.0);
    }
    let mut al = 0.0;
    for c in &lot.components {
        if let Component::Chemical { formula, mol, .. } = c
            && formula == "Al"
        {
            al += mol;
        }
    }
    Ok(al * Sp::Al.kg_per_mol(e)? / total)
}

/// The warehouse lots a day of the potline consumes besides what it buys (ELEC4-5): each is
/// used up whole, and the merchants supply the rest.
#[derive(Debug, Clone, Copy, Default)]
pub struct OwnGoods<'a> {
    pub anode: Option<&'a Lot>,
    pub cryolite: Option<&'a Lot>,
    pub aluminium_fluoride: Option<&'a Lot>,
}

/// The waste port of the ash that stays in the pots.
pub const SLUDGE_PORT: &str = "pot-sludge";

/// Mass of what the pots want from an own lot, kg per kg of the lot: the carbon of an anode, the
/// cryolite or the aluminium fluoride of a powder.
pub fn own_share(code: &str, lot: &Lot, e: &ElementTable) -> Result<f64, Error> {
    let total = lot.mass_kg(e)?;
    if total <= 0.0 {
        return Err(Error::Input("an empty lot"));
    }
    let wanted = match code {
        CARBON_ANODE_CODE => anode_parts(lot, e)?.0 * Sp::Carbon.kg_per_mol(e)?,
        CRYOLITE_CODE => {
            let (inv, _) = powder(lot, fluoride::species::Sp::Cryolite)?;
            inv * Sp::Cryolite.kg_per_mol(e)?
        }
        ALUMINIUM_FLUORIDE_CODE => {
            let (inv, _) = powder(lot, fluoride::species::Sp::AluminiumFluoride)?;
            inv * Sp::AlF3.kg_per_mol(e)?
        }
        _ => return Err(Error::Input("not a good of the potline")),
    };
    Ok(wanted / total)
}

/// A fluoride powder: `(mol of the fluoride, mol of the alumina left in it)`.
fn powder(lot: &Lot, wanted: fluoride::species::Sp) -> Result<(f64, f64), Error> {
    use fluoride::species::{Inv, Sp};
    let inv = Inv::from_lot(lot).map_err(|_| Error::Input("not a fluoride of the pots"))?;
    if !inv.only(&[wanted, Sp::Alumina]) {
        return Err(Error::Input("not a fluoride of the pots"));
    }
    Ok((inv.get(wanted), inv.get(Sp::Alumina)))
}

/// A baked anode: `(mol of carbon, mol of sulfur, ash)`.
fn anode_parts(lot: &Lot, e: &ElementTable) -> Result<(f64, f64, Vec<Component>), Error> {
    if lot.material != anode::CARBON_ANODE {
        return Err(Error::Input("the pots take a baked anode"));
    }
    let p = anode::Parts::read(lot, &["material.anode_carbon"], e)
        .map_err(|_| Error::Input("the pots take a baked anode"))?;
    Ok((
        p.carbon.get("C").copied().unwrap_or(0.0),
        p.carbon.get("S").copied().unwrap_or(0.0),
        p.ash,
    ))
}

/// What the ash of the anodes burnt does in the pots.
#[derive(Debug, Default)]
struct Ash {
    /// Aluminium the reducible oxides take from the metal, mol.
    aluminium_used: f64,
    /// Alumina that enters the bath (of the ash and of the reductions), mol.
    alumina: f64,
    iron: f64,
    silicon: f64,
    titanium: f64,
    /// The rest settles as sludge [simplification].
    sludge: Vec<Component>,
}

impl Ash {
    fn read(components: Vec<Component>, e: &ElementTable) -> Result<Self, Error> {
        let mut out = Self::default();
        for c in components {
            let m = Lot::new("material.coal_ash", "", vec![c.clone()]).element_mol(e)?;
            let at = |k: &str| m.get(k).copied().unwrap_or(0.0);
            let oxide = |metal: &str, per: f64| {
                m.len() == 2
                    && at(metal) > 0.0
                    && (at("O") - per * at(metal)).abs() < 1e-9 * at("O")
            };
            if oxide("Fe", 1.5) {
                // Fe2O3 + 2 Al -> Al2O3 + 2 Fe
                out.iron += at("Fe");
                out.aluminium_used += at("Fe");
                out.alumina += at("Fe") / 2.0;
            } else if oxide("Si", 2.0) {
                // 3 SiO2 + 4 Al -> 2 Al2O3 + 3 Si
                out.silicon += at("Si");
                out.aluminium_used += 4.0 / 3.0 * at("Si");
                out.alumina += 2.0 / 3.0 * at("Si");
            } else if oxide("Ti", 2.0) {
                out.titanium += at("Ti");
                out.aluminium_used += 4.0 / 3.0 * at("Ti");
                out.alumina += 2.0 / 3.0 * at("Ti");
            } else if oxide("Al", 1.5) {
                out.alumina += at("Al") / 2.0;
            } else {
                out.sludge.push(c);
            }
        }
        Ok(out)
    }
}

/// A day of one reference pot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PotDay {
    pub current_a: f64,
    /// Metal tapped, kg.
    pub metal_kg: f64,
    pub alumina_kg: f64,
    pub cryolite_kg: f64,
    pub aluminium_fluoride_kg: f64,
    pub carbon_kg: f64,
    /// Direct current taken, J.
    pub electric_j: f64,
    pub co2_mol: f64,
    pub co_mol: f64,
    /// NaAlF4 of the fume, mol.
    pub fume_mol: f64,
    pub current_efficiency: f64,
    pub end_voltage_v: f64,
    /// Temperature after the day and the day's feeding, less the working temperature, K.
    pub drift_k: f64,
    /// The residual of the day's energy balance in the cell, J.
    pub energy_residual_j: f64,
}

impl PotDay {
    /// Electrical work per kilogram of metal, kWh/kg.
    pub fn kwh_per_kg(&self) -> f64 {
        self.electric_j / 3.6e6 / self.metal_kg
    }
}

/// The seconds between two feedings of alumina (a point feeder of the day's rhythm) [provisional].
pub const FEED_INTERVAL_S: f64 = 3600.0;

/// Run one day of the reference pot at its works' current.
pub fn pot_day(e: &ElementTable) -> Result<PotDay, Error> {
    pot_day_at(params()?.works.current_a, e)
}

/// Run one day of the reference pot at `current_a`: 24 hours in feeding intervals, the alumina,
/// cryolite and aluminium fluoride the interval took being fed back (cold, so that the pot
/// cools by their heat).
pub fn pot_day_at(current_a: f64, e: &ElementTable) -> Result<PotDay, Error> {
    let p = params()?;
    let w = &p.works;
    let bath = lots::prepare_bath(
        &[
            lots::cryolite_powder(w.cryolite_kg, e)?,
            lots::aluminium_fluoride_powder(w.aluminium_fluoride_kg, e)?,
            lots::fluorspar_powder(w.fluorspar_kg, e)?,
            lots::alumina_powder(w.alumina_kg, e)?,
        ],
        e,
    )?;
    let mut cell = SmelterCell::new(&bath, &lots::carbon_anode(w.anode_kg, e)?, w.gap_m, e)?;
    cell.heat_to(w.working_k, e)?;
    let kg = |s: Sp, mol: f64| -> Result<f64, Error> { Ok(mol * s.kg_per_mol(e)?) };
    let intervals = (86_400.0 / FEED_INTERVAL_S).round() as usize;
    let mut day = PotDay {
        current_a,
        metal_kg: 0.0,
        alumina_kg: 0.0,
        cryolite_kg: 0.0,
        aluminium_fluoride_kg: 0.0,
        carbon_kg: 0.0,
        electric_j: 0.0,
        co2_mol: 0.0,
        co_mol: 0.0,
        fume_mol: 0.0,
        current_efficiency: 0.0,
        end_voltage_v: 0.0,
        drift_k: 0.0,
        energy_residual_j: 0.0,
    };
    let mut charge_c = 0.0;
    let mut metal_mol = 0.0;
    for _ in 0..intervals {
        let r = cell.run(current_a, FEED_INTERVAL_S, 0.0, e)?;
        if r.stopped.is_some() || r.run_s < FEED_INTERVAL_S {
            return Err(Error::Range("the reference pot stopped within its day"));
        }
        // The make-up: the alumina used and the fume's fluoride as cryolite (3 NaF + AlF3) and
        // aluminium fluoride (the fume took one NaF with each AlF3).
        let cryolite_mol = r.fume_mol / 3.0;
        let alf3_mol = 2.0 * r.fume_mol / 3.0;
        let alumina_kg = kg(Sp::Alumina, r.alumina_mol)?;
        let cryolite_kg = kg(Sp::Cryolite, cryolite_mol)?;
        let alf3_kg = kg(Sp::AlF3, alf3_mol)?;
        for lot in [
            lots::alumina_powder(alumina_kg, e)?,
            lots::cryolite_powder(cryolite_kg, e)?,
            lots::aluminium_fluoride_powder(alf3_kg, e)?,
        ] {
            cell.feed(&lot, e)?;
        }
        metal_mol += r.aluminium_mol;
        charge_c += r.charge_c;
        day.alumina_kg += alumina_kg;
        day.cryolite_kg += cryolite_kg;
        day.aluminium_fluoride_kg += alf3_kg;
        day.carbon_kg += kg(Sp::Carbon, r.carbon_mol)?;
        day.electric_j += r.work_j;
        day.co2_mol += r.carbon_dioxide_mol;
        day.co_mol += r.carbon_monoxide_mol;
        day.fume_mol += r.fume_mol;
        day.energy_residual_j += r.energy_residual_j;
        day.end_voltage_v = r.end_voltage.map_or(0.0, |v| v.terminal_v);
    }
    day.metal_kg = kg(Sp::Al, metal_mol)?;
    day.current_efficiency = 3.0 * metal_mol * crate::electro::FARADAY_C_PER_MOL / charge_c;
    day.drift_k = cell.temperature_k - w.working_k;
    Ok(day)
}

/// What a day of a potline made and used.
#[derive(Debug, Clone)]
pub struct PotlineBatch {
    pub products: Vec<(&'static str, Lot)>,
    pub wastes: Vec<Output>,
    /// The merchants' chemicals, kg by code.
    pub merchants: Vec<(&'static str, f64)>,
    /// Direct current, J.
    pub electric_j: f64,
    /// Pots of the line (fractional: the day's metal fills them).
    pub pots: f64,
    pub metal_kg: f64,
    /// Fluorine that went up with the fume, kg.
    pub fume_fluorine_kg: f64,
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

/// The day of the potline that taps `metal_kg` kilograms of aluminium. The carbon monoxide of
/// the pots burns under the hood to carbon dioxide (the air's oxygen is the works' input).
pub fn run_potline(metal_kg: f64, e: &ElementTable) -> Result<PotlineBatch, Error> {
    run_potline_with(metal_kg, OwnGoods::default(), e)
}

/// [`run_potline`] with the works' own anodes and fluorides. `metal_kg` is the aluminium the
/// cells deposit; the ingot is what is left after the ash's reductions, with what they freed.
pub fn run_potline_with(
    metal_kg: f64,
    own: OwnGoods,
    e: &ElementTable,
) -> Result<PotlineBatch, Error> {
    run_potline_from(&pot_day(e)?, metal_kg, own, e)
}

/// `run_potline_with` on a reference pot's day already solved (`pot_day` is a whole day of the
/// cell, the same every time).
pub fn run_potline_from(
    day: &PotDay,
    metal_kg: f64,
    own: OwnGoods,
    e: &ElementTable,
) -> Result<PotlineBatch, Error> {
    if !(metal_kg.is_finite() && metal_kg > 0.0) {
        return Err(Error::Input("a potline's day makes some metal"));
    }
    let pots = metal_kg / day.metal_kg;
    let mol = |s: Sp, kg: f64| -> Result<f64, Error> { Ok(kg / s.kg_per_mol(e)?) };
    // What the own lots bring.
    let need = |per_pot: f64| per_pot * pots;
    let within = |have_kg: f64, need_kg: f64| -> Result<f64, Error> {
        if have_kg > need_kg * (1.0 + 1e-6) {
            return Err(Error::Input("more of a good than the day uses"));
        }
        Ok((need_kg - have_kg).max(0.0))
    };
    let mut carbon_kg = need(day.carbon_kg);
    let mut cryolite_kg = need(day.cryolite_kg);
    let mut alf3_kg = need(day.aluminium_fluoride_kg);
    let mut sulfur = 0.0;
    let mut ash = Ash::default();
    let mut alumina_with_fluorides = 0.0;
    if let Some(lot) = own.anode {
        let (c, s, components) = anode_parts(lot, e)?;
        carbon_kg = within(c * Sp::Carbon.kg_per_mol(e)?, carbon_kg)?;
        sulfur = s;
        ash = Ash::read(components, e)?;
    }
    if let Some(lot) = own.cryolite {
        let (n, alumina) = powder(lot, fluoride::species::Sp::Cryolite)?;
        cryolite_kg = within(n * Sp::Cryolite.kg_per_mol(e)?, cryolite_kg)?;
        alumina_with_fluorides += alumina;
    }
    if let Some(lot) = own.aluminium_fluoride {
        let (n, alumina) = powder(lot, fluoride::species::Sp::AluminiumFluoride)?;
        alf3_kg = within(n * Sp::AlF3.kg_per_mol(e)?, alf3_kg)?;
        alumina_with_fluorides += alumina;
    }
    let alumina_kg = need(day.alumina_kg)
        - (ash.alumina + alumina_with_fluorides) * Sp::Alumina.kg_per_mol(e)?;
    let aluminium = mol(Sp::Al, metal_kg)? - ash.aluminium_used;
    if alumina_kg < 0.0 || aluminium <= 0.0 {
        return Err(Error::Range("more ash than the pots can take"));
    }
    let mut ingot = Inv(BTreeMap::from([(Sp::Al, aluminium)])).lot(ALUMINIUM_INGOT, "", false);
    for (record, formula, n) in [
        ("substance.iron", "Fe", ash.iron),
        ("substance.silicon", "Si", ash.silicon),
        ("substance.titanium", "Ti", ash.titanium),
    ] {
        if n > 0.0 {
            ingot.components.push(chemical(record, formula, "s", n));
        }
    }
    let mut gases = vec![chemical(
        "species.legacy_015",
        "CO2",
        "g",
        (day.co2_mol + day.co_mol) * pots,
    )];
    if sulfur > 0.0 {
        gases.push(chemical("species.legacy_055", "SO2", "g", sulfur));
    }
    let gas = Lot::new("material.potroom_gas", "", gases);
    let fume = Inv(BTreeMap::from([
        (Sp::NaF, day.fume_mol * pots),
        (Sp::AlF3, day.fume_mol * pots),
    ]))
    .lot("material.potroom_fume", "", false);
    let mut wastes = vec![
        Output {
            port: "potroom-gas".into(),
            to: Waste::Air,
            lot: gas,
        },
        Output {
            port: "potroom-fume".into(),
            to: Waste::Air,
            lot: fume,
        },
    ];
    if !ash.sludge.is_empty() {
        wastes.push(Output {
            port: SLUDGE_PORT.into(),
            to: Waste::Land,
            lot: Lot::new("material.coal_ash", "", ash.sludge),
        });
    }
    let f_mol = 4.0 * day.fume_mol * pots;
    Ok(PotlineBatch {
        products: vec![(ALUMINIUM, ingot)],
        wastes,
        merchants: vec![
            (ALUMINA_CODE, alumina_kg),
            (CRYOLITE_CODE, cryolite_kg),
            (ALUMINIUM_FLUORIDE_CODE, alf3_kg),
            (CARBON_ANODE_CODE, carbon_kg),
        ],
        electric_j: day.electric_j * pots,
        pots,
        metal_kg,
        fume_fluorine_kg: f_mol * fluorine_atomic_kg(e)?,
    })
}

fn fluorine_atomic_kg(e: &ElementTable) -> Result<f64, Error> {
    crate::electro::fm("F", e)
}

/// The reference day for the location study: the pot's figures per kilogram of metal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PotReference {
    pub metal_kg: f64,
    pub electric_kwh: f64,
    pub alumina_kg: f64,
    pub cryolite_kg: f64,
    pub aluminium_fluoride_kg: f64,
    pub carbon_kg: f64,
}

pub fn pot_reference(e: &ElementTable) -> Result<PotReference, Error> {
    let d = pot_day(e)?;
    Ok(PotReference {
        metal_kg: d.metal_kg,
        electric_kwh: d.electric_j / 3.6e6,
        alumina_kg: d.alumina_kg,
        cryolite_kg: d.cryolite_kg,
        aluminium_fluoride_kg: d.aluminium_fluoride_kg,
        carbon_kg: d.carbon_kg,
    })
}
