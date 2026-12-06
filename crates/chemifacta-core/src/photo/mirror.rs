//! The silver mirror (Liebig 1835): an ammoniacal silver solution reduced by an aldehyde, the silver
//! going partly on the glass and partly into the liquid as sludge.

use serde::{Deserialize, Serialize};

use super::{
    chem::{arrhenius, film_optics, liquid_volume_l, speciate_ammonia},
    params::params,
    sheet::PhotoSheet,
    species::{Inv, Sp},
};
use crate::{electro::Error, element::ElementTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reducer {
    Formaldehyde,
    InvertSugar,
}

impl Reducer {
    fn species(self) -> (Sp, Sp) {
        match self {
            Reducer::Formaldehyde => (Sp::Formaldehyde, Sp::Formate),
            Reducer::InvertSugar => (Sp::Sugar, Sp::Gluconate),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MirrorReport {
    pub duration_s: f64,
    /// Silver laid on the glass and left in the liquid as sludge, mol.
    pub on_glass_mol: f64,
    pub sludge_mol: f64,
    pub thickness_nm: f64,
    pub transmittance: f64,
    pub reflectance: f64,
}

/// Thickness of the silver on a plate, nm, from its mass.
pub fn thickness_nm(plate: &PhotoSheet, elements: &ElementTable) -> Result<f64, Error> {
    let p = params()?;
    let kg = plate.total().get(Sp::Ag) * Sp::Ag.kg_per_mol(elements)?;
    Ok(kg / (p.optics.silver_density_kg_m3 * plate.area_m2) * 1e9)
}

/// Run the mirror reaction in `liquid` (ammoniacal silver solution with the reducer already mixed
/// in) with a clean `plate` standing in it, for `seconds` at `t_k`.
pub fn silver_mirror(
    plate: &mut PhotoSheet,
    liquid: &mut Inv,
    reducer: Reducer,
    seconds: f64,
    t_k: f64,
    elements: &ElementTable,
) -> Result<MirrorReport, Error> {
    let p = params()?;
    let v = &p.validity;
    if !(seconds.is_finite() && seconds > 0.0 && seconds <= v.maximum_immersion_s) {
        return Err(Error::Range("time outside the bench"));
    }
    if !(t_k.is_finite() && (v.minimum_k..=v.maximum_k).contains(&t_k)) {
        return Err(Error::Range("temperature outside the model"));
    }
    if plate.zones.len() != 1 || !plate.zones[0].inv.is_empty() {
        return Err(Error::Input("the silver mirror needs a clean glass plate"));
    }
    let (red, product) = reducer.species();
    if liquid.get(red) <= 0.0 || liquid.get(Sp::AgNh3Two) <= 0.0 {
        return Err(Error::Input(
            "the mirror needs ammoniacal silver and a reducer",
        ));
    }
    let vol = liquid_volume_l(liquid, elements, p)?;
    let m = &p.mirror;
    let factor = match reducer {
        Reducer::Formaldehyde => 1.0,
        Reducer::InvertSugar => m.sugar_rate_factor,
    };
    let kw = arrhenius(m.wall_mol_per_s_m2_per_molar2, m.activation_j_per_mol, t_k) * factor;
    let kb = arrhenius(
        m.bulk_mol_per_s_per_l_per_molar2,
        m.activation_j_per_mol,
        t_k,
    ) * factor;
    let steps = ((seconds / v.max_substep_s).ceil() as usize).max(1);
    if steps > v.max_steps {
        return Err(Error::Range("too many steps"));
    }
    let dt = seconds / steps as f64;
    let (mut glass, mut sludge) = (0.0, 0.0);
    for _ in 0..steps {
        let c_ag = liquid.get(Sp::AgNh3Two) / vol;
        let c_r = liquid.get(red) / vol;
        let oh =
            (liquid.get(Sp::OhMinus) / vol / m.hydroxide_reference_molar).powf(m.hydroxide_order);
        let wall = kw * plate.area_m2 * c_ag * c_r * oh * dt;
        let bulk = kb * vol * c_ag * c_r * oh * dt;
        // Reducer moles reacted; each takes two silver.
        let cap = (liquid.get(Sp::AgNh3Two) / 2.0).min(liquid.get(red));
        let tot = wall + bulk;
        if tot <= 0.0 || cap <= 0.0 {
            break;
        }
        let scale = if tot > cap { cap / tot } else { 1.0 };
        let (xw, xb) = (wall * scale, bulk * scale);
        let xi = xw + xb;
        // R-CHO + 2 Ag(NH3)2+ + H2O -> R-COO- + 2 Ag + 3 NH4+ + NH3
        liquid.add(red, -xi);
        liquid.add(Sp::AgNh3Two, -2.0 * xi);
        liquid.add(Sp::Water, -xi);
        liquid.add(product, xi);
        liquid.add(Sp::Nh4, 3.0 * xi);
        liquid.add(Sp::Nh3, xi);
        liquid.add(Sp::Ag, 2.0 * xb);
        plate.zones[0].inv.add(Sp::Ag, 2.0 * xw);
        glass += 2.0 * xw;
        sludge += 2.0 * xb;
        speciate_ammonia(liquid, elements, p)?;
    }
    let thickness = thickness_nm(plate, elements)?;
    let (t, r) = film_optics(thickness, p);
    Ok(MirrorReport {
        duration_s: seconds,
        on_glass_mol: glass,
        sludge_mol: sludge,
        thickness_nm: thickness,
        transmittance: t,
        reflectance: r,
    })
}
