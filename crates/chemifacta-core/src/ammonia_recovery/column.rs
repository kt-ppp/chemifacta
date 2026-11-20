//! R3d: Countercurrent gas-liquid column solver for the Solvay ammonia still
//! (pre-heater trays + separated 3-tank/batch lime dissolution + countercurrent
//! stripping stages solved as one coupled stage column).
//!
//! Numerical method (Coordinator decision B2):
//! - Alternating sweeps (liquid downward, vapor upward) generate a physical
//!   initial temperature and composition profile.
//! - Block-tridiagonal damped Newton (7x7 blocks per stage: V_N, V_C, G, L_N,
//!   L_C, oxygen, T) converges the column to <1e-10 at fixed bottom steam G_bot.
//! - Outer bracketed secant loop on G_bot >= G_top matches the specified net
//!   top steam `G_top = steam_ratio * feed_water`, automatically supplying the
//!   additional live steam `G_cond = G_bot - G_top` condensed to warm cold feeds
//!   from 298.15 K (condensate enters liquid water and dilutes the liquor).
//!
//! Models & simplifications:
//! - Acid-base and Henry constants: existing M3a PHREEQC analytical laws
//!   (pure-water proxy; no carbamate NH2COO- or concentrated-brine gamma).
//! - CO2 dehydration (HCO3- -> CO2): local equilibrium [簡略化] (no finite
//!   dehydration kinetics; see docs/core/R3d.md for 0-43 C literature bounds).
//! - Water vapor pressure: Antoine equation 1..100 C (Lange/Perry [データ],
//!   log10(p_mmHg) = 8.07131 - 1730.63 / (233.426 + T_C)); pure-water Raoult
//!   limit without brine boiling-point elevation [簡略化].

use super::{
    REFERENCE_K, RecoveryError, chemistry,
    lime::{self, LimeStageConditions, Liquid},
    preheater::{
        Constants, HINT_BRACKET, PreheaterStage, System, at_h, solve_h_near, speciate_liquor_near,
    },
};
use crate::{
    brine_data::{BrineDatabase, CompiledConstant},
    element::ElementTable,
    high_temperature::{FastEnthalpy, HighTemperatureDatabase},
    species::{Phase, Species},
    units::Temperature,
};

const SOLVENT_HEAT_CAP_J_PER_KG_K: f64 = 4184.0;
const NEWTON_MAX_ITERS: usize = 24;
const NEWTON_TOL: f64 = 1e-11;
const OUTER_MAX_ITERS: usize = 24;
/// PERF3 2-B [numerical method]: the stage Newton re-solves the lime tanks
/// (`lime::solve_tanks`, most of a column's time) only when the dissolution
/// box's inputs (the pre-heater outlet liquid and the vapour rising into the
/// box) moved by more than this relative share since its last full solve;
/// in between the consumed lime is held and the box's mass and enthalpy are
/// still balanced. A column is accepted only with a fresh full solve.
/// PERF3c: 1e-4 (PERF3b 1e-5; the results moved at most 2.5e-11, 1e-3
/// moved them 1.6e-10 and was not taken).
const LIME_HOLD_TOLERANCE: f64 = 1e-4;
/// PERF3 2-C [numerical method]: the Jacobian's differenced states lie a
/// step of 1e-7 from the evaluated state, so their pH solves start from
/// this bracket around its root (the usual one if the root is outside):
/// the same 1e-13 in fewer steps.
const JACOBIAN_BRACKET: f64 = 1e-5;
/// PERF3c (e) [numerical method]: the stage Newton reuses its Jacobian while
/// a step reduces the residual norm to at most this share of the previous
/// one, for at most `JACOBIAN_REUSE_MAX` steps in a row (simplified Newton).
/// The convergence test is unchanged.
const JACOBIAN_REUSE_CONTRACTION: f64 = 0.5;
const JACOBIAN_REUSE_MAX: usize = 8;

#[derive(Debug, Clone, Copy)]
pub(super) struct ColumnInput {
    pub(super) n_in: f64,
    pub(super) c_in: f64,
    pub(super) ca_aq_in: f64,
    pub(super) oxygen_liq_in: f64,
    pub(super) strong_liq_in: f64,
    pub(super) water_liq_kg: f64,
    pub(super) solid_lime_in: f64,
    pub(super) solid_calcite_in: f64,
    pub(super) milk_water_mol: f64,
    pub(super) milk_c_in: f64,
    pub(super) milk_n_in: f64,
    pub(super) milk_ca_in: f64,
    pub(super) milk_strong_in: f64,
    pub(super) milk_oxygen_in: f64,
    pub(super) water_molar_kg: f64,
}

#[derive(Debug, Clone)]
pub(super) struct ColumnSpec {
    pub(super) preheater_stages: u32,
    pub(super) stripping_stages: u32,
    pub(super) preheater_eta: f64,
    pub(super) stripping_eta: f64,
    pub(super) temperature_k: f64,
    pub(super) g_top_target_mol: f64,
    pub(super) has_dissolution: bool,
    pub(super) lime_stage: LimeStageConditions,
    pub(super) lime_kinetic_scales: [f64; 2],
}

#[derive(Debug, Clone)]
pub(super) struct ColumnOutput {
    pub(super) preheater_stages: Vec<PreheaterStage>,
    pub(super) pre_n: f64,
    pub(super) pre_c: f64,
    pub(super) pre_ox: f64,
    pub(super) bot_n: f64,
    pub(super) bot_c: f64,
    pub(super) bot_ca: f64,
    pub(super) bot_ox: f64,
    pub(super) top_nh3_mol: f64,
    pub(super) top_co2_mol: f64,
    pub(super) preheater_nh3_mol: f64,
    pub(super) preheater_co2_mol: f64,
    pub(super) g_top_mol: f64,
    pub(super) g_bot_mol: f64,
    pub(super) t_top_k: f64,
    pub(super) t_bot_k: f64,
    pub(super) unreacted_lime_mol: f64,
    pub(super) consumed_lime_mol: f64,
    pub(super) precipitated_calcite_mol: f64,
    pub(super) steam_boiler_j: f64,
    pub(super) cooler_heat_j: f64,
}

/// Pure-water saturation vapor pressure (atm) from the standard 1..100 C Antoine
/// correlation: log10(p_mmHg) = 8.07131 - 1730.63 / (233.426 + T_C).
pub(super) fn water_vapor_pressure_atm(t_k: f64) -> f64 {
    let t_c = t_k - 273.15;
    10f64.powf(8.07131 - 1730.63 / (233.426 + t_c)) / 760.0
}

fn water_saturation_temp_k(p_atm: f64) -> f64 {
    let p_mmhg = (p_atm * 760.0).max(1e-6);
    273.15 + 1730.63 / (8.07131 - p_mmhg.log10()) - 233.426
}

struct ThermalProps<'a> {
    data: &'a BrineDatabase,
    thermal: &'a HighTemperatureDatabase,
    c_kw: CompiledConstant<'a>,
    c_ka1: CompiledConstant<'a>,
    c_ka2: CompiledConstant<'a>,
    c_kn: CompiledConstant<'a>,
    c_henry_nh3: CompiledConstant<'a>,
    c_henry_co2: CompiledConstant<'a>,
    f_h2o_l: FastEnthalpy<'a>,
    f_h2o_g: FastEnthalpy<'a>,
    f_nh3_g: FastEnthalpy<'a>,
    f_co2_g: FastEnthalpy<'a>,
    f_lime_s: FastEnthalpy<'a>,
    f_calcite_s: FastEnthalpy<'a>,
    h2o_l: Species,
    h2o_g: Species,
    nh3_g: Species,
    co2_g: Species,
    lime_s: Species,
    calcite_s: Species,
    t_still_k: f64,
    k_ref: Constants,
    k_still: Constants,
    h_still_h2o_l: f64,
    h_still_h2o_g: f64,
    h_still_nh3_g: f64,
    h_still_co2_g: f64,
    h_still_lime_s: f64,
    h_still_calcite_s: f64,
    h298_h2o_l: f64,
    h298_h2o_g: f64,
    h298_nh3_g: f64,
    h298_co2_g: f64,
    h298_lime_s: f64,
    h298_calcite_s: f64,
    h298_nh4: f64,
    h298_nh3_aq: f64,
    h298_co2_aq: f64,
    h298_hco3: f64,
    h298_co3: f64,
    h298_oh: f64,
    h298_ca: f64,
}

impl<'a> ThermalProps<'a> {
    fn new(
        data: &'a BrineDatabase,
        thermal: &'a HighTemperatureDatabase,
        elements: &ElementTable,
        t_still_k: f64,
    ) -> Result<Self, RecoveryError> {
        let sp = |f, p| Species::parse(f, p, elements).map_err(chemistry);
        let h_at = |s: &Species, t_k: f64| -> Result<f64, RecoveryError> {
            Ok(thermal
                .state(s, Temperature(t_k))
                .map_err(chemistry)?
                .h_j_per_mol)
        };
        let h298 = |f, p| -> Result<f64, RecoveryError> { h_at(&sp(f, p)?, REFERENCE_K) };
        let h2o_l = sp("H2O", Phase::Liquid)?;
        let h2o_g = sp("H2O", Phase::Gas)?;
        let nh3_g = sp("NH3", Phase::Gas)?;
        let co2_g = sp("CO2", Phase::Gas)?;
        let lime_s = sp("Ca(OH)2", Phase::Solid)?;
        let calcite_s = sp("CaCO3", Phase::Solid)?;
        Ok(Self {
            data,
            thermal,
            c_kw: data.compile_constant("kw").map_err(chemistry)?,
            c_ka1: data.compile_constant("ka_carbonic_1").map_err(chemistry)?,
            c_ka2: data.compile_constant("ka_carbonic_2").map_err(chemistry)?,
            c_kn: data.compile_constant("ka_ammonium").map_err(chemistry)?,
            c_henry_nh3: data.compile_henry("nh3").map_err(chemistry)?,
            c_henry_co2: data.compile_henry("co2").map_err(chemistry)?,
            f_h2o_l: thermal.fast_enthalpy(&h2o_l).map_err(chemistry)?,
            f_h2o_g: thermal.fast_enthalpy(&h2o_g).map_err(chemistry)?,
            f_nh3_g: thermal.fast_enthalpy(&nh3_g).map_err(chemistry)?,
            f_co2_g: thermal.fast_enthalpy(&co2_g).map_err(chemistry)?,
            f_lime_s: thermal.fast_enthalpy(&lime_s).map_err(chemistry)?,
            f_calcite_s: thermal.fast_enthalpy(&calcite_s).map_err(chemistry)?,
            t_still_k,
            k_ref: Constants::at(data, REFERENCE_K)?,
            k_still: Constants::at(data, t_still_k)?,
            h_still_h2o_l: h_at(&h2o_l, t_still_k)?,
            h_still_h2o_g: h_at(&h2o_g, t_still_k)?,
            h_still_nh3_g: h_at(&nh3_g, t_still_k)?,
            h_still_co2_g: h_at(&co2_g, t_still_k)?,
            h_still_lime_s: h_at(&lime_s, t_still_k)?,
            h_still_calcite_s: h_at(&calcite_s, t_still_k)?,
            h298_h2o_l: h_at(&h2o_l, REFERENCE_K)?,
            h298_h2o_g: h_at(&h2o_g, REFERENCE_K)?,
            h298_nh3_g: h_at(&nh3_g, REFERENCE_K)?,
            h298_co2_g: h_at(&co2_g, REFERENCE_K)?,
            h298_lime_s: h_at(&lime_s, REFERENCE_K)?,
            h298_calcite_s: h_at(&calcite_s, REFERENCE_K)?,
            h2o_l,
            h2o_g,
            nh3_g,
            co2_g,
            lime_s,
            calcite_s,
            h298_nh4: h298("NH4+", Phase::Aqueous)?,
            h298_nh3_aq: h298("NH3", Phase::Aqueous)?,
            h298_co2_aq: h298("CO2", Phase::Aqueous)?,
            h298_hco3: h298("HCO3-", Phase::Aqueous)?,
            h298_co3: h298("CO3^2-", Phase::Aqueous)?,
            h298_oh: h298("OH-", Phase::Aqueous)?,
            h298_ca: h298("Ca^2+", Phase::Aqueous)?,
        })
    }

    fn constants_at(&self, t_k: f64) -> Result<Constants, RecoveryError> {
        if t_k == self.t_still_k {
            return Ok(self.k_still);
        }
        if t_k == REFERENCE_K {
            return Ok(self.k_ref);
        }
        let k = |c: &CompiledConstant<'_>| -> Result<f64, RecoveryError> {
            let v = 10f64.powf(c.log10_k(Temperature(t_k)).map_err(chemistry)?);
            super::require(v.is_finite() && v > 0.0, "nonfinite acid-base constant")?;
            Ok(v)
        };
        Ok(Constants {
            kw: k(&self.c_kw)?,
            ka1: k(&self.c_ka1)?,
            ka2: k(&self.c_ka2)?,
            kn: k(&self.c_kn)?,
            henry_nh3: k(&self.c_henry_nh3)?,
            henry_co2: k(&self.c_henry_co2)?,
        })
    }

    fn h_species(&self, sp: &Species, t_k: f64) -> Result<f64, RecoveryError> {
        if t_k == self.t_still_k {
            if std::ptr::eq(sp, &self.h2o_l) {
                return Ok(self.h_still_h2o_l);
            } else if std::ptr::eq(sp, &self.h2o_g) {
                return Ok(self.h_still_h2o_g);
            } else if std::ptr::eq(sp, &self.nh3_g) {
                return Ok(self.h_still_nh3_g);
            } else if std::ptr::eq(sp, &self.co2_g) {
                return Ok(self.h_still_co2_g);
            } else if std::ptr::eq(sp, &self.lime_s) {
                return Ok(self.h_still_lime_s);
            } else if std::ptr::eq(sp, &self.calcite_s) {
                return Ok(self.h_still_calcite_s);
            }
        } else if t_k == REFERENCE_K {
            if std::ptr::eq(sp, &self.h2o_l) {
                return Ok(self.h298_h2o_l);
            } else if std::ptr::eq(sp, &self.h2o_g) {
                return Ok(self.h298_h2o_g);
            } else if std::ptr::eq(sp, &self.nh3_g) {
                return Ok(self.h298_nh3_g);
            } else if std::ptr::eq(sp, &self.co2_g) {
                return Ok(self.h298_co2_g);
            } else if std::ptr::eq(sp, &self.lime_s) {
                return Ok(self.h298_lime_s);
            } else if std::ptr::eq(sp, &self.calcite_s) {
                return Ok(self.h298_calcite_s);
            }
        } else if std::ptr::eq(sp, &self.h2o_l) {
            return self.f_h2o_l.at(Temperature(t_k)).map_err(chemistry);
        } else if std::ptr::eq(sp, &self.h2o_g) {
            return self.f_h2o_g.at(Temperature(t_k)).map_err(chemistry);
        } else if std::ptr::eq(sp, &self.nh3_g) {
            return self.f_nh3_g.at(Temperature(t_k)).map_err(chemistry);
        } else if std::ptr::eq(sp, &self.co2_g) {
            return self.f_co2_g.at(Temperature(t_k)).map_err(chemistry);
        } else if std::ptr::eq(sp, &self.lime_s) {
            return self.f_lime_s.at(Temperature(t_k)).map_err(chemistry);
        } else if std::ptr::eq(sp, &self.calcite_s) {
            return self.f_calcite_s.at(Temperature(t_k)).map_err(chemistry);
        }
        Ok(self
            .thermal
            .state(sp, Temperature(t_k))
            .map_err(chemistry)?
            .h_j_per_mol)
    }

    fn h_vapor(&self, vn: f64, vc: f64, g: f64, t_k: f64) -> Result<f64, RecoveryError> {
        let mut h = 0.0;
        if g > 0.0 {
            h += g * self.h_species(&self.h2o_g, t_k)?;
        }
        if vn > 0.0 {
            h += vn * self.h_species(&self.nh3_g, t_k)?;
        }
        if vc > 0.0 {
            h += vc * self.h_species(&self.co2_g, t_k)?;
        }
        Ok(h)
    }

    #[allow(clippy::too_many_arguments)]
    fn h_liquid(
        &self,
        n: f64,
        c: f64,
        ca: f64,
        strong_spectator: f64,
        oxygen: f64,
        t_k: f64,
        k: &Constants,
        solid_lime: f64,
        solid_calcite: f64,
        water_molar_kg: f64,
    ) -> Result<(f64, f64), RecoveryError> {
        let (h, w_kg, _) = self.h_liquid_hint(
            n,
            c,
            ca,
            strong_spectator,
            oxygen,
            t_k,
            k,
            solid_lime,
            solid_calcite,
            water_molar_kg,
            None,
        )?;
        Ok((h, w_kg))
    }

    #[allow(clippy::too_many_arguments)]
    fn h_liquid_hint(
        &self,
        n: f64,
        c: f64,
        ca: f64,
        strong_spectator: f64,
        oxygen: f64,
        t_k: f64,
        k: &Constants,
        solid_lime: f64,
        solid_calcite: f64,
        water_molar_kg: f64,
        hint_log_h: Option<f64>,
    ) -> Result<(f64, f64, f64), RecoveryError> {
        self.h_liquid_near(
            n,
            c,
            ca,
            strong_spectator,
            oxygen,
            t_k,
            k,
            solid_lime,
            solid_calcite,
            water_molar_kg,
            hint_log_h,
            HINT_BRACKET,
        )
    }

    /// [`Self::h_liquid_hint`] whose pH solves start from `hint ± width`.
    #[allow(clippy::too_many_arguments)]
    fn h_liquid_near(
        &self,
        n: f64,
        c: f64,
        ca: f64,
        strong_spectator: f64,
        oxygen: f64,
        t_k: f64,
        k: &Constants,
        solid_lime: f64,
        solid_calcite: f64,
        water_molar_kg: f64,
        hint_log_h: Option<f64>,
        width: f64,
    ) -> Result<(f64, f64, f64), RecoveryError> {
        let spec = speciate_liquor_near(
            n,
            c,
            strong_spectator + 2.0 * ca,
            oxygen,
            k,
            water_molar_kg,
            hint_log_h,
            width,
        )?;
        let h_l = self.h_species(&self.h2o_l, t_k)?;
        let mut h = spec.water * h_l
            + spec.ammonia * self.h298_nh3_aq
            + spec.ammonium * self.h298_nh4
            + spec.co2 * self.h298_co2_aq
            + spec.bicarb * self.h298_hco3
            + spec.carbonate * self.h298_co3
            + spec.hydroxide * self.h298_oh
            + ca * self.h298_ca;
        if solid_lime > 0.0 {
            h += solid_lime * self.h_species(&self.lime_s, t_k)?;
        }
        if solid_calcite > 0.0 {
            h += solid_calcite * self.h_species(&self.calcite_s, t_k)?;
        }
        Ok((h, spec.water_kg, spec.log_h))
    }
}

/// Equilibrium vapor (x_N*, x_C*) over the combined stage inventory `(L_in + V_in)`.
fn stage_equilibrium_hint(
    n_tot: f64,
    c_tot: f64,
    strong_eff: f64,
    w_kg: f64,
    k: &Constants,
    g_mol: f64,
    hint_log_h: Option<f64>,
) -> Result<(f64, f64, f64), RecoveryError> {
    stage_equilibrium_near(
        n_tot,
        c_tot,
        strong_eff,
        w_kg,
        k,
        g_mol,
        hint_log_h,
        HINT_BRACKET,
    )
}

/// [`stage_equilibrium_hint`] whose pH solve starts from `hint ± width`.
#[allow(clippy::too_many_arguments)]
fn stage_equilibrium_near(
    n_tot: f64,
    c_tot: f64,
    strong_eff: f64,
    w_kg: f64,
    k: &Constants,
    g_mol: f64,
    hint_log_h: Option<f64>,
    width: f64,
) -> Result<(f64, f64, f64), RecoveryError> {
    if g_mol <= 0.0 {
        return Ok((0.0, 0.0, -7.0));
    }
    let sys = System {
        ammonia: n_tot,
        carbonate: c_tot,
        strong: strong_eff,
        water_kg: w_kg,
    };
    let (h, log_h) = solve_h_near(&sys, k, g_mol, hint_log_h, width)?;
    let (_, _, x_n, x_c) = at_h(&sys, k, h, g_mol);
    Ok((x_n, x_c, log_h))
}

#[derive(Clone, Copy)]
struct StageState {
    vn: f64,
    vc: f64,
    g: f64,
    ln: f64,
    lc: f64,
    ox: f64,
    t: f64,
}

impl StageState {
    fn get(self, idx: usize) -> f64 {
        match idx {
            0 => self.vn,
            1 => self.vc,
            2 => self.g,
            3 => self.ln,
            4 => self.lc,
            5 => self.ox,
            _ => self.t,
        }
    }
    fn with(mut self, idx: usize, v: f64) -> Self {
        match idx {
            0 => self.vn = v,
            1 => self.vc = v,
            2 => self.g = v,
            3 => self.ln = v,
            4 => self.lc = v,
            5 => self.ox = v,
            _ => self.t = v,
        }
        self
    }
}

#[derive(Clone, Copy)]
struct LiquidIn {
    ln: f64,
    lc: f64,
    ca: f64,
    ox: f64,
    t: f64,
    solid_lime: f64,
    solid_calcite: f64,
    eta: f64,
}

#[derive(Clone, Copy)]
struct DissolutionState {
    ln: f64,
    lc: f64,
    ca: f64,
    ox: f64,
    t: f64,
    unreacted_lime: f64,
    consumed_lime: f64,
    precipitated_calcite: f64,
    total_calcite: f64,
    g_above: f64,
    q_cool: f64,
}

/// Solve cold pre-heater liquor + cold lime milk meeting rising stripping
/// top gas `(vn_up, vc_up, g_up, t_up)`: condenses steam into the slurry,
/// evaluates PROC4b dissolution tanks (transfer = 0), and balances enthalpy.
#[allow(clippy::too_many_arguments)]
fn solve_dissolution(
    tp: &ThermalProps,
    inp: &ColumnInput,
    spec: &ColumnSpec,
    pre_n: f64,
    pre_c: f64,
    pre_ox: f64,
    pre_t: f64,
    vn_up: f64,
    vc_up: f64,
    g_up: f64,
    t_up: f64,
    fixed_consumed: Option<f64>,
) -> Result<DissolutionState, RecoveryError> {
    let mw = inp.water_molar_kg;
    let k_pre = tp.constants_at(pre_t)?;
    let (h_pre, w_pre_kg) = tp.h_liquid(
        pre_n,
        pre_c,
        inp.ca_aq_in,
        inp.strong_liq_in,
        pre_ox,
        pre_t,
        &k_pre,
        0.0,
        0.0,
        mw,
    )?;
    let (h_milk, w_milk_kg) = if inp.milk_oxygen_in + inp.milk_water_mol > 0.0 {
        let k_ref = tp.constants_at(REFERENCE_K)?;
        tp.h_liquid(
            inp.milk_n_in,
            inp.milk_c_in,
            inp.milk_ca_in,
            inp.milk_strong_in,
            inp.milk_oxygen_in + inp.milk_water_mol,
            REFERENCE_K,
            &k_ref,
            inp.solid_lime_in,
            inp.solid_calcite_in,
            mw,
        )?
    } else {
        let h_solids = inp.solid_lime_in * tp.h_species(&tp.lime_s, REFERENCE_K)?
            + inp.solid_calcite_in * tp.h_species(&tp.calcite_s, REFERENCE_K)?;
        (h_solids, 0.0)
    };
    let h_v_up = tp.h_vapor(vn_up, vc_up, g_up, t_up)?;
    let h_tot_in = h_pre + h_milk + h_v_up;

    let n_diss_in = pre_n + inp.milk_n_in;
    let c_diss_in = pre_c + inp.milk_c_in;
    let ca_diss_in = inp.ca_aq_in + inp.milk_ca_in;
    let strong_diss = inp.strong_liq_in + inp.milk_strong_in;
    let ox_base = pre_ox + inp.milk_oxygen_in + inp.milk_water_mol;

    let t_cap = spec.temperature_k.min(t_up).max(REFERENCE_K);
    let mut t_d = t_cap;
    let mut d_g = 0.0_f64;
    let cp_est = (w_pre_kg + w_milk_kg).max(1e-9) * SOLVENT_HEAT_CAP_J_PER_KG_K;

    let mut consumed = match fixed_consumed {
        Some(c) => c,
        None => {
            let init_out = lime::solve_tanks(
                Liquid {
                    n: n_diss_in,
                    c: c_diss_in,
                    ca: ca_diss_in,
                    oxygen: ox_base,
                    strong: strong_diss,
                },
                inp.solid_lime_in,
                tp.data,
                &spec.lime_stage,
                t_d,
                0.0,
                spec.lime_kinetic_scales,
            )?;
            init_out.consumed_mol
        }
    };

    struct DissEval {
        ln: f64,
        lc: f64,
        ca: f64,
        ox: f64,
        unreact: f64,
        precip: f64,
        tot_calcite: f64,
        h_l_d: f64,
    }
    let eval_with_consumed =
        |d_g_val: f64, t_d_val: f64, c_mol: f64| -> Result<DissEval, RecoveryError> {
            let diss = c_mol.clamp(0.0, inp.solid_lime_in);
            let y = c_diss_in.min(ca_diss_in + diss);
            let ca_d = (ca_diss_in + diss - y).max(0.0);
            let lc_d = c_diss_in - y;
            let ox_d = ox_base + d_g_val + 2.0 * diss - 3.0 * y;
            let unreact = (inp.solid_lime_in - diss).max(0.0);
            let tot_calcite = inp.solid_calcite_in + y;
            let k_d = tp.constants_at(t_d_val)?;
            let (h_l_d, _) = tp.h_liquid(
                n_diss_in,
                lc_d,
                ca_d,
                strong_diss,
                ox_d,
                t_d_val,
                &k_d,
                unreact,
                tot_calcite,
                mw,
            )?;
            Ok(DissEval {
                ln: n_diss_in,
                lc: lc_d,
                ca: ca_d,
                ox: ox_d,
                unreact,
                precip: y,
                tot_calcite,
                h_l_d,
            })
        };

    for _ in 0..8 {
        let h_l_d = eval_with_consumed(d_g, t_d, consumed)?.h_l_d;
        let g_above = (g_up - d_g).max(0.0);
        let t_gas_out = if spec.preheater_stages > 0 { t_up } else { t_d };
        let h_v_above = tp.h_vapor(vn_up, vc_up, g_above, t_gas_out)?;
        let err_h = h_l_d + h_v_above - h_tot_in;
        let d_h_vap = (tp.h_species(&tp.h2o_g, t_up)? - tp.h_species(&tp.h2o_l, t_d)?).max(1000.0);
        let d_g_new = (d_g + err_h / d_h_vap).clamp(0.0, g_up);
        let t_d_new = if d_g_new == 0.0 && err_h < 0.0 {
            (t_d + (-err_h) / cp_est).clamp(REFERENCE_K, spec.temperature_k)
        } else if d_g_new >= g_up && err_h > 0.0 {
            (t_d - err_h / cp_est).clamp(REFERENCE_K, t_cap)
        } else {
            t_cap
        };
        if (d_g_new - d_g).abs() <= 1e-12 * (g_up + ox_base).max(1e-15)
            && (t_d_new - t_d).abs() < 1e-9
        {
            d_g = d_g_new;
            t_d = t_d_new;
            break;
        }
        d_g = if (t_d_new - t_d).abs() < 1e-9 {
            d_g_new
        } else {
            0.5 * (d_g + d_g_new)
        };
        t_d = if (t_d_new - t_d).abs() < 1.0 {
            t_d_new
        } else {
            0.5 * (t_d + t_d_new)
        };
    }

    if fixed_consumed.is_none() {
        let exact = lime::solve_tanks(
            Liquid {
                n: n_diss_in,
                c: c_diss_in,
                ca: ca_diss_in,
                oxygen: ox_base + d_g,
                strong: strong_diss,
            },
            inp.solid_lime_in,
            tp.data,
            &spec.lime_stage,
            t_d,
            0.0,
            spec.lime_kinetic_scales,
        )?;
        consumed = exact.consumed_mol;
        let h_l_d = eval_with_consumed(d_g, t_d, consumed)?.h_l_d;
        let g_above = (g_up - d_g).max(0.0);
        let t_gas_out = if spec.preheater_stages > 0 { t_up } else { t_d };
        let h_v_above = tp.h_vapor(vn_up, vc_up, g_above, t_gas_out)?;
        let err_h = h_l_d + h_v_above - h_tot_in;
        let d_h_vap = (tp.h_species(&tp.h2o_g, t_up)? - tp.h_species(&tp.h2o_l, t_d)?).max(1000.0);
        d_g = (d_g + err_h / d_h_vap).clamp(0.0, g_up);
    }

    let DissEval {
        ln,
        lc: lc_d,
        ca: ca_d,
        ox: ox_d,
        unreact,
        precip,
        tot_calcite,
        h_l_d,
    } = eval_with_consumed(d_g, t_d, consumed)?;
    let g_above = (g_up - d_g).max(0.0);
    let t_gas_out = if spec.preheater_stages > 0 { t_up } else { t_d };
    let h_v_above = tp.h_vapor(vn_up, vc_up, g_above, t_gas_out)?;
    let q_cool = (h_tot_in - (h_l_d + h_v_above)).max(0.0);

    Ok(DissolutionState {
        ln,
        lc: lc_d,
        ca: ca_d,
        ox: ox_d,
        t: t_d,
        unreacted_lime: unreact,
        consumed_lime: consumed,
        precipitated_calcite: precip,
        total_calcite: tot_calcite,
        g_above,
        q_cool,
    })
}

/// Local single-stage mass + enthalpy solver used by the alternating sweeps.
#[allow(clippy::too_many_arguments)]
fn solve_local_stage(
    tp: &ThermalProps,
    liq: &LiquidIn,
    strong_spectator: f64,
    vn_in: f64,
    vc_in: f64,
    g_in: f64,
    t_v_in: f64,
    t_still: f64,
    p_col: f64,
    mw: f64,
    init: Option<(f64, f64)>,
) -> Result<(StageState, f64), RecoveryError> {
    let k_in = tp.constants_at(liq.t)?;
    let (h_l_in, w_in_kg) = tp.h_liquid(
        liq.ln,
        liq.lc,
        liq.ca,
        strong_spectator,
        liq.ox,
        liq.t,
        &k_in,
        liq.solid_lime,
        liq.solid_calcite,
        mw,
    )?;
    let h_v_in = tp.h_vapor(vn_in, vc_in, g_in, t_v_in)?;
    let h_tot_in = h_l_in + h_v_in;
    let strong_eff = strong_spectator + 2.0 * liq.ca;

    let (mut g_j, mut t_j) = init.unwrap_or((g_in, t_still.min(t_v_in).max(REFERENCE_K)));
    t_j = t_j.clamp(REFERENCE_K, t_still);
    let mut vn = vn_in;
    let mut vc = vc_in;
    let scale = (w_in_kg / mw + g_in).max(1e-12);

    let mut hint_eq: Option<f64> = None;
    let mut hint_liq: Option<f64> = None;
    for _ in 0..8 {
        let k_j = tp.constants_at(t_j)?;
        let w_est_kg = (w_in_kg + (g_in - g_j) * mw).max(0.05 * w_in_kg).max(1e-15);
        let (x_n, x_c, lh_eq) = stage_equilibrium_hint(
            liq.ln + vn_in,
            liq.lc + vc_in,
            strong_eff,
            w_est_kg,
            &k_j,
            g_j.max(1e-14 * scale),
            hint_eq,
        )?;
        hint_eq = Some(lh_eq);
        if g_j <= 1e-13 * scale && liq.eta == 0.0 {
            vn = vn_in;
            vc = vc_in;
        } else {
            vn = vn_in + liq.eta * (x_n - vn_in);
            vc = vc_in + liq.eta * (x_c - vc_in);
        }
        let ln_o = (liq.ln + vn_in - vn).max(0.0);
        let lc_o = (liq.lc + vc_in - vc).max(0.0);
        let ox_o = (liq.ox + (g_in - g_j) - 2.0 * (vc - vc_in)).max(1e-12 * scale);
        let (h_l_o, w_o_kg, lh_l) = tp.h_liquid_hint(
            ln_o,
            lc_o,
            liq.ca,
            strong_spectator,
            ox_o,
            t_j,
            &k_j,
            liq.solid_lime,
            liq.solid_calcite,
            mw,
            hint_liq,
        )?;
        hint_liq = Some(lh_l);
        let h_v_nc = tp.h_vapor(vn, vc, 0.0, t_j)?;
        let d_h_vap = (tp.h_species(&tp.h2o_g, t_j)? - tp.h_species(&tp.h2o_l, t_j)?).max(1000.0);
        let g_raw =
            g_j + (h_tot_in - (h_l_o + h_v_nc + g_j * tp.h_species(&tp.h2o_g, t_j)?)) / d_h_vap;
        let max_boil = g_in + (liq.ox * 0.5).max(0.0);
        let mut g_next = g_raw.clamp(0.0, max_boil);
        if g_next > g_in && t_still < 373.14 {
            let y_h2o = g_next / (g_next + vn + vc).max(1e-15);
            if water_vapor_pressure_atm(t_still) < p_col * y_h2o {
                g_next = g_in;
            }
        }
        let t_next = if g_next > 1e-12 * scale {
            let y_h2o = g_next / (g_next + vn + vc);
            water_saturation_temp_k(p_col * y_h2o).clamp(REFERENCE_K, t_still)
        } else {
            g_next = 0.0;
            let ox_0 = (liq.ox + g_in - 2.0 * (vc - vc_in)).max(1e-12 * scale);
            let (h_l_0, _) = tp.h_liquid(
                ln_o,
                lc_o,
                liq.ca,
                strong_spectator,
                ox_0,
                t_j,
                &k_j,
                liq.solid_lime,
                liq.solid_calcite,
                mw,
            )?;
            let cp = (w_o_kg * SOLVENT_HEAT_CAP_J_PER_KG_K).max(1e-9);
            (t_j + (h_tot_in - (h_l_0 + h_v_nc)) / cp).clamp(REFERENCE_K, t_still)
        };
        if (g_next - g_j).abs() <= 1e-6 * (scale + g_j) && (t_next - t_j).abs() <= 1e-4 {
            g_j = g_next;
            t_j = t_next;
            break;
        }
        g_j = 0.5 * (g_j + g_next);
        t_j = 0.5 * (t_j + t_next);
    }

    let ln_o = (liq.ln + vn_in - vn).max(0.0);
    let lc_o = (liq.lc + vc_in - vc).max(0.0);
    let ox_o = (liq.ox + (g_in - g_j) - 2.0 * (vc - vc_in)).max(1e-12 * scale);
    let k_j = tp.constants_at(t_j)?;
    let (h_l_o, _) = tp.h_liquid(
        ln_o,
        lc_o,
        liq.ca,
        strong_spectator,
        ox_o,
        t_j,
        &k_j,
        liq.solid_lime,
        liq.solid_calcite,
        mw,
    )?;
    let h_v_o = tp.h_vapor(vn, vc, g_j, t_j)?;
    let q_cool = (h_tot_in - (h_l_o + h_v_o)).max(0.0);
    Ok((
        StageState {
            vn,
            vc,
            g: g_j,
            ln: ln_o,
            lc: lc_o,
            ox: ox_o,
            t: t_j,
        },
        q_cool,
    ))
}

fn solve_7x7(mat: &[[f64; 7]; 7], rhs: &[f64; 7]) -> [f64; 7] {
    let mut a = *mat;
    let mut b = *rhs;
    for i in 0..7 {
        let mut piv = i;
        for r in (i + 1)..7 {
            if a[r][i].abs() > a[piv][i].abs() {
                piv = r;
            }
        }
        a.swap(i, piv);
        b.swap(i, piv);
        let d = if a[i][i].abs() >= 1e-18 {
            a[i][i]
        } else {
            a[i][i].signum() * 1e-18 + if a[i][i] == 0.0 { 1e-18 } else { 0.0 }
        };
        let (top_rows, bot_rows) = a.split_at_mut(i + 1);
        let pivot_row = &top_rows[i];
        let pivot_b = b[i];
        for (r_idx, row) in bot_rows.iter_mut().enumerate() {
            let f = row[i] / d;
            b[i + 1 + r_idx] -= f * pivot_b;
            for (dst, &src) in row[i..].iter_mut().zip(&pivot_row[i..]) {
                *dst -= f * src;
            }
        }
    }
    let mut x = [0.0; 7];
    for i in (0..7).rev() {
        let mut sum = b[i];
        for c in (i + 1)..7 {
            sum -= a[i][c] * x[c];
        }
        let d = if a[i][i].abs() >= 1e-18 {
            a[i][i]
        } else {
            1e-18
        };
        x[i] = sum / d;
    }
    x
}

fn solve_7x7_mat(mat: &[[f64; 7]; 7], rhs: &[[f64; 7]; 7]) -> [[f64; 7]; 7] {
    let mut a = *mat;
    let mut b = *rhs;
    for i in 0..7 {
        let mut piv = i;
        for r in (i + 1)..7 {
            if a[r][i].abs() > a[piv][i].abs() {
                piv = r;
            }
        }
        a.swap(i, piv);
        b.swap(i, piv);
        let d = if a[i][i].abs() >= 1e-18 {
            a[i][i]
        } else {
            a[i][i].signum() * 1e-18 + if a[i][i] == 0.0 { 1e-18 } else { 0.0 }
        };
        let (a_top, a_bot) = a.split_at_mut(i + 1);
        let (b_top, b_bot) = b.split_at_mut(i + 1);
        let pivot_a = &a_top[i];
        let pivot_b = &b_top[i];
        for (row_a, row_b) in a_bot.iter_mut().zip(b_bot.iter_mut()) {
            let f = row_a[i] / d;
            for (dst, &src) in row_b.iter_mut().zip(pivot_b.iter()) {
                *dst -= f * src;
            }
            for (dst, &src) in row_a[i..].iter_mut().zip(&pivot_a[i..]) {
                *dst -= f * src;
            }
        }
    }
    let mut x = [[0.0; 7]; 7];
    for col in 0..7 {
        for i in (0..7).rev() {
            let mut sum = b[i][col];
            for c in (i + 1)..7 {
                sum -= a[i][c] * x[c][col];
            }
            let d = if a[i][i].abs() >= 1e-18 {
                a[i][i]
            } else {
                1e-18
            };
            x[i][col] = sum / d;
        }
    }
    x
}

fn thomas_block_tridiagonal(
    a_blocks: &[[[f64; 7]; 7]],
    b_blocks: &[[[f64; 7]; 7]],
    c_blocks: &[[[f64; 7]; 7]],
    residuals: &[[f64; 7]],
) -> Vec<[f64; 7]> {
    let m = b_blocks.len();
    let mut c_prime = Vec::with_capacity(m);
    let mut d_prime = Vec::with_capacity(m);

    let mut rhs0 = [0.0; 7];
    for k in 0..7 {
        rhs0[k] = -residuals[0][k];
    }
    c_prime.push(if m > 1 {
        solve_7x7_mat(&b_blocks[0], &c_blocks[0])
    } else {
        [[0.0; 7]; 7]
    });
    d_prime.push(solve_7x7(&b_blocks[0], &rhs0));

    for j in 1..m {
        let mut b_mod = b_blocks[j];
        let mut rhs_mod = [0.0; 7];
        for r in 0..7 {
            rhs_mod[r] = -residuals[j][r];
            for k in 0..7 {
                rhs_mod[r] -= a_blocks[j][r][k] * d_prime[j - 1][k];
                for c in 0..7 {
                    b_mod[r][c] -= a_blocks[j][r][k] * c_prime[j - 1][k][c];
                }
            }
        }
        c_prime.push(if j + 1 < m {
            solve_7x7_mat(&b_mod, &c_blocks[j])
        } else {
            [[0.0; 7]; 7]
        });
        d_prime.push(solve_7x7(&b_mod, &rhs_mod));
    }

    let mut delta = vec![[0.0; 7]; m];
    delta[m - 1] = d_prime[m - 1];
    for j in (0..(m - 1)).rev() {
        let mut dj = d_prime[j];
        for r in 0..7 {
            for k in 0..7 {
                dj[r] -= c_prime[j][r][k] * delta[j + 1][k];
            }
        }
        delta[j] = dj;
    }
    delta
}

struct StageEval {
    r: [f64; 7],
    q_cool: f64,
    cool_active: bool,
    liq_in: LiquidIn,
    strong_spectator: f64,
    h_l_in: f64,
    h_v_in_rates: [f64; 3],
    k_j: Constants,
    h_l_j: f64,
    h_v_j_rates: [f64; 3],
    w_j_kg: f64,
    x_n: f64,
    x_c: f64,
    log_h_eq: f64,
    log_h_liq: f64,
    g_in: f64,
    t_v_in: f64,
}

#[allow(clippy::too_many_arguments)]
fn eval_stage_full(
    tp: &ThermalProps,
    inp: &ColumnInput,
    spec: &ColumnSpec,
    j: usize,
    m: usize,
    g_bot: f64,
    p_col: f64,
    u_prev: Option<&StageState>,
    u_cur: &StageState,
    u_next: Option<&StageState>,
    diss: &DissolutionState,
    cached_h_l_in: Option<f64>,
    hints: (Option<f64>, Option<f64>),
    forced_cool: Option<bool>,
) -> Result<StageEval, RecoveryError> {
    let np = spec.preheater_stages as usize;
    let mw = inp.water_molar_kg;
    let strong_pre = inp.strong_liq_in;
    let strong_bot = inp.strong_liq_in + inp.milk_strong_in;
    let scale = (inp.oxygen_liq_in + inp.milk_water_mol).max(1e-12);
    let t_j = u_cur.t.clamp(REFERENCE_K, spec.temperature_k);

    let (vn_in, vc_in, g_in_raw, t_v_raw) = if j + 1 < m {
        let nxt = u_next.expect("next stage exists");
        (
            nxt.vn,
            nxt.vc,
            nxt.g,
            nxt.t.clamp(REFERENCE_K, spec.temperature_k),
        )
    } else {
        (0.0, 0.0, g_bot, spec.temperature_k)
    };

    let (liq_in, g_in, t_v_in, strong_spectator) = if !spec.has_dissolution || j < np {
        let liq = if j == 0 {
            LiquidIn {
                ln: inp.n_in,
                lc: inp.c_in,
                ca: inp.ca_aq_in,
                ox: inp.oxygen_liq_in,
                t: REFERENCE_K,
                solid_lime: 0.0,
                solid_calcite: 0.0,
                eta: spec.preheater_eta,
            }
        } else {
            let prv = u_prev.expect("prev preheater exists");
            LiquidIn {
                ln: prv.ln,
                lc: prv.lc,
                ca: inp.ca_aq_in,
                ox: prv.ox,
                t: prv.t.clamp(REFERENCE_K, spec.temperature_k),
                solid_lime: 0.0,
                solid_calcite: 0.0,
                eta: spec.preheater_eta,
            }
        };
        let (gi, tvi) = if spec.has_dissolution && j + 1 == np {
            let ds = solve_dissolution(
                tp,
                inp,
                spec,
                u_cur.ln,
                u_cur.lc,
                u_cur.ox,
                t_j,
                vn_in,
                vc_in,
                g_in_raw,
                t_v_raw,
                Some(diss.consumed_lime),
            )?;
            (ds.g_above, ds.t)
        } else {
            (g_in_raw, t_v_raw)
        };
        (liq, gi, tvi, strong_pre)
    } else if j == np {
        let ds = if np > 0 {
            let prv = u_prev.expect("preheater outlet exists");
            solve_dissolution(
                tp,
                inp,
                spec,
                prv.ln,
                prv.lc,
                prv.ox,
                prv.t.clamp(REFERENCE_K, spec.temperature_k),
                u_cur.vn,
                u_cur.vc,
                u_cur.g,
                t_j,
                Some(diss.consumed_lime),
            )?
        } else {
            solve_dissolution(
                tp,
                inp,
                spec,
                inp.n_in,
                inp.c_in,
                inp.oxygen_liq_in,
                REFERENCE_K,
                u_cur.vn,
                u_cur.vc,
                u_cur.g,
                t_j,
                Some(diss.consumed_lime),
            )?
        };
        (
            LiquidIn {
                ln: ds.ln,
                lc: ds.lc,
                ca: ds.ca,
                ox: ds.ox,
                t: ds.t,
                solid_lime: ds.unreacted_lime,
                solid_calcite: ds.total_calcite,
                eta: spec.stripping_eta,
            },
            g_in_raw,
            t_v_raw,
            strong_bot,
        )
    } else {
        let prv = u_prev.expect("prev stripping exists");
        (
            LiquidIn {
                ln: prv.ln,
                lc: prv.lc,
                ca: diss.ca,
                ox: prv.ox,
                t: prv.t.clamp(REFERENCE_K, spec.temperature_k),
                solid_lime: diss.unreacted_lime,
                solid_calcite: diss.total_calcite,
                eta: spec.stripping_eta,
            },
            g_in_raw,
            t_v_raw,
            strong_bot,
        )
    };

    let r_n = u_cur.ln + u_cur.vn - (liq_in.ln + vn_in);
    let r_c = u_cur.lc + u_cur.vc - (liq_in.lc + vc_in);
    let r_o = u_cur.ox + (2.0 * u_cur.vc + u_cur.g) - (liq_in.ox + 2.0 * vc_in + g_in);

    let k_j = tp.constants_at(t_j)?;
    let (h_l_j, w_j_kg, log_h_liq) = tp.h_liquid_hint(
        u_cur.ln,
        u_cur.lc,
        liq_in.ca,
        strong_spectator,
        u_cur.ox.max(1e-12 * scale),
        t_j,
        &k_j,
        liq_in.solid_lime,
        liq_in.solid_calcite,
        mw,
        hints.1,
    )?;
    let (x_n, x_c, log_h_eq) = stage_equilibrium_hint(
        (u_cur.ln + u_cur.vn).max(0.0),
        (u_cur.lc + u_cur.vc).max(0.0),
        strong_spectator + 2.0 * liq_in.ca,
        w_j_kg,
        &k_j,
        u_cur.g.max(1e-14 * scale),
        hints.0,
    )?;
    let r_vn = u_cur.vn - (vn_in + liq_in.eta * (x_n - vn_in));
    let r_vc = u_cur.vc - (vc_in + liq_in.eta * (x_c - vc_in));

    let h_l_in = match cached_h_l_in {
        Some(h) => h,
        None => {
            let k_in = tp.constants_at(liq_in.t)?;
            tp.h_liquid_hint(
                liq_in.ln,
                liq_in.lc,
                liq_in.ca,
                strong_spectator,
                liq_in.ox.max(1e-12 * scale),
                liq_in.t,
                &k_in,
                liq_in.solid_lime,
                liq_in.solid_calcite,
                mw,
                hints.1,
            )?
            .0
        }
    };
    let vapor_rates = |t_k: f64| -> Result<[f64; 3], RecoveryError> {
        Ok([
            tp.h_species(&tp.h2o_g, t_k)?,
            tp.h_species(&tp.nh3_g, t_k)?,
            tp.h_species(&tp.co2_g, t_k)?,
        ])
    };
    let h_v_in_rates = vapor_rates(t_v_in)?;
    let h_v_in = if g_in > 0.0 {
        g_in * h_v_in_rates[0]
    } else {
        0.0
    } + if vn_in > 0.0 {
        vn_in * h_v_in_rates[1]
    } else {
        0.0
    } + if vc_in > 0.0 {
        vc_in * h_v_in_rates[2]
    } else {
        0.0
    };
    let h_v_j_rates = if t_j == t_v_in {
        h_v_in_rates
    } else {
        vapor_rates(t_j)?
    };
    let h_v_j = if u_cur.g > 0.0 {
        u_cur.g * h_v_j_rates[0]
    } else {
        0.0
    } + if u_cur.vn > 0.0 {
        u_cur.vn * h_v_j_rates[1]
    } else {
        0.0
    } + if u_cur.vc > 0.0 {
        u_cur.vc * h_v_j_rates[2]
    } else {
        0.0
    };
    let mut r_h = (h_l_j + h_v_j) - (h_l_in + h_v_in);
    let mut q_cool = 0.0;
    let mut cool_active = false;

    let r_t = if u_cur.g > 1e-12 * scale {
        let y_h2o = u_cur.g / (u_cur.g + u_cur.vn + u_cur.vc);
        let t_dew = water_saturation_temp_k(p_col * y_h2o).clamp(REFERENCE_K, spec.temperature_k);
        if forced_cool.unwrap_or_else(|| {
            t_j >= spec.temperature_k - 1e-5
                && r_h < 0.0
                && u_cur.g >= g_in - 1e-10 * scale
                && water_vapor_pressure_atm(spec.temperature_k) < p_col * y_h2o
        }) {
            q_cool = (-r_h).max(0.0);
            r_h = (u_cur.g - g_in) * 44_000.0;
            cool_active = true;
            u_cur.t - spec.temperature_k
        } else {
            u_cur.t - t_dew
        }
    } else if forced_cool.unwrap_or(r_h < 0.0 && u_cur.t >= spec.temperature_k - 1e-5) {
        q_cool = (-r_h).max(0.0);
        r_h = u_cur.g * 44_000.0;
        cool_active = true;
        u_cur.t - spec.temperature_k
    } else {
        u_cur.g
    };

    Ok(StageEval {
        r: [r_n, r_c, r_o, r_vn, r_vc, r_h, r_t],
        q_cool,
        cool_active,
        liq_in,
        strong_spectator,
        h_l_in,
        h_v_in_rates,
        k_j,
        h_l_j,
        h_v_j_rates,
        w_j_kg,
        x_n,
        x_c,
        log_h_eq,
        log_h_liq,
        g_in,
        t_v_in,
    })
}

#[allow(clippy::too_many_arguments)]
fn finish_stage_residual(
    tp: &ThermalProps,
    spec: &ColumnSpec,
    scale: f64,
    p_col: f64,
    mw: f64,
    liq_in: &LiquidIn,
    strong_spectator: f64,
    h_l_in: f64,
    vn_in: f64,
    vc_in: f64,
    g_in: f64,
    t_v_in: f64,
    h_v_in_rates: Option<[f64; 3]>,
    u_cur: &StageState,
    k_j: &Constants,
    h_l_j: f64,
    h_v_j_rates: Option<[f64; 3]>,
    w_j_kg: f64,
    x_n_x_c: Option<(f64, f64)>,
    hint_log_h_eq: Option<f64>,
    cool_active: bool,
) -> Result<([f64; 7], (f64, f64)), RecoveryError> {
    let t_j = u_cur.t.clamp(REFERENCE_K, spec.temperature_k);
    let r_n = u_cur.ln + u_cur.vn - (liq_in.ln + vn_in);
    let r_c = u_cur.lc + u_cur.vc - (liq_in.lc + vc_in);
    let r_o = u_cur.ox + (2.0 * u_cur.vc + u_cur.g) - (liq_in.ox + 2.0 * vc_in + g_in);
    let (x_n, x_c) = match x_n_x_c {
        Some(v) => v,
        None => {
            let (xn, xc, _) = stage_equilibrium_near(
                (u_cur.ln + u_cur.vn).max(0.0),
                (u_cur.lc + u_cur.vc).max(0.0),
                strong_spectator + 2.0 * liq_in.ca,
                w_j_kg,
                k_j,
                u_cur.g.max(1e-14 * scale),
                hint_log_h_eq,
                JACOBIAN_BRACKET,
            )?;
            (xn, xc)
        }
    };
    let r_vn = u_cur.vn - (vn_in + liq_in.eta * (x_n - vn_in));
    let r_vc = u_cur.vc - (vc_in + liq_in.eta * (x_c - vc_in));
    let h_from_rates = |[hg, hn, hc]: [f64; 3], vn: f64, vc: f64, g: f64| -> f64 {
        let mut h = 0.0;
        if g > 0.0 {
            h += g * hg;
        }
        if vn > 0.0 {
            h += vn * hn;
        }
        if vc > 0.0 {
            h += vc * hc;
        }
        h
    };
    let h_v_in = match h_v_in_rates {
        Some(r) => h_from_rates(r, vn_in, vc_in, g_in),
        None => tp.h_vapor(vn_in, vc_in, g_in, t_v_in)?,
    };
    let h_v_j = match h_v_j_rates {
        Some(r) => h_from_rates(r, u_cur.vn, u_cur.vc, u_cur.g),
        None => tp.h_vapor(u_cur.vn, u_cur.vc, u_cur.g, t_j)?,
    };
    let _ = mw;
    let mut r_h = (h_l_j + h_v_j) - (h_l_in + h_v_in);
    let r_t = if u_cur.g > 1e-12 * scale {
        let y_h2o = u_cur.g / (u_cur.g + u_cur.vn + u_cur.vc);
        let t_dew = water_saturation_temp_k(p_col * y_h2o).clamp(REFERENCE_K, spec.temperature_k);
        if cool_active {
            r_h = (u_cur.g - g_in) * 44_000.0;
            u_cur.t - spec.temperature_k
        } else {
            u_cur.t - t_dew
        }
    } else if cool_active {
        r_h = u_cur.g * 44_000.0;
        u_cur.t - spec.temperature_k
    } else {
        u_cur.g
    };
    Ok(([r_n, r_c, r_o, r_vn, r_vc, r_h, r_t], (x_n, x_c)))
}

#[allow(clippy::too_many_arguments)]
fn eval_stage_residual(
    tp: &ThermalProps,
    inp: &ColumnInput,
    spec: &ColumnSpec,
    j: usize,
    m: usize,
    g_bot: f64,
    p_col: f64,
    u_prev: Option<&StageState>,
    u_cur: &StageState,
    u_next: Option<&StageState>,
    diss: &DissolutionState,
    cached_h_l_in: Option<f64>,
    hints: (Option<f64>, Option<f64>),
    forced_cool: Option<bool>,
) -> Result<([f64; 7], f64, f64), RecoveryError> {
    let ev = eval_stage_full(
        tp,
        inp,
        spec,
        j,
        m,
        g_bot,
        p_col,
        u_prev,
        u_cur,
        u_next,
        diss,
        cached_h_l_in,
        hints,
        forced_cool,
    )?;
    Ok((ev.r, ev.q_cool, ev.h_l_j))
}

struct GBotSolve {
    u: Vec<StageState>,
    diss: DissolutionState,
    q_cool_stages: f64,
    preheater_in: Vec<LiquidIn>,
}

fn solve_at_g_bot(
    tp: &ThermalProps,
    inp: &ColumnInput,
    spec: &ColumnSpec,
    g_bot: f64,
    p_col: f64,
    prev: Option<(f64, &Vec<StageState>)>,
    stage_hints: &mut [(Option<f64>, Option<f64>)],
) -> Result<GBotSolve, RecoveryError> {
    let np = spec.preheater_stages as usize;
    let ns = if spec.has_dissolution {
        spec.stripping_stages as usize
    } else {
        0
    };
    let m = np + ns;
    let mw = inp.water_molar_kg;
    let strong_pre = inp.strong_liq_in;
    let strong_bot = inp.strong_liq_in + inp.milk_strong_in;
    let scale = (inp.oxygen_liq_in + inp.milk_water_mol).max(1e-12);

    let mut u = match prev {
        Some((prev_g_bot, p)) if p.len() == m => {
            let mut shifted = p.clone();
            let dg = g_bot - prev_g_bot;
            if dg != 0.0 {
                for s in &mut shifted {
                    s.g = (s.g + dg).max(0.0);
                }
            }
            shifted
        }
        _ => vec![
            StageState {
                vn: 0.0,
                vc: 0.0,
                g: g_bot,
                ln: inp.n_in,
                lc: inp.c_in,
                ox: inp.oxygen_liq_in,
                t: spec.temperature_k,
            };
            m
        ],
    };
    let sweep_passes = if prev.is_some() { 0 } else { 2 };
    let mut preheater_in = Vec::with_capacity(np);
    let mut diss = DissolutionState {
        ln: inp.n_in,
        lc: inp.c_in,
        ca: inp.ca_aq_in,
        ox: inp.oxygen_liq_in,
        t: REFERENCE_K,
        unreacted_lime: inp.solid_lime_in,
        consumed_lime: 0.0,
        precipitated_calcite: 0.0,
        total_calcite: inp.solid_calcite_in,
        g_above: g_bot,
        q_cool: 0.0,
    };

    let run_sweep = |u: &mut Vec<StageState>,
                     diss: &mut DissolutionState,
                     preheater_in: &mut Vec<LiquidIn>|
     -> Result<f64, RecoveryError> {
        let mut l_in_saved = vec![
            LiquidIn {
                ln: 0.0,
                lc: 0.0,
                ca: 0.0,
                ox: 0.0,
                t: REFERENCE_K,
                solid_lime: 0.0,
                solid_calcite: 0.0,
                eta: 0.0
            };
            m
        ];
        // Downward sweep
        let (mut ln, mut lc, mut ox, mut t) = (inp.n_in, inp.c_in, inp.oxygen_liq_in, REFERENCE_K);
        for j in 0..np {
            let (vn_in, vc_in, g_in, t_v_in) = if j + 1 < m {
                (u[j + 1].vn, u[j + 1].vc, u[j + 1].g, u[j + 1].t)
            } else {
                (0.0, 0.0, g_bot, spec.temperature_k)
            };
            let g_enter = if spec.has_dissolution && j + 1 == np {
                diss.g_above.min(g_in)
            } else {
                g_in
            };
            let t_enter = if spec.has_dissolution && j + 1 == np {
                diss.t
            } else {
                t_v_in
            };
            let liq = LiquidIn {
                ln,
                lc,
                ca: inp.ca_aq_in,
                ox,
                t,
                solid_lime: 0.0,
                solid_calcite: 0.0,
                eta: spec.preheater_eta,
            };
            l_in_saved[j] = liq;
            let (s, _) = solve_local_stage(
                tp,
                &liq,
                strong_pre,
                vn_in,
                vc_in,
                g_enter,
                t_enter,
                spec.temperature_k,
                p_col,
                mw,
                Some((u[j].g, u[j].t)),
            )?;
            u[j] = s;
            ln = s.ln;
            lc = s.lc;
            ox = s.ox;
            t = s.t;
        }
        if spec.has_dissolution {
            let (vn_up, vc_up, g_up, t_up) = (u[np].vn, u[np].vc, u[np].g, u[np].t);
            *diss =
                solve_dissolution(tp, inp, spec, ln, lc, ox, t, vn_up, vc_up, g_up, t_up, None)?;
            (ln, lc, ox, t) = (diss.ln, diss.lc, diss.ox, diss.t);
            for j in np..m {
                let (vn_in, vc_in, g_in, t_v_in) = if j + 1 < m {
                    (u[j + 1].vn, u[j + 1].vc, u[j + 1].g, u[j + 1].t)
                } else {
                    (0.0, 0.0, g_bot, spec.temperature_k)
                };
                let liq = LiquidIn {
                    ln,
                    lc,
                    ca: diss.ca,
                    ox,
                    t,
                    solid_lime: diss.unreacted_lime,
                    solid_calcite: diss.total_calcite,
                    eta: spec.stripping_eta,
                };
                l_in_saved[j] = liq;
                let (s, _) = solve_local_stage(
                    tp,
                    &liq,
                    strong_bot,
                    vn_in,
                    vc_in,
                    g_in,
                    t_v_in,
                    spec.temperature_k,
                    p_col,
                    mw,
                    Some((u[j].g, u[j].t)),
                )?;
                u[j] = s;
                ln = s.ln;
                lc = s.lc;
                ox = s.ox;
                t = s.t;
            }
        }
        // Upward sweep
        let (mut vn_up, mut vc_up, mut g_up, mut t_up) = (0.0, 0.0, g_bot, spec.temperature_k);
        let mut q_cool_sum = 0.0;
        for j in (0..m).rev() {
            let (g_enter, t_enter) = if spec.has_dissolution && j + 1 == np {
                let pre_s = &l_in_saved[j + 1];
                let (pn, pc, pox, pt) = if np > 0 {
                    (u[np - 1].ln, u[np - 1].lc, u[np - 1].ox, u[np - 1].t)
                } else {
                    (inp.n_in, inp.c_in, inp.oxygen_liq_in, REFERENCE_K)
                };
                let _ = pre_s;
                *diss = solve_dissolution(
                    tp, inp, spec, pn, pc, pox, pt, vn_up, vc_up, g_up, t_up, None,
                )?;
                (diss.g_above, diss.t)
            } else {
                (g_up, t_up)
            };
            let strong_j = if !spec.has_dissolution || j < np {
                strong_pre
            } else {
                strong_bot
            };
            let (s, qc) = solve_local_stage(
                tp,
                &l_in_saved[j],
                strong_j,
                vn_up,
                vc_up,
                g_enter,
                t_enter,
                spec.temperature_k,
                p_col,
                mw,
                Some((u[j].g, u[j].t)),
            )?;
            u[j] = s;
            q_cool_sum += qc;
            vn_up = s.vn;
            vc_up = s.vc;
            g_up = s.g;
            t_up = s.t;
        }
        if spec.has_dissolution && np == 0 {
            *diss = solve_dissolution(
                tp,
                inp,
                spec,
                inp.n_in,
                inp.c_in,
                inp.oxygen_liq_in,
                REFERENCE_K,
                u[0].vn,
                u[0].vc,
                u[0].g,
                u[0].t,
                None,
            )?;
        }
        *preheater_in = l_in_saved[..np].to_vec();
        Ok(q_cool_sum)
    };

    let mut q_cool_stages = 0.0;
    for _ in 0..sweep_passes {
        q_cool_stages = run_sweep(&mut u, &mut diss, &mut preheater_in)?;
    }

    // Block-tridiagonal 7x7 damped Newton
    let h_scale = (44000.0 * scale).max(1.0);
    let norm_of = |r_all: &[[f64; 7]]| -> f64 {
        r_all
            .iter()
            .flat_map(|row| {
                [
                    row[0].abs() / scale,
                    row[1].abs() / scale,
                    row[2].abs() / scale,
                    row[3].abs() / scale,
                    row[4].abs() / scale,
                    row[5].abs() / h_scale,
                    row[6].abs() / 100.0,
                ]
            })
            .fold(0.0_f64, f64::max)
    };

    let mut converged = false;
    let mut best_u = u.clone();
    let mut best_diss = diss;
    let mut best_qc = 0.0;
    let mut best_norm = f64::INFINITY;
    // PERF3 2-B: the dissolution inputs of the last full lime solve.
    let mut lime_basis: Option<[f64; 8]> = None;
    let held = |basis: &[f64; 8], x: &[f64; 8]| {
        basis.iter().zip(x).enumerate().all(|(i, (b, v))| {
            // Amounts (N, C, O of the liquid; NH3, CO2, steam of the vapour)
            // at least against a millionth of the column's water; T in K.
            let floor = if i == 3 || i == 7 { 0.0 } else { 1e-6 * scale };
            (v - b).abs() <= LIME_HOLD_TOLERANCE * b.abs().max(floor)
        })
    };
    let mut newton_steps = 0;
    type Blocks = Vec<[[f64; 7]; 7]>;
    let mut jacobian: Option<(Blocks, Blocks, Blocks)> = None;
    let mut reused_steps = 0;
    let mut step_norm = f64::INFINITY;
    while newton_steps < NEWTON_MAX_ITERS {
        let mut fresh = true;
        if spec.has_dissolution {
            let (pn, pc, pox, pt) = if np > 0 {
                (u[np - 1].ln, u[np - 1].lc, u[np - 1].ox, u[np - 1].t)
            } else {
                (inp.n_in, inp.c_in, inp.oxygen_liq_in, REFERENCE_K)
            };
            let x = [pn, pc, pox, pt, u[np].vn, u[np].vc, u[np].g, u[np].t];
            fresh = !lime_basis.as_ref().is_some_and(|b| held(b, &x));
            diss = solve_dissolution(
                tp,
                inp,
                spec,
                pn,
                pc,
                pox,
                pt,
                u[np].vn,
                u[np].vc,
                u[np].g,
                u[np].t,
                (!fresh).then_some(diss.consumed_lime),
            )?;
            if fresh {
                lime_basis = Some(x);
            }
        }

        let mut evals: Vec<StageEval> = Vec::with_capacity(m);
        let mut r_all = Vec::with_capacity(m);
        let mut q_sum = 0.0;
        for j in 0..m {
            let up = if j > 0 { Some(&u[j - 1]) } else { None };
            let un = if j + 1 < m { Some(&u[j + 1]) } else { None };
            let cached_h_in = if j > 0 && (!spec.has_dissolution || j != np) {
                Some(evals[j - 1].h_l_j)
            } else {
                None
            };
            let ev = eval_stage_full(
                tp,
                inp,
                spec,
                j,
                m,
                g_bot,
                p_col,
                up,
                &u[j],
                un,
                &diss,
                cached_h_in,
                stage_hints[j],
                None,
            )?;
            stage_hints[j] = (Some(ev.log_h_eq), Some(ev.log_h_liq));
            r_all.push(ev.r);
            q_sum += ev.q_cool;
            evals.push(ev);
        }
        q_cool_stages = q_sum;
        let cur_norm = norm_of(&r_all);
        if cur_norm < best_norm {
            best_norm = cur_norm;
            best_u = u.clone();
            best_diss = diss;
            best_qc = q_cool_stages;
        }
        if cur_norm <= NEWTON_TOL {
            if fresh {
                converged = true;
                break;
            }
            // Converged on a held lime: solve the tanks at this state and
            // test again (not a Newton step).
            lime_basis = None;
            continue;
        }
        // PERF3c (e): a Jacobian is reused (simplified Newton) while each step
        // still contracts the residual by `JACOBIAN_REUSE_CONTRACTION`, at
        // most `JACOBIAN_REUSE_MAX` steps in a row; otherwise it is assembled
        // afresh. `newton_steps` counts the assembled Jacobians.
        let reuse = jacobian.is_some()
            && reused_steps < JACOBIAN_REUSE_MAX
            && cur_norm <= JACOBIAN_REUSE_CONTRACTION * step_norm;
        if reuse {
            reused_steps += 1;
        } else {
            newton_steps += 1;
            reused_steps = 0;
            let eps = 1e-7;
            let t_fd_step = |t_val: f64| -> f64 {
                if t_val + eps <= spec.temperature_k {
                    eps
                } else if t_val - eps >= REFERENCE_K {
                    -eps
                } else {
                    eps
                }
            };
            let mut a_blocks = vec![[[0.0; 7]; 7]; m];
            let mut b_blocks = vec![[[0.0; 7]; 7]; m];
            let mut c_blocks = vec![[[0.0; 7]; 7]; m];
            let mut dh_l_du = vec![[0.0; 4]; m];
            for j in 0..m {
                let up = if j > 0 { Some(&u[j - 1]) } else { None };
                let un = if j + 1 < m { Some(&u[j + 1]) } else { None };
                let ev = &evals[j];
                let base = &ev.r;
                let crosses_diss_down = spec.has_dissolution && j == np;
                let crosses_diss_up = spec.has_dissolution && j + 1 == np;
                let (vn_in, vc_in) = match un {
                    Some(nx) => (nx.vn, nx.vc),
                    None => (0.0, 0.0),
                };
                // PERF3 2-C: V_N and L_N (V_C and L_C) perturb the same stage
                // totals of the vapour-liquid equilibrium; the liquid columns
                // reuse the vapour columns' equilibrium of an equal step (their
                // only other effect, the liquid water mass, is not differenced).
                let mut shared_eq: [Option<(f64, (f64, f64))>; 2] = [None, None];
                for col in 0..7 {
                    let h_step = if col == 6 {
                        t_fd_step(u[j].t)
                    } else {
                        eps * scale.max(u[j].get(col).abs())
                    };
                    let pert = u[j].with(col, u[j].get(col) + h_step);
                    let rp = if !crosses_diss_down && !crosses_diss_up {
                        let (k_p, (h_l_p, w_p), cached_eq) = if col <= 2 {
                            let cache = if col == 2 {
                                Some((ev.x_n, ev.x_c))
                            } else {
                                None
                            };
                            (ev.k_j, (ev.h_l_j, ev.w_j_kg), cache)
                        } else if col == 6 {
                            let t_p = pert.t.clamp(REFERENCE_K, spec.temperature_k);
                            let kp = tp.constants_at(t_p)?;
                            let (h_p, w_p, _) = tp.h_liquid_near(
                                pert.ln,
                                pert.lc,
                                ev.liq_in.ca,
                                ev.strong_spectator,
                                pert.ox.max(1e-12 * scale),
                                t_p,
                                &kp,
                                ev.liq_in.solid_lime,
                                ev.liq_in.solid_calcite,
                                mw,
                                Some(ev.log_h_liq),
                                JACOBIAN_BRACKET,
                            )?;
                            dh_l_du[j][3] = (h_p - ev.h_l_j) / h_step;
                            (kp, (h_p, w_p), None)
                        } else {
                            let t_p = pert.t.clamp(REFERENCE_K, spec.temperature_k);
                            let (h_p, w_p, _) = tp.h_liquid_near(
                                pert.ln,
                                pert.lc,
                                ev.liq_in.ca,
                                ev.strong_spectator,
                                pert.ox.max(1e-12 * scale),
                                t_p,
                                &ev.k_j,
                                ev.liq_in.solid_lime,
                                ev.liq_in.solid_calcite,
                                mw,
                                Some(ev.log_h_liq),
                                JACOBIAN_BRACKET,
                            )?;
                            dh_l_du[j][col - 3] = (h_p - ev.h_l_j) / h_step;
                            let shared = match col {
                                3 => shared_eq[0],
                                4 => shared_eq[1],
                                _ => None,
                            };
                            (
                                ev.k_j,
                                (h_p, w_p),
                                shared.filter(|(h, _)| *h == h_step).map(|(_, eq)| eq),
                            )
                        };
                        let (rp, eq) = finish_stage_residual(
                            tp,
                            spec,
                            scale,
                            p_col,
                            mw,
                            &ev.liq_in,
                            ev.strong_spectator,
                            ev.h_l_in,
                            vn_in,
                            vc_in,
                            ev.g_in,
                            ev.t_v_in,
                            Some(ev.h_v_in_rates),
                            &pert,
                            &k_p,
                            h_l_p,
                            if col == 6 { None } else { Some(ev.h_v_j_rates) },
                            w_p,
                            cached_eq,
                            Some(ev.log_h_eq),
                            ev.cool_active,
                        )?;
                        if col < 2 {
                            shared_eq[col] = Some((h_step, eq));
                        }
                        rp
                    } else {
                        eval_stage_residual(
                            tp,
                            inp,
                            spec,
                            j,
                            m,
                            g_bot,
                            p_col,
                            up,
                            &pert,
                            un,
                            &diss,
                            Some(ev.h_l_in),
                            stage_hints[j],
                            Some(ev.cool_active),
                        )?
                        .0
                    };
                    for row in 0..7 {
                        b_blocks[j][row][col] = (rp[row] - base[row]) / h_step;
                    }
                }
                if let Some(prev_s) = up {
                    if !crosses_diss_down {
                        a_blocks[j][0][3] = -1.0;
                        a_blocks[j][1][4] = -1.0;
                        a_blocks[j][2][5] = -1.0;
                        if !ev.cool_active {
                            // Reuse d(h_l)/d(ln, lc, ox, t) computed on stage j - 1 when j - 1
                            // used the fast path (always true unless j - 1 + 1 == np, which
                            // sets crosses_diss_down == true on stage j = np anyway).
                            if !spec.has_dissolution || j - 1 != np {
                                for (idx, col) in [3, 4, 5, 6].into_iter().enumerate() {
                                    a_blocks[j][5][col] = -dh_l_du[j - 1][idx];
                                }
                            } else {
                                for col in [3, 4, 5, 6] {
                                    let h_step = if col == 6 {
                                        t_fd_step(prev_s.t)
                                    } else {
                                        eps * scale.max(prev_s.get(col).abs())
                                    };
                                    let pert = prev_s.with(col, prev_s.get(col) + h_step);
                                    let t_in_p = pert.t.clamp(REFERENCE_K, spec.temperature_k);
                                    let k_in_p = tp.constants_at(t_in_p)?;
                                    let (h_in_p, _) = tp.h_liquid(
                                        pert.ln,
                                        pert.lc,
                                        ev.liq_in.ca,
                                        ev.strong_spectator,
                                        pert.ox.max(1e-12 * scale),
                                        t_in_p,
                                        &k_in_p,
                                        ev.liq_in.solid_lime,
                                        ev.liq_in.solid_calcite,
                                        mw,
                                    )?;
                                    a_blocks[j][5][col] = -(h_in_p - ev.h_l_in) / h_step;
                                }
                            }
                        }
                    } else {
                        // Stage j reads liquid leaving dissolution box.
                        for col in [3, 4, 5, 6] {
                            let h_step = if col == 6 {
                                t_fd_step(prev_s.t)
                            } else {
                                eps * scale.max(prev_s.get(col).abs())
                            };
                            let pert = prev_s.with(col, prev_s.get(col) + h_step);
                            let rp = eval_stage_residual(
                                tp,
                                inp,
                                spec,
                                j,
                                m,
                                g_bot,
                                p_col,
                                Some(&pert),
                                &u[j],
                                un,
                                &diss,
                                None,
                                stage_hints[j],
                                Some(ev.cool_active),
                            )?
                            .0;
                            for row in 0..7 {
                                a_blocks[j][row][col] = (rp[row] - base[row]) / h_step;
                            }
                        }
                    }
                }
                if let Some(next_s) = un {
                    // Stage j only reads vapor leaving stage j+1: (vn, vc, g, t).
                    if !crosses_diss_up && !ev.cool_active && u[j].t < spec.temperature_k - 1e-5 {
                        c_blocks[j][0][0] = -1.0;
                        c_blocks[j][1][1] = -1.0;
                        c_blocks[j][2][1] = -2.0;
                        c_blocks[j][2][2] = -1.0;
                        c_blocks[j][3][0] = -(1.0 - ev.liq_in.eta);
                        c_blocks[j][4][1] = -(1.0 - ev.liq_in.eta);
                        c_blocks[j][5][0] = -ev.h_v_in_rates[1];
                        c_blocks[j][5][1] = -ev.h_v_in_rates[2];
                        c_blocks[j][5][2] = -ev.h_v_in_rates[0];
                        let h_step = t_fd_step(next_s.t);
                        let t_v_p = (next_s.t + h_step).clamp(REFERENCE_K, spec.temperature_k);
                        let h_v_in_p = tp.h_vapor(next_s.vn, next_s.vc, next_s.g, t_v_p)?;
                        let h_v_in_0 = if next_s.g > 0.0 {
                            next_s.g * ev.h_v_in_rates[0]
                        } else {
                            0.0
                        } + if next_s.vn > 0.0 {
                            next_s.vn * ev.h_v_in_rates[1]
                        } else {
                            0.0
                        } + if next_s.vc > 0.0 {
                            next_s.vc * ev.h_v_in_rates[2]
                        } else {
                            0.0
                        };
                        c_blocks[j][5][6] = -(h_v_in_p - h_v_in_0) / h_step;
                    } else {
                        for col in [0, 1, 2, 6] {
                            let h_step = if col == 6 {
                                t_fd_step(next_s.t)
                            } else {
                                eps * scale.max(next_s.get(col).abs())
                            };
                            let pert = next_s.with(col, next_s.get(col) + h_step);
                            let rp = if !crosses_diss_up {
                                let t_v_p = pert.t.clamp(REFERENCE_K, spec.temperature_k);
                                finish_stage_residual(
                                    tp,
                                    spec,
                                    scale,
                                    p_col,
                                    mw,
                                    &ev.liq_in,
                                    ev.strong_spectator,
                                    ev.h_l_in,
                                    pert.vn,
                                    pert.vc,
                                    pert.g,
                                    t_v_p,
                                    if col == 6 {
                                        None
                                    } else {
                                        Some(ev.h_v_in_rates)
                                    },
                                    &u[j],
                                    &ev.k_j,
                                    ev.h_l_j,
                                    Some(ev.h_v_j_rates),
                                    ev.w_j_kg,
                                    Some((ev.x_n, ev.x_c)),
                                    Some(ev.log_h_eq),
                                    ev.cool_active,
                                )?
                                .0
                            } else {
                                eval_stage_residual(
                                    tp,
                                    inp,
                                    spec,
                                    j,
                                    m,
                                    g_bot,
                                    p_col,
                                    up,
                                    &u[j],
                                    Some(&pert),
                                    &diss,
                                    Some(ev.h_l_in),
                                    stage_hints[j],
                                    Some(ev.cool_active),
                                )?
                                .0
                            };
                            for row in 0..7 {
                                c_blocks[j][row][col] = (rp[row] - base[row]) / h_step;
                            }
                        }
                    }
                }
            }
            jacobian = Some((a_blocks, b_blocks, c_blocks));
        }
        step_norm = cur_norm;
        let (a_blocks, b_blocks, c_blocks) = jacobian.as_ref().expect("assembled Jacobian");
        let delta = thomas_block_tridiagonal(a_blocks, b_blocks, c_blocks, &r_all);
        let strong_max = strong_pre.max(strong_bot).max(0.0);
        let mut alpha = 1.0;
        while alpha > 0.05 {
            let valid_ox = (0..m).all(|j| {
                let next_ox = u[j].ox + alpha * delta[j][5];
                let next_lc = (u[j].lc + alpha * delta[j][4]).max(0.0);
                next_ox >= (0.05 * scale).max(3.2 * next_lc + strong_max + 1e-4 * scale)
            });
            if valid_ox {
                break;
            }
            alpha *= 0.5;
        }
        let mut accepted = None;
        for _ in 0..10 {
            let mut cand = u.clone();
            for j in 0..m {
                for (k, &dj) in delta[j].iter().enumerate().take(6) {
                    cand[j] = cand[j].with(k, (cand[j].get(k) + alpha * dj).max(0.0));
                }
                let min_ox = (0.05 * scale).max(3.2 * cand[j].lc + strong_max + 1e-4 * scale);
                if cand[j].ox < min_ox {
                    cand[j].ox = min_ox;
                }
                cand[j].t =
                    (cand[j].t + alpha * delta[j][6]).clamp(REFERENCE_K, spec.temperature_k);
            }
            let cand_eval: Result<(DissolutionState, Vec<[f64; 7]>, f64), RecoveryError> = (|| {
                let cand_diss = if spec.has_dissolution {
                    let (pn, pc, pox, pt) = if np > 0 {
                        (
                            cand[np - 1].ln,
                            cand[np - 1].lc,
                            cand[np - 1].ox,
                            cand[np - 1].t,
                        )
                    } else {
                        (inp.n_in, inp.c_in, inp.oxygen_liq_in, REFERENCE_K)
                    };
                    solve_dissolution(
                        tp,
                        inp,
                        spec,
                        pn,
                        pc,
                        pox,
                        pt,
                        cand[np].vn,
                        cand[np].vc,
                        cand[np].g,
                        cand[np].t,
                        Some(diss.consumed_lime),
                    )?
                } else {
                    diss
                };
                let mut r_cand = Vec::with_capacity(m);
                let mut qc_cand = 0.0;
                let mut prev_h_l_j: Option<f64> = None;
                for j in 0..m {
                    let up = if j > 0 { Some(&cand[j - 1]) } else { None };
                    let un = if j + 1 < m { Some(&cand[j + 1]) } else { None };
                    let cached_h_in = if j > 0 && (!spec.has_dissolution || j != np) {
                        prev_h_l_j
                    } else {
                        None
                    };
                    let (rj, qc, hl_j) = eval_stage_residual(
                        tp,
                        inp,
                        spec,
                        j,
                        m,
                        g_bot,
                        p_col,
                        up,
                        &cand[j],
                        un,
                        &cand_diss,
                        cached_h_in,
                        stage_hints[j],
                        None,
                    )?;
                    prev_h_l_j = Some(hl_j);
                    r_cand.push(rj);
                    qc_cand += qc;
                }
                Ok((cand_diss, r_cand, qc_cand))
            })(
            );
            if let Ok((cand_diss, r_cand, qc_cand)) = cand_eval {
                let cand_norm = norm_of(&r_cand);
                if cand_norm < best_norm {
                    best_norm = cand_norm;
                    best_u = cand.clone();
                    best_diss = cand_diss;
                    best_qc = qc_cand;
                }
                if cand_norm < cur_norm || cand_norm <= NEWTON_TOL {
                    accepted = Some((cand, cand_diss, qc_cand));
                    break;
                }
            }
            alpha *= 0.5;
        }
        if let Some((cand, cand_diss, qc_cand)) = accepted {
            u = cand;
            diss = cand_diss;
            q_cool_stages = qc_cand;
        } else if reuse {
            // A reused Jacobian found no descent: assemble it afresh here.
            jacobian = None;
        } else {
            break;
        }
    }

    if !converged {
        u = best_u.clone();
        diss = best_diss;
        q_cool_stages = best_qc;
        if best_norm > 1e-4 {
            let mut sweep_u = u.clone();
            let mut sweep_diss = diss;
            let mut sweep_pre_in = preheater_in.clone();
            for _ in 0..8 {
                if run_sweep(&mut sweep_u, &mut sweep_diss, &mut sweep_pre_in).is_err() {
                    break;
                }
                let mut r_sw = Vec::with_capacity(m);
                let mut qc_sw = 0.0;
                let mut prev_h = None;
                let mut eval_ok = true;
                for j in 0..m {
                    let up = if j > 0 { Some(&sweep_u[j - 1]) } else { None };
                    let un = if j + 1 < m {
                        Some(&sweep_u[j + 1])
                    } else {
                        None
                    };
                    let cached_h = if j > 0 && (!spec.has_dissolution || j != np) {
                        prev_h
                    } else {
                        None
                    };
                    match eval_stage_residual(
                        tp,
                        inp,
                        spec,
                        j,
                        m,
                        g_bot,
                        p_col,
                        up,
                        &sweep_u[j],
                        un,
                        &sweep_diss,
                        cached_h,
                        stage_hints[j],
                        None,
                    ) {
                        Ok((rj, qc, hlj)) => {
                            r_sw.push(rj);
                            qc_sw += qc;
                            prev_h = Some(hlj);
                        }
                        Err(_) => {
                            eval_ok = false;
                            break;
                        }
                    }
                }
                if !eval_ok {
                    break;
                }
                let snorm = norm_of(&r_sw);
                if snorm < best_norm {
                    best_norm = snorm;
                    u = sweep_u.clone();
                    diss = sweep_diss;
                    q_cool_stages = qc_sw;
                    preheater_in = sweep_pre_in.clone();
                } else {
                    break;
                }
            }
        }
    }

    if np > 0 {
        preheater_in.clear();
        let (mut ln, mut lc, mut ox, mut t) = (inp.n_in, inp.c_in, inp.oxygen_liq_in, REFERENCE_K);
        for uj in u.iter().take(np) {
            preheater_in.push(LiquidIn {
                ln,
                lc,
                ca: inp.ca_aq_in,
                ox,
                t,
                solid_lime: 0.0,
                solid_calcite: 0.0,
                eta: spec.preheater_eta,
            });
            ln = uj.ln;
            lc = uj.lc;
            ox = uj.ox;
            t = uj.t;
        }
    }

    Ok(GBotSolve {
        u,
        diss,
        q_cool_stages,
        preheater_in,
    })
}

#[derive(Clone)]
pub(super) struct ColumnWarmStart {
    g_bot: f64,
    g_top_target: f64,
    milk_water_mol: f64,
    u: Vec<StageState>,
    stage_hints: Vec<(Option<f64>, Option<f64>)>,
}

pub(super) fn solve_column(
    data: &BrineDatabase,
    thermal: &HighTemperatureDatabase,
    elements: &ElementTable,
    inp: &ColumnInput,
    spec: &ColumnSpec,
    mut warm: Option<&mut Option<ColumnWarmStart>>,
) -> Result<ColumnOutput, RecoveryError> {
    let tp = ThermalProps::new(data, thermal, elements, spec.temperature_k)?;
    let mw = inp.water_molar_kg;
    let np = spec.preheater_stages as usize;
    let active = spec.g_top_target_mol > 0.0
        && ((spec.has_dissolution && spec.stripping_stages > 0 && spec.stripping_eta > 0.0)
            || (!spec.has_dissolution && spec.preheater_stages > 0 && spec.preheater_eta > 0.0));

    if !active {
        let mut pre_stages = Vec::with_capacity(np);
        for _ in 0..np {
            pre_stages.push(PreheaterStage {
                carbonate_mol: inp.c_in,
                ammonia_mol: inp.n_in,
                stripped_nh3_mol: 0.0,
                stripped_co2_mol: 0.0,
            });
        }
        let tot_n_in = inp.n_in + inp.milk_n_in;
        let tot_c_in = inp.c_in + inp.milk_c_in;
        let tot_ca_in = inp.ca_aq_in + inp.milk_ca_in;
        let tot_ox_in = inp.oxygen_liq_in + inp.milk_oxygen_in + inp.milk_water_mol;
        let tot_strong = inp.strong_liq_in + inp.milk_strong_in;
        if spec.has_dissolution {
            let tank = lime::solve_tanks(
                Liquid {
                    n: tot_n_in,
                    c: tot_c_in,
                    ca: tot_ca_in,
                    oxygen: tot_ox_in,
                    strong: tot_strong,
                },
                inp.solid_lime_in,
                tp.data,
                &spec.lime_stage,
                spec.temperature_k,
                0.0,
                spec.lime_kinetic_scales,
            )?;
            let tot_calcite = inp.solid_calcite_in + tank.precipitated_mol;
            return Ok(ColumnOutput {
                preheater_stages: pre_stages,
                pre_n: inp.n_in,
                pre_c: inp.c_in,
                pre_ox: inp.oxygen_liq_in,
                bot_n: tank.liquid.n,
                bot_c: tank.liquid.c,
                bot_ca: tank.liquid.ca,
                bot_ox: tank.liquid.oxygen,
                top_nh3_mol: 0.0,
                top_co2_mol: 0.0,
                preheater_nh3_mol: 0.0,
                preheater_co2_mol: 0.0,
                g_top_mol: 0.0,
                g_bot_mol: 0.0,
                t_top_k: REFERENCE_K,
                t_bot_k: spec.temperature_k,
                unreacted_lime_mol: tank.unreacted_lime,
                consumed_lime_mol: tank.consumed_mol,
                precipitated_calcite_mol: tank.precipitated_mol,
                steam_boiler_j: 0.0,
                cooler_heat_j: {
                    let k_s = tp.constants_at(spec.temperature_k)?;
                    let k_r = tp.constants_at(REFERENCE_K)?;
                    let (h_s, _) = tp.h_liquid(
                        tank.liquid.n,
                        tank.liquid.c,
                        tank.liquid.ca,
                        tot_strong,
                        tank.liquid.oxygen,
                        spec.temperature_k,
                        &k_s,
                        tank.unreacted_lime,
                        tot_calcite,
                        mw,
                    )?;
                    let (h_r, _) = tp.h_liquid(
                        tank.liquid.n,
                        tank.liquid.c,
                        tank.liquid.ca,
                        tot_strong,
                        tank.liquid.oxygen,
                        REFERENCE_K,
                        &k_r,
                        tank.unreacted_lime,
                        tot_calcite,
                        mw,
                    )?;
                    let _ = h_s - h_r;
                    0.0
                },
            });
        }
        return Ok(ColumnOutput {
            preheater_stages: pre_stages,
            pre_n: inp.n_in,
            pre_c: inp.c_in,
            pre_ox: inp.oxygen_liq_in,
            bot_n: inp.n_in,
            bot_c: inp.c_in,
            bot_ca: inp.ca_aq_in,
            bot_ox: inp.oxygen_liq_in,
            top_nh3_mol: 0.0,
            top_co2_mol: 0.0,
            preheater_nh3_mol: 0.0,
            preheater_co2_mol: 0.0,
            g_top_mol: 0.0,
            g_bot_mol: 0.0,
            t_top_k: REFERENCE_K,
            t_bot_k: REFERENCE_K,
            unreacted_lime_mol: inp.solid_lime_in,
            consumed_lime_mol: 0.0,
            precipitated_calcite_mol: 0.0,
            steam_boiler_j: 0.0,
            cooler_heat_j: 0.0,
        });
    }

    let p_col = 1.0_f64.max(water_vapor_pressure_atm(spec.temperature_k));
    let w_feed_kg = inp.water_liq_kg + inp.milk_water_mol * mw;
    let g_target = spec.g_top_target_mol;
    let scale = (inp.oxygen_liq_in + inp.milk_water_mol).max(1e-12);
    let g_tol = 1e-10 * (scale + g_target);

    // Sensible heat warming estimate for initial G_bot guess
    let dh_vap_ref = (tp.h_species(&tp.h2o_g, spec.temperature_k)?
        - tp.h_species(&tp.h2o_l, REFERENCE_K)?)
    .max(1000.0);
    let milk_heat_per_mol =
        mw * SOLVENT_HEAT_CAP_J_PER_KG_K * (spec.temperature_k - REFERENCE_K) / dh_vap_ref;
    let cond_est =
        w_feed_kg * SOLVENT_HEAT_CAP_J_PER_KG_K * (spec.temperature_k - REFERENCE_K) / dh_vap_ref;
    let ns_active = if spec.has_dissolution {
        spec.stripping_stages as usize
    } else {
        0
    };
    let (mut g_bot, warm_prev, mut stage_hints) = match warm.as_deref_mut().and_then(Option::take) {
        Some(w) if w.u.len() == np + ns_active && w.stage_hints.len() == np + ns_active => {
            let d_milk = inp.milk_water_mol - w.milk_water_mol;
            let g_init =
                (w.g_bot + (g_target - w.g_top_target) + d_milk * milk_heat_per_mol).max(g_target);
            let u_pair = if d_milk.abs() <= 0.02 * scale {
                Some((w.g_bot, w.u))
            } else {
                None
            };
            (g_init, u_pair, w.stage_hints)
        }
        _ => (
            g_target + cond_est,
            None,
            vec![(None::<f64>, None::<f64>); np + ns_active],
        ),
    };
    let mut lo_pair: Option<(f64, f64)> = None;
    let mut hi_pair: Option<(f64, f64)> = None;
    let mut prev_sec: Option<(f64, f64)> = None;
    let mut best_solve: Option<(f64, GBotSolve)> = None;

    let top_g = |s: &GBotSolve| -> f64 {
        if np > 0 {
            s.u[0].g
        } else if spec.has_dissolution {
            s.diss.g_above
        } else {
            0.0
        }
    };

    for outer in 0..OUTER_MAX_ITERS {
        let prev_u = best_solve
            .as_ref()
            .map(|(pg, s)| (*pg, &s.u))
            .or_else(|| warm_prev.as_ref().map(|(pg, u)| (*pg, u)));
        let sol = solve_at_g_bot(&tp, inp, spec, g_bot, p_col, prev_u, &mut stage_hints)?;
        let g0 = top_g(&sol);
        let err = g0 - g_target;
        best_solve = Some((g_bot, sol));
        if err.abs() <= g_tol {
            break;
        }
        if err < 0.0 {
            lo_pair = Some((g_bot, err));
        } else {
            hi_pair = Some((g_bot, err));
        }
        if let (Some((glo, _)), Some((ghi, _))) = (lo_pair, hi_pair)
            && (ghi - glo).abs() <= g_tol
        {
            break;
        }

        // True secant from most recent two points, kept strictly inside [glo, ghi] if bracketed.
        let next_g = if let Some((gp, ep)) = prev_sec
            && (g_bot - gp).abs() > 1e-15 * scale
            && (err - ep).abs() > 1e-15 * scale
        {
            let sec = g_bot - err * (g_bot - gp) / (err - ep);
            match (lo_pair, hi_pair) {
                (Some((glo, _)), Some((ghi, _))) => {
                    if sec > glo && sec < ghi && outer % 8 != 7 {
                        sec
                    } else {
                        0.5 * (glo + ghi)
                    }
                }
                _ => sec.clamp(g_target, (g_bot + 0.5 * scale).max(g_target)),
            }
        } else {
            match (lo_pair, hi_pair) {
                (Some((glo, _)), Some((ghi, _))) => 0.5 * (glo + ghi),
                (Some(_), None) => {
                    let step = if (-err) >= 0.01 * scale {
                        (-err).max(0.05 * scale)
                    } else {
                        (1.1 * -err).max(1e-9 * scale)
                    };
                    g_bot + step
                }
                (None, Some(_)) => (g_bot - 1.05 * err.max(0.0)).max(g_target),
                (None, None) => unreachable!(),
            }
        };
        if (next_g - g_bot).abs() <= 1e-14 * (scale + g_bot) {
            break;
        }
        prev_sec = Some((g_bot, err));
        g_bot = next_g;
    }

    let (g_bot, sol) = best_solve.expect("at least one outer iteration");
    let ns = if spec.has_dissolution {
        spec.stripping_stages as usize
    } else {
        0
    };
    let m = np + ns;
    let g_top = top_g(&sol);
    let t_top = if np > 0 { sol.u[0].t } else { sol.diss.t };
    let t_bot = sol.u[m - 1].t;
    let bot_s = sol.u[m - 1];
    let tot_n_in = inp.n_in + inp.milk_n_in;
    let tot_c_in = inp.c_in + inp.milk_c_in;
    let bot_ca = if spec.has_dissolution {
        sol.diss.ca
    } else {
        inp.ca_aq_in
    };
    // Exact boundary element reconciliation (stage Newton residuals are <= 1e-9;
    // distributing that truncation at exit keeps N/C/O/H conserved to 1e-15).
    let bot_n = bot_s.ln.clamp(0.0, tot_n_in);
    let bot_c = bot_s
        .lc
        .clamp(0.0, (tot_c_in - sol.diss.precipitated_calcite).max(0.0));
    let top_nh3_mol = (tot_n_in - bot_n).max(0.0);
    let top_co2_mol = (tot_c_in - sol.diss.precipitated_calcite - bot_c).max(0.0);
    let (mut pre_n, mut pre_c, pre_ox) = if np > 0 {
        (
            sol.u[np - 1].ln.clamp(0.0, inp.n_in),
            sol.u[np - 1].lc.clamp(0.0, inp.c_in),
            sol.u[np - 1].ox,
        )
    } else {
        (inp.n_in, inp.c_in, inp.oxygen_liq_in)
    };
    let (pre_nh3_mol, pre_co2_mol, preheater_stages) = if np > 0 {
        let pre_c_desorbed = if inp.c_in == 0.0 {
            0.0
        } else {
            (inp.c_in - pre_c).max(0.0).min(top_co2_mol)
        };
        pre_c = inp.c_in - pre_c_desorbed;
        let pre_n_desorbed = (inp.n_in - pre_n).max(0.0).min(top_nh3_mol);
        pre_n = inp.n_in - pre_n_desorbed;
        let mut stages = Vec::with_capacity(np);
        for j in 0..np {
            stages.push(PreheaterStage {
                carbonate_mol: sol.u[j].lc.clamp(0.0, inp.c_in),
                ammonia_mol: sol.u[j].ln.clamp(0.0, inp.n_in),
                stripped_nh3_mol: sol.preheater_in[j].ln - sol.u[j].ln.clamp(0.0, inp.n_in),
                stripped_co2_mol: sol.preheater_in[j].lc - sol.u[j].lc.clamp(0.0, inp.c_in),
            });
        }
        (pre_n_desorbed, pre_c_desorbed, stages)
    } else {
        (0.0, 0.0, Vec::new())
    };
    let ox_liq_in_tot = inp.oxygen_liq_in + inp.milk_oxygen_in + inp.milk_water_mol;
    let bot_ox = ox_liq_in_tot + 2.0 * sol.diss.consumed_lime - 3.0 * sol.diss.precipitated_calcite
        + (g_bot - g_top)
        - 2.0 * top_co2_mol;
    let steam_boiler_j = g_bot * (tp.h_species(&tp.h2o_g, spec.temperature_k)? - tp.h298_h2o_l);
    let k_bot = tp.constants_at(t_bot)?;
    let k_ref = tp.constants_at(REFERENCE_K)?;
    let tot_strong = if spec.has_dissolution {
        inp.strong_liq_in + inp.milk_strong_in
    } else {
        inp.strong_liq_in
    };
    let (h_bot_t, _) = tp.h_liquid(
        bot_n,
        bot_c,
        bot_ca,
        tot_strong,
        bot_ox,
        t_bot,
        &k_bot,
        sol.diss.unreacted_lime,
        sol.diss.total_calcite,
        mw,
    )?;
    let (h_bot_ref, _) = tp.h_liquid(
        bot_n,
        bot_c,
        bot_ca,
        tot_strong,
        bot_ox,
        REFERENCE_K,
        &k_ref,
        sol.diss.unreacted_lime,
        sol.diss.total_calcite,
        mw,
    )?;
    let cooler_heat_j = (h_bot_t - h_bot_ref).max(0.0) + sol.diss.q_cool + sol.q_cool_stages;

    if let Some(slot) = warm {
        *slot = Some(ColumnWarmStart {
            g_bot,
            g_top_target: g_target,
            milk_water_mol: inp.milk_water_mol,
            u: sol.u,
            stage_hints,
        });
    }

    Ok(ColumnOutput {
        preheater_stages,
        pre_n,
        pre_c,
        pre_ox,
        bot_n,
        bot_c,
        bot_ca,
        bot_ox,
        top_nh3_mol,
        top_co2_mol,
        preheater_nh3_mol: pre_nh3_mol,
        preheater_co2_mol: pre_co2_mol,
        g_top_mol: g_top,
        g_bot_mol: g_bot,
        t_top_k: t_top,
        t_bot_k: t_bot,
        unreacted_lime_mol: sol.diss.unreacted_lime,
        consumed_lime_mol: sol.diss.consumed_lime,
        precipitated_calcite_mol: sol.diss.precipitated_calcite,
        steam_boiler_j,
        cooler_heat_j,
    })
}
