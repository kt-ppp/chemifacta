//! HP1f-2b: cryogenic separation of coke-oven gas (docs/process/HP1f-2.md,
//! TOM25 Castrop-Rauxel, Greenwood pp.168-174).
//!
//! - [`raw_coke_oven_gas`]: USBM Bulletin 510 sample `usbm-b510-390`
//!   (`illuminants` taken as ethylene [simplification], with H2S and
//!   saturated water).
//! - [`water_wash`]: 4-stage compression (if feed is below wash pressure) and
//!   an 8-stage countercurrent water wash (ICT vol. III Henry constants and
//!   the Ordnance CO2 ratio, matching [`super::coal_gas::scrub`]).
//! - [`ammonia_wash`]: 3 wt% ammonia water wash removing remaining CO2 and
//!   H2S, with regeneration steam.
//! - [`separate`]: 3-stage cryogenic cold box (-110 C ethylene condenser,
//!   -180 C methane condenser, multistage countercurrent liquid-nitrogen CO
//!   wash column, and optional reciprocating hydrogen expander), solved with
//!   Peng-Robinson (`kij(H2, *) = 0` [provisional]) and closed for species,
//!   elements and energy.

#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{ledger::Ledger, metallurgy::carbonization};

use super::{
    ATM_PA, GAS_CONSTANT, Gas, GasCharge, Gases, HpError, Refusal, STP_MOLAR_VOLUME_M3,
    add_elements,
    air_eos::Phase,
    check_elements,
    coal_gas::{self, co2_solubility_ratio, element_table, interpolate_ln, kremser, rows},
    coke_oven_eos::{
        self, CO, Eos, H2, Mix, N, N2, bubble_temperature, flash, fractions, from_gases, k_values,
        liquid_nitrogen_enthalpy, mixture_enthalpy, model, scaled, to_gases, total,
    },
    coke_oven_params::coke_oven_params,
    compression::{CompressionSettings, Drive, compress, drive_energy},
    data_error, molar_mass_kg,
    params::params as hp_params,
    positive,
    purification::{check_explosive, saturated_water_mol},
    refused, within,
};

const CELSIUS_ZERO_K: f64 = 273.15;
const MMHG_PA: f64 = 133.322_387_415;
const GRAIN_KG: f64 = 6.479_891e-5;
const CUBIC_FOOT_M3: f64 = 0.028_316_846_592;
const WATER_KG_PER_M3: f64 = 1000.0;

struct CokeOvenTables {
    henry: BTreeMap<Gas, Vec<(f64, f64)>>,
}

fn load_tables() -> Result<CokeOvenTables, HpError> {
    let ledger = Ledger::builtin().map_err(data_error)?;
    let mut henry = BTreeMap::new();
    for (gas, slug) in [
        (Gas::HydrogenSulfide, "hydrogen_sulfide"),
        (Gas::Ethylene, "ethylene"),
        (Gas::Ethane, "ethane"),
    ] {
        let list = rows::<2>(&ledger, &format!("cokeoven.ict3.henry.{slug}"))?
            .into_iter()
            .map(|[t, k]| (t + CELSIUS_ZERO_K, k * MMHG_PA))
            .collect();
        henry.insert(gas, list);
    }
    Ok(CokeOvenTables { henry })
}

fn tables() -> Result<&'static CokeOvenTables, HpError> {
    static T: OnceLock<Result<CokeOvenTables, HpError>> = OnceLock::new();
    T.get_or_init(load_tables).as_ref().map_err(Clone::clone)
}

/// Aqueous Henry constant at `t`, K, Pa per mole fraction.
pub fn henry_pa(gas: Gas, t: f64) -> Result<f64, HpError> {
    if let Some(rows) = tables()?.henry.get(&gas) {
        return interpolate_ln(rows, t);
    }
    coal_gas::henry_pa(gas, t)
}

/// Raw coke-oven gas (`usbm-b510-390`) saturated with water at 1 atm and `t_k`,
/// scaled to `mol` total moles.
/// [simplification] B510 `illuminants` (3.8 vol%) are represented as ethylene.
pub fn raw_coke_oven_gas(mol: f64, t_k: f64) -> Result<GasCharge, HpError> {
    if !positive(mol) {
        return Err(refused(Refusal::Input));
    }
    if !(t_k.is_finite() && t_k > 273.15 && t_k < 373.15) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let sample_id = &coke_oven_params()?.bench.reference_coal_sample;
    let entry = carbonization::pilot()
        .map_err(data_error)?
        .entries
        .iter()
        .find(|e| e.sample == *sample_id)
        .ok_or_else(|| data_error("coke-oven reference coal sample"))?;
    let c = &entry.gas.dry_volume_percent;
    let mut dry = Gases {
        carbon_dioxide: c.carbon_dioxide,
        ethylene: c.illuminants,
        oxygen: c.oxygen,
        hydrogen: c.hydrogen,
        carbon_monoxide: c.carbon_monoxide,
        methane: c.methane,
        ethane: c.ethane,
        nitrogen: c.nitrogen,
        ..Gases::default()
    };
    let dry_sum = dry.total();
    if !positive(dry_sum) {
        return Err(data_error("coke-oven dry composition"));
    }
    dry = dry.scaled(1.0 / dry_sum);

    // H2S per dry mole at the B510 reference state (60 F, 30 inHg, saturated).
    let ref_k = 288.705_555_555_555_6;
    let ref_pa = 101_591.6;
    let elements = element_table()?;
    let h2s_molar = molar_mass_kg("H2S", elements)?;
    let p_h2o_ref = crate::electro::water_saturation_pressure_pa(ref_k).map_err(data_error)?;
    let dry_mol_per_m3_ref = (ref_pa - p_h2o_ref) / (GAS_CONSTANT * ref_k);
    let h2s_mol_per_m3_ref = entry.gas.hydrogen_sulfide_grains_per_100_cubic_feet * GRAIN_KG
        / (100.0 * CUBIC_FOOT_M3)
        / h2s_molar;
    dry.hydrogen_sulfide = h2s_mol_per_m3_ref / dry_mol_per_m3_ref;

    let mut gas = dry;
    gas.water = saturated_water_mol(gas.total(), t_k, ATM_PA)?;
    let scaled = gas.scaled(mol / gas.total());
    GasCharge::new(scaled, ATM_PA, t_k)
}

// ---- Water wash ---------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterWashed {
    pub gas: GasCharge,
    pub released: Gases,
    pub condensate_water_mol: f64,
    pub water_out_mol: f64,
    pub compression_electric_j: f64,
    pub compression_shaft_j: f64,
    pub compression_cooler_heat_j: f64,
    pub pump_j: f64,
    pub turbine_j: f64,
}

impl WaterWashed {
    pub fn net_electric_j(&self) -> f64 {
        self.compression_electric_j + self.pump_j - self.turbine_j
    }
}

/// Compresses `feed` to `pressure_pa` (when below it, in 4 stages cooled to
/// `water_k`) and washes it countercurrently with `water_mol` of water.
pub fn water_wash(
    feed: &GasCharge,
    pressure_pa: f64,
    water_k: f64,
    water_mol: f64,
) -> Result<WaterWashed, HpError> {
    let p = &coke_oven_params()?.water_wash;
    if !(pressure_pa >= p.minimum_pressure_pa * (1.0 - 1e-9)
        && pressure_pa <= p.maximum_pressure_pa * (1.0 + 1e-9)
        && feed.pressure_pa <= pressure_pa * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::PressureRange));
    }
    if !(p.minimum_water_k - 1e-9..=p.maximum_water_k + 1e-9).contains(&water_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !positive(water_mol) {
        return Err(refused(Refusal::Input));
    }
    if feed.amounts.ammonia > 0.0 {
        return Err(refused(Refusal::CompositionRange));
    }
    if !positive(feed.amounts.total() - feed.amounts.water) {
        return Err(refused(Refusal::NoGas));
    }
    let (compressed_charge, comp_elec, comp_shaft, comp_heat, comp_drain) =
        if pressure_pa > feed.pressure_pa * (1.0 + 1e-9) {
            let c = compress(
                feed,
                &CompressionSettings {
                    outlet_pa: pressure_pa,
                    stages: p.compressor_stages,
                    cooling_k: water_k,
                },
            )?;
            let drive = drive_energy(c.indicated_j, Drive::Electric)?;
            (
                c.gas,
                drive.electric_j,
                c.shaft_j,
                c.cooler_heat_j,
                c.drain_water_mol,
            )
        } else {
            (feed.clone(), 0.0, 0.0, 0.0, 0.0)
        };

    let g = compressed_charge.amounts;
    let dry = g.total() - g.water;
    if !positive(dry) {
        return Err(refused(Refusal::NoGas));
    }
    let co2_pressure = g.carbon_dioxide / dry * pressure_pa;
    let ratio = co2_solubility_ratio(co2_pressure, water_k)?;
    let mut released = Gases::default();
    for (gas, n) in g.iter() {
        if gas == Gas::Water || n <= 0.0 {
            continue;
        }
        let r = if gas == Gas::CarbonDioxide {
            ratio
        } else {
            1.0
        };
        let m = henry_pa(gas, water_k)? / (pressure_pa * r);
        let a = water_mol / (m * dry);
        let mut share = kremser(a, p.stages);
        if matches!(
            gas,
            Gas::Hydrogen | Gas::Nitrogen | Gas::Oxygen | Gas::Argon
        ) {
            share = (share * p.hydrogen_nitrogen_loss_factor).min(1.0);
        }
        *released.get_mut(gas) = n * share;
    }
    let mut washed = g.minus(&released);
    washed.water = 0.0;
    let held = saturated_water_mol(washed.total(), water_k, pressure_pa)?;
    let from_water = (held - g.water).max(0.0);
    if from_water > water_mol {
        return Err(refused(Refusal::WashWaterShort));
    }
    washed.water = held;
    let tower_condensate = (g.water - held).max(0.0);
    let water_out = water_mol - from_water;
    let elements = element_table()?;
    let hydraulic = water_mol * molar_mass_kg("H2O", elements)? / WATER_KG_PER_M3
        * (pressure_pa - ATM_PA).max(0.0);
    let mut before = feed.amounts.element_mol(elements)?;
    add_elements(
        &mut before,
        &Gases::of(&[(Gas::Water, water_mol)]).element_mol(elements)?,
    );
    let mut after = washed.element_mol(elements)?;
    add_elements(&mut after, &released.element_mol(elements)?);
    add_elements(
        &mut after,
        &Gases::of(&[(Gas::Water, water_out + tower_condensate + comp_drain)])
            .element_mol(elements)?,
    );
    check_elements(&before, &after, 1e-10, "coke-oven water wash")?;

    Ok(WaterWashed {
        gas: GasCharge::new(washed, pressure_pa, water_k)?,
        released,
        condensate_water_mol: tower_condensate + comp_drain,
        water_out_mol: water_out,
        compression_electric_j: comp_elec,
        compression_shaft_j: comp_shaft,
        compression_cooler_heat_j: comp_heat,
        pump_j: hydraulic / p.pump_efficiency,
        turbine_j: hydraulic * p.turbine_recovery,
    })
}

// ---- 3 % Ammonia water wash ---------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmmoniaWashed {
    pub gas: GasCharge,
    pub solution_kg: f64,
    pub water_in_mol: f64,
    pub ammonia_in_mol: f64,
    pub water_out_mol: f64,
    pub ammonia_out_mol: f64,
    pub carbon_dioxide_taken_mol: f64,
    pub hydrogen_sulfide_taken_mol: f64,
    pub regeneration_steam_kg: f64,
}

/// Washes `feed` with `solution_kg` of 3 wt% ammonia water at `temperature_k`.
pub fn ammonia_wash(
    feed: &GasCharge,
    solution_kg: f64,
    temperature_k: f64,
) -> Result<AmmoniaWashed, HpError> {
    let p = &coke_oven_params()?.ammonia_wash;
    if !positive(solution_kg) {
        return Err(refused(Refusal::Input));
    }
    if !(p.minimum_temperature_k - 1e-9..=p.maximum_temperature_k + 1e-9).contains(&temperature_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !positive(feed.amounts.total() - feed.amounts.water) {
        return Err(refused(Refusal::NoGas));
    }
    let elements = element_table()?;
    let nh3_molar = molar_mass_kg("NH3", elements)?;
    let h2o_molar = molar_mass_kg("H2O", elements)?;
    let nh3_in_mol = solution_kg * p.solution_ammonia_mass_fraction / nh3_molar;
    let water_in_mol = solution_kg * (1.0 - p.solution_ammonia_mass_fraction) / h2o_molar;

    let g = feed.amounts;
    let demand =
        p.ammonia_per_co2_mol * g.carbon_dioxide + p.ammonia_per_h2s_mol * g.hydrogen_sulfide;
    let capture = if demand <= 0.0 {
        0.0
    } else if nh3_in_mol >= demand {
        p.removal_efficiency
    } else {
        (nh3_in_mol / demand * p.removal_efficiency).min(p.removal_efficiency)
    };
    let co2_taken = g.carbon_dioxide * capture;
    let h2s_taken = g.hydrogen_sulfide * capture;

    let mut out_gas = g;
    out_gas.carbon_dioxide -= co2_taken;
    out_gas.hydrogen_sulfide -= h2s_taken;
    out_gas.water = 0.0;
    let held = saturated_water_mol(out_gas.total(), temperature_k, feed.pressure_pa)?;
    let water_out_mol = water_in_mol + g.water - held;
    if water_out_mol < 0.0 {
        return Err(refused(Refusal::WashWaterShort));
    }
    out_gas.water = held;

    let mut before = feed.amounts.element_mol(elements)?;
    add_elements(
        &mut before,
        &Gases::of(&[(Gas::Water, water_in_mol), (Gas::Ammonia, nh3_in_mol)])
            .element_mol(elements)?,
    );
    let mut after = out_gas.element_mol(elements)?;
    add_elements(
        &mut after,
        &Gases::of(&[
            (Gas::Water, water_out_mol),
            (Gas::Ammonia, nh3_in_mol),
            (Gas::CarbonDioxide, co2_taken),
            (Gas::HydrogenSulfide, h2s_taken),
        ])
        .element_mol(elements)?,
    );
    check_elements(&before, &after, 1e-10, "coke-oven ammonia wash")?;

    Ok(AmmoniaWashed {
        gas: GasCharge::new(out_gas, feed.pressure_pa, temperature_k)?,
        solution_kg,
        water_in_mol,
        ammonia_in_mol: nh3_in_mol,
        water_out_mol,
        ammonia_out_mol: nh3_in_mol,
        carbon_dioxide_taken_mol: co2_taken,
        hydrogen_sulfide_taken_mol: h2s_taken,
        regeneration_steam_kg: solution_kg * p.regeneration_steam_kg_per_kg_solution,
    })
}

// ---- Cryogenic cold box -------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SeparateSettings {
    pub flow_mol_s: f64,
    pub ethylene_k: f64,
    pub methane_k: f64,
    pub wash_k: f64,
    pub wash_stages: usize,
    pub liquid_nitrogen_mol: f64,
    pub expand_hydrogen: bool,
    pub precool: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Separated {
    pub hydrogen: GasCharge,
    pub ethylene_cut: GasCharge,
    pub methane_cut: GasCharge,
    pub wash_tail: GasCharge,
    /// Trace CO2, H2O, H2S and NH3 (< freezing limits) frozen/trapped in the
    /// reversing cold-box exchangers.
    pub trapped_impurities: Gases,
    pub feed_mol: f64,
    pub liquid_nitrogen_mol: f64,
    pub high_pressure_pa: f64,
    pub ethylene_k: f64,
    pub methane_k: f64,
    pub wash_k: f64,
    pub expander_outlet_k: f64,
    pub warm_outlet_k: f64,
    pub warm_approach_k: f64,
    pub minimum_approach_k: f64,
    pub expander_work_j: f64,
    pub precool_electric_j: f64,
    pub heat_leak_j: f64,
    pub hydrogen_purity: f64,
    pub hydrogen_recovery: f64,
    pub hydrogen_co_fraction: f64,
    pub wash_iterations: usize,
}

/// Countercurrent multistage liquid-nitrogen wash column at fixed `t` and `p`.
fn solve_wash_column(
    eos: &Eos,
    vapour_in: &Mix,
    ln2_mol: f64,
    t: f64,
    p: f64,
    stages: usize,
) -> Result<(Mix, Mix, usize), HpError> {
    let c = &coke_oven_params()?.cold_box;
    if !(c.minimum_wash_stages..=c.maximum_wash_stages).contains(&stages) {
        return Err(refused(Refusal::StagesRange));
    }
    let v_tot = total(vapour_in);
    if !positive(v_tot) || !positive(ln2_mol) {
        return Err(refused(Refusal::Input));
    }
    let mut l_init = [0.0; N];
    l_init[N2] = 1.0;
    let v_init = fractions(vapour_in);
    let k0 = k_values(eos, &l_init, &v_init, t, p)?;
    let mut k = vec![k0; stages];
    let mut l_flow = vec![ln2_mol; stages];
    let mut v_flow = vec![v_tot; stages];
    let mut l_mat = vec![[0.0; N]; stages];
    let mut v_mat = vec![[0.0; N]; stages];
    let mut iterations = 0;

    let active: [bool; N] = std::array::from_fn(|i| i == N2 || vapour_in[i] > 0.0);

    loop {
        iterations += 1;
        if iterations > c.maximum_iterations {
            return Err(refused(Refusal::NotConverged));
        }
        for i in 0..N {
            if !active[i] {
                for j in 0..stages {
                    l_mat[j][i] = 0.0;
                    v_mat[j][i] = 0.0;
                }
                continue;
            }
            let mut a = vec![0.0; stages];
            let mut b = vec![0.0; stages];
            let mut cc = vec![0.0; stages];
            let mut d = vec![0.0; stages];
            for j in 0..stages {
                a[j] = if j > 0 { 1.0 } else { 0.0 };
                let sj = k[j][i] * v_flow[j] / l_flow[j];
                b[j] = -(1.0 + sj);
                cc[j] = if j + 1 < stages {
                    k[j + 1][i] * v_flow[j + 1] / l_flow[j + 1]
                } else {
                    0.0
                };
                let mut rhs = 0.0;
                if j == 0 && i == N2 {
                    rhs -= ln2_mol;
                }
                if j + 1 == stages {
                    rhs -= vapour_in[i];
                }
                d[j] = rhs;
            }
            let solved = thomas(&a, &b, &cc, &d)?;
            for j in 0..stages {
                l_mat[j][i] = solved[j].max(0.0);
                v_mat[j][i] = k[j][i] * v_flow[j] / l_flow[j] * l_mat[j][i];
            }
        }
        let mut moved = 0.0_f64;
        let w = if iterations > 120 {
            0.25
        } else if iterations > 40 {
            0.45
        } else {
            0.65
        };
        for j in 0..stages {
            let nl = total(&l_mat[j]);
            let nv = total(&v_mat[j]);
            if !(nl > 0.0 && nv > 0.0) {
                return Err(refused(Refusal::NotConverged));
            }
            moved = moved
                .max((nl - l_flow[j]).abs())
                .max((nv - v_flow[j]).abs());
            l_flow[j] = (1.0 - w) * l_flow[j] + w * nl;
            v_flow[j] = (1.0 - w) * v_flow[j] + w * nv;
            let x_j = fractions(&l_mat[j]);
            let y_j = fractions(&v_mat[j]);
            let nk = k_values(eos, &x_j, &y_j, t, p)?;
            for i in 0..N {
                if active[i] && (i == N2 || vapour_in[i] > 1e-12 * v_tot) {
                    moved = moved.max((nk[i].clamp(1e-30, 1e30) / k[j][i].max(1e-30) - 1.0).abs());
                }
                if active[i] {
                    k[j][i] = (1.0 - w) * k[j][i] + w * nk[i].clamp(1e-30, 1e30);
                }
            }
        }
        if moved < c.tolerance {
            break;
        }
    }
    Ok((v_mat[0], l_mat[stages - 1], iterations))
}

fn thomas(a: &[f64], b: &[f64], c: &[f64], d: &[f64]) -> Result<Vec<f64>, HpError> {
    let n = b.len();
    let mut cp = vec![0.0; n];
    let mut dp = vec![0.0; n];
    let mut denom = b[0];
    if denom == 0.0 {
        return Err(refused(Refusal::NotConverged));
    }
    cp[0] = c[0] / denom;
    dp[0] = d[0] / denom;
    for j in 1..n {
        denom = b[j] - a[j] * cp[j - 1];
        if denom == 0.0 {
            return Err(refused(Refusal::NotConverged));
        }
        cp[j] = c[j] / denom;
        dp[j] = (d[j] - a[j] * dp[j - 1]) / denom;
    }
    let mut x = vec![0.0; n];
    x[n - 1] = dp[n - 1];
    for j in (0..n - 1).rev() {
        x[j] = dp[j] - cp[j] * x[j + 1];
    }
    Ok(x)
}

fn close_split(whole: &Mix, parts: &mut [&mut Mix], tol: f64, what: &str) -> Result<(), HpError> {
    let mut sum = [0.0; N];
    for p in parts.iter() {
        for i in 0..N {
            sum[i] += p[i];
        }
    }
    let scale = whole.iter().fold(1.0_f64, |m, v| m.max(v.abs()));
    for i in 0..N {
        let gap = whole[i] - sum[i];
        if !within(gap, tol * scale) {
            return Err(HpError::Balance(format!(
                "{what}: component {i} off by {gap} mol"
            )));
        }
        if sum[i] > 0.0 {
            let factor = whole[i] / sum[i];
            for p in parts.iter_mut() {
                p[i] *= factor;
            }
        }
    }
    Ok(())
}

/// Checks inlet impurities (CO2, H2O, H2S, NH3, explosive O2) before the cold box.
fn check_cold_inlet(g: &Gases) -> Result<(), HpError> {
    let c = &coke_oven_params()?.cold_box;
    g.validate()?;
    if !positive(g.total()) {
        return Err(refused(Refusal::NoGas));
    }
    check_explosive(g)?;
    if g.fraction(Gas::CarbonDioxide) > c.maximum_carbon_dioxide_fraction {
        return Err(refused(Refusal::CarbonDioxide));
    }
    if g.fraction(Gas::Water) > c.maximum_water_fraction {
        return Err(refused(Refusal::WaterFreezes));
    }
    if g.fraction(Gas::HydrogenSulfide) > c.maximum_hydrogen_sulfide_fraction {
        return Err(refused(Refusal::HydrogenSulfide));
    }
    if g.fraction(Gas::Ammonia) > c.maximum_ammonia_fraction {
        return Err(refused(Refusal::AmmoniaLeft));
    }
    Ok(())
}

fn expand_hydrogen(
    eos: &Eos,
    y: &Mix,
    t_in: f64,
    p_high: f64,
    p_out: f64,
    efficiency: f64,
) -> Result<(f64, f64), HpError> {
    let s_in = eos.entropy(y, t_in, p_high, Phase::Vapour)?;
    let h_in = eos.enthalpy(y, t_in, p_high, Phase::Vapour)?;
    let t_min = 25.0;
    let (mut lo, mut hi) = (t_min, t_in);
    for _ in 0..90 {
        let mid = 0.5 * (lo + hi);
        // Ideal-gas Cp(200 K) holds down to low T inside the hydrogen expander.
        let s = eos.phase(y, mid, p_out, Phase::Vapour)?.s_departure
            - GAS_CONSTANT * (p_out / super::STANDARD_PA).ln()
            + (0..N)
                .filter(|&i| y[i] > 0.0)
                .map(|i| -> Result<f64, HpError> {
                    let p200 = super::thermo::thermo()?
                        .ideal(coke_oven_eos::COMPONENTS[i], super::thermo::MINIMUM_K)?;
                    let s_id = p200.s + p200.cp * (mid / super::thermo::MINIMUM_K).ln();
                    Ok(y[i] * (s_id - GAS_CONSTANT * y[i].ln()))
                })
                .sum::<Result<f64, _>>()?;
        if s > s_in {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let t_is = 0.5 * (lo + hi);
    let h_vapour = |t: f64| -> Result<f64, HpError> {
        let dep = eos.phase(y, t, p_out, Phase::Vapour)?.h_departure;
        let id = (0..N)
            .filter(|&i| y[i] > 0.0)
            .map(|i| -> Result<f64, HpError> {
                let p200 = super::thermo::thermo()?
                    .ideal(coke_oven_eos::COMPONENTS[i], super::thermo::MINIMUM_K)?;
                Ok(y[i] * (p200.h + p200.cp * (t - super::thermo::MINIMUM_K)))
            })
            .sum::<Result<f64, _>>()?;
        Ok(dep + id)
    };
    let h_is = h_vapour(t_is)?;
    let w_per = efficiency * (h_in - h_is);
    let h_target = h_in - w_per;
    let (mut lo, mut hi) = (t_min, t_in);
    for _ in 0..90 {
        let mid = 0.5 * (lo + hi);
        if h_vapour(mid)? > h_target {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let t_out = 0.5 * (lo + hi);
    // Check that the expanded stream stays dry (above its dew point if within EOS range).
    let eq_min = coke_oven_params()?.equilibrium.minimum_temperature_k;
    if t_out >= eq_min && flash(eos, y, t_out, p_out)?.vapour_fraction < 1.0 - 1e-6 {
        return Err(refused(Refusal::ExpanderWet));
    }
    Ok((t_out, w_per))
}

/// Runs the 3-stage cryogenic coke-oven gas separation.
pub fn separate(feed: &GasCharge, s: &SeparateSettings) -> Result<Separated, HpError> {
    let p = coke_oven_params()?;
    let cb = &p.cold_box;
    let eq = &p.equilibrium;
    let eos = model()?;

    check_cold_inlet(&feed.amounts)?;
    if !(s.flow_mol_s >= cb.minimum_flow_mol_s * (1.0 - 1e-9)
        && s.flow_mol_s <= cb.maximum_flow_mol_s * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::Input));
    }
    if !(feed.pressure_pa >= cb.product_pressure_pa * 1.5
        && feed.pressure_pa <= eq.maximum_pressure_pa * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::PressureRange));
    }
    if !(cb.ethylene_minimum_k..=cb.ethylene_maximum_k).contains(&s.ethylene_k)
        || !(cb.methane_minimum_k..=cb.methane_maximum_k).contains(&s.methane_k)
        || !(cb.wash_minimum_k..=cb.wash_maximum_k).contains(&s.wash_k)
        || s.methane_k >= s.ethylene_k
        || s.wash_k >= s.methane_k
    {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(cb.minimum_wash_stages..=cb.maximum_wash_stages).contains(&s.wash_stages) {
        return Err(refused(Refusal::StagesRange));
    }
    if !positive(s.liquid_nitrogen_mol) {
        return Err(refused(Refusal::Input));
    }

    let z_raw = from_gases(&feed.amounts);
    let f_mol = total(&z_raw);
    let z = fractions(&z_raw);
    let ln2_per = s.liquid_nitrogen_mol / f_mol;
    let p_high = feed.pressure_pa;
    let p_prod = cb.product_pressure_pa;

    // Stage 1: ethylene condenser.
    let f1 = flash(eos, &z, s.ethylene_k, p_high)?;
    let mut l1 = scaled(&f1.x, (1.0 - f1.vapour_fraction).clamp(0.0, 1.0));
    let mut v1 = scaled(&f1.y, f1.vapour_fraction.clamp(0.0, 1.0));
    close_split(&z, &mut [&mut l1, &mut v1], 1e-8, "ethylene condenser")?;

    // Stage 2: methane condenser.
    let f2 = flash(eos, &v1, s.methane_k, p_high)?;
    let n_v1 = total(&v1);
    let mut l2 = scaled(&f2.x, n_v1 * (1.0 - f2.vapour_fraction).clamp(0.0, 1.0));
    let mut v2 = scaled(&f2.y, n_v1 * f2.vapour_fraction.clamp(0.0, 1.0));
    close_split(&v1, &mut [&mut l2, &mut v2], 1e-8, "methane condenser")?;

    // Stage 3: liquid-nitrogen CO wash column.
    let (mut v3, mut l3, wash_iters) =
        solve_wash_column(eos, &v2, ln2_per, s.wash_k, p_high, s.wash_stages)?;
    let mut stage3_in = v2;
    stage3_in[N2] += ln2_per;
    close_split(
        &stage3_in,
        &mut [&mut v3, &mut l3],
        1e-6,
        "liquid-nitrogen wash",
    )?;

    let y_v3 = fractions(&v3);
    let n_v3 = total(&v3);
    let (p_h2_out, t_exp, w_exp_per) = if s.expand_hydrogen {
        let p_exp = cb.expander_outlet_pa.min(p_high * 0.9);
        let (t_out, w) =
            expand_hydrogen(eos, &y_v3, s.wash_k, p_high, p_exp, cb.expander_efficiency)?;
        (p_exp, t_out, n_v3 * w)
    } else {
        // Valve expansion to product pressure: enthalpy preserved.
        let h_v3 = eos.enthalpy(&y_v3, s.wash_k, p_high, Phase::Vapour)?;
        let (mut lo, mut hi) = (eq.minimum_temperature_k, s.wash_k + 15.0);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if mixture_enthalpy(eos, &y_v3, mid, p_prod)? > h_v3 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        (p_prod, 0.5 * (lo + hi), 0.0)
    };

    // Cold-box inlet temperature (after optional -30 C ammonia precooling).
    let (t_box, precool_per) = if s.precool && feed.temperature_k > cb.precool_k {
        let q_pre = eos.enthalpy(&z, feed.temperature_k, p_high, Phase::Vapour)?
            - eos.enthalpy(&z, cb.precool_k, p_high, Phase::Vapour)?;
        (cb.precool_k, q_pre.max(0.0) / cb.refrigeration_cop)
    } else {
        (feed.temperature_k, 0.0)
    };

    let leak_per = cb.leak_reference_j_per_mol
        * (cb.leak_reference_flow_mol_s / s.flow_mol_s).powf(cb.leak_flow_exponent);
    let (t_ln2_b, h_ln2_in) = liquid_nitrogen_enthalpy(eos)?;
    let _ = t_ln2_b;
    let h_feed_in = eos.enthalpy(&z, t_box, p_high, Phase::Vapour)?;
    let h_in_total = h_feed_in + ln2_per * h_ln2_in + leak_per - w_exp_per;

    // Enthalpy of all exiting products at warm-end temperature `t_w`.
    let out_enthalpy = |t_w: f64| -> Result<f64, HpError> {
        let mut s_out = 0.0;
        for (amt, p_out) in [(&l1, p_prod), (&l2, p_prod), (&l3, p_prod), (&v3, p_h2_out)] {
            let n = total(amt);
            if n > 0.0 {
                s_out += n * eos.enthalpy(&fractions(amt), t_w, p_out, Phase::Vapour)?;
            }
        }
        Ok(s_out)
    };

    let t_w_max = t_box - cb.minimum_warm_approach_k;
    if t_w_max <= s.ethylene_k {
        return Err(refused(Refusal::TemperatureRange));
    }
    if h_in_total > out_enthalpy(t_w_max)? {
        return Err(refused(Refusal::ColdShort));
    }
    let t_w_min = s.ethylene_k + 1.0;
    if h_in_total < out_enthalpy(t_w_min)? {
        return Err(refused(Refusal::ExchangerPinch));
    }
    let (mut lo, mut hi) = (t_w_min, t_w_max);
    for _ in 0..70 {
        let mid = 0.5 * (lo + hi);
        if out_enthalpy(mid)? > h_in_total {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let t_warm_out = 0.5 * (lo + hi);
    let warm_approach = t_box - t_warm_out;

    // Composite heat-exchanger pinch check from the warm end down to `wash_k`.
    let min_approach = composite_approach(
        eos, &z, &v1, &v2, &l1, &l2, &l3, &v3, t_box, t_warm_out, s, p_high, p_prod, p_h2_out,
        t_exp,
    )?;
    if min_approach < 0.0 {
        return Err(refused(Refusal::ExchangerPinch));
    }

    // Scale streams back to total moles and check elements.
    let h2_amounts = to_gases(&scaled(&v3, f_mol));
    let eth_amounts = to_gases(&scaled(&l1, f_mol));
    let ch4_amounts = to_gases(&scaled(&l2, f_mol));
    let tail_amounts = to_gases(&scaled(&l3, f_mol));
    let trapped_impurities = Gases {
        water: feed.amounts.water,
        carbon_dioxide: feed.amounts.carbon_dioxide,
        hydrogen_sulfide: feed.amounts.hydrogen_sulfide,
        ammonia: feed.amounts.ammonia,
        ..Gases::default()
    };

    let elements = element_table()?;
    let mut before = feed.amounts.element_mol(elements)?;
    add_elements(
        &mut before,
        &Gases::of(&[(Gas::Nitrogen, s.liquid_nitrogen_mol)]).element_mol(elements)?,
    );
    let mut after = h2_amounts.element_mol(elements)?;
    add_elements(&mut after, &eth_amounts.element_mol(elements)?);
    add_elements(&mut after, &ch4_amounts.element_mol(elements)?);
    add_elements(&mut after, &tail_amounts.element_mol(elements)?);
    add_elements(&mut after, &trapped_impurities.element_mol(elements)?);
    check_elements(&before, &after, 1e-8, "coke-oven separation")?;

    let h2_total = h2_amounts.total();
    let h2_purity = if h2_total > 0.0 {
        h2_amounts.hydrogen / h2_total
    } else {
        0.0
    };
    let h2_co = if h2_total > 0.0 {
        h2_amounts.carbon_monoxide / h2_total
    } else {
        0.0
    };
    let h2_recovery = if feed.amounts.hydrogen > 0.0 {
        h2_amounts.hydrogen / feed.amounts.hydrogen
    } else {
        0.0
    };

    Ok(Separated {
        hydrogen: GasCharge::new(h2_amounts, p_prod, t_warm_out)?,
        ethylene_cut: GasCharge::new(eth_amounts, p_prod, t_warm_out)?,
        methane_cut: GasCharge::new(ch4_amounts, p_prod, t_warm_out)?,
        wash_tail: GasCharge::new(tail_amounts, p_prod, t_warm_out)?,
        trapped_impurities,
        feed_mol: f_mol,
        liquid_nitrogen_mol: s.liquid_nitrogen_mol,
        high_pressure_pa: p_high,
        ethylene_k: s.ethylene_k,
        methane_k: s.methane_k,
        wash_k: s.wash_k,
        expander_outlet_k: t_exp,
        warm_outlet_k: t_warm_out,
        warm_approach_k: warm_approach,
        minimum_approach_k: min_approach,
        expander_work_j: w_exp_per * f_mol,
        precool_electric_j: precool_per * f_mol,
        heat_leak_j: leak_per * f_mol,
        hydrogen_purity: h2_purity,
        hydrogen_recovery: h2_recovery,
        hydrogen_co_fraction: h2_co,
        wash_iterations: wash_iters,
    })
}

#[allow(clippy::too_many_arguments)]
fn composite_approach(
    eos: &Eos,
    z: &Mix,
    v1: &Mix,
    v2: &Mix,
    l1: &Mix,
    l2: &Mix,
    l3: &Mix,
    v3: &Mix,
    t_box: f64,
    t_warm_out: f64,
    s: &SeparateSettings,
    p_high: f64,
    p_prod: f64,
    p_h2_out: f64,
    t_exp: f64,
) -> Result<f64, HpError> {
    let steps = coke_oven_params()?.cold_box.profile_steps;
    let eq_min = coke_oven_params()?.equilibrium.minimum_temperature_k;
    let stream_h = |amt: &Mix, t: f64, p: f64| -> Result<f64, HpError> {
        let n = total(amt);
        if n <= 0.0 {
            return Ok(0.0);
        }
        Ok(n * mixture_enthalpy(eos, &fractions(amt), t.max(eq_min), p)?)
    };
    let hot_segments = [
        (z, t_box, s.ethylene_k),
        (v1, s.ethylene_k, s.methane_k),
        (v2, s.methane_k, s.wash_k),
    ];
    let mut hot_curve = Vec::new();
    let mut q = 0.0;
    for (amt, t0, t1) in hot_segments {
        let n = total(amt);
        if n <= 0.0 {
            continue;
        }
        let h0 = stream_h(amt, t0, p_high)?;
        let mut last = h0;
        for i in 0..=steps {
            let t = t0 + (t1 - t0) * i as f64 / steps as f64;
            let h = stream_h(amt, t, p_high)?;
            hot_curve.push((q + (h0 - h), t));
            last = h;
        }
        q += h0 - last;
    }
    let q_hot = q;

    // Cold stream base enthalpies as each stream enters the exchanger.
    let l1_h0 = if total(l1) > 0.0 {
        total(l1) * eos.enthalpy(&fractions(l1), s.ethylene_k, p_high, Phase::Liquid)?
    } else {
        0.0
    };
    let l2_h0 = if total(l2) > 0.0 {
        total(l2) * eos.enthalpy(&fractions(l2), s.methane_k, p_high, Phase::Liquid)?
    } else {
        0.0
    };
    let l3_h0 = if total(l3) > 0.0 {
        total(l3) * eos.enthalpy(&fractions(l3), s.wash_k, p_high, Phase::Liquid)?
    } else {
        0.0
    };
    let v3_h0 = if total(v3) > 0.0 {
        // Clamp below eq_min by ideal-gas Cp extrapolation if expander went colder.
        let n = total(v3);
        let y = fractions(v3);
        if t_exp >= eq_min {
            n * eos.enthalpy(&y, t_exp, p_h2_out, Phase::Vapour)?
        } else {
            let h_eq = eos.enthalpy(&y, eq_min, p_h2_out, Phase::Vapour)?;
            let cp = (0..N)
                .filter(|&i| y[i] > 0.0)
                .map(|i| -> Result<f64, HpError> {
                    Ok(y[i]
                        * super::thermo::thermo()?
                            .ideal(coke_oven_eos::COMPONENTS[i], super::thermo::MINIMUM_K)?
                            .cp)
                })
                .sum::<Result<f64, _>>()?;
            n * (h_eq + cp * (t_exp - eq_min))
        }
    } else {
        0.0
    };

    let cold_warm_total = stream_h(l1, t_warm_out, p_prod)?
        + stream_h(l2, t_warm_out, p_prod)?
        + stream_h(l3, t_warm_out, p_prod)?
        + stream_h(v3, t_warm_out, p_h2_out)?;
    let cold_start_total = l1_h0 + l2_h0 + l3_h0 + v3_h0;
    let q_cold_total = cold_warm_total - cold_start_total;
    let q_max = q_hot.min(q_cold_total);
    if !(q_max > 0.0) {
        return Ok(t_box - t_warm_out);
    }

    let absorbed = |t: f64| -> Result<f64, HpError> {
        let h_at = (stream_h(l1, t, p_prod)?).max(l1_h0)
            + (stream_h(l2, t, p_prod)?).max(l2_h0)
            + (stream_h(l3, t, p_prod)?).max(l3_h0)
            + (if t >= eq_min {
                stream_h(v3, t, p_h2_out)?
            } else {
                v3_h0
            })
            .max(v3_h0);
        Ok(cold_warm_total - h_at)
    };

    let t_cold_floor = eq_min.min(t_exp).max(eq_min);
    let mut minimum = t_box - t_warm_out;
    for (qh, th) in &hot_curve {
        if *qh > q_max {
            break;
        }
        let (mut lo, mut hi) = (t_cold_floor, t_warm_out);
        for _ in 0..45 {
            let mid = 0.5 * (lo + hi);
            if absorbed(mid)? > *qh {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        minimum = minimum.min(th - 0.5 * (lo + hi));
    }
    Ok(minimum)
}

/// Checks whether a gas meets the synthesis catalyst CO limit (0.02 %).
pub fn synthesis_grade(gas: &GasCharge) -> bool {
    let limit = hp_params()
        .map(|_| {
            coal_gas::params()
                .map(|c| c.synthesis.maximum_carbon_monoxide_fraction)
                .unwrap_or(2.0e-4)
        })
        .unwrap_or(2.0e-4);
    let dry = gas.amounts.total() - gas.amounts.water;
    dry > 0.0 && gas.amounts.carbon_monoxide / dry <= limit
}

/// Standard volumetric conversion at 0 C, 1 atm, m3 per mol.
pub fn stp_m3(mol: f64) -> f64 {
    mol * STP_MOLAR_VOLUME_M3
}

/// Checks if bubble temperature of nitrogen at 1 atm is close to ICT III.
pub fn nitrogen_boiling_k() -> Result<f64, HpError> {
    let eos = model()?;
    let mut n2 = [0.0; N];
    n2[N2] = 1.0;
    bubble_temperature(eos, &n2, ATM_PA)
}

/// Returns the CO mole fraction of a stream (dry basis).
pub fn dry_co_fraction(gas: &GasCharge) -> f64 {
    let dry = gas.amounts.total() - gas.amounts.water;
    if dry > 0.0 {
        gas.amounts.carbon_monoxide / dry
    } else {
        0.0
    }
}

/// Unused helper guard for CO index export.
pub const CO_INDEX: usize = CO;
pub const H2_INDEX: usize = H2;
