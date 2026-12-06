//! Standard potentials of the plates' reactions, from the USGS Bulletin 2131 rows in the ledger.

use std::sync::OnceLock;

use crate::electro::{Error, FARADAY_C_PER_MOL, REFERENCE_K, ledger_scalar, thermo_298};

/// Standard potential (V against the hydrogen electrode) of a half reaction at 298.15 K and
/// its change per kelvin, taking the entropy of the electron and of H+ as zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfCell {
    pub e0_v: f64,
    pub de0_dt_v_per_k: f64,
}

impl HalfCell {
    pub fn at(self, temperature_k: f64) -> f64 {
        self.e0_v + self.de0_dt_v_per_k * (temperature_k - REFERENCE_K)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateThermo {
    /// PbSO4 + 2e- = Pb + SO4^2-.
    pub negative: HalfCell,
    /// PbO2 + SO4^2- + 4H+ + 2e- = PbSO4 + 2H2O.
    pub positive: HalfCell,
    /// O2 + 4H+ + 4e- = 2H2O.
    pub oxygen: HalfCell,
    /// Enthalpies of formation, J/mol, for the energy balance.
    pub h_pb: f64,
    pub h_pbso4: f64,
    pub h_pbo2: f64,
    pub h_pbo: f64,
    pub h_water: f64,
    pub h_so4: f64,
}

fn table_at_298(id: &str) -> Result<f64, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    let prop = ledger
        .property(id)
        .ok_or_else(|| Error::Data(format!("missing ledger property {id}")))?;
    prop.values
        .as_chunks::<2>()
        .0
        .iter()
        .find(|row| (row[0] - REFERENCE_K).abs() < 1e-6)
        .map(|row| row[1])
        .ok_or_else(|| Error::Data(format!("missing 298.15 K row in {id}")))
}

pub fn plate_thermo() -> Result<&'static PlateThermo, Error> {
    static T: OnceLock<Result<PlateThermo, Error>> = OnceLock::new();
    T.get_or_init(|| {
        let t = thermo_298()?;
        let f = FARADAY_C_PER_MOL;
        let (g_pbo2, g_pbso4) = (
            ledger_scalar("usgs.plattnerite.gibbs_formation_energy")?,
            ledger_scalar("usgs.anglesite.gibbs_formation_energy")?,
        );
        let g_so4 = t
            .sulfate_ion
            .df_g_j
            .ok_or(Error::Data("no sulphate Gibbs energy".into()))?;
        let g_w = t
            .water_liquid
            .df_g_j
            .ok_or(Error::Data("no water Gibbs energy".into()))?;
        let s_w = t
            .water_liquid
            .s_j_k
            .ok_or(Error::Data("no water entropy".into()))?;
        let s_so4 = t
            .sulfate_ion
            .s_j_k
            .ok_or(Error::Data("no sulphate entropy".into()))?;
        let s_o2 = t
            .oxygen_gas
            .s_j_k
            .ok_or(Error::Data("no oxygen entropy".into()))?;
        let s_pb = table_at_298("usgs.lead.entropy")?;
        let s_pbso4 = table_at_298("usgs.anglesite.entropy")?;
        let s_pbo2 = ledger_scalar("usgs.plattnerite.entropy")?;
        // Negative: PbSO4 + 2e- -> Pb + SO4^2-.
        let dg_n = 0.0 + g_so4 - g_pbso4;
        let ds_n = s_pb + s_so4 - s_pbso4;
        // Positive: PbO2 + SO4^2- + 4H+ + 2e- -> PbSO4 + 2H2O.
        let dg_p = g_pbso4 + 2.0 * g_w - g_pbo2 - g_so4;
        let ds_p = s_pbso4 + 2.0 * s_w - s_pbo2 - s_so4;
        // Oxygen: O2 + 4H+ + 4e- -> 2H2O.
        let dg_o = 2.0 * g_w;
        let ds_o = 2.0 * s_w - s_o2;
        let half = |dg: f64, ds: f64, n: f64| HalfCell {
            e0_v: -dg / (n * f),
            de0_dt_v_per_k: ds / (n * f),
        };
        Ok(PlateThermo {
            negative: half(dg_n, ds_n, 2.0),
            positive: half(dg_p, ds_p, 2.0),
            oxygen: half(dg_o, ds_o, 4.0),
            h_pb: 0.0,
            h_pbso4: ledger_scalar("usgs.anglesite.formation_enthalpy")?,
            h_pbo2: ledger_scalar("usgs.plattnerite.formation_enthalpy")?,
            h_pbo: ledger_scalar("usgs.litharge.formation_enthalpy")?,
            h_water: t.water_liquid.df_h_j,
            h_so4: t.sulfate_ion.df_h_j,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}
