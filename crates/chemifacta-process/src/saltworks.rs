//! SALT1b-1 unified saltworks process model across Lab, Pilot, and Industry.
//!
//! Pipeline:
//!   Feed Brine -> Stage 1 (Preconcentration: Solar -> Pan) -> Gypsum Clarification
//!   -> Stage 2 (Crystallization with Bittern Recycle: Solar -> Pan)
//!   -> Solid/Liquid Separation (retaining `alpha` mother liquor, purging `bittern`)
//!   -> Stage 4 (Washing) -> Stage 5 (Thermal Drying)
//!
//! Physical/chemical rules:
//! - Uses M3a Pitzer equilibrium with all 9 evaporite solids (`EVAPORATION_SOLIDS`),
//!   shared `BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG` (`I_cut = 11.5 mol/kg`), and `T <= 373.15 K`.
//! - Solar pond evaporation velocity `[簡略化・暫定]`: `e = max(a_w * E - P, 0)`.
//! - Identical equations across `Scale::Lab`, `Scale::Pilot`, and `Scale::Industry`.

use crate::{
    MassFlow, MolarFlow, Power, ProcessError, ProcessModel, Scale, Stream,
    assay::{MoistureSaltAssay, salt_assay_with_moisture},
    model::{chemistry, fraction, nonnegative, require},
    unit::Balance,
};
use chemifacta_core::{
    brine::{
        BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG, BrineOptions, EVAPORATION_SOLIDS,
        dissolve_evaporite_solids, evaporation_brine_options, pack_evaporite_bookkeeping_solids,
    },
    species::Phase,
    units::Temperature,
};

/// Game year length in seconds matching `data/economy/config.toml` (`days_per_year = 365`).
const SECONDS_PER_YEAR: f64 = 365.0 * 86_400.0;

/// Minimum temperature supported by bundled M3a brine / M7 caloric data (`273.15 K`).
const MIN_PROCESS_TEMPERATURE_K: f64 = 273.15;

/// Upper temperature supported by bundled M3a Pitzer / M7 brine data (`373.15 K`).
const MAX_PROCESS_TEMPERATURE_K: f64 = 373.15;

/// Provisional open-pan boiling/concentration temperature (`75 C = 348.15 K`), `[暫定]`.
pub const DEFAULT_PAN_TEMPERATURE_K: f64 = 348.15;

/// Provisional open-pan thermal efficiency (`0.70`), `[暫定]` (SALT1a representative 0.55..=0.75).
pub const DEFAULT_PAN_THERMAL_EFFICIENCY: f64 = 0.70;

/// Provisional retained mother liquor fraction on traditional basket-drained crystals, `[暫定]`.
pub const DEFAULT_TRADITIONAL_RETAINED_LIQUOR_FRACTION: f64 = 0.10;

/// Provisional retained mother liquor fraction on washed/refined saltworks crystals, `[暫定]`.
pub const DEFAULT_IMPROVED_RETAINED_LIQUOR_FRACTION: f64 = 0.03;

/// Provisional default crystallization water removal fraction (`0.85`, clamped at `I_cut`), `[暫定]`.
pub const DEFAULT_CRYSTALLIZATION_WATER_REMOVAL_FRACTION: f64 = 0.85;

/// Provisional wash water mass ratio per crystallized solid mass in refined mode, `[暫定]`.
pub const DEFAULT_IMPROVED_WASH_WATER_RATIO: f64 = 0.25;

const SOLAR_QUADRATURE_STEPS: usize = 12;
const MAX_RECYCLE_ITERATIONS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SaltworksClimate {
    /// Annual open-water potential evaporation `E` (`mm / year`).
    pub annual_evaporation_mm: f64,
    /// Annual precipitation `P` (`mm / year`).
    pub annual_precipitation_mm: f64,
    /// Pond and wash ambient temperature (`273.15..=373.15 K`).
    pub ambient_temperature_k: Temperature,
}

impl SaltworksClimate {
    pub fn validate(&self) -> Result<(), ProcessError> {
        require(
            nonnegative(self.annual_evaporation_mm)
                && nonnegative(self.annual_precipitation_mm)
                && self.ambient_temperature_k.0.is_finite()
                && (MIN_PROCESS_TEMPERATURE_K..=MAX_PROCESS_TEMPERATURE_K)
                    .contains(&self.ambient_temperature_k.0),
            "saltworks climate E, P must be nonnegative and ambient T in 273.15..=373.15 K",
        )
    }

    /// Net solar pond evaporation rate `e = max(a_w * E - P, 0)` (`mm / year`), `[簡略化・暫定]`.
    pub fn net_evaporation_mm_per_year(&self, water_activity: f64) -> f64 {
        (water_activity * self.annual_evaporation_mm - self.annual_precipitation_mm).max(0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SaltworksSettings {
    pub scale: Scale,
    pub fuel_id: String,
    /// Fraction of overall evaporation target assigned to open solar ponds (`0..=1`, dilute first).
    pub solar_fraction: f64,
    /// Pan / thermal drying temperature (`273.15..=373.15 K`), `[暫定] 348.15 K`.
    pub pan_temperature_k: Temperature,
    /// Fractional thermal efficiency of pan & stove (`(0..=1]`), `[暫定] 0.70`.
    pub pan_efficiency: f64,
    /// Fraction of feed solvent water removed in Stage 1 before gypsum separation (`0..=1`).
    pub preconcentration_water_removal_fraction: f64,
    /// Fraction of Stage 2 crystallizer feed water targeted for removal per pass (`0..=1`).
    pub crystallization_water_removal_fraction: f64,
    /// Fraction of separated free mother liquor purged as bittern (`0..=1`; `1 - p` recycles).
    pub bittern_purge_fraction: f64,
    /// Fraction of Stage 2 mother liquor retained on separated salt crystals (`0..=1`).
    pub retained_liquor_fraction: f64,
    /// Fresh wash water mass per unit crystallized solid mass (`>= 0`, `kg/kg`).
    pub wash_water_per_solid_mass: f64,
    /// Fraction of remaining free liquid `H2O` driven off by thermal drying (`0..=1`).
    pub drying_fraction: f64,
}

impl SaltworksSettings {
    pub fn validate(&self, model: &ProcessModel) -> Result<(), ProcessError> {
        model.fuel(&self.fuel_id)?;
        require(
            fraction(self.solar_fraction),
            "solar_fraction must be in 0..=1",
        )?;
        require(
            self.pan_temperature_k.0.is_finite()
                && (MIN_PROCESS_TEMPERATURE_K..=MAX_PROCESS_TEMPERATURE_K)
                    .contains(&self.pan_temperature_k.0),
            "pan_temperature_k must be in 273.15..=373.15 K",
        )?;
        require(
            self.pan_efficiency.is_finite()
                && (0.0..=1.0).contains(&self.pan_efficiency)
                && self.pan_efficiency > 0.0,
            "pan_efficiency must be in (0, 1]",
        )?;
        require(
            fraction(self.preconcentration_water_removal_fraction)
                && fraction(self.crystallization_water_removal_fraction)
                && fraction(self.bittern_purge_fraction)
                && fraction(self.retained_liquor_fraction)
                && nonnegative(self.wash_water_per_solid_mass)
                && fraction(self.drying_fraction),
            "saltworks control fractions and wash ratio must be valid",
        )
    }

    /// Coordinator-approved `[暫定]` traditional ("在来の塩") boiling settings:
    /// pan-only (`solar_fraction = 0`), preconcentration right before halite saturation,
    /// once-through bittern draining (`alpha = 0.10`), zero wash, zero firing dry.
    pub fn traditional_for(
        model: &ProcessModel,
        feed: &Stream,
        scale: Scale,
        fuel_id: impl Into<String>,
    ) -> Result<Self, ProcessError> {
        let pan_temperature_k = Temperature(DEFAULT_PAN_TEMPERATURE_K);
        let preconc = preconcentration_before_halite(model, feed, pan_temperature_k)?;
        Ok(Self {
            scale,
            fuel_id: fuel_id.into(),
            solar_fraction: 0.0,
            pan_temperature_k,
            pan_efficiency: DEFAULT_PAN_THERMAL_EFFICIENCY,
            preconcentration_water_removal_fraction: preconc,
            crystallization_water_removal_fraction: DEFAULT_CRYSTALLIZATION_WATER_REMOVAL_FRACTION,
            bittern_purge_fraction: 1.0,
            retained_liquor_fraction: DEFAULT_TRADITIONAL_RETAINED_LIQUOR_FRACTION,
            wash_water_per_solid_mass: 0.0,
            drying_fraction: 0.0,
        })
    }

    /// Representative washed & dried saltworks configuration (`[暫定]` reference).
    pub fn improved_for(
        model: &ProcessModel,
        feed: &Stream,
        climate: &SaltworksClimate,
        scale: Scale,
        solar_fraction: f64,
        fuel_id: impl Into<String>,
    ) -> Result<Self, ProcessError> {
        climate.validate()?;
        require(fraction(solar_fraction), "solar_fraction must be in 0..=1")?;
        let t_pre = if solar_fraction > 0.0 {
            Temperature(
                climate
                    .ambient_temperature_k
                    .0
                    .min(DEFAULT_PAN_TEMPERATURE_K),
            )
        } else {
            Temperature(DEFAULT_PAN_TEMPERATURE_K)
        };
        let preconc = preconcentration_before_halite(model, feed, t_pre)?;
        Ok(Self {
            scale,
            fuel_id: fuel_id.into(),
            solar_fraction,
            pan_temperature_k: Temperature(DEFAULT_PAN_TEMPERATURE_K),
            pan_efficiency: DEFAULT_PAN_THERMAL_EFFICIENCY,
            preconcentration_water_removal_fraction: preconc,
            crystallization_water_removal_fraction: DEFAULT_CRYSTALLIZATION_WATER_REMOVAL_FRACTION,
            bittern_purge_fraction: 0.25,
            retained_liquor_fraction: DEFAULT_IMPROVED_RETAINED_LIQUOR_FRACTION,
            wash_water_per_solid_mass: DEFAULT_IMPROVED_WASH_WATER_RATIO,
            drying_fraction: 1.0,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SaltworksResult {
    pub feed: Stream,
    pub wash_water: Stream,
    pub gypsum_sludge: Stream,
    pub preconcentrate_vapor: Stream,
    pub crystallization_vapor: Stream,
    pub bittern: Stream,
    pub wash_effluent: Stream,
    pub dryer_vapor: Stream,
    pub product: Stream,
    pub assay: Option<MoistureSaltAssay>,
    pub nacl_recovery: f64,
    pub evaporated_water_solar_kg_s: f64,
    pub evaporated_water_pan_kg_s: f64,
    pub evaporated_water_dryer_kg_s: f64,
    pub total_evaporated_water_kg_s: f64,
    pub pond_area_m2: f64,
    pub solar_heat_w: f64,
    pub pan_heat_w: f64,
    pub dryer_heat_w: f64,
    pub rejected_heat_w: f64,
    pub fuel: MassFlow,
    pub pan_fuel: MassFlow,
    pub dryer_fuel: MassFlow,
    pub lower_heating_power_w: f64,
    pub co2: MassFlow,
    pub fuel_cost_per_s: f64,
    pub final_mother_liquor_ionic_strength: f64,
    pub final_mother_liquor_water_activity: f64,
    pub hit_ionic_strength_limit: bool,
    pub forced_bittern_purge_boundary: bool,
    pub solar_stalled: bool,
    pub recycle_iterations: usize,
    pub warnings: Vec<String>,
}

impl SaltworksResult {
    pub fn balance(&self, model: &ProcessModel) -> Result<Balance, ProcessError> {
        Balance::between(
            model,
            &[self.feed.clone(), self.wash_water.clone()],
            &[
                self.gypsum_sludge.clone(),
                self.preconcentrate_vapor.clone(),
                self.crystallization_vapor.clone(),
                self.bittern.clone(),
                self.wash_effluent.clone(),
                self.dryer_vapor.clone(),
                self.product.clone(),
            ],
            Power(self.solar_heat_w + self.pan_heat_w + self.dryer_heat_w - self.rejected_heat_w),
        )
    }
}

fn brine_options_for(stream: &Stream) -> Result<BrineOptions, ProcessError> {
    let q = stream.rates.total_charge().map_err(chemistry)?.0;
    Ok(evaporation_brine_options(q.abs().max(1e-8)))
}

fn add_stream(target: &mut Stream, source: &Stream) -> Result<(), ProcessError> {
    for (s, n) in source.rates.amounts() {
        let prev = target.rates.amount(s).0;
        target.set_flow(s.clone(), MolarFlow(prev + n.0))?;
    }
    Ok(())
}

fn remove_water_at(
    model: &ProcessModel,
    stream: &Stream,
    water_to_remove_kg_s: f64,
    temperature: Temperature,
) -> Result<(Stream, f64, f64, f64, Vec<String>), ProcessError> {
    require(nonnegative(water_to_remove_kg_s), "negative water removal")?;
    let water_sp = model.species("H2O", Phase::Liquid)?;
    let mw_water = model.molar_mass("H2O")?;
    let available_kg_s = stream.water_kg_s(model)?;
    require(
        water_to_remove_kg_s < available_kg_s - 1e-12 * available_kg_s.max(1e-12),
        "insufficient liquid water remaining for brine equilibrium",
    )?;
    let mut trial = stream.clone();
    trial.temperature = temperature;
    let next_moles = (available_kg_s - water_to_remove_kg_s) / mw_water;
    trial.set_flow(water_sp, MolarFlow(next_moles))?;
    let opts = brine_options_for(&trial)?;
    let res = model.equilibrate_with_options(&trial, &opts)?;
    require(
        res.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG,
        "exceeds I_cut",
    )?;
    Ok((
        res.stream,
        res.water_activity,
        res.ionic_strength_mol_per_kg,
        water_to_remove_kg_s,
        res.warnings,
    ))
}

/// Find the maximum feed water removal fraction `f in [0, 1)` at `temperature`
/// before halite (`NaCl(s)`) reaches saturation and while staying within `I_cut`.
pub fn preconcentration_before_halite(
    model: &ProcessModel,
    feed: &Stream,
    temperature: Temperature,
) -> Result<f64, ProcessError> {
    feed.validate()?;
    require(
        temperature.0.is_finite()
            && (MIN_PROCESS_TEMPERATURE_K..=MAX_PROCESS_TEMPERATURE_K).contains(&temperature.0),
        "preconcentration temperature outside 273.15..=373.15 K",
    )?;
    let mut normalized = feed.clone();
    normalized.rates =
        dissolve_evaporite_solids(&feed.rates, &model.elements).map_err(chemistry)?;
    let water_kg_s = normalized.water_kg_s(model)?;
    require(water_kg_s > 0.0, "feed requires positive liquid H2O")?;
    let halite = model.species("NaCl", Phase::Solid)?;
    let pre_halite = |f: f64| -> bool {
        let remove = f * water_kg_s;
        if remove >= water_kg_s * (1.0 - 1e-10) {
            return false;
        }
        let mut trial = normalized.clone();
        trial.temperature = temperature;
        let Ok(water_sp) = model.species("H2O", Phase::Liquid) else {
            return false;
        };
        let Ok(mw) = model.molar_mass("H2O") else {
            return false;
        };
        if trial
            .set_flow(water_sp, MolarFlow((water_kg_s - remove) / mw))
            .is_err()
        {
            return false;
        }
        let Ok(opts) = brine_options_for(&trial) else {
            return false;
        };
        let Ok(eq) = model.equilibrate_with_options(&trial, &opts) else {
            return false;
        };
        eq.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG
            && eq.stream.rates.amount(&halite).0 <= 1e-12 * water_kg_s.max(1e-12)
            && eq
                .saturation_indices
                .get("halite")
                .is_none_or(|&si| si < -1e-5)
    };
    if !pre_halite(0.0) {
        return Ok(0.0);
    }
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..26 {
        let mid = 0.5 * (lo + hi);
        if pre_halite(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(lo)
}

#[derive(Debug)]
struct StageEvapOutcome {
    slurry: Stream,
    vapor: Stream,
    evaporated_solar_kg_s: f64,
    evaporated_pan_kg_s: f64,
    pond_area_m2: f64,
    solar_heat_w: f64,
    pan_heat_w: f64,
    rejected_heat_w: f64,
    water_activity: f64,
    ionic_strength: f64,
    hit_ionic_strength_limit: bool,
    solar_stalled: bool,
    warnings: Vec<String>,
}

fn empty_vapor(model: &ProcessModel, template: &Stream, temperature: Temperature) -> Stream {
    let mut v = model.empty_stream();
    v.temperature = temperature;
    v.pressure = template.pressure;
    v
}

#[allow(clippy::too_many_arguments)]
fn evaporate_stage(
    model: &ProcessModel,
    input: &Stream,
    input_enthalpy_w: f64,
    solar_budget_kg_s: f64,
    pan_target_kg_s: f64,
    pan_temp: Temperature,
    climate: &SaltworksClimate,
) -> Result<StageEvapOutcome, ProcessError> {
    let rho_w = model.parameters.water_density_kg_m3;
    let mw_water = model.molar_mass("H2O")?;
    let vapor_sp = model.species("H2O", Phase::Gas)?;

    // Start baseline equilibrium at input temperature (or ambient if solar begins at T_amb).
    let start_temp = if solar_budget_kg_s > 0.0 {
        climate.ambient_temperature_k
    } else {
        input.temperature
    };
    let mut state_stream;
    let mut aw;
    let mut ionic;
    let mut warnings = Vec::new();
    match remove_water_at(model, input, 0.0, start_temp) {
        Ok((s, a, i, _, w)) => {
            state_stream = s;
            aw = a;
            ionic = i;
            warnings.extend(w);
        }
        Err(_) => {
            // Input feed is already beyond I_cut; equilibrate zero-evap at input T as hard stop.
            let opts = brine_options_for(input)?;
            let eq = model.equilibrate_with_options(input, &opts)?;
            return Ok(StageEvapOutcome {
                slurry: eq.stream,
                vapor: empty_vapor(model, input, start_temp),
                evaporated_solar_kg_s: 0.0,
                evaporated_pan_kg_s: 0.0,
                pond_area_m2: 0.0,
                solar_heat_w: 0.0,
                pan_heat_w: 0.0,
                rejected_heat_w: 0.0,
                water_activity: eq.water_activity,
                ionic_strength: eq.ionic_strength_mol_per_kg,
                hit_ionic_strength_limit: true,
                solar_stalled: false,
                warnings: vec![format!(
                    "feed already beyond I_cut={BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG} mol/kg: evaporation stopped (I={:.3}).",
                    eq.ionic_strength_mol_per_kg
                )],
            });
        }
    }

    let mut evap_solar = 0.0;
    let mut pond_area_m2 = 0.0;
    let mut solar_stalled = false;
    let mut hit_icut = false;
    let mut solar_vapor = empty_vapor(model, input, climate.ambient_temperature_k);
    let mut h_after_prev = input_enthalpy_w;
    let mut solar_heat_w = 0.0;
    let mut pan_heat_w = 0.0;
    let mut rejected_heat_w = 0.0;

    // 1. Open solar evaporation (integrated stepwise using Pitzer a_w and e = max(a_w * E - P, 0))
    if solar_budget_kg_s > 0.0 {
        let dw = solar_budget_kg_s / SOLAR_QUADRATURE_STEPS as f64;
        for _ in 0..SOLAR_QUADRATURE_STEPS {
            let e_start = climate.net_evaporation_mm_per_year(aw);
            if e_start <= 0.0 {
                solar_stalled = true;
                warnings.push(format!(
                    "solar evaporation stalled: net rate e=max(a_w*E-P,0) <= 0 at a_w={aw:.4} ({:.1} mm/yr vs P={:.1} mm/yr)",
                    climate.annual_evaporation_mm, climate.annual_precipitation_mm
                ));
                break;
            }
            if let Ok((next_s, next_aw, next_i, _, w)) =
                remove_water_at(model, &state_stream, dw, climate.ambient_temperature_k)
            {
                let e_end = climate.net_evaporation_mm_per_year(next_aw);
                if e_end > 0.0 {
                    let e_mid_m_s = 0.5 * (e_start + e_end) * 0.001 / SECONDS_PER_YEAR;
                    pond_area_m2 += (dw / rho_w) / e_mid_m_s;
                    evap_solar += dw;
                    state_stream = next_s;
                    aw = next_aw;
                    ionic = next_i;
                    warnings = w;
                    continue;
                }
                // Crossed e == 0 inside step: bisect to the onset of zero net evaporation.
                let mut lo = 0.0;
                let mut hi = dw;
                let mut best = (state_stream.clone(), aw, ionic, warnings.clone());
                for _ in 0..22 {
                    let mid = 0.5 * (lo + hi);
                    if let Ok((s_m, aw_m, i_m, _, w_m)) =
                        remove_water_at(model, &state_stream, mid, climate.ambient_temperature_k)
                        && climate.net_evaporation_mm_per_year(aw_m)
                            > 1e-6 * climate.annual_evaporation_mm.max(1.0)
                    {
                        lo = mid;
                        best = (s_m, aw_m, i_m, w_m);
                    } else {
                        hi = mid;
                    }
                }
                if lo > 0.0 {
                    let e_end = climate
                        .net_evaporation_mm_per_year(best.1)
                        .max(e_start * 1e-3);
                    let e_mid_m_s = 0.5 * (e_start + e_end) * 0.001 / SECONDS_PER_YEAR;
                    pond_area_m2 += (lo / rho_w) / e_mid_m_s;
                    evap_solar += lo;
                    state_stream = best.0;
                    aw = best.1;
                    ionic = best.2;
                    warnings = best.3;
                }
                solar_stalled = true;
                warnings.push(format!(
                    "solar evaporation stalled: e=max(a_w*E-P,0)=0 reached at a_w={aw:.4}."
                ));
                break;
            }
            // Hit I_cut or Pitzer limit within solar step: bisect safely below I_cut = 11.5
            let mut lo = 0.0;
            let mut hi = dw;
            let mut best = (state_stream.clone(), aw, ionic, warnings.clone());
            let skip_bisect = ionic >= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG - 1e-6
                && remove_water_at(
                    model,
                    &state_stream,
                    dw * 0.5_f64.powi(24),
                    climate.ambient_temperature_k,
                )
                .is_err();
            if !skip_bisect {
                for _ in 0..24 {
                    let mid = 0.5 * (lo + hi);
                    if let Ok((s_m, aw_m, i_m, _, w_m)) =
                        remove_water_at(model, &state_stream, mid, climate.ambient_temperature_k)
                    {
                        lo = mid;
                        best = (s_m, aw_m, i_m, w_m);
                    } else {
                        hi = mid;
                    }
                }
            }
            if lo > 0.0 {
                let e_end = climate.net_evaporation_mm_per_year(best.1);
                let e_eff = if e_end > 0.0 {
                    0.5 * (e_start + e_end)
                } else {
                    0.5 * e_start
                };
                let e_mid_m_s = e_eff * 0.001 / SECONDS_PER_YEAR;
                pond_area_m2 += (lo / rho_w) / e_mid_m_s;
                evap_solar += lo;
                state_stream = best.0;
                aw = best.1;
                ionic = best.2;
                warnings = best.3;
            }
            hit_icut = true;
            warnings.push(format!(
                "M3a/Pitzer boundary (I <= I_cut={BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG} mol/kg) reached: solar evaporation stopped; the remaining liquor is the bittern purge boundary (I={ionic:.3})."
            ));
            break;
        }

        if evap_solar > 0.0 {
            solar_vapor.set_flow(vapor_sp.clone(), MolarFlow(evap_solar / mw_water))?;
        }
        let h_solar_out =
            state_stream.enthalpy_flow(model)?.0 + solar_vapor.enthalpy_flow(model)?.0;
        let dh = h_solar_out - h_after_prev;
        if dh >= 0.0 {
            solar_heat_w += dh;
        } else {
            rejected_heat_w += -dh;
        }
        h_after_prev = state_stream.enthalpy_flow(model)?.0;
    }

    // 2. Open-pan boiling evaporation (if requested and I_cut has not already been reached)
    let mut evap_pan = 0.0;
    let mut pan_vapor = empty_vapor(model, input, pan_temp);
    if pan_target_kg_s > 0.0 && !hit_icut {
        if let Ok((next_s, next_aw, next_i, _, w)) =
            remove_water_at(model, &state_stream, pan_target_kg_s, pan_temp)
        {
            evap_pan = pan_target_kg_s;
            state_stream = next_s;
            aw = next_aw;
            ionic = next_i;
            warnings = w;
        } else if let Ok((s_0, aw_0, i_0, _, w_0)) =
            remove_water_at(model, &state_stream, 0.0, pan_temp)
        {
            let mut lo = 0.0;
            let mut hi = pan_target_kg_s;
            let mut best = (s_0, aw_0, i_0, w_0);
            let skip_bisect = i_0 >= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG - 1e-6
                && remove_water_at(
                    model,
                    &state_stream,
                    pan_target_kg_s * 0.5_f64.powi(26),
                    pan_temp,
                )
                .is_err();
            if !skip_bisect {
                for _ in 0..26 {
                    let mid = 0.5 * (lo + hi);
                    if let Ok((s_m, aw_m, i_m, _, w_m)) =
                        remove_water_at(model, &state_stream, mid, pan_temp)
                    {
                        lo = mid;
                        best = (s_m, aw_m, i_m, w_m);
                    } else {
                        hi = mid;
                    }
                }
            }
            evap_pan = lo;
            state_stream = best.0;
            aw = best.1;
            ionic = best.2;
            warnings = best.3;
            hit_icut = true;
            warnings.push(format!(
                "M3a/Pitzer boundary (I <= I_cut={BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG} mol/kg) reached: pan evaporation stopped; the remaining liquor is the bittern purge boundary (I={ionic:.3})."
            ));
        } else {
            hit_icut = true;
            warnings.push(format!(
                "concentration at the pan temperature {pan_temp:?} would exceed I_cut={BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG} mol/kg: evaporation stopped."
            ));
        }
        if evap_pan > 0.0 {
            pan_vapor.set_flow(vapor_sp, MolarFlow(evap_pan / mw_water))?;
        }
        let h_pan_out = state_stream.enthalpy_flow(model)?.0 + pan_vapor.enthalpy_flow(model)?.0;
        let dh = h_pan_out - h_after_prev;
        if dh >= 0.0 {
            pan_heat_w += dh;
        } else {
            rejected_heat_w += -dh;
        }
    }

    let mut total_vapor = solar_vapor;
    add_stream(&mut total_vapor, &pan_vapor)?;
    // If both solar and pan evaporated vapor at different temperatures, carry energy
    // weighted enthalpy consistently on the combined vapor stream when T differs.
    if evap_solar > 0.0 && evap_pan > 0.0 {
        let total_v_kg = evap_solar + evap_pan;
        total_vapor.temperature = Temperature(
            (evap_solar * climate.ambient_temperature_k.0 + evap_pan * pan_temp.0) / total_v_kg,
        );
    } else if evap_pan > 0.0 {
        total_vapor.temperature = pan_temp;
    } else if evap_solar == 0.0 {
        total_vapor.temperature = climate.ambient_temperature_k;
    }

    Ok(StageEvapOutcome {
        slurry: state_stream,
        vapor: total_vapor,
        evaporated_solar_kg_s: evap_solar,
        evaporated_pan_kg_s: evap_pan,
        pond_area_m2,
        solar_heat_w,
        pan_heat_w,
        rejected_heat_w,
        water_activity: aw,
        ionic_strength: ionic,
        hit_ionic_strength_limit: hit_icut,
        solar_stalled,
        warnings,
    })
}

fn split_phases(model: &ProcessModel, slurry: &Stream) -> Result<(Stream, Stream), ProcessError> {
    let mut liquid = model.empty_stream();
    liquid.temperature = slurry.temperature;
    liquid.pressure = slurry.pressure;
    let mut solid = model.empty_stream();
    solid.temperature = slurry.temperature;
    solid.pressure = slurry.pressure;
    for (s, n) in slurry.rates.amounts() {
        if n.0 == 0.0 {
            continue;
        }
        match s.phase() {
            Phase::Liquid | Phase::Aqueous => liquid.set_flow(s.clone(), MolarFlow(n.0))?,
            Phase::Solid => solid.set_flow(s.clone(), MolarFlow(n.0))?,
            Phase::Gas => {
                return Err(ProcessError::Invalid(
                    "unexpected gas in slurry split".into(),
                ));
            }
        }
    }
    Ok((liquid, solid))
}

#[derive(Debug)]
struct CrystallizerPass {
    vapor: Stream,
    solids: Stream,
    retained: Stream,
    bittern: Stream,
    recycle: Stream,
    evap_solar_kg_s: f64,
    evap_pan_kg_s: f64,
    pond_area_m2: f64,
    solar_heat_w: f64,
    pan_heat_w: f64,
    rejected_heat_w: f64,
    water_activity: f64,
    ionic_strength: f64,
    hit_icut: bool,
    solar_stalled: bool,
    warnings: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
fn run_crystallizer_pass(
    model: &ProcessModel,
    clarified: &Stream,
    recycle_in: &Stream,
    settings: &SaltworksSettings,
    climate: &SaltworksClimate,
    cryst_solar_share: f64,
    purge_fraction: f64,
) -> Result<CrystallizerPass, ProcessError> {
    let mut mix = model.empty_stream();
    mix.temperature = clarified.temperature;
    mix.pressure = clarified.pressure;
    add_stream(&mut mix, clarified)?;
    add_stream(&mut mix, recycle_in)?;
    let h_in = clarified.enthalpy_flow(model)?.0 + recycle_in.enthalpy_flow(model)?.0;

    let w_mix = mix.water_kg_s(model)?;
    let w_target = settings.crystallization_water_removal_fraction * w_mix;
    let s_target = cryst_solar_share * w_target;
    let p_target = (w_target - s_target).max(0.0);

    let evap = evaporate_stage(
        model,
        &mix,
        h_in,
        s_target,
        p_target,
        settings.pan_temperature_k,
        climate,
    )?;
    let (mother_liquor, solids) = split_phases(model, &evap.slurry)?;
    let solid_mass = solids.mass_flow(model)?.0;
    let alpha = if solid_mass > 1e-15 {
        settings.retained_liquor_fraction
    } else {
        0.0
    };
    let retained = mother_liquor.scaled(alpha)?;
    let free_liquor = mother_liquor.scaled(1.0 - alpha)?;
    let bittern = free_liquor.scaled(purge_fraction)?;
    let recycle = free_liquor.scaled(1.0 - purge_fraction)?;

    Ok(CrystallizerPass {
        vapor: evap.vapor,
        solids,
        retained,
        bittern,
        recycle,
        evap_solar_kg_s: evap.evaporated_solar_kg_s,
        evap_pan_kg_s: evap.evaporated_pan_kg_s,
        pond_area_m2: evap.pond_area_m2,
        solar_heat_w: evap.solar_heat_w,
        pan_heat_w: evap.pan_heat_w,
        rejected_heat_w: evap.rejected_heat_w,
        water_activity: evap.water_activity,
        ionic_strength: evap.ionic_strength,
        hit_icut: evap.hit_ionic_strength_limit,
        solar_stalled: evap.solar_stalled,
        warnings: evap.warnings,
    })
}

fn streams_match(a: &Stream, b: &Stream) -> bool {
    let scale = a
        .rates
        .amounts()
        .values()
        .chain(b.rates.amounts().values())
        .map(|v| v.0)
        .fold(1.0, f64::max);
    for s in a.rates.amounts().keys().chain(b.rates.amounts().keys()) {
        let diff = (a.rates.amount(s).0 - b.rates.amount(s).0).abs();
        if diff > 1e-8 * scale {
            return false;
        }
    }
    true
}

fn stream_distance(a: &Stream, b: &Stream) -> f64 {
    let mut sum = 0.0;
    for s in a.rates.amounts().keys().chain(b.rates.amounts().keys()) {
        sum += (a.rates.amount(s).0 - b.rates.amount(s).0).abs();
    }
    sum
}

/// Scalar-ratio fixed-point extrapolation (`x2 + (r / (1 - r)) * (x2 - x1)`)
/// clamped to nonnegative molar flows for linearly contracting recycle streams.
fn aitken_recycle_step(
    x0: &Stream,
    x1: &Stream,
    x2: &Stream,
) -> Result<Option<Stream>, ProcessError> {
    let d1 = stream_distance(x1, x0);
    let d2 = stream_distance(x2, x1);
    if d1 <= 0.0 || d2 <= 0.0 || d2 >= d1 * 0.97 {
        return Ok(None);
    }
    let ratio = (d2 / d1).min(0.95);
    let gain = ratio / (1.0 - ratio);
    if !gain.is_finite() || gain <= 0.0 {
        return Ok(None);
    }
    let mut out = x2.clone();
    for s in x1.rates.amounts().keys().chain(x2.rates.amounts().keys()) {
        let v1 = x1.rates.amount(s).0;
        let v2 = x2.rates.amount(s).0;
        let next = v2 + gain * (v2 - v1);
        if !next.is_finite() || next < 0.0 {
            return Ok(None);
        }
        out.set_flow(s.clone(), MolarFlow(next))?;
    }
    Ok(Some(out))
}

fn fuel_for_heat(
    model: &ProcessModel,
    fuel_id: &str,
    heat_w: f64,
    efficiency: f64,
) -> Result<(f64, f64, f64, f64), ProcessError> {
    if heat_w <= 0.0 {
        return Ok((0.0, 0.0, 0.0, 0.0));
    }
    let fuel = model.fuel(fuel_id)?;
    let mass = heat_w / (efficiency * fuel.lower_heating_value_j_kg);
    let burn = fuel.burn(model, MassFlow(mass))?;
    Ok((
        mass,
        burn.lower_heating_power.0,
        burn.co2.0,
        burn.fuel_cost_per_s,
    ))
}

fn recombine_trace_hydrolysis_to_dry(
    model: &ProcessModel,
    product: &mut Stream,
    vapor: &mut Stream,
) -> Result<(), ProcessError> {
    let take = |st: &mut Stream, f: &str, p: Phase| -> Result<f64, ProcessError> {
        let sp = model.species(f, p)?;
        let n = st.rates.amount(&sp).0;
        if n > 0.0 {
            st.set_flow(sp, MolarFlow(0.0))?;
        }
        Ok(n)
    };
    let add_sp = |st: &mut Stream, f: &str, p: Phase, n: f64| -> Result<(), ProcessError> {
        if n > 0.0 {
            let sp = model.species(f, p)?;
            let cur = st.rates.amount(&sp).0;
            st.set_flow(sp, MolarFlow(cur + n))?;
        }
        Ok(())
    };

    let n_mgoh = take(product, "MgOH+", Phase::Aqueous)?;
    let n_hso4 = take(product, "HSO4-", Phase::Aqueous)?;
    let n_mgco3 = take(product, "MgCO3", Phase::Aqueous)?;
    let mut n_h = take(product, "H+", Phase::Aqueous)? + n_hso4;
    let mut n_oh = take(product, "OH-", Phase::Aqueous)? + n_mgoh;
    let mut n_hco3 = take(product, "HCO3-", Phase::Aqueous)?;
    let mut n_co3 = take(product, "CO3^2-", Phase::Aqueous)? + n_mgco3;

    add_sp(product, "Mg^2+", Phase::Aqueous, n_mgoh + n_mgco3)?;
    add_sp(product, "SO4^2-", Phase::Aqueous, n_hso4)?;

    let mut steam_mol = 0.0;
    let h_oh = n_h.min(n_oh);
    if h_oh > 0.0 {
        n_h -= h_oh;
        n_oh -= h_oh;
        steam_mol += h_oh;
    }
    let hco3_oh = n_hco3.min(n_oh);
    if hco3_oh > 0.0 {
        n_hco3 -= hco3_oh;
        n_oh -= hco3_oh;
        n_co3 += hco3_oh;
        steam_mol += hco3_oh;
    }
    let h_co3 = n_h.min(n_co3);
    if h_co3 > 0.0 {
        n_h -= h_co3;
        n_co3 -= h_co3;
        n_hco3 += h_co3;
    }

    add_sp(product, "H+", Phase::Aqueous, n_h)?;
    add_sp(product, "OH-", Phase::Aqueous, n_oh)?;
    add_sp(product, "HCO3-", Phase::Aqueous, n_hco3)?;
    add_sp(product, "CO3^2-", Phase::Aqueous, n_co3)?;
    add_sp(vapor, "H2O", Phase::Gas, steam_mol)?;
    Ok(())
}

/// Evaluate the full SALT1b-1 saltworks flowsheet across all 6 stages.
/// Uses the exact same chemistry and transport/energy laws for `Lab`, `Pilot`, and `Industry`.
pub fn evaluate_saltworks(
    model: &ProcessModel,
    feed: &Stream,
    settings: &SaltworksSettings,
    climate: &SaltworksClimate,
) -> Result<SaltworksResult, ProcessError> {
    feed.validate()?;
    settings.validate(model)?;
    climate.validate()?;

    let mut normalized_feed = feed.clone();
    normalized_feed.rates =
        dissolve_evaporite_solids(&feed.rates, &model.elements).map_err(chemistry)?;
    let w_feed = normalized_feed.water_kg_s(model)?;
    require(w_feed > 0.0, "feed requires positive liquid H2O")?;

    let sodium_mol_s = normalized_feed
        .rates
        .amount(&model.species("Na+", Phase::Aqueous)?)
        .0;

    // Split target solar budget: dilute Stage 1 first, then overflow to Stage 2.
    let w_pre_target = settings.preconcentration_water_removal_fraction * w_feed;
    let w_clar_nom = w_feed - w_pre_target;
    let w_cryst_nom = settings.crystallization_water_removal_fraction * w_clar_nom;
    let w_total_nom = w_pre_target + w_cryst_nom;
    let solar_total_nom = settings.solar_fraction * w_total_nom;
    let stage1_solar = solar_total_nom.min(w_pre_target);
    let stage1_pan = (w_pre_target - stage1_solar).max(0.0);
    let stage2_solar_share = if settings.solar_fraction >= 1.0 {
        1.0
    } else if settings.solar_fraction <= 0.0 || w_cryst_nom <= 0.0 {
        0.0
    } else {
        ((solar_total_nom - w_pre_target) / w_cryst_nom).clamp(0.0, 1.0)
    };

    // Stage 1: Preconcentration + Gypsum Clarification
    let h_feed = normalized_feed.enthalpy_flow(model)?.0;
    let stage1 = evaporate_stage(
        model,
        &normalized_feed,
        h_feed,
        stage1_solar,
        stage1_pan,
        settings.pan_temperature_k,
        climate,
    )?;
    let (clarified, gypsum_sludge) = split_phases(model, &stage1.slurry)?;

    // Stage 2: Crystallization + Recycle Loop (with forced I_cut boundary guard on zero bleed)
    let mut rec = empty_vapor(model, &clarified, clarified.temperature);
    let mut prev_rec: Option<Stream> = None;
    let mut prev_out: Option<Stream> = None;
    let mut converged_pass = None;
    let mut iters = 0usize;
    let mut forced_purge = false;

    for iter in 0..MAX_RECYCLE_ITERATIONS {
        iters = iter + 1;
        let pass = run_crystallizer_pass(
            model,
            &clarified,
            &rec,
            settings,
            climate,
            stage2_solar_share,
            settings.bittern_purge_fraction,
        )?;
        let done = settings.bittern_purge_fraction >= 1.0 || streams_match(&rec, &pass.recycle);
        if done {
            // Confirm Stage 2 external balance closure.
            let bal = Balance::between(
                model,
                std::slice::from_ref(&clarified),
                &[
                    pass.vapor.clone(),
                    pass.solids.clone(),
                    pass.retained.clone(),
                    pass.bittern.clone(),
                ],
                Power(pass.solar_heat_w + pass.pan_heat_w - pass.rejected_heat_w),
            )?;
            if bal.closes(1e-8, 1e-8) {
                converged_pass = Some(pass);
                break;
            }
        }
        // If zero purge & zero retained sink accumulates at I_cut, exit to forced boundary purge.
        if settings.bittern_purge_fraction == 0.0
            && settings.retained_liquor_fraction == 0.0
            && pass.hit_icut
        {
            break;
        }
        let next = if iter % 3 == 2
            && let Some(r0) = &prev_rec
            && let Some(r1) = &prev_out
            && let Some(extrap) = aitken_recycle_step(r0, r1, &pass.recycle)?
        {
            extrap
        } else {
            pass.recycle.clone()
        };
        prev_rec = Some(rec);
        prev_out = Some(pass.recycle);
        rec = next;
    }

    let mut stage2 = if let Some(p) = converged_pass {
        p
    } else {
        forced_purge = true;
        run_crystallizer_pass(
            model,
            &clarified,
            &empty_vapor(model, &clarified, clarified.temperature),
            settings,
            climate,
            stage2_solar_share,
            1.0,
        )?
    };
    if forced_purge {
        stage2.hit_icut = true;
        stage2.warnings.push(format!(
            "no bittern purge: non-crystallizing ions (Mg etc.) reach I_cut={BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG} mol/kg without a steady state; the liquor left after evaporation is purged at the bittern boundary."
        ));
    }

    // Assemble unwashed wet cake
    let mut cake = stage2.solids.clone();
    add_stream(&mut cake, &stage2.retained)?;
    let solids_mass_kg_s = stage2.solids.mass_flow(model)?.0;
    let retained_liquor_mass_kg_s = stage2.retained.mass_flow(model)?.0;

    // Stage 4: Washing (continuous as wash -> 0+)
    let wash_mass_kg_s = settings.wash_water_per_solid_mass * solids_mass_kg_s;
    let mut wash_water = empty_vapor(model, feed, climate.ambient_temperature_k);
    if wash_mass_kg_s > 0.0 {
        let mw_w = model.molar_mass("H2O")?;
        wash_water.set_flow(
            model.species("H2O", Phase::Liquid)?,
            MolarFlow(wash_mass_kg_s / mw_w),
        )?;
    }

    let mut washed_cake = stage2.solids;
    let mut wash_effluent = empty_vapor(model, &cake, cake.temperature);
    if wash_mass_kg_s > 0.0 {
        let m_cake = cake.mass_flow(model)?.0;
        let t_mix = if m_cake + wash_mass_kg_s > 0.0 {
            Temperature(
                (m_cake * cake.temperature.0 + wash_mass_kg_s * wash_water.temperature.0)
                    / (m_cake + wash_mass_kg_s),
            )
        } else {
            cake.temperature
        };
        washed_cake.temperature = t_mix;
        wash_effluent.temperature = t_mix;

        let mut wash_liquor = stage2.retained;
        add_stream(&mut wash_liquor, &wash_water)?;
        let total_wash_liq = retained_liquor_mass_kg_s + wash_mass_kg_s;
        let stay_frac = if total_wash_liq > 0.0 {
            retained_liquor_mass_kg_s / total_wash_liq
        } else {
            0.0
        };
        let kept_liquor = wash_liquor.scaled(stay_frac)?;
        let drained = wash_liquor.scaled(1.0 - stay_frac)?;
        add_stream(&mut washed_cake, &kept_liquor)?;
        add_stream(&mut wash_effluent, &drained)?;
    } else {
        add_stream(&mut washed_cake, &stage2.retained)?;
    }

    // Stage 5: Thermal Drying (stove/kiln at pan_temperature_k, keeping solid-phase consistency)
    let mut product = washed_cake.clone();
    let mut dryer_vapor = empty_vapor(model, &washed_cake, settings.pan_temperature_k);
    let mut dryer_heat_w = 0.0;
    let mut evap_dryer_kg_s = 0.0;
    let mut extra_rejected_w = 0.0;

    if settings.drying_fraction > 0.0 {
        let free_w = washed_cake.water_kg_s(model)?;
        if free_w > 0.0 {
            let water_liq = model.species("H2O", Phase::Liquid)?;
            let water_gas = model.species("H2O", Phase::Gas)?;
            let mw_w = model.molar_mass("H2O")?;
            let removed = free_w * settings.drying_fraction;
            let remaining = free_w - removed;
            evap_dryer_kg_s = removed;

            product.temperature = settings.pan_temperature_k;
            product.set_flow(water_liq, MolarFlow(remaining / mw_w))?;
            dryer_vapor.set_flow(water_gas.clone(), MolarFlow(removed / mw_w))?;

            if settings.drying_fraction == 1.0 {
                recombine_trace_hydrolysis_to_dry(model, &mut product, &mut dryer_vapor)?;
                evap_dryer_kg_s = dryer_vapor.rates.amount(&water_gas).0 * mw_w;
                let tol = product
                    .rates
                    .total_charge()
                    .map_err(chemistry)?
                    .0
                    .abs()
                    .max(1e-8);
                product.rates =
                    pack_evaporite_bookkeeping_solids(&product.rates, &model.elements, tol)
                        .map_err(chemistry)?;
            }

            let h_before = washed_cake.enthalpy_flow(model)?.0;
            let h_after = product.enthalpy_flow(model)?.0 + dryer_vapor.enthalpy_flow(model)?.0;
            if h_after >= h_before {
                dryer_heat_w = h_after - h_before;
            } else {
                extra_rejected_w = h_before - h_after;
            }
        }
    }

    // Combine fuel, energy, assay, recovery & warnings
    let solar_heat_w = stage1.solar_heat_w + stage2.solar_heat_w;
    let pan_heat_w = stage1.pan_heat_w + stage2.pan_heat_w;
    let rejected_heat_w = stage1.rejected_heat_w + stage2.rejected_heat_w + extra_rejected_w;

    let (pan_fuel_mass, pan_lhv, pan_co2, pan_cost) = fuel_for_heat(
        model,
        &settings.fuel_id,
        pan_heat_w,
        settings.pan_efficiency,
    )?;
    let (dry_fuel_mass, dry_lhv, dry_co2, dry_cost) = fuel_for_heat(
        model,
        &settings.fuel_id,
        dryer_heat_w,
        settings.pan_efficiency,
    )?;

    let assay = if product.mass_flow(model)?.0 > 1e-12 {
        Some(
            salt_assay_with_moisture(&product.rates, &model.elements)
                .map_err(ProcessError::Chemistry)?,
        )
    } else {
        None
    };
    let feed_nacl_equiv = sodium_mol_s * model.molar_mass("NaCl")?;
    let nacl_recovery = match (&assay, feed_nacl_equiv > 0.0) {
        (Some(a), true) => a.dry_basis.nacl_equivalent_kg / feed_nacl_equiv,
        _ => 0.0,
    };

    let mut warnings = stage1.warnings;
    for w in stage2.warnings {
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    }

    let evap_solar_kg_s = stage1.evaporated_solar_kg_s + stage2.evap_solar_kg_s;
    let evap_pan_kg_s = stage1.evaporated_pan_kg_s + stage2.evap_pan_kg_s;

    Ok(SaltworksResult {
        feed: normalized_feed,
        wash_water,
        gypsum_sludge,
        preconcentrate_vapor: stage1.vapor,
        crystallization_vapor: stage2.vapor,
        bittern: stage2.bittern,
        wash_effluent,
        dryer_vapor,
        product,
        assay,
        nacl_recovery,
        evaporated_water_solar_kg_s: evap_solar_kg_s,
        evaporated_water_pan_kg_s: evap_pan_kg_s,
        evaporated_water_dryer_kg_s: evap_dryer_kg_s,
        total_evaporated_water_kg_s: evap_solar_kg_s + evap_pan_kg_s + evap_dryer_kg_s,
        pond_area_m2: stage1.pond_area_m2 + stage2.pond_area_m2,
        solar_heat_w,
        pan_heat_w,
        dryer_heat_w,
        rejected_heat_w,
        fuel: MassFlow(pan_fuel_mass + dry_fuel_mass),
        pan_fuel: MassFlow(pan_fuel_mass),
        dryer_fuel: MassFlow(dry_fuel_mass),
        lower_heating_power_w: pan_lhv + dry_lhv,
        co2: MassFlow(pan_co2 + dry_co2),
        fuel_cost_per_s: pan_cost + dry_cost,
        final_mother_liquor_ionic_strength: stage2.ionic_strength,
        final_mother_liquor_water_activity: stage2.water_activity,
        hit_ionic_strength_limit: stage1.hit_ionic_strength_limit || stage2.hit_icut,
        forced_bittern_purge_boundary: forced_purge,
        solar_stalled: stage1.solar_stalled || stage2.solar_stalled,
        recycle_iterations: iters,
        warnings,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaporationStepPoint {
    pub water_evaporated_fraction: f64,
    pub water_activity: f64,
    pub ionic_strength_mol_per_kg: f64,
    pub solid_masses_kg_per_kg_water: Vec<(String, f64)>,
}

/// Trace step-by-step equilibrium precipitation order of a brine across `[0, 1]`
/// evaporation down to `I_cut`, for comparing against Usiglio (1849).
pub fn trace_evaporation_sequence(
    model: &ProcessModel,
    feed: &Stream,
    temperature: Temperature,
    steps: usize,
) -> Result<Vec<EvaporationStepPoint>, ProcessError> {
    feed.validate()?;
    require(steps >= 2, "need at least 2 trace steps")?;
    let mut normalized = feed.clone();
    normalized.rates =
        dissolve_evaporite_solids(&feed.rates, &model.elements).map_err(chemistry)?;
    let w0 = normalized.water_kg_s(model)?;
    require(w0 > 0.0, "positive water required")?;

    let mut points = Vec::new();
    for k in 0..=steps {
        let f = k as f64 / steps as f64;
        if f >= 1.0 {
            break;
        }
        let Ok((slurry, aw, ionic, _, _)) =
            remove_water_at(model, &normalized, f * w0, temperature)
        else {
            break;
        };
        let mut solids = Vec::new();
        for id in EVAPORATION_SOLIDS {
            let phase = model
                .equilibrium_data
                .phase(id)
                .ok_or_else(|| ProcessError::Invalid(format!("missing phase {id}")))?;
            let sp = model.species(&phase.formula, Phase::Solid)?;
            let moles = slurry.rates.amount(&sp).0;
            if moles > 1e-12 {
                let mw = sp
                    .formula()
                    .molar_mass(&model.elements)
                    .map_err(chemistry)?
                    .0;
                solids.push((id.to_owned(), moles * mw / w0));
            }
        }
        points.push(EvaporationStepPoint {
            water_evaporated_fraction: f,
            water_activity: aw,
            ionic_strength_mol_per_kg: ionic,
            solid_masses_kg_per_kg_water: solids,
        });
    }
    Ok(points)
}
