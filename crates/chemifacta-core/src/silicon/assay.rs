//! The silicon assay in hot alkali (gasometric): Si + 2 OH- + H2O -> SiO3^2- + 2 H2, Al + OH- + 3 H2O -> Al(OH)4- + 1.5 H2
//! and Ca + 2 H2O -> Ca(OH)2 + H2. The hydrogen is measured; what the alkali leaves (carbide, iron, boron, phosphorus and
//! any silicon not yet dissolved) is dried and weighed. Aluminium gives hydrogen too, so the volume alone overstates the
//! silicon; a short run understates it. Rates are provisional (`data/silicon/silicon.toml`).

use serde::{Deserialize, Serialize};

use super::{
    params::params,
    species::{Inv, Sp},
};
use crate::{electro::Error, element::ElementTable, metallurgy::thermo::R};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssayReport {
    pub silicon_dissolved_mol: f64,
    pub silicon_left_mol: f64,
    pub aluminium_mol: f64,
    pub calcium_mol: f64,
    pub hydrogen_mol: f64,
    /// Dry insoluble residue (carbide, iron, boron, phosphorus, silicon left), kg.
    pub residue_kg: f64,
    /// The hydrogen as a dry gas at the assay temperature and atmospheric pressure, m3.
    pub hydrogen_m3: f64,
    pub dissolving_fraction: f64,
}

pub const ATMOSPHERIC_PA: f64 = 101_325.0;

pub struct AssayRun {
    /// Everything left in the flask: the lye with its products and the insoluble residue.
    pub slurry: Inv,
    pub report: AssayReport,
}

/// Dissolve `sample` in `lye` (sodium hydroxide in water) for `duration_s` at `temperature_k`.
pub fn run(
    sample: &Inv,
    lye: &Inv,
    duration_s: f64,
    temperature_k: f64,
    elements: &ElementTable,
) -> Result<AssayRun, Error> {
    let p = params()?;
    let v = &p.validity;
    let a = &p.assay;
    if !(temperature_k.is_finite()
        && temperature_k >= v.assay_min_k
        && temperature_k <= v.assay_max_k)
    {
        return Err(Error::Range(
            "assay temperature outside the supported range",
        ));
    }
    if !(duration_s.is_finite() && duration_s > 0.0 && duration_s <= v.assay_max_s) {
        return Err(Error::Range("assay time outside the supported range"));
    }
    for (sp, mol) in &sample.0 {
        if !(mol.is_finite() && *mol >= 0.0) {
            return Err(Error::Input("sample amount must be nonnegative"));
        }
        if !matches!(
            sp,
            Sp::Si | Sp::SiC | Sp::Fe | Sp::Al | Sp::Ca | Sp::B | Sp::P
        ) {
            return Err(Error::Input("not a sample of silicon metal"));
        }
    }
    for (sp, mol) in &lye.0 {
        if !(mol.is_finite() && *mol >= 0.0) {
            return Err(Error::Input("lye amount must be nonnegative"));
        }
        if !matches!(sp, Sp::NaPlus | Sp::OhMinus | Sp::Water) {
            return Err(Error::Input("the alkali is sodium hydroxide in water"));
        }
    }
    let kg = sample.mass_kg(elements)?;
    if kg < v.sample_min_kg || kg > v.sample_max_kg {
        return Err(Error::Range("sample mass outside the assay"));
    }
    let water_kg = lye.get(Sp::Water) * Sp::Water.kg_per_mol(elements)?;
    let oh = lye.get(Sp::OhMinus);
    if water_kg <= 0.0 || oh <= 0.0 {
        return Err(Error::Input("the lye needs sodium hydroxide and water"));
    }
    let n_si = sample.get(Sp::Si);
    let n_al = sample.get(Sp::Al);
    let n_ca = sample.get(Sp::Ca);
    let demand_oh = 2.0 * n_si + n_al;
    if oh < a.oh_excess * demand_oh {
        return Err(Error::Range("not enough alkali for the sample"));
    }
    let demand_water = n_si + 3.0 * n_al + 2.0 * n_ca;
    if lye.get(Sp::Water) < 2.0 * demand_water {
        return Err(Error::Range("not enough water in the lye for the sample"));
    }
    // Aluminium and calcium go at once; the silicon dissolves by a first-order law that rises with temperature and alkali.
    let c_oh = oh / water_kg;
    let k = a.rate_per_s
        * (-a.activation_j_per_mol / R * (1.0 / temperature_k - 1.0 / a.rate_ref_k)).exp()
        * (c_oh / a.rate_ref_oh_mol_per_kg);
    let frac = 1.0 - (-k * duration_s).exp();
    let si_diss = n_si * frac;
    let mut slurry = lye.clone();
    slurry.add(Sp::OhMinus, -(2.0 * si_diss + n_al));
    slurry.add(Sp::Water, -(si_diss + 3.0 * n_al + 2.0 * n_ca));
    slurry.add(Sp::SiO3, si_diss);
    slurry.add(Sp::AlOH4, n_al);
    slurry.add(Sp::CaOH2, n_ca);
    let h2 = 2.0 * si_diss + 1.5 * n_al + n_ca;
    for sp in [Sp::SiC, Sp::Fe, Sp::B, Sp::P] {
        slurry.add(sp, sample.get(sp));
    }
    slurry.add(Sp::Si, n_si - si_diss);
    slurry.0.retain(|_, n| *n > 0.0);
    let mut residue_kg = 0.0;
    for sp in [Sp::Si, Sp::SiC, Sp::Fe, Sp::B, Sp::P] {
        residue_kg += slurry.get(sp) * sp.kg_per_mol(elements)?;
    }
    Ok(AssayRun {
        slurry,
        report: AssayReport {
            silicon_dissolved_mol: si_diss,
            silicon_left_mol: n_si - si_diss,
            aluminium_mol: n_al,
            calcium_mol: n_ca,
            hydrogen_mol: h2,
            residue_kg,
            hydrogen_m3: h2 * R * temperature_k / ATMOSPHERIC_PA,
            dissolving_fraction: frac,
        },
    })
}

/// Hydrogen that leaves the flask (H elements, mol) for the bench's element accounting.
pub fn hydrogen_atoms(report: &AssayReport) -> f64 {
    2.0 * report.hydrogen_mol
}
