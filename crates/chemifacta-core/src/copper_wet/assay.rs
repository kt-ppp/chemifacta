//! Analyses of the wet copper tank: the liquor (copper, free acid, iron(II),
//! iron(III), chloride, g/L) and a solid sample (mass fractions of copper,
//! iron, chlorine and silicon). These return the true values; the bench adds
//! the instrument's resolution and random error (`[assay]` of
//! `data/metallurgy/copper-wet.toml`).

use serde::{Deserialize, Serialize};

use super::{
    species::{Inv, Sp},
    tank::speciation,
};
use crate::{electro::Error, element::ElementTable};

/// True liquor composition, g/L, at a temperature.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LiquorAssay {
    pub volume_m3: f64,
    /// Copper(II) as copper.
    pub copper_g_per_l: f64,
    /// Free acid as H2SO4 (all the hydrogen ion counted).
    pub acid_g_per_l: f64,
    pub iron_ii_g_per_l: f64,
    pub iron_iii_g_per_l: f64,
    pub chloride_g_per_l: f64,
}

/// Mass fractions of the elements of a solid sample (with the liquor it
/// keeps).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolidAssay {
    pub sample_kg: f64,
    pub copper: f64,
    pub iron: f64,
    pub chlorine: f64,
    pub silicon: f64,
}

fn aqueous_only(inv: &Inv) -> bool {
    inv.0.iter().all(|(s, n)| *n == 0.0 || s.is_liquor())
}

pub fn liquor_assay(
    liquor: &Inv,
    temperature_k: f64,
    elements: &ElementTable,
) -> Result<LiquorAssay, Error> {
    if !aqueous_only(liquor) || liquor.get(Sp::Water) <= 0.0 {
        return Err(Error::Input("the liquor must be an aqueous solution"));
    }
    crate::electro::params::check_temperature(temperature_k)?;
    let m_water = Sp::Water.kg_per_mol(elements)?;
    let r = speciation(liquor, temperature_k, m_water)?;
    let per_l = |sp: Sp| -> Result<f64, Error> {
        Ok(liquor.get(sp) * sp.kg_per_mol(elements)? / r.volume_m3)
    };
    Ok(LiquorAssay {
        volume_m3: r.volume_m3,
        copper_g_per_l: per_l(Sp::Cu2Plus)?,
        acid_g_per_l: 0.5 * liquor.get(Sp::HPlus) * Sp::SulfuricAcid.kg_per_mol(elements)?
            / r.volume_m3,
        iron_ii_g_per_l: per_l(Sp::Fe2Plus)?,
        iron_iii_g_per_l: per_l(Sp::Fe3Plus)?,
        chloride_g_per_l: per_l(Sp::Cl)?,
    })
}

/// Elemental composition of a solid sample, the liquor it keeps counted by
/// its elements (a wet analysis dissolves it all).
pub fn solid_assay(inv: &Inv, elements: &ElementTable) -> Result<SolidAssay, Error> {
    let total = inv.mass_kg(elements)?;
    if total.is_nan() || total <= 0.0 {
        return Err(Error::Input("nothing to analyse"));
    }
    let atomic = |symbol: &str| -> Result<f64, Error> { crate::electro::fm(symbol, elements) };
    let frac = |terms: &[(Sp, f64)], symbol: &str| -> Result<f64, Error> {
        let m = atomic(symbol)?;
        Ok(terms.iter().map(|(s, n)| inv.get(*s) * n).sum::<f64>() * m / total)
    };
    Ok(SolidAssay {
        sample_kg: total,
        // Atacamite counts two coppers and one chlorine.
        copper: frac(
            &[(Sp::Cu, 1.0), (Sp::Atacamite, 2.0), (Sp::Cu2Plus, 1.0)],
            "Cu",
        )?,
        iron: frac(
            &[(Sp::Fe, 1.0), (Sp::Fe2Plus, 1.0), (Sp::Fe3Plus, 1.0)],
            "Fe",
        )?,
        chlorine: frac(&[(Sp::Atacamite, 1.0), (Sp::Cl, 1.0)], "Cl")?,
        silicon: frac(&[(Sp::Quartz, 1.0)], "Si")?,
    })
}
