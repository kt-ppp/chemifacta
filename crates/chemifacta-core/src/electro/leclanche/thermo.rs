//! Standard potential and heats of the Leclanche cell, from the USGS Bulletin 2131 rows in the ledger
//! and the NBS Circular 500 heat of formation of zinc chloride diammine (in the settings).

use std::sync::OnceLock;

use super::params::params;
use crate::electro::{Error, FARADAY_C_PER_MOL, REFERENCE_K, ledger_scalar, thermo_298};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DryCellThermo {
    /// E0 of 2 MnO2 + Zn + 2 H+ -> Mn2O3 + Zn2+ + H2O at 298.15 K, V.
    pub e0_v: f64,
    pub de0_dt_v_per_k: f64,
    /// Enthalpy of Zn + 2 MnO2 + 2 NH4+ + 2 Cl- -> Mn2O3 + H2O + ZnCl2.2NH3, J per mol zinc.
    pub cell_reaction_j: f64,
    /// Enthalpy of Zn + 2 NH4+ + 2 Cl- -> ZnCl2.2NH3 + H2, J per mol zinc.
    pub local_action_j: f64,
}

impl DryCellThermo {
    pub fn e0_at(self, temperature_k: f64) -> f64 {
        self.e0_v + self.de0_dt_v_per_k * (temperature_k - REFERENCE_K)
    }
}

pub fn dry_cell_thermo() -> Result<&'static DryCellThermo, Error> {
    static T: OnceLock<Result<DryCellThermo, Error>> = OnceLock::new();
    T.get_or_init(|| {
        let t = thermo_298()?;
        let missing = || Error::Data("missing a Gibbs energy or entropy".into());
        let g = |id: &str| ledger_scalar(&format!("usgs.{id}.gibbs_formation_energy"));
        let h = |id: &str| ledger_scalar(&format!("usgs.{id}.formation_enthalpy"));
        let s = |id: &str| ledger_scalar(&format!("usgs.{id}.entropy"));
        let g_zn2 = t.zn_2plus.df_g_j.ok_or_else(missing)?;
        let g_w = t.water_liquid.df_g_j.ok_or_else(missing)?;
        let dg = g("bixbyite")? + g_zn2 + g_w - 2.0 * g("pyrolusite")?;
        let ds = s("bixbyite")?
            + t.zn_2plus.s_j_k.ok_or_else(missing)?
            + t.water_liquid.s_j_k.ok_or_else(missing)?
            - 2.0 * s("pyrolusite")?
            - t.zinc.s_j_k.ok_or_else(missing)?;
        let h_diammine = params()?.chemistry.diammine_formation_enthalpy_j_per_mol;
        let h_nh4 = h("ammonium_ion")?;
        let h_cl = t.chloride_ion.df_h_j;
        let local_action_j = h_diammine - 2.0 * h_nh4 - 2.0 * h_cl;
        Ok(DryCellThermo {
            e0_v: -dg / (2.0 * FARADAY_C_PER_MOL),
            de0_dt_v_per_k: ds / (2.0 * FARADAY_C_PER_MOL),
            cell_reaction_j: h("bixbyite")? + t.water_liquid.df_h_j - 2.0 * h("pyrolusite")?
                + local_action_j,
            local_action_j,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}
