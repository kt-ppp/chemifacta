/// R3 (docs/design/r3-preheater.md, docs/core/R3a.md): acid-base equilibrium,
/// aqueous speciation and stoichiometric lime helpers shared by the
/// countercurrent ammonia still column (`column.rs`) and lab/process callers.
use super::{ContactorDesign, RecoveryConditions, RecoveryError, Temperature, chemistry, require};
use crate::{
    brine_data::BrineDatabase,
    element::ElementTable,
    mixture::Mixture,
    species::{Phase, Species},
};
use serde::{Deserialize, Serialize};

/// One pre-heater stage, after its transfer (liquid inventories, mol).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PreheaterStage {
    /// Total dissolved carbonate (CO2(aq) + HCO3- + CO3^2-) left in the liquor.
    pub carbonate_mol: f64,
    /// Total ammonia (NH4+ + NH3(aq)) left in the liquor.
    pub ammonia_mol: f64,
    pub stripped_nh3_mol: f64,
    pub stripped_co2_mol: f64,
}

/// The pre-heated liquor and what the stages drove off.
#[derive(Debug, Clone, PartialEq)]
pub struct Preheated {
    /// The liquor, re-speciated at the still temperature (no carbamate).
    pub liquor: Mixture,
    pub stripped_nh3_mol: f64,
    pub stripped_co2_mol: f64,
    pub stages: Vec<PreheaterStage>,
    /// Carrier vapour each stage contacts, mol H2O(g).
    pub carrier_mol: f64,
    pub stage_efficiency: f64,
}

impl RecoveryConditions {
    /// Per-tray efficiency of the pre-heater, including the contact-time
    /// approach: the stripper's own trays (R1 fixed value or the R2 tray
    /// correlation); a packed still's pre-heater is sieve trays.
    pub fn preheater_stage_efficiency(&self) -> Result<f64, RecoveryError> {
        let approach = -(-self.contact_time_s / super::CONTACT_TIME_SCALE_S).exp_m1();
        let tray = match self.contactor {
            None => self.stage_efficiency,
            Some(ContactorDesign::Packed { .. }) => {
                let sieve = RecoveryConditions {
                    contactor: Some(ContactorDesign::SieveTray),
                    stages: self.preheater_stages,
                    ..*self
                };
                sieve.contactor_performance()?.stage_efficiency
            }
            Some(_) => self.contactor_performance()?.stage_efficiency,
        };
        let eta = tray * approach;
        require(
            eta.is_finite() && (0.0..=1.0).contains(&eta),
            "pre-heater efficiency failed",
        )?;
        Ok(eta)
    }
}

/// Acid-base constants at one temperature (molal, ideal activities).
#[derive(Debug, Clone, Copy)]
pub(super) struct Constants {
    pub(super) kw: f64,
    pub(super) ka1: f64,
    pub(super) ka2: f64,
    pub(super) kn: f64,
    pub(super) henry_nh3: f64,
    pub(super) henry_co2: f64,
}
impl Constants {
    pub(super) fn at(data: &BrineDatabase, t: f64) -> Result<Self, RecoveryError> {
        let k = |id: &str| -> Result<f64, RecoveryError> {
            let v = 10f64.powf(data.log10_k(id, Temperature(t)).map_err(chemistry)?);
            require(v.is_finite() && v > 0.0, "nonfinite acid-base constant")?;
            Ok(v)
        };
        Ok(Self {
            kw: k("kw")?,
            ka1: k("ka_carbonic_1")?,
            ka2: k("ka_carbonic_2")?,
            kn: k("ka_ammonium")?,
            henry_nh3: data
                .henry_mol_kg_atm("nh3", Temperature(t))
                .map_err(chemistry)?,
            henry_co2: data
                .henry_mol_kg_atm("co2", Temperature(t))
                .map_err(chemistry)?,
        })
    }
}

/// The acid-base system of a liquor: totals that the stages change, and the
/// spectator ions' charge.
#[derive(Debug, Clone, Copy)]
pub(super) struct System {
    pub(super) ammonia: f64,
    pub(super) carbonate: f64,
    /// Net charge (mol e) of every aqueous ion outside NH4+/HCO3-/CO3^2-/H+/OH-.
    pub(super) strong: f64,
    pub(super) water_kg: f64,
}

/// Speciation at hydrogen-ion molality `h`, in equilibrium with a carrier of
/// `carrier` mol (0: closed liquor). Returns (NH3 molality, CO2 molality,
/// gas-phase moles of NH3, gas-phase moles of CO2).
pub(super) fn at_h(s: &System, k: &Constants, h: f64, carrier: f64) -> (f64, f64, f64, f64) {
    let alpha_n = 1.0 + h / k.kn;
    let alpha_c = 1.0 + k.ka1 / h + k.ka1 * k.ka2 / (h * h);
    let liquid_n = k.henry_nh3 * s.water_kg * alpha_n;
    let liquid_c = k.henry_co2 * s.water_kg * alpha_c;
    let gas = |p: f64| {
        (
            if s.ammonia > 0.0 {
                s.ammonia * p / (p + liquid_n)
            } else {
                0.0
            },
            if s.carbonate > 0.0 {
                s.carbonate * p / (p + liquid_c)
            } else {
                0.0
            },
        )
    };
    let (x_n, x_c) = if carrier > 0.0 && (s.ammonia > 0.0 || s.carbonate > 0.0) {
        // Total gas P (1 atm): f(P) = P - G - x_N(P) - x_C(P) = 0 is strictly
        // increasing and convex on [G, G + ammonia + carbonate]. Safeguarded Newton
        // hits machine precision in ~5 iterations instead of 200 bisections.
        let (mut lo, mut hi) = (carrier, carrier + s.ammonia + s.carbonate);
        let mut p = carrier + 0.5 * (s.ammonia + s.carbonate);
        for _ in 0..24 {
            let (fn_val, fc_val) = gas(p);
            let fx = p - carrier - fn_val - fc_val;
            if fx > 0.0 {
                hi = p;
            } else {
                lo = p;
            }
            if fx.abs() <= 1e-14 * p || hi - lo <= 1e-14 * p {
                break;
            }
            let dfx =
                1.0 - if s.ammonia > 0.0 {
                    s.ammonia * liquid_n / ((p + liquid_n) * (p + liquid_n))
                } else {
                    0.0
                } - if s.carbonate > 0.0 {
                    s.carbonate * liquid_c / ((p + liquid_c) * (p + liquid_c))
                } else {
                    0.0
                };
            if dfx > 1e-15 {
                let next = p - fx / dfx;
                if next > lo && next < hi {
                    p = next;
                    continue;
                }
            }
            p = 0.5 * (lo + hi);
        }
        gas(p)
    } else {
        (0.0, 0.0)
    };
    let m_nh3 = (s.ammonia - x_n).max(0.0) / (s.water_kg * alpha_n);
    let m_co2 = (s.carbonate - x_c).max(0.0) / (s.water_kg * alpha_c);
    (m_nh3, m_co2, x_n, x_c)
}

/// Charge residual (mol/kg); increases with `h` (more NH4+, less carbonate).
fn charge(s: &System, k: &Constants, h: f64, carrier: f64) -> f64 {
    let (a, c, _, _) = at_h(s, k, h, carrier);
    s.strong / s.water_kg + a * h / k.kn + h
        - k.ka1 * c / h
        - 2.0 * k.ka1 * k.ka2 * c / (h * h)
        - k.kw / h
}

/// The log10 h bracket around a hint of [`solve_h_near`].
pub(super) const HINT_BRACKET: f64 = 0.02;

/// PERF3 2-C: the pH solve starts from the bracket `hint ± width`
/// (`HINT_BRACKET` before PERF3); when that bracket holds no root, from the
/// usual bracket, then the full range. A narrow width serves a state a small
/// step from the hint's (the column Jacobian's differences): the root is
/// found to the same 1e-13 in fewer steps.
pub(super) fn solve_h_near(
    s: &System,
    k: &Constants,
    carrier: f64,
    hint_log_h: Option<f64>,
    width: f64,
) -> Result<(f64, f64), RecoveryError> {
    let (lo_init, hi_init) = match hint_log_h {
        Some(lh) => ((lh - width).max(-18.0), (lh + width).min(6.0)),
        None => (-18.0, 6.0),
    };
    let (mut lo, mut hi) = (lo_init, hi_init);
    let mut f_lo = charge(s, k, 10f64.powf(lo), carrier);
    let mut f_hi = charge(s, k, 10f64.powf(hi), carrier);
    if !(f_lo <= 0.0 && f_hi >= 0.0) && width < HINT_BRACKET {
        return solve_h_near(s, k, carrier, hint_log_h, HINT_BRACKET);
    }
    if !(f_lo <= 0.0 && f_hi >= 0.0) {
        lo = -18.0;
        hi = 6.0;
        f_lo = charge(s, k, 10f64.powf(lo), carrier);
        f_hi = charge(s, k, 10f64.powf(hi), carrier);
    }
    require(
        f_lo <= 0.0 && f_hi >= 0.0,
        "pre-heater liquor outside the speciation range",
    )?;
    let mut last_side: i8 = 0;
    for iter in 0..56 {
        let mid = if iter % 4 != 3 && (hi - lo) < 6.0 && (f_hi - f_lo).abs() > 1e-30 {
            let sec = (lo * f_hi - hi * f_lo) / (f_hi - f_lo);
            if sec > lo + 0.01 * (hi - lo) && sec < hi - 0.01 * (hi - lo) {
                sec
            } else {
                0.5 * (lo + hi)
            }
        } else {
            0.5 * (lo + hi)
        };
        if mid <= lo || mid >= hi || (hi - lo) <= 1e-13 {
            break;
        }
        let fm = charge(s, k, 10f64.powf(mid), carrier);
        if fm == 0.0 {
            return Ok((10f64.powf(mid), mid));
        }
        if fm > 0.0 {
            hi = mid;
            f_hi = fm;
            if last_side == 1 {
                f_lo *= 0.5;
            }
            last_side = 1;
        } else {
            lo = mid;
            f_lo = fm;
            if last_side == -1 {
                f_hi *= 0.5;
            }
            last_side = -1;
        }
    }
    let log_h = 0.5 * (lo + hi);
    Ok((10f64.powf(log_h), log_h))
}

#[derive(Debug, Clone, Copy)]
pub(super) struct AqueousSpeciation {
    pub(super) water: f64,
    pub(super) ammonium: f64,
    pub(super) ammonia: f64,
    pub(super) co2: f64,
    pub(super) bicarb: f64,
    pub(super) carbonate: f64,
    pub(super) hydrogen: f64,
    pub(super) hydroxide: f64,
    pub(super) water_kg: f64,
    pub(super) log_h: f64,
}

/// Closed acid-base equilibrium speciation from conserved elemental totals:
/// `(N, C, strong_plus_2ca, total_oxygen, k, water_molar_kg)`.
pub(super) fn speciate_liquor(
    n_tot: f64,
    c_tot: f64,
    strong_eff: f64,
    oxygen_mol: f64,
    k: &Constants,
    water_molar_kg: f64,
) -> Result<AqueousSpeciation, RecoveryError> {
    speciate_liquor_hint(
        n_tot,
        c_tot,
        strong_eff,
        oxygen_mol,
        k,
        water_molar_kg,
        None,
    )
}

pub(super) fn speciate_liquor_hint(
    n_tot: f64,
    c_tot: f64,
    strong_eff: f64,
    oxygen_mol: f64,
    k: &Constants,
    water_molar_kg: f64,
    hint_log_h: Option<f64>,
) -> Result<AqueousSpeciation, RecoveryError> {
    speciate_liquor_near(
        n_tot,
        c_tot,
        strong_eff,
        oxygen_mol,
        k,
        water_molar_kg,
        hint_log_h,
        HINT_BRACKET,
    )
}

/// PERF3 2-C: [`speciate_liquor_hint`] whose pH solves start from the
/// bracket `hint ± width` ([`solve_h_near`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn speciate_liquor_near(
    n_tot: f64,
    c_tot: f64,
    strong_eff: f64,
    oxygen_mol: f64,
    k: &Constants,
    water_molar_kg: f64,
    hint_log_h: Option<f64>,
    width: f64,
) -> Result<AqueousSpeciation, RecoveryError> {
    let mut water_kg = (oxygen_mol * water_molar_kg).max(1e-12);
    let mut out = None;
    let mut last_log_h = hint_log_h;
    for _ in 0..3 {
        let sys = System {
            ammonia: n_tot,
            carbonate: c_tot,
            strong: strong_eff,
            water_kg,
        };
        let (h, log_h) = solve_h_near(&sys, k, 0.0, last_log_h, width)?;
        last_log_h = Some(log_h);
        let alpha_c = 1.0 + k.ka1 / h + k.ka1 * k.ka2 / (h * h);
        let mut co2 = c_tot / alpha_c;
        let mut bicarb = c_tot * (k.ka1 / h) / alpha_c;
        let mut carbonate = c_tot * (k.ka1 * k.ka2 / (h * h)) / alpha_c;
        let rest = c_tot - co2 - bicarb - carbonate;
        if co2 >= bicarb && co2 >= carbonate {
            co2 += rest;
        } else if bicarb >= carbonate {
            bicarb += rest;
        } else {
            carbonate += rest;
        }
        let (co2, bicarb, carbonate) = (co2.max(0.0), bicarb.max(0.0), carbonate.max(0.0));
        let needed = -strong_eff + bicarb + 2.0 * carbonate;
        let (ammonium, ammonia, hydrogen, hydroxide) = if needed < 0.0 {
            (0.0, n_tot, 0.0, -needed)
        } else if needed <= n_tot {
            (needed, n_tot - needed, 0.0, 0.0)
        } else {
            (n_tot, 0.0, needed - n_tot, 0.0)
        };
        let water = oxygen_mol - 3.0 * (bicarb + carbonate) - 2.0 * co2 - hydroxide;
        require(
            water.is_finite() && water > 0.0,
            "pre-heater solvent balance",
        )?;
        let next_w_kg = water * water_molar_kg;
        let converged = (next_w_kg - water_kg).abs() <= 1e-12 * water_kg;
        water_kg = next_w_kg;
        out = Some(AqueousSpeciation {
            water,
            ammonium,
            ammonia,
            co2,
            bicarb,
            carbonate,
            hydrogen,
            hydroxide,
            water_kg,
            log_h,
        });
        if converged {
            break;
        }
    }
    Ok(out.expect("speciate iterations >= 1"))
}

pub(super) struct Species7 {
    pub(super) water: Species,
    pub(super) ammonium: Species,
    pub(super) ammonia: Species,
    pub(super) co2: Species,
    pub(super) bicarbonate: Species,
    pub(super) carbonate: Species,
    pub(super) hydrogen: Species,
    pub(super) hydroxide: Species,
}
impl Species7 {
    pub(super) fn new(elements: &ElementTable) -> Result<Self, RecoveryError> {
        let s = |f, p| Species::parse(f, p, elements).map_err(chemistry);
        Ok(Self {
            water: s("H2O", Phase::Liquid)?,
            ammonium: s("NH4+", Phase::Aqueous)?,
            ammonia: s("NH3", Phase::Aqueous)?,
            co2: s("CO2", Phase::Aqueous)?,
            bicarbonate: s("HCO3-", Phase::Aqueous)?,
            carbonate: s("CO3^2-", Phase::Aqueous)?,
            hydrogen: s("H+", Phase::Aqueous)?,
            hydroxide: s("OH-", Phase::Aqueous)?,
        })
    }
    pub(super) fn acid_base(&self, s: &Species) -> bool {
        [
            &self.ammonium,
            &self.ammonia,
            &self.co2,
            &self.bicarbonate,
            &self.carbonate,
            &self.hydrogen,
            &self.hydroxide,
        ]
        .contains(&s)
    }
}

/// Free/fixed bookkeeping helper for tests and reports: total ammonia and
/// carbonate of a liquor (mol).
/// R3c.1 (docs/core/R3c.md 13 章): the **stoichiometric slaked lime** of a
/// liquor, mol Ca(OH)2: the lime that frees all its ammonia and precipitates
/// all its carbonate as calcite (PROC3's carbonate-first liming). In that
/// end state every C is in CaCO3, every N is NH3 and the solution's other
/// ions are balanced by Ca2+, so Ca = C_total + ½(Cl- − Na+ − …); with the
/// liquor's charge balance (NH4+ + Na+ + H+ = Cl- + HCO3- + 2 CO3^2- + OH-)
/// this is CO2(aq) + ½(NH4+ + HCO3- + H+ − OH-): CO2(aq) and HCO3- each
/// take one Ca(OH)2 (HCO3- frees one NH4+ with it), CO3^2- takes one and
/// frees two NH4+, every other NH4+ takes ½. A carbonate-free NH4Cl solution
/// gives ½ NH4+ (R1's definition, bit for bit).
pub fn lime_stoichiometric_mol(
    liquor: &Mixture,
    elements: &ElementTable,
) -> Result<f64, RecoveryError> {
    let sp = Species7::new(elements)?;
    let n = |s: &Species| liquor.amount(s).0;
    let mol = n(&sp.co2)
        + 0.5 * (n(&sp.ammonium) + n(&sp.bicarbonate) + n(&sp.hydrogen) - n(&sp.hydroxide));
    require(mol.is_finite(), "nonfinite stoichiometric lime")?;
    Ok(mol.max(0.0))
}

pub fn ammonia_and_carbonate(
    liquor: &Mixture,
    elements: &ElementTable,
) -> Result<(f64, f64), RecoveryError> {
    let sp = Species7::new(elements)?;
    let n = |s: &Species| liquor.amount(s).0;
    Ok((
        n(&sp.ammonium) + n(&sp.ammonia),
        n(&sp.co2) + n(&sp.bicarbonate) + n(&sp.carbonate),
    ))
}
