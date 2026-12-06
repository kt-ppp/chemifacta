//! Thermodynamic data of the aluminium cell from the USGS Bulletin 2131 rows in the ledger
//! (`data/ledger/elec4b.toml` for liquid aluminium and cryolite; corundum, graphite, carbon
//! monoxide and dioxide are read through the metallurgy tables) and the reversible voltage of
//! the cell reaction.

use std::sync::OnceLock;

use super::{params::params, species::Sp};
use crate::{
    electro::{Error, FARADAY_C_PER_MOL, GAS_CONSTANT},
    metallurgy::thermo::{Species, Thermochemistry},
};

type Table = Vec<[f64; 2]>;

#[derive(Debug, Clone)]
struct Tables {
    al_cp: Table,
    al_s: Table,
    al_h: Table,
    cry_h: Table,
}

fn table(id: &str) -> Result<Table, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    let p = ledger
        .property(id)
        .ok_or_else(|| Error::Data(format!("missing ledger property {id}")))?;
    if p.model != "table" {
        return Err(Error::Data(format!("{id} is not a table")));
    }
    Ok(p.values.as_chunks::<2>().0.to_vec())
}

fn tables() -> Result<&'static Tables, Error> {
    static T: OnceLock<Result<Tables, Error>> = OnceLock::new();
    T.get_or_init(|| {
        Ok(Tables {
            al_cp: table("usgs.aluminium_liquid.heat_capacity")?,
            al_s: table("usgs.aluminium_liquid.entropy")?,
            al_h: table("usgs.aluminium_liquid.enthalpy_increment")?,
            cry_h: table("usgs.cryolite.enthalpy_increment")?,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn thermochemistry() -> Result<&'static Thermochemistry, Error> {
    static T: OnceLock<Result<Thermochemistry, Error>> = OnceLock::new();
    T.get_or_init(Thermochemistry::builtin)
        .as_ref()
        .map_err(Clone::clone)
}

/// Linear interpolation in a table sorted by x, continued linearly with the slope of the
/// nearest two rows outside it (used only inside the energy solver's search, never for a
/// value that is reported from outside the printed range).
fn interp_ext(t: &[[f64; 2]], x: f64) -> f64 {
    let n = t.len();
    let i = t.partition_point(|r| r[0] <= x).clamp(1, n - 1);
    let (a, b) = (t[i - 1], t[i]);
    a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
}

/// Enthalpy of liquid aluminium relative to solid aluminium at 298.15 K, J/mol.
pub fn al_liquid_enthalpy(k: f64) -> Result<f64, Error> {
    Ok(interp_ext(&tables()?.al_h, k))
}

pub fn al_liquid_entropy(k: f64) -> Result<f64, Error> {
    Ok(interp_ext(&tables()?.al_s, k))
}

pub fn al_liquid_heat_capacity(k: f64) -> Result<f64, Error> {
    Ok(interp_ext(&tables()?.al_cp, k))
}

/// Enthalpy of a cryolite melt per atom, J/mol of atoms, relative to the solid at 298.15 K:
/// the solid rows up to 1200 K (continued with the last heat capacity) below the melting
/// range, the liquid rows from 1300 K (3 x the same Cp, supercooled below 1290 K) above
/// `t_liq`, and a straight line between that takes up the heat of fusion.
pub fn bath_enthalpy_per_atom(k: f64, t_liquidus_k: f64) -> Result<f64, Error> {
    let p = params()?;
    let t = tables()?;
    let rows = &t.cry_h;
    let solid: Vec<[f64; 2]> = rows.iter().copied().filter(|r| r[0] <= 1200.0).collect();
    let liquid: Vec<[f64; 2]> = rows.iter().copied().filter(|r| r[0] >= 1300.0).collect();
    let h_solid = |x: f64| interp_ext(&solid, x);
    let h_liquid = |x: f64| interp_ext(&liquid, x);
    let t_start = t_liquidus_k - p.bath.melting_width_k;
    let h = if k <= t_start {
        h_solid(k)
    } else if k >= t_liquidus_k {
        h_liquid(k)
    } else {
        let (a, b) = (h_solid(t_start), h_liquid(t_liquidus_k));
        a + (b - a) * (k - t_start) / (t_liquidus_k - t_start)
    };
    Ok(h / Sp::Cryolite.atoms())
}

/// Enthalpy of one mol of a species, J/mol (formation enthalpies of the reacting species,
/// sensible enthalpy of the fluorides, which do not react).
pub fn species_enthalpy(sp: Sp, k: f64, t_liquidus_k: f64) -> Result<f64, Error> {
    let tc = thermochemistry()?;
    Ok(match sp {
        Sp::Alumina => tc.at(Species::Corundum, k)?.enthalpy_j_per_mol,
        Sp::Carbon => tc.at(Species::Carbon, k)?.enthalpy_j_per_mol,
        Sp::Al => al_liquid_enthalpy(k)?,
        fl => fl.atoms() * bath_enthalpy_per_atom(k, t_liquidus_k)?,
    })
}

/// Enthalpy of the gas products at the cell temperature, J/mol.
pub fn co2_enthalpy(k: f64) -> Result<f64, Error> {
    Ok(thermochemistry()?
        .at(Species::CarbonDioxide, k)?
        .enthalpy_j_per_mol)
}

pub fn co_enthalpy(k: f64) -> Result<f64, Error> {
    Ok(thermochemistry()?
        .at(Species::CarbonMonoxide, k)?
        .enthalpy_j_per_mol)
}

/// Heat capacity of graphite, J/(mol K) (the crucible and the anodes).
pub fn carbon_heat_capacity(k: f64) -> Result<f64, Error> {
    Ok(thermochemistry()?
        .at(Species::Carbon, k)?
        .heat_capacity_j_per_mol_k)
}

/// Standard Gibbs energy of 2 Al2O3 + 3 C -> 4 Al(l) + 3 CO2 at `k` (corundum standard state
/// for the alumina, 1 bar CO2), J per 12 mol of electrons.
pub fn reaction_gibbs(k: f64) -> Result<f64, Error> {
    let tc = thermochemistry()?;
    let g = |s: Species| -> Result<f64, Error> { Ok(tc.at(s, k)?.gibbs_j_per_mol(k)) };
    let g_al = al_liquid_enthalpy(k)? - k * al_liquid_entropy(k)?;
    Ok(4.0 * g_al + 3.0 * g(Species::CarbonDioxide)?
        - 2.0 * g(Species::Corundum)?
        - 3.0 * g(Species::Carbon)?)
}

/// Reversible (decomposition) voltage of the cell reaction with CO2 at the anode, V: the
/// alumina has activity `a_alumina` (1 when saturated, against solid corundum) and the CO2 a
/// pressure `p_co2_bar`.
pub fn reversible_voltage(k: f64, a_alumina: f64, p_co2_bar: f64) -> Result<f64, Error> {
    if !(a_alumina.is_finite() && a_alumina > 0.0 && a_alumina <= 1.0 + 1e-9) {
        return Err(Error::Range("alumina activity outside (0, 1]"));
    }
    if !(p_co2_bar.is_finite() && p_co2_bar > 0.0) {
        return Err(Error::Input("CO2 pressure must be positive"));
    }
    let f = FARADAY_C_PER_MOL;
    let rt = GAS_CONSTANT * k;
    let dg = reaction_gibbs(k)? + rt * (3.0 * p_co2_bar.ln() - 2.0 * a_alumina.min(1.0).ln());
    Ok(dg / (12.0 * f))
}

/// Voltage at which the heat of the reaction is just supplied by the current (the
/// thermoneutral voltage) for the CO2 reaction at `k`, V: the enthalpy of the reaction per
/// 12 mol of electrons over 12 F.
pub fn thermoneutral_voltage(k: f64) -> Result<f64, Error> {
    let tc = thermochemistry()?;
    let h = |s: Species| -> Result<f64, Error> { Ok(tc.at(s, k)?.enthalpy_j_per_mol) };
    let dh = 4.0 * al_liquid_enthalpy(k)? + 3.0 * h(Species::CarbonDioxide)?
        - 2.0 * h(Species::Corundum)?
        - 3.0 * h(Species::Carbon)?;
    Ok(dh / (12.0 * FARADAY_C_PER_MOL))
}
