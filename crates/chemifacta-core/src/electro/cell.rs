//! Single-cell and battery-array electrochemical solvers:
//! - Daniell cell (`Zn | ZnSO4 || CuSO4 | Cu`): OCV, internal resistance,
//!   overpotential polarization, series/parallel arrays, material depletion;
//! - Water electrolysis (`H2SO4`, `Na2SO4`, `K2SO4`) and copper deposition /
//!   coulometer (`CuSO4` with Cu or inert anode);
//! - Full deterministic substepping with closed element, charge, Faraday
//!   electric charge Q, and first-law thermodynamic energy accounting.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    Amounts, Error, FARADAY_C_PER_MOL, GAS_CONSTANT, MATERIAL_ELECTROLYSIS_GAS, REFERENCE_K,
    check_conservation,
    conductivity::{ElectrolyteComposition, evaluate_conductivity},
    kinetics::{
        CellVoltageBreakdown, HalfReactionTerm, anode_terms, cathode_terms, fraction_for,
        solve_electrode_potential,
    },
    lots::electrode_material,
    params::{ElectrodeMaterial, HalfReaction, check_temperature_pressure, params},
    thermo::{ElectrodeEquilibria, amounts_enthalpy_j, heat_capacity_j_per_k, nernst_equilibria},
};
use crate::{element::ElementTable, metallurgy::lot::Lot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThermalMode {
    Isothermal,
    Adiabatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum BatteryLoadMode {
    ConstantCurrent { current_a: f64 },
    ExternalResistor { resistance_ohm: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ElectrolysisDriveMode {
    ConstantCurrent { current_a: f64 },
    ConstantVoltage { voltage_v: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaniellCell {
    pub anode: Lot,
    pub cathode: Lot,
    pub anolyte: Lot,
    pub catholyte: Lot,
    pub area_m2: f64,
    pub gap_m: f64,
    pub diaphragm_ohm: f64,
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub thermal_mode: ThermalMode,
    pub cumulative_charge_c: f64,
    pub cumulative_cu_deposited_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElectrolysisCell {
    pub anode: Lot,
    pub cathode: Lot,
    pub bath: Lot,
    pub area_m2: f64,
    pub gap_m: f64,
    pub diaphragm_ohm: f64,
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub stirred: bool,
    pub thermal_mode: ThermalMode,
    pub cumulative_charge_c: f64,
    pub cumulative_cu_deposited_mol: f64,
    pub last_h2_rate_mol_per_s: f64,
    pub last_o2_rate_mol_per_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatteryDischargeReport {
    pub terminal_voltage_v: f64,
    pub total_current_a: f64,
    pub total_charge_c: f64,
    pub electrical_work_delivered_j: f64,
    pub net_heat_absorbed_from_bath_j: f64,
    pub average_temperature_k: f64,
    pub energy_residual_j: f64,
    pub open_circuit_voltage_v: f64,
    pub internal_resistance_ohm: f64,
    pub depleted: bool,
    pub cell_breakdowns: Vec<CellVoltageBreakdown>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElectrolysisReport {
    pub terminal_voltage_v: f64,
    pub current_a: f64,
    pub charge_passed_c: f64,
    pub electrical_work_in_j: f64,
    pub net_heat_absorbed_from_bath_j: f64,
    pub final_temperature_k: f64,
    pub energy_residual_j: f64,
    pub cu_deposited_mol: f64,
    pub cu_dissolved_mol: f64,
    pub h2_evolved_mol: f64,
    pub o2_evolved_mol: f64,
    pub average_cu_current_efficiency: f64,
    pub average_her_current_efficiency: f64,
    pub h2_gas: Lot,
    pub o2_gas: Lot,
    pub final_breakdown: CellVoltageBreakdown,
    pub warnings: Vec<String>,
}

fn check_geometry(area_m2: f64, gap_m: f64, diaphragm_ohm: f64) -> Result<(), Error> {
    if !(area_m2.is_finite() && area_m2 > 0.0 && gap_m.is_finite() && gap_m > 0.0) {
        return Err(Error::Input("electrode area and gap must be positive"));
    }
    if !(diaphragm_ohm.is_finite() && diaphragm_ohm >= 0.0) {
        return Err(Error::Input(
            "diaphragm/contact resistance must be nonnegative",
        ));
    }
    Ok(())
}

fn reject_chloride_in_electrolysis(comp: &ElectrolyteComposition) -> Result<(), Error> {
    if comp.cl_mol > 0.0 {
        return Err(Error::Range(
            "chloride-bearing electrolytes (Cl2 competition) are outside the ELEC1b water/sulfate electrolysis scope",
        ));
    }
    Ok(())
}

struct PreparedDaniell {
    an_a: Amounts,
    cat_a: Amounts,
    ano_a: Amounts,
    catho_a: Amounts,
    ano_eq: ElectrodeEquilibria,
    catho_eq: ElectrodeEquilibria,
    r_total_ohm: f64,
    an_terms: Vec<HalfReactionTerm>,
    cat_terms: Vec<HalfReactionTerm>,
    ocv_v: f64,
    active: bool,
    warnings: Vec<String>,
}

impl DaniellCell {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        anode: Lot,
        cathode: Lot,
        anolyte: Lot,
        catholyte: Lot,
        area_m2: f64,
        gap_m: f64,
        diaphragm_ohm: f64,
        temperature_k: f64,
        pressure_pa: f64,
        thermal_mode: ThermalMode,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        check_geometry(area_m2, gap_m, diaphragm_ohm)?;
        check_temperature_pressure(temperature_k, pressure_pa)?;
        if electrode_material(&anode, elements)? != ElectrodeMaterial::Zinc {
            return Err(Error::Input("Daniell cell anode must be metallic zinc"));
        }
        if electrode_material(&cathode, elements)? != ElectrodeMaterial::Copper {
            return Err(Error::Input("Daniell cell cathode must be metallic copper"));
        }
        let ano_comp = ElectrolyteComposition::from_lot(&anolyte, elements)?;
        let catho_comp = ElectrolyteComposition::from_lot(&catholyte, elements)?;
        reject_chloride_in_electrolysis(&ano_comp)?;
        reject_chloride_in_electrolysis(&catho_comp)?;
        evaluate_conductivity(&ano_comp, temperature_k, pressure_pa)?;
        evaluate_conductivity(&catho_comp, temperature_k, pressure_pa)?;
        Ok(Self {
            anode,
            cathode,
            anolyte,
            catholyte,
            area_m2,
            gap_m,
            diaphragm_ohm,
            temperature_k,
            pressure_pa,
            thermal_mode,
            cumulative_charge_c: 0.0,
            cumulative_cu_deposited_mol: 0.0,
        })
    }

    fn prepare(&self, elements: &ElementTable) -> Result<PreparedDaniell, Error> {
        self.anode.validate(elements)?;
        self.cathode.validate(elements)?;
        self.anolyte.validate(elements)?;
        self.catholyte.validate(elements)?;
        let an_a = Amounts::of(&self.anode)?;
        let cat_a = Amounts::of(&self.cathode)?;
        let ano_a = Amounts::of(&self.anolyte)?;
        let catho_a = Amounts::of(&self.catholyte)?;

        let ano_comp = ElectrolyteComposition::from_amounts(&ano_a)?;
        let catho_comp = ElectrolyteComposition::from_amounts(&catho_a)?;
        reject_chloride_in_electrolysis(&ano_comp)?;
        reject_chloride_in_electrolysis(&catho_comp)?;
        let ano_cond = evaluate_conductivity(&ano_comp, self.temperature_k, self.pressure_pa)?;
        let catho_cond = evaluate_conductivity(&catho_comp, self.temperature_k, self.pressure_pa)?;
        let ano_eq = nernst_equilibria(&ano_cond, self.pressure_pa)?;
        let catho_eq = nernst_equilibria(&catho_cond, self.pressure_pa)?;

        let r_ano = (0.5 * self.gap_m) / (ano_cond.kappa_s_per_m * self.area_m2);
        let r_catho = (0.5 * self.gap_m) / (catho_cond.kappa_s_per_m * self.area_m2);
        let r_total_ohm = r_ano + r_catho + self.diaphragm_ohm;

        let active = an_a.zinc > 1e-12 && catho_a.cu_2plus > 1e-12;
        let an_terms = anode_terms(
            ElectrodeMaterial::Zinc,
            &ano_eq,
            0.0,
            an_a.zinc.max(1e-12),
            false,
        )?;
        let cat_terms = cathode_terms(
            ElectrodeMaterial::Copper,
            &catho_cond,
            &catho_eq,
            false,
            true,
            false,
        )?;
        let ocv_v = (catho_eq.e_eq_cu_v - ano_eq.e_eq_zn_v).max(0.0);
        let mut warnings = ano_cond.warnings.clone();
        for w in &catho_cond.warnings {
            if !warnings.contains(w) {
                warnings.push(w.clone());
            }
        }
        Ok(PreparedDaniell {
            an_a,
            cat_a,
            ano_a,
            catho_a,
            ano_eq,
            catho_eq,
            r_total_ohm,
            an_terms,
            cat_terms,
            ocv_v,
            active,
            warnings,
        })
    }

    pub fn operating_point(
        &self,
        current_a: f64,
        elements: &ElementTable,
    ) -> Result<CellVoltageBreakdown, Error> {
        let prep = self.prepare(elements)?;
        Self::breakdown_from(&prep, current_a, self.area_m2, self.temperature_k)
    }

    fn breakdown_from(
        prep: &PreparedDaniell,
        current_a: f64,
        area_m2: f64,
        temperature_k: f64,
    ) -> Result<CellVoltageBreakdown, Error> {
        if !(current_a.is_finite() && current_a >= 0.0) {
            return Err(Error::Input("cell current must be finite and nonnegative"));
        }
        if !prep.active {
            return Ok(CellVoltageBreakdown {
                current_a: 0.0,
                current_density_a_per_m2: 0.0,
                anode_potential_she_v: prep.ano_eq.e_eq_zn_v,
                cathode_potential_she_v: prep.catho_eq.e_eq_cu_v,
                e_rev_anode_v: prep.ano_eq.e_eq_zn_v,
                e_rev_cathode_v: prep.catho_eq.e_eq_cu_v,
                v_rev_v: 0.0,
                anode_overpotential_v: 0.0,
                cathode_overpotential_v: 0.0,
                r_total_ohm: prep.r_total_ohm,
                ir_drop_v: 0.0,
                v_terminal_v: 0.0,
                cathode_cu_fraction: 0.0,
                cathode_her_fraction: 0.0,
                anode_cu_fraction: 0.0,
                anode_zn_fraction: 0.0,
                anode_oer_fraction: 0.0,
            });
        }
        let j = current_a / area_m2;
        let (e_a, parts_a) =
            solve_electrode_potential(j, &prep.an_terms, temperature_k, prep.ano_eq.e_eq_zn_v)?;
        let (e_c, parts_c) =
            solve_electrode_potential(-j, &prep.cat_terms, temperature_k, prep.catho_eq.e_eq_cu_v)?;
        let eta_a = (e_a - prep.ano_eq.e_eq_zn_v).abs();
        let eta_c = (e_c - prep.catho_eq.e_eq_cu_v).abs();
        let ir = current_a * prep.r_total_ohm;
        let v_term = (e_c - e_a) - ir;
        Ok(CellVoltageBreakdown {
            current_a,
            current_density_a_per_m2: j,
            anode_potential_she_v: e_a,
            cathode_potential_she_v: e_c,
            e_rev_anode_v: prep.ano_eq.e_eq_zn_v,
            e_rev_cathode_v: prep.catho_eq.e_eq_cu_v,
            v_rev_v: prep.ocv_v,
            anode_overpotential_v: eta_a,
            cathode_overpotential_v: eta_c,
            r_total_ohm: prep.r_total_ohm,
            ir_drop_v: ir,
            v_terminal_v: v_term,
            cathode_cu_fraction: fraction_for(HalfReaction::CopperRedox, &prep.cat_terms, &parts_c),
            cathode_her_fraction: 0.0,
            anode_cu_fraction: 0.0,
            anode_zn_fraction: fraction_for(HalfReaction::ZincRedox, &prep.an_terms, &parts_a),
            anode_oer_fraction: 0.0,
        })
    }

    pub fn open_circuit_voltage(&self, elements: &ElementTable) -> Result<f64, Error> {
        let prep = self.prepare(elements)?;
        Ok(if prep.active { prep.ocv_v } else { 0.0 })
    }

    pub fn internal_resistance_ohm(&self, elements: &ElementTable) -> Result<f64, Error> {
        let prep = self.prepare(elements)?;
        Ok(prep.r_total_ohm)
    }

    pub fn cell_enthalpy_j(&self, elements: &ElementTable) -> Result<f64, Error> {
        let tot = self.total_amounts()?;
        super::thermo::amounts_enthalpy_j(&tot, self.temperature_k, elements)
    }

    pub fn total_amounts(&self) -> Result<Amounts, Error> {
        Ok(Amounts::of(&self.anode)?
            .plus(&Amounts::of(&self.cathode)?)
            .plus(&Amounts::of(&self.anolyte)?)
            .plus(&Amounts::of(&self.catholyte)?))
    }

    fn apply_charge_step(
        &mut self,
        prep: &PreparedDaniell,
        current_a: f64,
        dt_s: f64,
        v_terminal_v: f64,
        elements: &ElementTable,
    ) -> Result<(f64, f64, f64), Error> {
        if current_a <= 0.0 || dt_s <= 0.0 || !prep.active {
            return Ok((0.0, 0.0, 0.0));
        }
        let h_before = self.cell_enthalpy_j(elements)?;
        let req_xi = current_a * dt_s / (2.0 * FARADAY_C_PER_MOL);
        // Leave >= 0 reactants identically; migrate SO4^2- across porous pot
        // to preserve individual half-cell electroneutrality.
        let avail_xi = prep
            .an_a
            .zinc
            .min(prep.catho_a.cu_2plus)
            .min(prep.catho_a.so4_2minus);
        let xi = req_xi.min(avail_xi).max(0.0);
        let dq = xi * 2.0 * FARADAY_C_PER_MOL;
        let dw_elec_in = -v_terminal_v * dq;

        let mut an_a = prep.an_a;
        let mut cat_a = prep.cat_a;
        let mut ano_a = prep.ano_a;
        let mut catho_a = prep.catho_a;

        an_a.zinc -= xi;
        cat_a.copper += xi;
        ano_a.zn_2plus += xi;
        ano_a.so4_2minus += xi;
        catho_a.cu_2plus -= xi;
        catho_a.so4_2minus -= xi;

        self.anode = an_a.lot(&self.anode.material, &self.anode.origin);
        self.cathode = cat_a.lot(&self.cathode.material, &self.cathode.origin);
        self.anolyte = ano_a.lot(&self.anolyte.material, &self.anolyte.origin);
        self.catholyte = catho_a.lot(&self.catholyte.material, &self.catholyte.origin);
        self.cumulative_charge_c += dq;
        self.cumulative_cu_deposited_mol += xi;

        let tot_after = self.total_amounts()?;
        let q_bath_in = match self.thermal_mode {
            ThermalMode::Isothermal => {
                let h_after = amounts_enthalpy_j(&tot_after, self.temperature_k, elements)?;
                h_after - h_before - dw_elec_in
            }
            ThermalMode::Adiabatic => {
                let h298_after = super::thermo::h_298_j(&tot_after, super::thermo_298()?);
                let cp_after = heat_capacity_j_per_k(&tot_after)?;
                let target_h = h_before + dw_elec_in;
                let t_new = REFERENCE_K + (target_h - h298_after) / cp_after;
                let v = &params()?.validity;
                self.temperature_k = t_new.clamp(v.minimum_k, v.maximum_k);
                let h_after = amounts_enthalpy_j(&tot_after, self.temperature_k, elements)?;
                h_after - h_before - dw_elec_in
            }
        };
        Ok((dq, -dw_elec_in, q_bath_in))
    }
}

/// Evaluate open-circuit voltage and series-parallel effective internal
/// resistance of a bank `strings` (`M` parallel strings of `N_s` series cells)
/// at `current_a == 0` without mutating cells.
pub fn battery_ocv_and_resistance(
    strings: &[Vec<DaniellCell>],
    wiring_ohm: f64,
    elements: &ElementTable,
) -> Result<(f64, f64, bool), Error> {
    if strings.is_empty() || strings.iter().any(|s| s.is_empty()) {
        return Err(Error::Input(
            "battery bank requires at least one cell string",
        ));
    }
    if !(wiring_ohm.is_finite() && wiring_ohm >= 0.0) {
        return Err(Error::Input("wiring resistance must be nonnegative"));
    }
    let mut max_ocv = 0.0_f64;
    let mut total_conductance = 0.0_f64;
    let mut any_active = false;
    for s in strings {
        let mut s_ocv = 0.0;
        let mut s_res = 0.0;
        let mut s_active = true;
        for c in s {
            let p = c.prepare(elements)?;
            if !p.active {
                s_active = false;
                break;
            }
            s_ocv += p.ocv_v;
            s_res += p.r_total_ohm;
        }
        if s_active {
            any_active = true;
            max_ocv = max_ocv.max(s_ocv);
            if s_res > 0.0 {
                total_conductance += 1.0 / s_res;
            }
        }
    }
    let r_eq = if total_conductance > 0.0 {
        1.0 / total_conductance + wiring_ohm
    } else {
        wiring_ohm
    };
    Ok((max_ocv, r_eq, any_active))
}

fn string_voltage_at_current(
    preps: &[PreparedDaniell],
    area_m2s: &[f64],
    temps: &[f64],
    i_string: f64,
) -> Result<f64, Error> {
    let mut v = 0.0;
    for ((p, &a), &t) in preps.iter().zip(area_m2s.iter()).zip(temps.iter()) {
        if !p.active {
            return Ok(0.0);
        }
        let bd = DaniellCell::breakdown_from(p, i_string, a, t)?;
        v += bd.v_terminal_v;
    }
    Ok(v)
}

fn max_cathode_current_a(terms: &[HalfReactionTerm], area_m2: f64) -> Option<f64> {
    if terms.iter().any(|t| t.j_lim_c_per_m2.is_none()) {
        return None;
    }
    Some(terms.iter().filter_map(|t| t.j_lim_c_per_m2).sum::<f64>() * area_m2)
}

fn string_current_at_bus_v(
    preps: &[PreparedDaniell],
    area_m2s: &[f64],
    temps: &[f64],
    v_bus: f64,
) -> Result<f64, Error> {
    if preps.iter().any(|p| !p.active) {
        return Ok(0.0);
    }
    let v_ocv = string_voltage_at_current(preps, area_m2s, temps, 0.0)?;
    if v_bus >= v_ocv {
        return Ok(0.0);
    }
    // Bound current strictly below any mass-transport cathodic limiting current
    // where concentration overpotential grows without bound.
    let i_cap = preps
        .iter()
        .zip(area_m2s.iter())
        .filter_map(|(p, &a)| max_cathode_current_a(&p.cat_terms, a))
        .fold(f64::INFINITY, f64::min);
    let mut lo = 0.0;
    let mut hi = if i_cap.is_finite() {
        (0.999_999 * i_cap).min(0.5)
    } else {
        0.5
    };
    let hard_cap = if i_cap.is_finite() {
        0.999_999 * i_cap
    } else {
        1e6
    };
    for _ in 0..30 {
        if string_voltage_at_current(preps, area_m2s, temps, hi)? <= v_bus {
            break;
        }
        hi = (hi * 2.0).min(hard_cap);
        if (hi - hard_cap).abs() <= 1e-15 * hard_cap {
            break;
        }
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if string_voltage_at_current(preps, area_m2s, temps, mid)? > v_bus {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

fn battery_total_current_at_bus_v(
    all_preps: &[Vec<PreparedDaniell>],
    strings: &[Vec<DaniellCell>],
    v_bus: f64,
) -> Result<(f64, Vec<f64>), Error> {
    let mut total_i = 0.0;
    let mut string_i = Vec::with_capacity(strings.len());
    for (sp, cells) in all_preps.iter().zip(strings.iter()) {
        let areas: Vec<f64> = cells.iter().map(|c| c.area_m2).collect();
        let temps: Vec<f64> = cells.iter().map(|c| c.temperature_k).collect();
        let i_s = string_current_at_bus_v(sp, &areas, &temps, v_bus)?;
        total_i += i_s;
        string_i.push(i_s);
    }
    Ok((total_i, string_i))
}

struct BatteryOperatingPoint {
    v_terminal_v: f64,
    i_total_a: f64,
    string_currents_a: Vec<f64>,
    breakdowns: Vec<Vec<CellVoltageBreakdown>>,
    warnings: Vec<String>,
}

/// Solve battery bank operating point (`V_terminal` AFTER `wiring_ohm`,
/// `I_total`, and per-string currents `Vec<f64>`).
fn solve_battery_point(
    strings: &[Vec<DaniellCell>],
    wiring_ohm: f64,
    mode: BatteryLoadMode,
    elements: &ElementTable,
) -> Result<BatteryOperatingPoint, Error> {
    let mut all_preps = Vec::with_capacity(strings.len());
    let mut max_ocv = 0.0_f64;
    let mut warnings = Vec::new();
    for s in strings {
        let mut sp = Vec::with_capacity(s.len());
        let mut s_ocv = 0.0;
        let mut s_active = true;
        for c in s {
            let p = c.prepare(elements)?;
            for w in &p.warnings {
                if !warnings.contains(w) {
                    warnings.push(w.clone());
                }
            }
            if !p.active {
                s_active = false;
            }
            s_ocv += p.ocv_v;
            sp.push(p);
        }
        if s_active {
            max_ocv = max_ocv.max(s_ocv);
        }
        all_preps.push(sp);
    }

    let (i_short, _) = battery_total_current_at_bus_v(&all_preps, strings, 0.0)?;
    if max_ocv <= 0.0 || i_short <= 1e-18 {
        let bds = all_preps
            .iter()
            .zip(strings.iter())
            .map(|(sp, cells)| {
                sp.iter()
                    .zip(cells.iter())
                    .map(|(p, c)| DaniellCell::breakdown_from(p, 0.0, c.area_m2, c.temperature_k))
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(BatteryOperatingPoint {
            v_terminal_v: 0.0,
            i_total_a: 0.0,
            string_currents_a: vec![0.0; strings.len()],
            breakdowns: bds,
            warnings,
        });
    }

    // Solve internal bus voltage V_bus >= 0 where external terminal V_term = V_bus - I * wiring_ohm.
    let v_bus = match mode {
        BatteryLoadMode::ConstantCurrent { current_a } => {
            if !(current_a.is_finite() && current_a >= 0.0) {
                return Err(Error::Input(
                    "requested discharge current must be nonnegative",
                ));
            }
            // Note at I_req, V_term = V_bus - I_req * wiring_ohm >= 0 only if V_bus >= I_req * wiring_ohm.
            if current_a > i_short + 1e-12 {
                return Err(Error::Range(
                    "requested discharge current exceeds Daniell battery short-circuit current",
                ));
            }
            let (i_at_wiring_floor, _) =
                battery_total_current_at_bus_v(&all_preps, strings, current_a * wiring_ohm)?;
            if current_a > i_at_wiring_floor + 1e-12 {
                return Err(Error::Range(
                    "requested discharge current exceeds battery limit with wiring resistance",
                ));
            }
            let mut lo = current_a * wiring_ohm;
            let mut hi = max_ocv;
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                let (tot, _) = battery_total_current_at_bus_v(&all_preps, strings, mid)?;
                if tot > current_a {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        }
        BatteryLoadMode::ExternalResistor { resistance_ohm } => {
            if !(resistance_ohm.is_finite() && resistance_ohm >= 0.0) {
                return Err(Error::Input("external load resistance must be nonnegative"));
            }
            // Match V_bus - I_total(V_bus) * wiring_ohm == I_total(V_bus) * resistance_ohm
            // => V_bus == I_total(V_bus) * (wiring_ohm + resistance_ohm)
            let r_ext = wiring_ohm + resistance_ohm;
            if r_ext == 0.0 {
                0.0
            } else {
                let mut lo = 0.0;
                let mut hi = max_ocv;
                for _ in 0..80 {
                    let mid = 0.5 * (lo + hi);
                    let (tot, _) = battery_total_current_at_bus_v(&all_preps, strings, mid)?;
                    if tot * r_ext > mid {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                0.5 * (lo + hi)
            }
        }
    };

    let (i_total, string_i) = battery_total_current_at_bus_v(&all_preps, strings, v_bus)?;
    let v_terminal = (v_bus - i_total * wiring_ohm).max(0.0);
    let mut bds = Vec::with_capacity(strings.len());
    for ((sp, cells), &is) in all_preps.iter().zip(strings.iter()).zip(string_i.iter()) {
        let row = sp
            .iter()
            .zip(cells.iter())
            .map(|(p, c)| DaniellCell::breakdown_from(p, is, c.area_m2, c.temperature_k))
            .collect::<Result<Vec<_>, _>>()?;
        bds.push(row);
    }
    Ok(BatteryOperatingPoint {
        v_terminal_v: v_terminal,
        i_total_a: i_total,
        string_currents_a: string_i,
        breakdowns: bds,
        warnings,
    })
}

/// Discharge a Daniell battery bank (`strings`: parallel strings of series
/// cells) for `duration_s` with deterministic substepping and strict mass,
/// charge, electric charge Q, and energy conservation checks.
pub fn discharge_battery(
    strings: &mut [Vec<DaniellCell>],
    wiring_ohm: f64,
    mode: BatteryLoadMode,
    duration_s: f64,
    elements: &ElementTable,
) -> Result<BatteryDischargeReport, Error> {
    if !(duration_s.is_finite() && duration_s >= 0.0) {
        return Err(Error::Input("discharge duration must be nonnegative"));
    }
    let (ocv_initial, r_eq_initial, any_active_init) =
        battery_ocv_and_resistance(strings, wiring_ohm, elements)?;
    let n_steps = if duration_s == 0.0 {
        0
    } else {
        (duration_s / params()?.validity.max_substep_s)
            .ceil()
            .clamp(1.0, 200.0) as usize
    };
    let dt = if n_steps > 0 {
        duration_s / n_steps as f64
    } else {
        0.0
    };

    let mut before_lots = Vec::new();
    let mut h_before = 0.0;
    for s in strings.iter() {
        for c in s {
            h_before += c.cell_enthalpy_j(elements)?;
            before_lots.push(c.anode.clone());
            before_lots.push(c.cathode.clone());
            before_lots.push(c.anolyte.clone());
            before_lots.push(c.catholyte.clone());
        }
    }

    let mut total_q = 0.0;
    let mut total_w_delivered = 0.0;
    let mut total_q_bath = 0.0;
    let mut warnings = Vec::new();

    for _ in 0..n_steps {
        let op = solve_battery_point(strings, wiring_ohm, mode, elements)?;
        let (v_term, i_tot, string_i) = (op.v_terminal_v, op.i_total_a, op.string_currents_a);
        for w in op.warnings {
            if !warnings.contains(&w) {
                warnings.push(w);
            }
        }
        if i_tot <= 1e-18 {
            break;
        }
        let mut step_q = 0.0;
        let mut step_w_cells = 0.0;
        for (s, &is) in strings.iter_mut().zip(string_i.iter()) {
            if is <= 0.0 {
                continue;
            }
            // Limit substep reaction to the limiting cell in this series string
            let mut string_min_xi = is * dt / (2.0 * FARADAY_C_PER_MOL);
            for c in s.iter() {
                let p = c.prepare(elements)?;
                let avail = p
                    .an_a
                    .zinc
                    .min(p.catho_a.cu_2plus)
                    .min(p.catho_a.so4_2minus);
                string_min_xi = string_min_xi.min(avail);
            }
            let effective_dt = if is > 0.0 {
                (string_min_xi * 2.0 * FARADAY_C_PER_MOL) / is
            } else {
                0.0
            };
            let mut s_dq = 0.0;
            for c in s.iter_mut() {
                let p = c.prepare(elements)?;
                let bd = DaniellCell::breakdown_from(&p, is, c.area_m2, c.temperature_k)?;
                let (dq, w_cell, qb) =
                    c.apply_charge_step(&p, is, effective_dt, bd.v_terminal_v, elements)?;
                s_dq = dq;
                step_w_cells += w_cell;
                total_q_bath += qb;
            }
            step_q += s_dq;
        }
        // Wiring Joule heat leaves to room/environment identically (energy audit tracks terminal load vs cell + wiring).
        let avg_v_term = v_term;
        let wiring_loss_j = (step_w_cells - avg_v_term * step_q).max(0.0);
        total_q += step_q;
        total_w_delivered += step_w_cells - wiring_loss_j;
        // Include wiring dissipation in heat balance with environment for exact closure:
        total_q_bath -= wiring_loss_j;
    }

    let final_op = solve_battery_point(
        strings,
        wiring_ohm,
        if n_steps == 0 {
            mode
        } else {
            match mode {
                BatteryLoadMode::ExternalResistor { resistance_ohm } => {
                    BatteryLoadMode::ExternalResistor { resistance_ohm }
                }
                BatteryLoadMode::ConstantCurrent { current_a } => {
                    // After depletion, evaluate open/remaining load cleanly if shorted/depleted
                    let (i_s, _) = {
                        let preps: Vec<_> = strings
                            .iter()
                            .map(|s| {
                                s.iter()
                                    .map(|c| c.prepare(elements))
                                    .collect::<Result<Vec<_>, _>>()
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        battery_total_current_at_bus_v(&preps, strings, 0.0)?
                    };
                    if i_s >= current_a {
                        BatteryLoadMode::ConstantCurrent { current_a }
                    } else {
                        BatteryLoadMode::ExternalResistor {
                            resistance_ohm: 1e12,
                        }
                    }
                }
            }
        },
        elements,
    )?;
    let (v_final, i_final, bds_grid) = (
        final_op.v_terminal_v,
        final_op.i_total_a,
        final_op.breakdowns,
    );
    for w in final_op.warnings {
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    }

    let mut after_lots = Vec::new();
    let mut h_after = 0.0;
    let mut sum_t = 0.0;
    let mut count_cells = 0_usize;
    let mut depleted = !any_active_init;
    for s in strings.iter() {
        for c in s {
            h_after += c.cell_enthalpy_j(elements)?;
            sum_t += c.temperature_k;
            count_cells += 1;
            let p = c.prepare(elements)?;
            if !p.active {
                depleted = true;
            }
            after_lots.push(c.anode.clone());
            after_lots.push(c.cathode.clone());
            after_lots.push(c.anolyte.clone());
            after_lots.push(c.catholyte.clone());
        }
    }
    let before_refs: Vec<&Lot> = before_lots.iter().collect();
    let after_refs: Vec<&Lot> = after_lots.iter().collect();
    check_conservation(
        &before_refs,
        &after_refs,
        &BTreeMap::new(),
        "Daniell battery bank",
        elements,
    )?;
    let energy_residual_j = h_after - h_before - (-total_w_delivered) - total_q_bath;
    if energy_residual_j.abs() > 1e-6 + 1e-9 * h_before.abs().max(h_after.abs()) {
        return Err(Error::Balance(format!(
            "battery energy residual {energy_residual_j} J"
        )));
    }
    let cell_breakdowns = bds_grid.into_iter().flatten().collect();
    Ok(BatteryDischargeReport {
        terminal_voltage_v: v_final,
        total_current_a: i_final,
        total_charge_c: total_q,
        electrical_work_delivered_j: total_w_delivered,
        net_heat_absorbed_from_bath_j: total_q_bath,
        average_temperature_k: sum_t / count_cells as f64,
        energy_residual_j,
        open_circuit_voltage_v: ocv_initial,
        internal_resistance_ohm: r_eq_initial,
        depleted,
        cell_breakdowns,
        warnings,
    })
}

struct PreparedElectrolysis {
    an_mat: ElectrodeMaterial,
    an_a: Amounts,
    cat_a: Amounts,
    bath_a: Amounts,
    r_total_ohm: f64,
    an_terms: Vec<HalfReactionTerm>,
    cat_terms: Vec<HalfReactionTerm>,
    v_rev_main_v: f64,
    warnings: Vec<String>,
}

impl ElectrolysisCell {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        anode: Lot,
        cathode: Lot,
        bath: Lot,
        area_m2: f64,
        gap_m: f64,
        diaphragm_ohm: f64,
        temperature_k: f64,
        pressure_pa: f64,
        stirred: bool,
        thermal_mode: ThermalMode,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        check_geometry(area_m2, gap_m, diaphragm_ohm)?;
        check_temperature_pressure(temperature_k, pressure_pa)?;
        let an_mat = electrode_material(&anode, elements)?;
        electrode_material(&cathode, elements)?;
        if an_mat == ElectrodeMaterial::Zinc {
            return Err(Error::Range(
                "zinc anode electrolysis is not configured in ELEC1b (use Pt, Graphite, or Cu anode)",
            ));
        }
        let comp = ElectrolyteComposition::from_lot(&bath, elements)?;
        reject_chloride_in_electrolysis(&comp)?;
        evaluate_conductivity(&comp, temperature_k, pressure_pa)?;
        Ok(Self {
            anode,
            cathode,
            bath,
            area_m2,
            gap_m,
            diaphragm_ohm,
            temperature_k,
            pressure_pa,
            stirred,
            thermal_mode,
            cumulative_charge_c: 0.0,
            cumulative_cu_deposited_mol: 0.0,
            last_h2_rate_mol_per_s: 0.0,
            last_o2_rate_mol_per_s: 0.0,
        })
    }

    fn prepare(&self, elements: &ElementTable) -> Result<PreparedElectrolysis, Error> {
        self.anode.validate(elements)?;
        self.cathode.validate(elements)?;
        self.bath.validate(elements)?;
        let an_mat = electrode_material(&self.anode, elements)?;
        electrode_material(&self.cathode, elements)?;
        let an_a = Amounts::of(&self.anode)?;
        let cat_a = Amounts::of(&self.cathode)?;
        let bath_a = Amounts::of(&self.bath)?;
        let comp = ElectrolyteComposition::from_amounts(&bath_a)?;
        reject_chloride_in_electrolysis(&comp)?;
        let cond = evaluate_conductivity(&comp, self.temperature_k, self.pressure_pa)?;
        let eq = nernst_equilibria(&cond, self.pressure_pa)?;
        let r_total_ohm = self.gap_m / (cond.kappa_s_per_m * self.area_m2) + self.diaphragm_ohm;
        let has_cu = bath_a.cu_2plus > 1e-12;
        let an_terms = anode_terms(an_mat, &eq, an_a.copper, 0.0, true)?;
        let cat_terms = cathode_terms(
            electrode_material(&self.cathode, elements)?,
            &cond,
            &eq,
            self.stirred,
            has_cu,
            true,
        )?;
        let e_rev_anode = an_terms[0].e_eq_v;
        let e_rev_cathode = cat_terms[0].e_eq_v;
        let v_rev_main_v = (e_rev_anode - e_rev_cathode).max(0.0);
        let warnings = cond.warnings.clone();
        Ok(PreparedElectrolysis {
            an_mat,
            an_a,
            cat_a,
            bath_a,
            r_total_ohm,
            an_terms,
            cat_terms,
            v_rev_main_v,
            warnings,
        })
    }

    fn breakdown_from(
        prep: &PreparedElectrolysis,
        current_a: f64,
        area_m2: f64,
        temperature_k: f64,
    ) -> Result<CellVoltageBreakdown, Error> {
        if !(current_a.is_finite() && current_a >= 0.0) {
            return Err(Error::Input("electrolysis current must be nonnegative"));
        }
        let e_rev_anode = prep.an_terms[0].e_eq_v;
        let e_rev_cathode = prep.cat_terms[0].e_eq_v;
        if current_a <= 1e-18 {
            return Ok(CellVoltageBreakdown {
                current_a: 0.0,
                current_density_a_per_m2: 0.0,
                anode_potential_she_v: e_rev_anode,
                cathode_potential_she_v: e_rev_cathode,
                e_rev_anode_v: e_rev_anode,
                e_rev_cathode_v: e_rev_cathode,
                v_rev_v: prep.v_rev_main_v,
                anode_overpotential_v: 0.0,
                cathode_overpotential_v: 0.0,
                r_total_ohm: prep.r_total_ohm,
                ir_drop_v: 0.0,
                v_terminal_v: prep.v_rev_main_v,
                cathode_cu_fraction: if prep.bath_a.cu_2plus > 1e-12 {
                    1.0
                } else {
                    0.0
                },
                cathode_her_fraction: if prep.bath_a.cu_2plus > 1e-12 {
                    0.0
                } else {
                    1.0
                },
                anode_cu_fraction: if prep.an_mat == ElectrodeMaterial::Copper {
                    1.0
                } else {
                    0.0
                },
                anode_zn_fraction: 0.0,
                anode_oer_fraction: if prep.an_mat == ElectrodeMaterial::Copper {
                    0.0
                } else {
                    1.0
                },
            });
        }
        let j = current_a / area_m2;
        let (e_a, parts_a) =
            solve_electrode_potential(j, &prep.an_terms, temperature_k, e_rev_anode)?;
        let (e_c, parts_c) =
            solve_electrode_potential(-j, &prep.cat_terms, temperature_k, e_rev_cathode)?;
        let eta_a = (e_a - e_rev_anode).abs();
        let eta_c = (e_c - e_rev_cathode).abs();
        let ir = current_a * prep.r_total_ohm;
        let v_req = (e_a - e_c) + ir;
        Ok(CellVoltageBreakdown {
            current_a,
            current_density_a_per_m2: j,
            anode_potential_she_v: e_a,
            cathode_potential_she_v: e_c,
            e_rev_anode_v: e_rev_anode,
            e_rev_cathode_v: e_rev_cathode,
            v_rev_v: prep.v_rev_main_v,
            anode_overpotential_v: eta_a,
            cathode_overpotential_v: eta_c,
            r_total_ohm: prep.r_total_ohm,
            ir_drop_v: ir,
            v_terminal_v: v_req,
            cathode_cu_fraction: fraction_for(HalfReaction::CopperRedox, &prep.cat_terms, &parts_c),
            cathode_her_fraction: fraction_for(
                HalfReaction::HydrogenEvolution,
                &prep.cat_terms,
                &parts_c,
            ),
            anode_cu_fraction: fraction_for(HalfReaction::CopperRedox, &prep.an_terms, &parts_a),
            anode_zn_fraction: 0.0,
            anode_oer_fraction: fraction_for(
                HalfReaction::OxygenEvolution,
                &prep.an_terms,
                &parts_a,
            ),
        })
    }

    pub fn operating_point(
        &self,
        current_a: f64,
        elements: &ElementTable,
    ) -> Result<CellVoltageBreakdown, Error> {
        let prep = self.prepare(elements)?;
        Self::breakdown_from(&prep, current_a, self.area_m2, self.temperature_k)
    }

    fn current_at_applied_voltage(
        &self,
        prep: &PreparedElectrolysis,
        voltage_v: f64,
    ) -> Result<f64, Error> {
        if !(voltage_v.is_finite() && voltage_v >= 0.0) {
            return Err(Error::Input(
                "applied voltage must be finite and nonnegative",
            ));
        }
        let bd0 = Self::breakdown_from(prep, 0.0, self.area_m2, self.temperature_k)?;
        if voltage_v <= bd0.v_terminal_v {
            return Ok(0.0);
        }
        let mut lo = 0.0;
        let mut hi = (voltage_v - bd0.v_terminal_v) / prep.r_total_ohm.max(1e-3) + 1.0;
        for _ in 0..30 {
            let bd_hi = Self::breakdown_from(prep, hi, self.area_m2, self.temperature_k)?;
            if bd_hi.v_terminal_v >= voltage_v {
                break;
            }
            hi *= 2.0;
        }
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            let bd = Self::breakdown_from(prep, mid, self.area_m2, self.temperature_k)?;
            if bd.v_terminal_v < voltage_v {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(0.5 * (lo + hi))
    }

    pub fn total_amounts(&self) -> Result<Amounts, Error> {
        Ok(Amounts::of(&self.anode)?
            .plus(&Amounts::of(&self.cathode)?)
            .plus(&Amounts::of(&self.bath)?))
    }

    pub fn run(
        &mut self,
        drive: ElectrolysisDriveMode,
        duration_s: f64,
        elements: &ElementTable,
    ) -> Result<ElectrolysisReport, Error> {
        if !(duration_s.is_finite() && duration_s >= 0.0) {
            return Err(Error::Input("electrolysis duration must be nonnegative"));
        }
        match drive {
            ElectrolysisDriveMode::ConstantCurrent { current_a } => {
                if !(current_a.is_finite() && current_a >= 0.0) {
                    return Err(Error::Input("current must be finite and nonnegative"));
                }
            }
            ElectrolysisDriveMode::ConstantVoltage { voltage_v } => {
                if !(voltage_v.is_finite() && voltage_v >= 0.0) {
                    return Err(Error::Input("voltage must be finite and nonnegative"));
                }
            }
        }
        let n_steps = if duration_s == 0.0 {
            0
        } else {
            (duration_s / params()?.validity.max_substep_s)
                .ceil()
                .clamp(1.0, 200.0) as usize
        };
        let dt = if n_steps > 0 {
            duration_s / n_steps as f64
        } else {
            0.0
        };
        run_electrolysis_substeps(
            self,
            n_steps,
            dt,
            |cell, prep, _| {
                let i = match drive {
                    ElectrolysisDriveMode::ConstantCurrent { current_a } => current_a,
                    ElectrolysisDriveMode::ConstantVoltage { voltage_v } => {
                        cell.current_at_applied_voltage(prep, voltage_v)?
                    }
                };
                let bd = Self::breakdown_from(prep, i, cell.area_m2, cell.temperature_k)?;
                Ok((i, bd))
            },
            elements,
        )
    }
}

/// Drive an electrolysis cell directly from a connected Daniell battery bank
/// (`strings`: M parallel strings of N series cells + wiring resistance).
/// Solves `V_battery(I) - I * wiring_ohm == V_cell(I)` on each substep and
/// advances both battery and electrolysis cell simultaneously!
pub fn electrolyze_with_battery(
    cell: &mut ElectrolysisCell,
    strings: &mut [Vec<DaniellCell>],
    wiring_ohm: f64,
    duration_s: f64,
    elements: &ElementTable,
) -> Result<(ElectrolysisReport, BatteryDischargeReport), Error> {
    if !(duration_s.is_finite() && duration_s >= 0.0) {
        return Err(Error::Input("electrolysis duration must be nonnegative"));
    }
    if !(wiring_ohm.is_finite() && wiring_ohm >= 0.0) {
        return Err(Error::Input("wiring resistance must be nonnegative"));
    }
    let (bat_ocv_init, bat_r_init, any_active_init) =
        battery_ocv_and_resistance(strings, 0.0, elements)?;
    let n_steps = if duration_s == 0.0 {
        0
    } else {
        (duration_s / params()?.validity.max_substep_s)
            .ceil()
            .clamp(1.0, 200.0) as usize
    };
    let dt = if n_steps > 0 {
        duration_s / n_steps as f64
    } else {
        0.0
    };

    let mut bat_before_lots = Vec::new();
    let mut bat_h_before = 0.0;
    for s in strings.iter() {
        for c in s {
            bat_h_before += c.cell_enthalpy_j(elements)?;
            bat_before_lots.push(c.anode.clone());
            bat_before_lots.push(c.cathode.clone());
            bat_before_lots.push(c.anolyte.clone());
            bat_before_lots.push(c.catholyte.clone());
        }
    }

    let mut bat_total_q = 0.0;
    let mut bat_total_w_delivered = 0.0;
    let mut bat_total_q_bath = 0.0;
    let mut bat_warnings = Vec::new();

    let elec_report = run_electrolysis_substeps(
        cell,
        n_steps,
        dt,
        |ecell, prep, sub_dt| {
            // Compute V_bus intersection between battery and (ecell + wiring).
            let mut all_preps = Vec::with_capacity(strings.len());
            let mut max_ocv = 0.0_f64;
            for s in strings.iter() {
                let mut sp = Vec::with_capacity(s.len());
                let mut s_ocv = 0.0;
                let mut s_active = true;
                for c in s.iter() {
                    let p = c.prepare(elements)?;
                    for w in &p.warnings {
                        if !bat_warnings.contains(w) {
                            bat_warnings.push(w.clone());
                        }
                    }
                    if !p.active {
                        s_active = false;
                    }
                    s_ocv += p.ocv_v;
                    sp.push(p);
                }
                if s_active {
                    max_ocv = max_ocv.max(s_ocv);
                }
                all_preps.push(sp);
            }
            let bd0 =
                ElectrolysisCell::breakdown_from(prep, 0.0, ecell.area_m2, ecell.temperature_k)?;
            if max_ocv <= bd0.v_terminal_v {
                return Ok((0.0, bd0));
            }
            let mut lo = bd0.v_terminal_v;
            let mut hi = max_ocv;
            for _ in 0..80 {
                let mid_v_bus = 0.5 * (lo + hi);
                let (i_bat, _) = battery_total_current_at_bus_v(&all_preps, strings, mid_v_bus)?;
                let bd_c = ElectrolysisCell::breakdown_from(
                    prep,
                    i_bat,
                    ecell.area_m2,
                    ecell.temperature_k,
                )?;
                let v_req = bd_c.v_terminal_v + i_bat * wiring_ohm;
                if mid_v_bus > v_req {
                    hi = mid_v_bus;
                } else {
                    lo = mid_v_bus;
                }
            }
            let v_bus = 0.5 * (lo + hi);
            let (i_tot, string_i) = battery_total_current_at_bus_v(&all_preps, strings, v_bus)?;
            let mut bd =
                ElectrolysisCell::breakdown_from(prep, i_tot, ecell.area_m2, ecell.temperature_k)?;

            // Advance each active string by effective dt bounded by cell depletion
            if i_tot > 1e-18 && sub_dt > 0.0 {
                let mut actual_step_q = 0.0;
                let mut step_w_cells = 0.0;
                for (s, &is) in strings.iter_mut().zip(string_i.iter()) {
                    if is <= 0.0 {
                        continue;
                    }
                    let mut string_min_xi = is * sub_dt / (2.0 * FARADAY_C_PER_MOL);
                    for c in s.iter() {
                        let p = c.prepare(elements)?;
                        let avail = p
                            .an_a
                            .zinc
                            .min(p.catho_a.cu_2plus)
                            .min(p.catho_a.so4_2minus);
                        string_min_xi = string_min_xi.min(avail);
                    }
                    let eff_dt = (string_min_xi * 2.0 * FARADAY_C_PER_MOL) / is;
                    let mut s_dq = 0.0;
                    for c in s.iter_mut() {
                        let p = c.prepare(elements)?;
                        let c_bd = DaniellCell::breakdown_from(&p, is, c.area_m2, c.temperature_k)?;
                        let (dq, w_cell, qb) =
                            c.apply_charge_step(&p, is, eff_dt, c_bd.v_terminal_v, elements)?;
                        s_dq = dq;
                        step_w_cells += w_cell;
                        bat_total_q_bath += qb;
                    }
                    actual_step_q += s_dq;
                }
                let eff_i = actual_step_q / sub_dt;
                let wiring_loss_j = (step_w_cells - bd.v_terminal_v * actual_step_q).max(0.0);
                bat_total_q += actual_step_q;
                bat_total_w_delivered += bd.v_terminal_v * actual_step_q;
                bat_total_q_bath -= wiring_loss_j;
                bd = ElectrolysisCell::breakdown_from(
                    prep,
                    eff_i,
                    ecell.area_m2,
                    ecell.temperature_k,
                )?;
                return Ok((eff_i, bd));
            }
            Ok((i_tot, bd))
        },
        elements,
    )?;

    // Build battery conservation and final breakdown report
    let mut bat_after_lots = Vec::new();
    let mut bat_h_after = 0.0;
    let mut sum_t = 0.0;
    let mut count = 0_usize;
    let mut depleted = !any_active_init;
    let mut cell_bds = Vec::new();
    for s in strings.iter() {
        for c in s {
            bat_h_after += c.cell_enthalpy_j(elements)?;
            sum_t += c.temperature_k;
            count += 1;
            let p = c.prepare(elements)?;
            if !p.active {
                depleted = true;
            }
            cell_bds.push(DaniellCell::breakdown_from(
                &p,
                0.0,
                c.area_m2,
                c.temperature_k,
            )?);
            bat_after_lots.push(c.anode.clone());
            bat_after_lots.push(c.cathode.clone());
            bat_after_lots.push(c.anolyte.clone());
            bat_after_lots.push(c.catholyte.clone());
        }
    }
    let before_refs: Vec<&Lot> = bat_before_lots.iter().collect();
    let after_refs: Vec<&Lot> = bat_after_lots.iter().collect();
    check_conservation(
        &before_refs,
        &after_refs,
        &BTreeMap::new(),
        "coupled Daniell battery",
        elements,
    )?;
    let energy_residual_j =
        bat_h_after - bat_h_before - (-bat_total_w_delivered) - bat_total_q_bath;
    if energy_residual_j.abs() > 1e-6 + 1e-9 * bat_h_before.abs().max(bat_h_after.abs()) {
        return Err(Error::Balance(format!(
            "coupled battery energy residual {energy_residual_j} J"
        )));
    }
    let bat_report = BatteryDischargeReport {
        terminal_voltage_v: elec_report.terminal_voltage_v,
        total_current_a: elec_report.current_a,
        total_charge_c: bat_total_q,
        electrical_work_delivered_j: bat_total_w_delivered,
        net_heat_absorbed_from_bath_j: bat_total_q_bath,
        average_temperature_k: sum_t / count as f64,
        energy_residual_j,
        open_circuit_voltage_v: bat_ocv_init,
        internal_resistance_ohm: bat_r_init,
        depleted,
        cell_breakdowns: cell_bds,
        warnings: bat_warnings,
    };
    Ok((elec_report, bat_report))
}

fn run_electrolysis_substeps<F>(
    cell: &mut ElectrolysisCell,
    n_steps: usize,
    dt: f64,
    mut step_driver: F,
    elements: &ElementTable,
) -> Result<ElectrolysisReport, Error>
where
    F: FnMut(
        &ElectrolysisCell,
        &PreparedElectrolysis,
        f64,
    ) -> Result<(f64, CellVoltageBreakdown), Error>,
{
    let tot_before = cell.total_amounts()?;
    let h_before = amounts_enthalpy_j(&tot_before, cell.temperature_k, elements)?;
    let before_lots = [cell.anode.clone(), cell.cathode.clone(), cell.bath.clone()];

    let mut total_q = 0.0;
    let mut total_q_cu_cat = 0.0;
    let mut total_q_her = 0.0;
    let mut total_w_in = 0.0;
    let mut total_q_bath = 0.0;
    let mut cu_dep_mol = 0.0;
    let mut cu_diss_mol = 0.0;
    let mut h2_mol = 0.0;
    let mut o2_mol = 0.0;
    let mut h_gas_out_j = 0.0;
    let mut last_i = 0.0;
    let mut last_h2_rate = 0.0;
    let mut last_o2_rate = 0.0;
    let mut warnings = Vec::new();
    let mut last_bd = None;

    for _ in 0..n_steps {
        let prep = cell.prepare(elements)?;
        for w in &prep.warnings {
            if !warnings.contains(w) {
                warnings.push(w.clone());
            }
        }
        let (i, bd) = step_driver(cell, &prep, dt)?;
        last_i = i;
        last_bd = Some(bd.clone());
        if i <= 1e-18 || dt <= 0.0 {
            last_h2_rate = 0.0;
            last_o2_rate = 0.0;
            continue;
        }
        let h_cell_before =
            amounts_enthalpy_j(&cell.total_amounts()?, cell.temperature_k, elements)?;
        let dq_req = i * dt;

        // Cathode allocation clamped to available Cu2+ and water:
        let dq_cu_cat_want = dq_req * bd.cathode_cu_fraction;
        let xi_cu_cat_avail = prep.bath_a.cu_2plus;
        let xi_cu_cat = (dq_cu_cat_want / (2.0 * FARADAY_C_PER_MOL)).min(xi_cu_cat_avail);
        let dq_cu_cat = xi_cu_cat * 2.0 * FARADAY_C_PER_MOL;
        let dq_her = (dq_req - dq_cu_cat).max(0.0);
        let mut xi_her = dq_her / (2.0 * FARADAY_C_PER_MOL);

        // Anode allocation clamped to available Cu(s) anode and water:
        let dq_cu_an_want = dq_req * bd.anode_cu_fraction;
        let xi_cu_an = (dq_cu_an_want / (2.0 * FARADAY_C_PER_MOL)).min(prep.an_a.copper);
        let dq_cu_an = xi_cu_an * 2.0 * FARADAY_C_PER_MOL;
        let dq_oer = (dq_req - dq_cu_an).max(0.0);
        let mut xi_oer = dq_oer / (4.0 * FARADAY_C_PER_MOL);

        // Water cap: HER needs 2*xi_her H2O, OER needs 2*xi_oer H2O (before H+/OH- recombination,
        // or conservatively check raw H2O consumed = 2*xi_her + 2*xi_oer <= water)
        let water_needed = 2.0 * xi_her + 2.0 * xi_oer;
        let scale = if water_needed > prep.bath_a.water && water_needed > 0.0 {
            prep.bath_a.water / water_needed
        } else {
            1.0
        };
        xi_her *= scale;
        xi_oer *= scale;
        let dq_step = if scale < 1.0 {
            dq_cu_cat + 2.0 * FARADAY_C_PER_MOL * xi_her
        } else {
            dq_req
        };
        let dw_in = bd.v_terminal_v * dq_step;

        let mut an_a = prep.an_a;
        let mut cat_a = prep.cat_a;
        let mut bath_a = prep.bath_a;

        an_a.copper -= xi_cu_an;
        cat_a.copper += xi_cu_cat;
        bath_a.cu_2plus = bath_a.cu_2plus + xi_cu_an - xi_cu_cat;
        // Write HER on H2O -> H2 + 2 OH- and OER on H2O -> O2 + 4 H+ then neutralize!
        bath_a.water -= 2.0 * xi_her + 2.0 * xi_oer;
        bath_a.oh_minus += 2.0 * xi_her;
        bath_a.h_plus += 4.0 * xi_oer;
        bath_a.neutralize_water_ions();

        cell.anode = an_a.lot(&cell.anode.material, &cell.anode.origin);
        cell.cathode = cat_a.lot(&cell.cathode.material, &cell.cathode.origin);
        cell.bath = bath_a.lot(&cell.bath.material, &cell.bath.origin);
        cell.cumulative_charge_c += dq_step;
        cell.cumulative_cu_deposited_mol += xi_cu_cat;

        let gas_step = Amounts {
            hydrogen: xi_her,
            oxygen: xi_oer,
            ..Amounts::default()
        };
        let tot_cell_after = cell.total_amounts()?;
        let t_gas;
        let q_bath_step = match cell.thermal_mode {
            ThermalMode::Isothermal => {
                t_gas = cell.temperature_k;
                let h_cell_after =
                    amounts_enthalpy_j(&tot_cell_after, cell.temperature_k, elements)?;
                let h_g = amounts_enthalpy_j(&gas_step, t_gas, elements)?;
                h_cell_after + h_g - h_cell_before - dw_in
            }
            ThermalMode::Adiabatic => {
                let t298 = super::thermo_298()?;
                let h298_after = super::thermo::h_298_j(&tot_cell_after, t298)
                    + super::thermo::h_298_j(&gas_step, t298);
                let cp_total =
                    heat_capacity_j_per_k(&tot_cell_after)? + heat_capacity_j_per_k(&gas_step)?;
                let t_new = REFERENCE_K + (h_cell_before + dw_in - h298_after) / cp_total;
                let v = &params()?.validity;
                cell.temperature_k = t_new.clamp(v.minimum_k, v.maximum_k);
                t_gas = cell.temperature_k;
                let h_cell_after =
                    amounts_enthalpy_j(&tot_cell_after, cell.temperature_k, elements)?;
                let h_g = amounts_enthalpy_j(&gas_step, t_gas, elements)?;
                h_cell_after + h_g - h_cell_before - dw_in
            }
        };

        h_gas_out_j += amounts_enthalpy_j(&gas_step, t_gas, elements)?;
        total_q += dq_step;
        total_q_cu_cat += dq_cu_cat * scale.min(1.0);
        total_q_her += xi_her * 2.0 * FARADAY_C_PER_MOL;
        total_w_in += dw_in;
        total_q_bath += q_bath_step;
        cu_dep_mol += xi_cu_cat;
        cu_diss_mol += xi_cu_an;
        h2_mol += xi_her;
        o2_mol += xi_oer;
        last_h2_rate = xi_her / dt;
        last_o2_rate = xi_oer / dt;
    }

    cell.last_h2_rate_mol_per_s = last_h2_rate;
    cell.last_o2_rate_mol_per_s = last_o2_rate;

    let h2_gas = Amounts {
        hydrogen: h2_mol,
        ..Amounts::default()
    }
    .lot(MATERIAL_ELECTROLYSIS_GAS, "cathode-gas");
    let o2_gas = Amounts {
        oxygen: o2_mol,
        ..Amounts::default()
    }
    .lot(MATERIAL_ELECTROLYSIS_GAS, "anode-gas");

    let mut gone = BTreeMap::new();
    if h2_mol > 0.0 {
        gone.insert("H2".into(), h2_mol);
    }
    if o2_mol > 0.0 {
        gone.insert("O2".into(), o2_mol);
    }
    check_conservation(
        &before_lots.iter().collect::<Vec<_>>(),
        &[&cell.anode, &cell.cathode, &cell.bath],
        &gone,
        "electrolysis cell",
        elements,
    )?;

    let h_after = amounts_enthalpy_j(&cell.total_amounts()?, cell.temperature_k, elements)?;
    let energy_residual_j = h_after + h_gas_out_j - h_before - total_w_in - total_q_bath;
    if energy_residual_j.abs() > 1e-6 + 1e-9 * h_before.abs().max(h_after.abs()) {
        return Err(Error::Balance(format!(
            "electrolysis energy residual {energy_residual_j} J"
        )));
    }

    let final_prep = cell.prepare(elements)?;
    for w in &final_prep.warnings {
        if !warnings.contains(w) {
            warnings.push(w.clone());
        }
    }
    let final_breakdown = match last_bd {
        Some(_) => {
            ElectrolysisCell::breakdown_from(&final_prep, last_i, cell.area_m2, cell.temperature_k)?
        }
        None => {
            ElectrolysisCell::breakdown_from(&final_prep, 0.0, cell.area_m2, cell.temperature_k)?
        }
    };

    let (eff_cu, eff_her) = if total_q > 0.0 {
        (
            (total_q_cu_cat / total_q).clamp(0.0, 1.0),
            (total_q_her / total_q).clamp(0.0, 1.0),
        )
    } else {
        (0.0, 0.0)
    };

    Ok(ElectrolysisReport {
        terminal_voltage_v: final_breakdown.v_terminal_v,
        current_a: last_i,
        charge_passed_c: total_q,
        electrical_work_in_j: total_w_in,
        net_heat_absorbed_from_bath_j: total_q_bath,
        final_temperature_k: cell.temperature_k,
        energy_residual_j,
        cu_deposited_mol: cu_dep_mol,
        cu_dissolved_mol: cu_diss_mol,
        h2_evolved_mol: h2_mol,
        o2_evolved_mol: o2_mol,
        average_cu_current_efficiency: eff_cu,
        average_her_current_efficiency: eff_her,
        h2_gas,
        o2_gas,
        final_breakdown,
        warnings,
    })
}

/// Pure gas volume check utility over dry ideal gas vs wet gas over liquid water.
pub fn gas_volume_ratio_check(
    h2_mol: f64,
    o2_mol: f64,
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<Option<f64>, Error> {
    if o2_mol <= 0.0 {
        return Ok(None);
    }
    let v_h2 = super::gas_volume_dry_m3(h2_mol, temperature_k, pressure_pa)?;
    let v_o2 = super::gas_volume_dry_m3(o2_mol, temperature_k, pressure_pa)?;
    let _check_gas_const = GAS_CONSTANT;
    Ok(Some(v_h2 / v_o2))
}
