//! Laboratory bell jar: sulfur (optionally with nitre) burnt on a spoon in a
//! closed jar over water, left for a finite time, then analysed at 298.15 K.
//! Uses the SAME kinetics, acid-strength rule and thermochemistry as the
//! plant chamber; only the geometry (closed volume, finite time) differs.

use serde::{Deserialize, Serialize};

use super::{
    ATMOSPHERE_PA, REFERENCE_K, SulfuricAcidModel, SulfuricError, add,
    aqueous::SpeciationResult,
    invalid,
    kinetics::{self, ChamberProfilePoint},
    set,
};
use crate::mixture::Mixture;

/// Game settings for qualitative observations [暫定]. They decide only what
/// is reported as seen; the chemistry does not depend on them.
pub const VISIBLE_NO2_MOL_PER_M3: f64 = 0.01;
pub const VISIBLE_DROPS_MOL: f64 = 1e-5;
pub const VISIBLE_CRYSTALS_MOL: f64 = 1e-6;
/// Liquid water density proxy for mL -> kg (simplification, as in M7).
pub const WATER_DENSITY_KG_M3: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BellJarConditions {
    pub sulfur_g: f64,
    pub nitre_g: f64,
    pub water_ml: f64,
    pub minutes: f64,
    pub temperature_k: f64,
    /// Inner volume of the jar [暫定 apparatus setting].
    pub jar_volume_l: f64,
    pub steps: u32,
}

impl Default for BellJarConditions {
    fn default() -> Self {
        Self {
            sulfur_g: 0.5,
            nitre_g: 0.0,
            water_ml: 20.0,
            minutes: 30.0,
            temperature_k: REFERENCE_K,
            jar_volume_l: 5.0,
            steps: 2000,
        }
    }
}

/// What can be seen; texts belong to the UI (design document strings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BellJarObservation {
    BlueFlame,
    PungentGasFilled,
    ReddishBrownGas,
    LiquidDropsOnGlass,
    WhiteCrystalsOnGlass,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BellJarResult {
    pub observations: Vec<BellJarObservation>,
    /// Water phase after the run, speciated at 298.15 K (with its headspace).
    pub analysis: Option<SpeciationResult>,
    /// Gas left in the jar at 298.15 K (S(IV) partitioned with the water).
    pub gas: Mixture,
    /// Spoon: Na2SO4 from the nitre, unburnt sulfur, unreacted nitre.
    pub spoon_residue: Mixture,
    /// Crystals deposited on the glass (NOHSO4) when water is short.
    pub deposit: Mixture,
    /// Truth values for tests and development tools. The UI must not show
    /// them before the player has measured them (AGENTS.md 3.3).
    pub sulfur_burnt_mol: f64,
    pub sulfur_to_sulfate_mol: f64,
    pub sulfur_iv_left_mol: f64,
    pub max_no2_mol_per_m3: f64,
    pub profile: Vec<ChamberProfilePoint>,
    pub heat_released_j: f64,
    pub energy_residual_j: f64,
    pub warnings: Vec<String>,
}

impl SulfuricAcidModel {
    pub fn bell_jar(&self, c: &BellJarConditions) -> Result<BellJarResult, SulfuricError> {
        let sp = &self.species;
        let ok = |x: f64, lo: f64, hi: f64| x.is_finite() && (lo..=hi).contains(&x);
        if !(ok(c.sulfur_g, 0.0, 50.0)
            && ok(c.nitre_g, 0.0, 50.0)
            && ok(c.water_ml, 0.0, 2000.0)
            && ok(c.minutes, 0.0, 10_080.0)
            && ok(c.jar_volume_l, 0.2, 100.0)
            && c.steps > 0
            && c.steps <= 1_000_000)
        {
            return Err(invalid(
                "bell jar: sulfur/nitre 0-50 g, water 0-2000 mL, 0-10080 min, jar 0.2-100 L",
            ));
        }
        if !ok(c.temperature_k, 273.15, 373.15) {
            return Err(SulfuricError::OutsideRange(
                "bell jar temperature must be 273.15-373.15 K".into(),
            ));
        }
        let water_m3 = c.water_ml * 1e-6;
        let gas_m3 = c.jar_volume_l * 1e-3 - water_m3;
        if gas_m3 <= 0.0 {
            return Err(invalid("water fills the jar"));
        }
        let sulfur = c.sulfur_g * 1e-3 / self.molar_mass_kg(&sp.sulfur)?;
        let nitre = c.nitre_g * 1e-3 / self.molar_mass_kg(&sp.nitre)?;
        let water = water_m3 * WATER_DENSITY_KG_M3 / self.water_molar_kg();
        // Jar air at the jar temperature and 1 atm.
        let air_mol = ATMOSPHERE_PA * gas_m3 / (Self::gas_constant() * c.temperature_k);
        let x = self.data.estimates.air_oxygen_mole_fraction;
        let mut initial_spoon = Mixture::new();
        set(&mut initial_spoon, &sp.sulfur, sulfur)?;
        set(&mut initial_spoon, &sp.nitre, nitre)?;
        let mut air = Mixture::new();
        set(&mut air, &sp.o2, air_mol * x)?;
        set(&mut air, &sp.n2, air_mol * (1.0 - x))?;
        let mut initial_water = Mixture::new();
        set(&mut initial_water, &sp.water, water)?;

        // Burning on the spoon: 2 NaNO3 + S -> Na2SO4 + 2 NO, then S + O2 -> SO2.
        let e = (nitre / 2.0).min(sulfur);
        let burnt = (sulfur - e).min(air_mol * x);
        let mut spoon = Mixture::new();
        set(&mut spoon, &sp.sodium_sulfate, e)?;
        set(&mut spoon, &sp.nitre, nitre - 2.0 * e)?;
        set(&mut spoon, &sp.sulfur, sulfur - e - burnt)?;
        let mut gas = air.clone();
        add(&mut gas, &sp.o2, -burnt)?;
        add(&mut gas, &sp.so2, burnt)?;
        add(&mut gas, &sp.no, 2.0 * e)?;
        let mut observations = Vec::new();
        if burnt > 0.0 {
            observations.push(BellJarObservation::BlueFlame);
            observations.push(BellJarObservation::PungentGasFilled);
        }

        // Closed-vessel kinetics over the finite time.
        let rate = self.data.no_oxidation.rate_constant(c.temperature_k)?;
        let (mut state, others) = self.chamber_state(&gas, &initial_water, 0.0)?;
        let limit = self.acid_limit();
        state.fast_step(&limit);
        let k = rate.k_m6_per_mol2_s;
        let v = gas_m3;
        let stats = kinetics::integrate(&mut state, c.minutes * 60.0, c.steps, &limit, 60, |s| {
            k * s.no * s.no * s.o2 / (v * v)
        })?;
        let max_no2 = stats
            .profile
            .iter()
            .map(|p| p.no2 / v)
            .fold(state.no2 / v, f64::max);
        if max_no2 >= VISIBLE_NO2_MOL_PER_M3 {
            observations.push(BellJarObservation::ReddishBrownGas);
        }
        if state.acid >= VISIBLE_DROPS_MOL {
            observations.push(BellJarObservation::LiquidDropsOnGlass);
        }
        if state.nitrosyl >= VISIBLE_CRYSTALS_MOL {
            observations.push(BellJarObservation::WhiteCrystalsOnGlass);
        }
        let mut deposit = Mixture::new();
        set(&mut deposit, &sp.nitrosyl, state.nitrosyl)?;
        let mut final_gas = others;
        set(&mut final_gas, &sp.o2, state.o2)?;
        set(&mut final_gas, &sp.no, state.no)?;
        set(&mut final_gas, &sp.no2, state.no2)?;
        let mut warnings = vec![
            "Simplification: nitre on the spoon reacts as 2 NaNO3 + S -> Na2SO4 + 2 NO; residue stays on the spoon".into(),
            "Simplification: closed jar at constant temperature; burning is instantaneous; same NO-oxidation-limited chemistry as the chamber model".into(),
            "Simplification: NO2 does not dissolve to nitric acid; S(IV) is partitioned between water and headspace only at the 298.15 K analysis".into(),
        ];
        let (analysis, gas_out) = if state.water > 0.0 {
            let mut liquid = Mixture::new();
            set(&mut liquid, &sp.water, state.water)?;
            set(&mut liquid, &sp.acid, state.acid)?;
            set(&mut liquid, &sp.so2_aq, state.so2)?;
            let result = self.speciate(&liquid, gas_m3)?;
            add(&mut final_gas, &sp.so2, result.headspace_so2_mol)?;
            warnings.extend(result.warnings.iter().cloned());
            (Some(result), final_gas)
        } else {
            add(&mut final_gas, &sp.so2, state.so2)?;
            if state.acid > 0.0 {
                return Err(invalid("acid without water"));
            }
            (None, final_gas)
        };
        let solution = analysis
            .as_ref()
            .map(|a| a.solution.clone())
            .unwrap_or_default();
        self.check_conservation(
            &[&initial_spoon, &air, &initial_water],
            &[&spoon, &gas_out, &solution, &deposit],
            "bell jar",
        )?;
        // Energy at 298.15 K before and after (the jar returns to room
        // temperature for analysis); aqueous ions at infinite-dilution H.
        let h_in = self.enthalpy_j(&initial_spoon, REFERENCE_K)?
            + self.enthalpy_j(&air, REFERENCE_K)?
            + self.enthalpy_j(&initial_water, REFERENCE_K)?;
        let h_out = self.enthalpy_j(&spoon, REFERENCE_K)?
            + self.enthalpy_j(&gas_out, REFERENCE_K)?
            + self.enthalpy_j(&solution, REFERENCE_K)?
            + self.enthalpy_j(&deposit, REFERENCE_K)?;
        let heat_released_j = h_in - h_out;
        Ok(BellJarResult {
            observations,
            sulfur_burnt_mol: burnt + e,
            sulfur_to_sulfate_mol: state.acid,
            sulfur_iv_left_mol: state.so2,
            max_no2_mol_per_m3: max_no2,
            analysis,
            gas: gas_out,
            spoon_residue: spoon,
            deposit,
            profile: stats.profile,
            heat_released_j,
            energy_residual_j: h_in - h_out - heat_released_j,
            warnings,
        })
    }
}
