//! The molten bath: composition, liquidus and conductivity (Arkhipov & Tkacheva 2021, Table 1,
//! NaF-AlF3-CaF2-Al2O3 melts at 1200 to 1336 K).

use super::{
    params::params,
    species::{Inv, Sp},
};
use crate::{electro::Error, element::ElementTable};

/// Composition of the melt, as the model sees it.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Composition {
    /// Molar ratio NaF/AlF3 (3 for cryolite).
    pub cryolite_ratio: f64,
    /// Dissolved alumina, mass per cent of the melt (fluorides and dissolved alumina).
    pub alumina_wt: f64,
    pub calcium_fluoride_wt: f64,
    /// Alumina beyond the saturation, undissolved, kg.
    pub undissolved_alumina_kg: f64,
    /// Mass of the melt (fluorides and dissolved alumina), kg.
    pub mass_kg: f64,
}

/// NaF and AlF3 in the bath as formula units (cryolite counted as 3 NaF + AlF3).
pub fn naf_alf3(bath: &Inv) -> (f64, f64) {
    (
        3.0 * bath.get(Sp::Cryolite) + bath.get(Sp::NaF),
        bath.get(Sp::Cryolite) + bath.get(Sp::AlF3),
    )
}

pub fn composition(bath: &Inv, elements: &ElementTable) -> Result<Composition, Error> {
    let p = params()?;
    let (naf, alf3) = naf_alf3(bath);
    if !(naf > 0.0 && alf3 > 0.0) {
        return Err(Error::Input(
            "a bath needs sodium fluoride and aluminium fluoride",
        ));
    }
    let kg = |s: Sp, mol: f64| -> Result<f64, Error> { Ok(mol * s.kg_per_mol(elements)?) };
    let fluoride_kg = kg(Sp::NaF, naf)? + kg(Sp::AlF3, alf3)? + kg(Sp::CaF2, bath.get(Sp::CaF2))?;
    let alumina_kg = kg(Sp::Alumina, bath.get(Sp::Alumina))?;
    let s = p.bath.saturation_alumina_wt / 100.0;
    let dissolved_kg = alumina_kg.min(s / (1.0 - s) * fluoride_kg);
    let mass_kg = fluoride_kg + dissolved_kg;
    Ok(Composition {
        cryolite_ratio: naf / alf3,
        alumina_wt: 100.0 * dissolved_kg / mass_kg,
        calcium_fluoride_wt: 100.0 * kg(Sp::CaF2, bath.get(Sp::CaF2))? / mass_kg,
        undissolved_alumina_kg: alumina_kg - dissolved_kg,
        mass_kg,
    })
}

/// Refuse a bath that is outside the measured range of the liquidus and conductivity data.
pub fn check_range(c: &Composition) -> Result<(), Error> {
    let v = &params()?.validity;
    if !(c.cryolite_ratio >= v.minimum_cryolite_ratio
        && c.cryolite_ratio <= v.maximum_cryolite_ratio)
    {
        return Err(Error::Range(
            "cryolite ratio outside the bath model's range",
        ));
    }
    if !(c.calcium_fluoride_wt >= 0.0 && c.calcium_fluoride_wt <= v.maximum_calcium_fluoride_wt) {
        return Err(Error::Range(
            "calcium fluoride outside the bath model's range",
        ));
    }
    if !(c.alumina_wt >= 0.0 && c.alumina_wt <= v.maximum_alumina_wt + 1e-9) {
        return Err(Error::Range("alumina outside the bath model's range"));
    }
    Ok(())
}

fn interp(table: &[[f64; 2]], x: f64) -> f64 {
    let n = table.len();
    let i = table.partition_point(|r| r[0] <= x).clamp(1, n - 1);
    let (a, b) = (table[i - 1], table[i]);
    a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
}

/// Liquidus of the melt, K: by the cryolite ratio, lowered by the dissolved alumina
/// [simplification: the same lowering at every ratio; calcium fluoride ignored].
pub fn liquidus_k(c: &Composition) -> Result<f64, Error> {
    let p = params()?;
    Ok(interp(&p.bath.liquidus_by_ratio_k, c.cryolite_ratio)
        + interp(&p.bath.liquidus_alumina_k, c.alumina_wt))
}

/// Specific conductivity of the melt, S/m (Table 1 fit; see `data/elec/aluminium.toml`).
pub fn conductivity_s_per_m(c: &Composition, kelvin: f64) -> Result<f64, Error> {
    let p = params()?;
    let v = &p.validity;
    if !(kelvin >= v.minimum_k && kelvin <= v.maximum_k) {
        return Err(Error::Range("temperature outside the conductivity data"));
    }
    check_range(c)?;
    let x = [1.0, c.cryolite_ratio, c.alumina_wt, c.calcium_fluoride_wt];
    let dot = |k: &[f64; 4]| -> f64 { k.iter().zip(x).map(|(a, b)| a * b).sum() };
    let ln_kappa = dot(&p.conductivity.a) + dot(&p.conductivity.b) / kelvin;
    Ok(100.0 * ln_kappa.exp())
}
