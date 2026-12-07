//! Making solutions, dissolving silver in nitric acid, taking silver out of used baths with iron,
//! and the stock lots of the bench.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    chem::{arrhenius, equilibrate_silver, liquid_volume_l, speciate_ammonia},
    params::{Params, params},
    species::{Inv, Sp},
};
use crate::{electro::Error, element::ElementTable};

/// A solution of `solutes` (species, mol per kg of solution... of water) in `water_kg` of water.
pub fn solution(
    solutes: &[(Sp, f64)],
    water_kg: f64,
    elements: &ElementTable,
) -> Result<Inv, Error> {
    if !(water_kg.is_finite() && water_kg > 0.0) {
        return Err(Error::Input("an amount must be positive"));
    }
    let mut inv = Inv::default();
    inv.add(Sp::Water, water_kg / Sp::Water.kg_per_mol(elements)?);
    for (s, per_kg) in solutes {
        inv.add(*s, per_kg * water_kg);
    }
    if inv.net_charge().abs() > 1e-9 {
        return Err(Error::Input("a stock solution must be neutral"));
    }
    Ok(inv)
}

/// Mix inventories and let the dissolved species settle (ammonia and its silver complex, silver
/// chloride): what a bench does when solutions are poured together.
pub fn mix(parts: &[Inv], elements: &ElementTable) -> Result<Inv, Error> {
    let p = params()?;
    let mut inv = Inv::default();
    for part in parts {
        inv.merge(part);
    }
    settle(&mut inv, elements, p)?;
    Ok(inv)
}

pub fn settle(inv: &mut Inv, elements: &ElementTable, p: &Params) -> Result<(), Error> {
    if inv.get(Sp::Nh3) + inv.get(Sp::Nh4) + inv.get(Sp::AgNh3Two) > 0.0 {
        speciate_ammonia(inv, elements, p)?;
    }
    settle_bromide_and_oxalate(inv)?;
    let v = liquid_volume_l(inv, elements, p)?;
    equilibrate_silver(inv, v, p)
}

/// ADV1f-3: potassium bromide and chloride dissolve in water, silver bromide settles out, and
/// ferrous salt dissolves in potassium oxalate as the developer — with too little oxalate the
/// yellow ferrous oxalate falls [simplification: by the amounts, no solubility equilibrium].
/// Does nothing to a liquid without these, so the baths of ADV1c settle as before.
fn settle_bromide_and_oxalate(inv: &mut Inv) -> Result<(), Error> {
    if inv.get(Sp::Water) > 0.0 {
        for (salt, anion) in [(Sp::KBr, Sp::BrMinus), (Sp::KCl, Sp::ClMinus)] {
            let n = inv.get(salt);
            if n > 0.0 {
                inv.set(salt, 0.0);
                inv.add(Sp::KPlus, n);
                inv.add(anion, n);
            }
        }
    }
    let x = inv.get(Sp::AgPlus).min(inv.get(Sp::BrMinus));
    if x > 0.0 {
        inv.add(Sp::AgPlus, -x);
        inv.add(Sp::BrMinus, -x);
        inv.add(Sp::AgBr, x);
    }
    if inv.get(Sp::Oxalate) + inv.get(Sp::FeOx2) + inv.get(Sp::FeC2O4) <= 0.0 {
        return Ok(());
    }
    if inv.get(Sp::AgPlus) > 0.0 {
        return Err(Error::Input("silver with oxalate is outside the model"));
    }
    let iron = inv.get(Sp::Fe2) + inv.get(Sp::FeOx2) + inv.get(Sp::FeC2O4);
    if iron <= 0.0 {
        return Ok(());
    }
    let oxalate = inv.get(Sp::Oxalate) + 2.0 * inv.get(Sp::FeOx2) + inv.get(Sp::FeC2O4);
    let complex = (oxalate - iron).clamp(0.0, iron);
    let solid = (iron - complex).min(oxalate - 2.0 * complex).max(0.0);
    inv.set(Sp::FeOx2, complex);
    inv.set(Sp::FeC2O4, solid);
    inv.set(Sp::Fe2, iron - complex - solid);
    inv.set(Sp::Oxalate, oxalate - 2.0 * complex - solid);
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DissolveReport {
    /// Silver dissolved, mol.
    pub dissolved_mol: f64,
    /// Share of the silver that went by the NO2 route (the rest by the NO route).
    pub no2_share: f64,
    pub nitric_acid_mass_fraction: f64,
}

/// Silver in nitric acid: Ag + 2 HNO3 -> AgNO3 + NO2 + H2O in strong acid, 3 Ag + 4 HNO3 ->
/// 3 AgNO3 + NO + 2 H2O in dilute acid. The acid left over is counted as H+ and NO3-. Returns the
/// solution (with any undissolved silver as solid), the gases lost (formula -> mol) and a report.
pub fn dissolve_silver(
    silver_mol: f64,
    acid: &Inv,
    elements: &ElementTable,
) -> Result<(Inv, BTreeMap<String, f64>, DissolveReport), Error> {
    let p = params()?;
    if !(silver_mol.is_finite() && silver_mol > 0.0) {
        return Err(Error::Input("an amount must be positive"));
    }
    if acid.0.keys().any(|s| !matches!(s, Sp::Hno3 | Sp::Water)) || acid.get(Sp::Hno3) <= 0.0 {
        return Err(Error::Input("the acid must be nitric acid in water"));
    }
    let hno3 = acid.get(Sp::Hno3);
    let w = hno3 * Sp::Hno3.kg_per_mol(elements)? / acid.mass_kg(elements)?;
    let d = &p.dissolving;
    let phi = ((w - d.no_below_mass_fraction)
        / (d.no2_above_mass_fraction - d.no_below_mass_fraction))
        .clamp(0.0, 1.0);
    let need_per_ag = 2.0 * phi + 4.0 / 3.0 * (1.0 - phi);
    let xi = silver_mol.min(hno3 / need_per_ag);
    let mut sol = Inv::default();
    sol.add(Sp::AgPlus, xi);
    sol.add(Sp::No3, xi);
    let left = hno3 - xi * need_per_ag;
    sol.add(Sp::HPlus, left);
    sol.add(Sp::No3, left);
    sol.add(
        Sp::Water,
        acid.get(Sp::Water) + xi * (phi + 2.0 / 3.0 * (1.0 - phi)),
    );
    sol.add(Sp::Ag, silver_mol - xi);
    let mut gas = BTreeMap::new();
    if phi > 0.0 {
        gas.insert("NO2".to_owned(), xi * phi);
    }
    if phi < 1.0 {
        gas.insert("NO".to_owned(), xi * (1.0 - phi) / 3.0);
    }
    Ok((
        sol,
        gas,
        DissolveReport {
            dissolved_mol: xi,
            no2_share: phi,
            nitric_acid_mass_fraction: w,
        },
    ))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoverReport {
    pub duration_s: f64,
    /// Silver taken out of the liquid, mol.
    pub silver_mol: f64,
    pub iron_used_mol: f64,
}

/// Iron takes silver out of a used bath: Fe + 2 Ag+ -> Fe2+ + 2 Ag, and the same from the
/// thiosulphate, ammine and chloro complexes (and from solid silver chloride as it dissolves).
pub fn recover_silver(
    bath: &mut Inv,
    iron_mol: &mut f64,
    seconds: f64,
    t_k: f64,
    elements: &ElementTable,
) -> Result<RecoverReport, Error> {
    let p = params()?;
    let v = &p.validity;
    if !(seconds.is_finite() && seconds > 0.0 && seconds <= v.maximum_immersion_s) {
        return Err(Error::Range("time outside the bench"));
    }
    if !(t_k.is_finite() && (v.minimum_k..=v.maximum_k).contains(&t_k)) {
        return Err(Error::Range("temperature outside the model"));
    }
    let fe_kg_per_mol = Sp::Iron.kg_per_mol(elements)?;
    let fe0 = *iron_mol;
    if fe0 <= 0.0 {
        return Err(Error::Input("no iron"));
    }
    let vol = liquid_volume_l(bath, elements, p)?;
    if vol <= 0.0 {
        return Err(Error::Input("no liquid"));
    }
    let k = arrhenius(
        p.recovery.rate_mol_per_s_m2_per_molar,
        p.recovery.activation_j_per_mol,
        t_k,
    );
    let steps = ((seconds / v.max_substep_s).ceil() as usize).max(1);
    if steps > v.max_steps {
        return Err(Error::Range("too many steps"));
    }
    let dt = seconds / steps as f64;
    let mut silver = 0.0;
    for _ in 0..steps {
        let forms = [
            (Sp::AgPlus, Sp::AgPlus, 0.0),
            (Sp::AgS2O3Two, Sp::S2O3, 2.0),
            (Sp::AgNh3Two, Sp::Nh3, 2.0),
            (Sp::AgCl2, Sp::ClMinus, 2.0),
        ];
        let dissolved: f64 = forms.iter().map(|f| bath.get(f.0)).sum();
        if dissolved <= 0.0 || *iron_mol <= 0.0 {
            break;
        }
        // Iron surface shrinks with the iron left.
        let surface = p.recovery.iron_surface_m2_per_kg
            * fe0
            * fe_kg_per_mol
            * (*iron_mol / fe0).powf(2.0 / 3.0);
        let rate = k * surface * dissolved / vol;
        let ag = (2.0 * rate * dt).min(dissolved).min(2.0 * *iron_mol);
        if ag <= 0.0 {
            break;
        }
        for (form, ligand, per_ag) in forms {
            let n = bath.get(form);
            if n > 0.0 {
                let part = ag * n / dissolved;
                bath.add(form, -part);
                if per_ag > 0.0 {
                    bath.add(ligand, per_ag * part);
                }
            }
        }
        bath.add(Sp::Ag, ag);
        bath.add(Sp::Fe2, ag / 2.0);
        *iron_mol -= ag / 2.0;
        silver += ag;
        equilibrate_silver(bath, vol, p)?;
    }
    Ok(RecoverReport {
        duration_s: seconds,
        silver_mol: silver,
        iron_used_mol: fe0 - *iron_mol,
    })
}
