//! CH1a apparatus: roaster (with nitre pot), Glover-type denitrating tower,
//! lead chamber (plug flow) and Gay-Lussac-type nitrous-gas absorber.
//!
//! Amounts may be mol (batch) or mol/s (flows); every function is linear in
//! the inventory scale except where a volume enters (chamber kinetics).
//! Liquid acid boundaries are at 298.15 K, where the NBS solution enthalpy
//! applies; gas boundaries are at their stated temperatures.

use serde::{Deserialize, Serialize};

use super::{
    ATMOSPHERE_PA, REFERENCE_K, SulfuricAcidModel, SulfuricError, add, chemistry, invalid,
    kinetics::{self, AcidLimit, ChamberProfilePoint, ChamberState, Regime},
    set,
};
use crate::{
    ammonia_recovery::ContactorDesign,
    gas_solid::{self, GasConstraint, GasSolidOptions},
    mixture::Mixture,
    reaction::{Reaction, Term},
    species::{Phase, Species},
    units::{Pressure, Temperature},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SulfurSource {
    /// Native (brimstone) sulfur, S(rhombic).
    Sulfur,
    /// Iron pyrite, FeS2.
    Pyrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoasterConditions {
    /// Air O2 / O2 needed to burn the whole feed to SO2 (and Fe2O3).
    pub air_ratio: f64,
    /// Burner gas temperature leaving the roaster, K.
    pub gas_temperature_k: f64,
    /// Fraction of FeS2 leaving unroasted in the cinder (game setting).
    pub unburnt_pyrite_fraction: f64,
}

impl RoasterConditions {
    /// Game defaults [暫定]: air 2x theoretical, gas 350 C (Lunge: Glover inlet
    /// gas usually 300-400 C), unburnt pyrite from the declared estimate.
    pub fn default_for(model: &SulfuricAcidModel) -> Self {
        Self {
            air_ratio: 2.0,
            gas_temperature_k: 623.15,
            unburnt_pyrite_fraction: model.data.estimates.unburnt_pyrite_fraction,
        }
    }
    fn validate(&self) -> Result<(), SulfuricError> {
        if !(self.air_ratio.is_finite() && self.air_ratio > 0.0 && self.air_ratio <= 10.0) {
            return Err(invalid("air ratio must be in (0, 10]"));
        }
        if !(self.gas_temperature_k.is_finite()
            && (REFERENCE_K..=1200.0).contains(&self.gas_temperature_k))
        {
            return Err(SulfuricError::OutsideRange(
                "roaster gas temperature must be 298.15-1200 K".into(),
            ));
        }
        if !(0.0..1.0).contains(&self.unburnt_pyrite_fraction) {
            return Err(invalid("unburnt pyrite fraction must be in [0, 1)"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoasterResult {
    /// Burner gas at `gas_temperature_k`.
    pub gas: Mixture,
    pub gas_temperature_k: f64,
    /// Cinder (Fe2O3 + unburnt FeS2), unburnt S and nitre cake, cooled to 298.15 K.
    pub residue: Mixture,
    /// Air drawn in at 298.15 K: an explicit source, not created material.
    pub air_feed: Mixture,
    pub theoretical_oxygen_mol: f64,
    pub sulfur_burnt_mol: f64,
    pub nitre_reacted_mol: f64,
    pub heat_rejected_j: f64,
    /// Gas temperature with no heat loss (composition fixed at the result).
    pub adiabatic_gas_temperature_k: Option<f64>,
    pub inlet_enthalpy_j: f64,
    pub outlet_enthalpy_j: f64,
    pub energy_residual_j: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GloverConditions {
    pub gas_exit_temperature_k: f64,
    /// Hot acid leaving the tower before its cooler (upper bound), K.
    pub acid_exit_temperature_k: f64,
    /// Estimated reachable strength [推算], used ONLY as a fallback when the
    /// vapour-liquid limit cannot be evaluated (acid exit temperature outside
    /// the Gmitro & Vermeulen data range).
    pub max_acid_mass_fraction: f64,
}

impl GloverConditions {
    /// Lunge (1891, p. 594-595): gas leaves at 50-80 C, acid at 120-130 C.
    pub fn default_for(model: &SulfuricAcidModel) -> Self {
        Self {
            gas_exit_temperature_k: 333.15,
            acid_exit_temperature_k: 398.15,
            max_acid_mass_fraction: model.data.estimates.glover_max_acid_mass_fraction,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GloverResult {
    pub gas: Mixture,
    pub gas_temperature_k: f64,
    /// Denitrated, concentrated acid after its cooler, 298.15 K.
    pub acid: Mixture,
    pub acid_mass_fraction: Option<f64>,
    pub water_evaporated_mol: f64,
    pub nitrosyl_denitrated_mol: f64,
    /// SO2 converted to H2SO4 by the denitration (2 NOHSO4 + SO2 + 2 H2O).
    pub so2_converted_mol: f64,
    /// Evaporation stopped by the heat balance rather than the strength cap.
    pub heat_limited: bool,
    /// The strength cap came from the water vapour pressure over the acid at
    /// its exit temperature against the inlet gas (CH1a.1); false when the
    /// estimated fallback cap or the data-range edge was used.
    pub vapour_limited: bool,
    /// Water partial pressure of the exit gas / equilibrium pressure over the
    /// feed acid at the gas exit temperature (top of the tower). Above 1 the
    /// top is not at equilibrium; the tower profile is not modelled. None when
    /// outside the data range.
    pub exit_water_saturation_ratio: Option<f64>,
    pub acid_exit_temperature_k: f64,
    pub cooler_heat_j: f64,
    pub heat_rejected_j: f64,
    pub inlet_enthalpy_j: f64,
    pub outlet_enthalpy_j: f64,
    pub energy_residual_j: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChamberConditions {
    pub volume_m3: f64,
    pub temperature_k: f64,
    /// Total water (gas vapour + fresh steam) per mol SO2 entering; 1 is the
    /// stoichiometric ("theoretical") amount for H2SO4.
    pub steam_ratio: f64,
    /// Fixed integration steps over the chamber volume.
    pub steps: u32,
}

impl Default for ChamberConditions {
    fn default() -> Self {
        Self {
            volume_m3: 1.0,
            temperature_k: 323.15,
            steam_ratio: 4.0,
            steps: 2000,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChamberResult {
    /// Exit gas at the chamber temperature (dry: water is counted as condensed).
    pub gas: Mixture,
    /// Chamber acid (H2SO4, H2O, NOHSO4 crystals), 298.15 K.
    pub acid: Mixture,
    pub acid_mass_fraction: Option<f64>,
    /// Fresh boiler water at 298.15 K (explicit source).
    pub steam_feed: Mixture,
    /// Boiler duty to raise the fresh steam to 373.15 K vapour.
    pub steam_heat_j: f64,
    pub external_heat_j: f64,
    pub heat_rejected_j: f64,
    pub so2_in_mol: f64,
    pub so2_out_mol: f64,
    pub acid_formed_mol: f64,
    pub nitrosyl_formed_mol: f64,
    /// N2O formed by the empirical chamber reduction (CH1a.1).
    pub n2o_formed_mol: f64,
    /// Inlet gas residence time V/Q at chamber temperature, s (flows only).
    pub residence_time_s: f64,
    pub rate_constant_m6_per_mol2_s: f64,
    pub regimes: Vec<Regime>,
    pub profile: Vec<ChamberProfilePoint>,
    pub inlet_enthalpy_j: f64,
    pub outlet_enthalpy_j: f64,
    pub energy_residual_j: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitrousAbsorberConditions {
    /// R2 internals vocabulary; transfer units are CH1a estimates.
    pub contactor: ContactorDesign,
    /// Number of trays (ignored for packing).
    pub stages: u32,
    pub temperature_k: f64,
}

impl Default for NitrousAbsorberConditions {
    fn default() -> Self {
        Self {
            contactor: ContactorDesign::Packed { height_m: 10.0 },
            stages: 0,
            temperature_k: REFERENCE_K,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbsorberResult {
    pub gas: Mixture,
    pub gas_temperature_k: f64,
    /// Nitrous vitriol (acid + NOHSO4), 298.15 K.
    pub vitriol: Mixture,
    pub transfer_units: f64,
    /// 1 - exp(-NTU), before acid-strength and capacity limits.
    pub capture_efficiency: f64,
    pub nitrogen_in_mol: f64,
    pub nitrogen_captured_mol: f64,
    /// Captured N / N in NO + NO2 entering.
    pub recovery_fraction: f64,
    pub acid_too_weak: bool,
    /// Capture stopped by the estimated vitriol capacity.
    pub capacity_limited: bool,
    pub external_heat_j: f64,
    pub heat_rejected_j: f64,
    pub inlet_enthalpy_j: f64,
    pub outlet_enthalpy_j: f64,
    pub energy_residual_j: f64,
    pub warnings: Vec<String>,
}

fn only(m: &Mixture, allowed: &[&Species], what: &str) -> Result<(), SulfuricError> {
    for s in m.amounts().keys() {
        if !allowed.contains(&s) {
            return Err(invalid(&format!("{what} may not contain {s:?}")));
        }
    }
    Ok(())
}

fn all_gas(m: &Mixture, what: &str) -> Result<(), SulfuricError> {
    if m.amounts().keys().any(|s| s.phase() != Phase::Gas) {
        return Err(invalid(&format!("{what} must contain gases only")));
    }
    Ok(())
}

impl SulfuricAcidModel {
    fn liquid_acid_species(&self) -> [&Species; 4] {
        [
            &self.species.acid,
            &self.species.water,
            &self.species.nitrosyl,
            &self.species.hno3_liquid,
        ]
    }

    /// Air O2 mole fraction of the declared dry-air simplification.
    fn air(&self, oxygen_mol: f64) -> Result<Mixture, SulfuricError> {
        let x = self.data.estimates.air_oxygen_mole_fraction;
        let mut air = Mixture::new();
        set(&mut air, &self.species.o2, oxygen_mol)?;
        set(&mut air, &self.species.n2, oxygen_mol * (1.0 - x) / x)?;
        Ok(air)
    }

    /// Roaster with an attached nitre pot. `feed`: S(rhombic), FeS2 and
    /// NaNO3 solids at 298.15 K. `nitre_acid`: H2SO4/H2O(/NOHSO4) at 298.15 K
    /// for NaNO3 + H2SO4 -> NaHSO4 + HNO3(g). HNO3 vapour decomposes in the
    /// hot gas (4 HNO3 -> 4 NO2 + 2 H2O + O2) and NO/NO2 is equilibrated at the
    /// gas temperature with M12a data.
    pub fn roast(
        &self,
        feed: &Mixture,
        nitre_acid: &Mixture,
        conditions: &RoasterConditions,
    ) -> Result<RoasterResult, SulfuricError> {
        conditions.validate()?;
        let sp = &self.species;
        only(feed, &[&sp.sulfur, &sp.pyrite, &sp.nitre], "roaster feed")?;
        only(nitre_acid, &self.liquid_acid_species(), "nitre-pot acid")?;
        let sulfur = feed.amount(&sp.sulfur).0;
        let pyrite = feed.amount(&sp.pyrite).0;
        let theoretical_oxygen_mol = sulfur + 2.75 * pyrite;
        let air_feed = self.air(conditions.air_ratio * theoretical_oxygen_mol)?;
        let mut gas = air_feed.clone();
        let mut residue = Mixture::new();
        let mut warnings = vec![
            "Simplification: complete combustion to SO2 within the available O2; no burner SO3, sublimed sulfur, dust or arsenic".into(),
            format!("Simplification: {}", self.data.estimates.air_oxygen_note),
            "Simplification: HNO3 vapour fully decomposes to NO2 + H2O + O2 in the hot gas, then 2 NO + O2 = 2 NO2 is at M12a equilibrium at the gas temperature".into(),
            "Boundary: cinder, unburnt sulfur and nitre cake are cooled to 298.15 K; their sensible heat is rejected".into(),
        ];

        // Nitre pot. Dissolved nitrous compounds in the acid are released first.
        let mut acid = nitre_acid.amount(&sp.acid).0;
        let mut water = nitre_acid.amount(&sp.water).0;
        let mut nitrosyl = nitre_acid.amount(&sp.nitrosyl).0;
        let dissolved_nitric = nitre_acid.amount(&sp.hno3_liquid).0;
        let hydrolysed = (nitrosyl / 2.0).min(water);
        nitrosyl -= 2.0 * hydrolysed;
        water -= hydrolysed;
        acid += 2.0 * hydrolysed;
        add(&mut gas, &sp.no, hydrolysed)?;
        add(&mut gas, &sp.no2, hydrolysed)?;
        let nitre = feed.amount(&sp.nitre).0;
        let nitre_reacted_mol = nitre.min(acid);
        acid -= nitre_reacted_mol;
        add(&mut residue, &sp.nitre_cake, nitre_reacted_mol)?;
        add(&mut residue, &sp.nitre, nitre - nitre_reacted_mol)?;
        add(&mut residue, &sp.acid, acid)?;
        add(&mut residue, &sp.nitrosyl, nitrosyl)?;
        add(&mut gas, &sp.steam, water)?;
        if nitre > nitre_reacted_mol {
            warnings.push("Nitre pot: not enough acid; unreacted NaNO3 stays in the cake".into());
        }
        // 4 HNO3 -> 4 NO2 + 2 H2O + O2 (pot vapour and any dissolved HNO3).
        let nitric = nitre_reacted_mol + dissolved_nitric;
        add(&mut gas, &sp.no2, nitric)?;
        add(&mut gas, &sp.steam, 0.5 * nitric)?;
        add(&mut gas, &sp.o2, 0.25 * nitric)?;

        // Combustion, limited by the air O2 (proportional burn-off).
        let burnable_pyrite = pyrite * (1.0 - conditions.unburnt_pyrite_fraction);
        let needed = sulfur + 2.75 * burnable_pyrite;
        let available = air_feed.amount(&sp.o2).0;
        let f = if needed > 0.0 {
            (available / needed).min(1.0)
        } else {
            0.0
        };
        if f < 1.0 && needed > 0.0 {
            warnings
                .push("Roaster: air below theoretical; part of the feed is left unburnt".into());
        }
        let s_burnt = f * sulfur;
        let p_burnt = f * burnable_pyrite;
        add(&mut gas, &sp.o2, -(s_burnt + 2.75 * p_burnt))?;
        add(&mut gas, &sp.so2, s_burnt + 2.0 * p_burnt)?;
        add(&mut residue, &sp.hematite, 0.5 * p_burnt)?;
        add(&mut residue, &sp.pyrite, pyrite - p_burnt)?;
        add(&mut residue, &sp.sulfur, sulfur - s_burnt)?;
        let t = conditions.gas_temperature_k;
        gas = self.nox_equilibrium(&gas, t, &mut warnings)?;

        let inlet_enthalpy_j = self.enthalpy_j(feed, REFERENCE_K)?
            + self.enthalpy_j(nitre_acid, REFERENCE_K)?
            + self.enthalpy_j(&air_feed, REFERENCE_K)?;
        let residue_h = self.enthalpy_j(&residue, REFERENCE_K)?;
        let outlet_enthalpy_j = self.enthalpy_j(&gas, t)? + residue_h;
        let heat_rejected_j = inlet_enthalpy_j - outlet_enthalpy_j;
        if heat_rejected_j < -1e-9 * inlet_enthalpy_j.abs().max(1.0) {
            return Err(SulfuricError::OutsideRange(format!(
                "combustion heat cannot raise the burner gas to {t} K"
            )));
        }
        let heat_rejected_j = heat_rejected_j.max(0.0);
        let adiabatic_gas_temperature_k =
            self.temperature_for_enthalpy(&gas, inlet_enthalpy_j - residue_h, REFERENCE_K, 2500.0);
        self.check_conservation(&[feed, nitre_acid, &air_feed], &[&gas, &residue], "roaster")?;
        Ok(RoasterResult {
            gas,
            gas_temperature_k: t,
            residue,
            air_feed,
            theoretical_oxygen_mol,
            sulfur_burnt_mol: s_burnt + 2.0 * p_burnt,
            nitre_reacted_mol,
            heat_rejected_j,
            adiabatic_gas_temperature_k,
            inlet_enthalpy_j,
            outlet_enthalpy_j,
            energy_residual_j: inlet_enthalpy_j - outlet_enthalpy_j - heat_rejected_j,
            warnings,
        })
    }

    /// 2 NO + O2 = 2 NO2 at ideal-gas equilibrium (T, 1 atm), M12a data.
    fn nox_equilibrium(
        &self,
        gas: &Mixture,
        temperature_k: f64,
        warnings: &mut Vec<String>,
    ) -> Result<Mixture, SulfuricError> {
        let sp = &self.species;
        if gas.amount(&sp.no).0 + gas.amount(&sp.no2).0 <= 0.0 || gas.amount(&sp.o2).0 <= 0.0 {
            return Ok(gas.clone());
        }
        let reaction = Reaction::new(
            vec![Term::new(sp.no.clone(), 2), Term::new(sp.o2.clone(), 1)],
            vec![Term::new(sp.no2.clone(), 2)],
        )
        .map_err(chemistry)?;
        let result = gas_solid::equilibrate(
            gas,
            &reaction,
            &self.thermal,
            Temperature(temperature_k),
            GasConstraint::Pressure(Pressure(ATMOSPHERE_PA)),
            &GasSolidOptions::default(),
        )
        .map_err(chemistry)?;
        warnings.push(format!(
            "NO/NO2 equilibrium at {temperature_k} K, 1 atm (M12a, ideal gas)"
        ));
        Ok(result.inventory)
    }

    /// Temperature where H(m, T) equals `target` (bisection), if bracketed.
    pub(crate) fn temperature_for_enthalpy(
        &self,
        m: &Mixture,
        target: f64,
        lo: f64,
        hi: f64,
    ) -> Option<f64> {
        let h = |t: f64| self.enthalpy_j(m, t).ok().map(|h| h - target);
        let (mut a, mut b) = (lo, hi);
        let (fa, fb) = (h(a)?, h(b)?);
        if fa > 0.0 || fb < 0.0 {
            return None;
        }
        for _ in 0..200 {
            let mid = 0.5 * (a + b);
            if h(mid)? > 0.0 {
                b = mid;
            } else {
                a = mid;
            }
            if b - a < 1e-9 {
                break;
            }
        }
        Some(0.5 * (a + b))
    }

    /// Denitrating tower: 2 NOHSO4 + SO2 + 2 H2O -> 3 H2SO4 + 2 NO (any rest:
    /// 2 NOHSO4 + H2O -> 2 H2SO4 + NO + NO2), then water evaporation into the
    /// hot gas, limited by the water vapour pressure over the hot exit acid
    /// against the inlet gas (Gmitro & Vermeulen 1963) and by the heat balance with the
    /// acid heated to its exit temperature (pure-component Cp; excess Cp of
    /// the solution neglected) and cooled back to 298.15 K in a cooler.
    pub fn glover(
        &self,
        gas: &Mixture,
        gas_temperature_k: f64,
        acid_feed: &Mixture,
        conditions: &GloverConditions,
    ) -> Result<GloverResult, SulfuricError> {
        let sp = &self.species;
        all_gas(gas, "Glover gas")?;
        only(acid_feed, &self.liquid_acid_species(), "Glover acid")?;
        let c = conditions;
        if !(c.gas_exit_temperature_k.is_finite()
            && (REFERENCE_K..=500.0).contains(&c.gas_exit_temperature_k)
            && c.gas_exit_temperature_k <= gas_temperature_k
            && c.acid_exit_temperature_k.is_finite()
            && (REFERENCE_K..=500.0).contains(&c.acid_exit_temperature_k)
            && c.max_acid_mass_fraction > 0.0
            && c.max_acid_mass_fraction < 1.0)
        {
            return Err(SulfuricError::OutsideRange(
                "Glover: exit temperatures 298.15-500 K, gas exit not above inlet, strength cap in (0,1)".into(),
            ));
        }
        let inlet_enthalpy_j =
            self.enthalpy_j(gas, gas_temperature_k)? + self.enthalpy_j(acid_feed, REFERENCE_K)?;
        let mut g = gas.clone();
        let mut acid = acid_feed.amount(&sp.acid).0;
        let mut water = acid_feed.amount(&sp.water).0;
        let mut nitrosyl = acid_feed.amount(&sp.nitrosyl).0;
        let so2 = g.amount(&sp.so2).0;
        let z = (nitrosyl / 2.0).min(so2).min(water / 2.0);
        nitrosyl -= 2.0 * z;
        water -= 2.0 * z;
        acid += 3.0 * z;
        add(&mut g, &sp.so2, -z)?;
        add(&mut g, &sp.no, 2.0 * z)?;
        // Dissolved nitric acid: 2 HNO3 + 3 SO2 + 2 H2O -> 3 H2SO4 + 2 NO,
        // any rest decomposes into the hot gas: 4 HNO3 -> 4 NO2 + 2 H2O + O2.
        let mut nitric = acid_feed.amount(&sp.hno3_liquid).0;
        let u = (nitric / 2.0)
            .min(g.amount(&sp.so2).0 / 3.0)
            .min(water / 2.0);
        nitric -= 2.0 * u;
        water -= 2.0 * u;
        acid += 3.0 * u;
        add(&mut g, &sp.so2, -3.0 * u)?;
        add(&mut g, &sp.no, 2.0 * u)?;
        add(&mut g, &sp.no2, nitric)?;
        add(&mut g, &sp.steam, 0.5 * nitric)?;
        add(&mut g, &sp.o2, 0.25 * nitric)?;
        let y = (nitrosyl / 2.0).min(water);
        nitrosyl -= 2.0 * y;
        water -= y;
        acid += 2.0 * y;
        add(&mut g, &sp.no, y)?;
        add(&mut g, &sp.no2, y)?;
        let mut warnings = vec![
            "Simplification: complete denitration while SO2/water last (Lunge 1891 p. 595 reports 'perfect' denitration); no SO2 oxidation by NO2 inside the tower".into(),
            "Simplification: acid sensible heat from pure-component Cp (H2SO4 JANAF table, H2O Shomate); solution excess Cp neglected; NBS solution enthalpy at 298.15 K".into(),
        ];
        if nitrosyl > 0.0 {
            warnings.push("Glover: no water left to release all nitrous compounds".into());
        }
        let liquid = |w: f64| -> Result<Mixture, SulfuricError> {
            let mut m = Mixture::new();
            set(&mut m, &sp.acid, acid)?;
            set(&mut m, &sp.water, water - w)?;
            set(&mut m, &sp.nitrosyl, nitrosyl)?;
            Ok(m)
        };
        let gas_out = |w: f64| -> Result<Mixture, SulfuricError> {
            let mut m = g.clone();
            add(&mut m, &sp.steam, w)?;
            Ok(m)
        };
        let t_out = c.gas_exit_temperature_k;
        // Heat left after delivering the gas at t_out and the acid at t_acid.
        let surplus = |w: f64, t_acid: f64| -> Result<(f64, f64), SulfuricError> {
            let l = liquid(w)?;
            let mut hot = Mixture::new();
            set(&mut hot, &sp.acid, acid)?;
            set(&mut hot, &sp.water, water - w)?;
            let sensible = self.enthalpy_j(&hot, t_acid)? - self.enthalpy_j(&hot, REFERENCE_K)?;
            let h_out = self.enthalpy_j(&gas_out(w)?, t_out)? + self.enthalpy_j(&l, REFERENCE_K)?;
            Ok((inlet_enthalpy_j - h_out - sensible, sensible))
        };
        let mut t_acid = c.acid_exit_temperature_k.min(gas_temperature_k);
        if surplus(0.0, t_acid)?.0 < 0.0 {
            // Not enough gas heat even to warm the acid: lower its exit T.
            if surplus(0.0, REFERENCE_K)?.0 < 0.0 {
                return Err(SulfuricError::OutsideRange(
                    "Glover: the gas cannot supply the heat balance".into(),
                ));
            }
            let (mut a, mut b) = (REFERENCE_K, t_acid);
            for _ in 0..200 {
                let mid = 0.5 * (a + b);
                if surplus(0.0, mid)?.0 >= 0.0 {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            t_acid = a;
            warnings.push("Glover: gas heat limits the acid exit temperature".into());
        }
        // Reachable strength: at the bottom the hot exit acid meets the
        // entering gas; water can leave the acid only while its vapour pressure
        // exceeds the water partial pressure of that gas.
        let vp = &self.data.water_vapour_pressure;
        let total_gas_in: f64 = gas.amounts().values().map(|n| n.0).sum();
        let p_in = if total_gas_in > 0.0 {
            gas.amount(&sp.steam).0 / total_gas_in * ATMOSPHERE_PA
        } else {
            0.0
        };
        let (w_lo, w_hi) = vp.mass_fraction_range();
        let (strength, vapour_limited) = match (
            vp.mass_fraction_at(p_in, t_acid),
            vp.pressure_pa(w_lo, t_acid),
            vp.pressure_pa(w_hi, t_acid),
        ) {
            (Some(w), _, _) => (w, true),
            (None, Some(_), Some(p_hi)) if p_in < p_hi => {
                warnings.push(format!(
                    "Glover: the inlet gas is drier than the equilibrium over {:.0} % acid; strength capped at the edge of the vapour-pressure data (no extrapolation)",
                    100.0 * w_hi
                ));
                (w_hi, false)
            }
            (None, Some(_), Some(_)) => {
                warnings.push(format!(
                    "Glover: the inlet gas is wetter than the equilibrium over {:.0} % acid; strength capped at the edge of the vapour-pressure data (upper bound)",
                    100.0 * w_lo
                ));
                (w_lo, false)
            }
            _ => {
                warnings.push(format!(
                    "Glover: acid exit temperature outside the vapour-pressure data; estimated strength cap {} used",
                    c.max_acid_mass_fraction
                ));
                (c.max_acid_mass_fraction, false)
            }
        };
        warnings.push(format!(
            "Vapour-liquid limit: {} ({}); bottom terminal only, the temperature/composition profile of the tower is not modelled",
            vp.source, vp.uncertainty_note
        ));
        let cap = (water - self.water_for_mass_fraction(acid, strength)).max(0.0);
        let (evaporated, heat_limited) = if surplus(cap, t_acid)?.0 >= 0.0 {
            (cap, false)
        } else {
            let (mut a, mut b) = (0.0, cap);
            for _ in 0..200 {
                let mid = 0.5 * (a + b);
                if surplus(mid, t_acid)?.0 >= 0.0 {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            (a, true)
        };
        if heat_limited {
            warnings.push("Glover: evaporation limited by the heat balance".into());
        } else if vapour_limited {
            warnings.push(
                "Glover: evaporation limited by the water vapour pressure at the bottom".into(),
            );
        }
        let acid_out = liquid(evaporated)?;
        let gas_final = gas_out(evaporated)?;
        let feed_strength = (acid > 0.0).then(|| {
            acid * self.acid_molar_kg()
                / (acid * self.acid_molar_kg() + water * self.water_molar_kg())
        });
        let total_out: f64 = gas_final.amounts().values().map(|n| n.0).sum();
        let exit_water_saturation_ratio = feed_strength
            .and_then(|w| vp.pressure_pa(w, t_out))
            .filter(|_| total_out > 0.0)
            .map(|p_eq| gas_final.amount(&sp.steam).0 / total_out * ATMOSPHERE_PA / p_eq);
        if let Some(r) = exit_water_saturation_ratio
            && r > 1.0
        {
            warnings.push(format!(
                "Glover: exit-gas water is {r:.1} x the equilibrium over the feed acid at the gas exit temperature (top of the tower not at equilibrium; profile not modelled)"
            ));
        }
        let (loss, cooler_heat_j) = surplus(evaporated, t_acid)?;
        let heat_rejected_j = loss.max(0.0) + cooler_heat_j;
        let outlet_enthalpy_j =
            self.enthalpy_j(&gas_final, t_out)? + self.enthalpy_j(&acid_out, REFERENCE_K)?;
        self.check_conservation(&[gas, acid_feed], &[&gas_final, &acid_out], "Glover")?;
        Ok(GloverResult {
            acid_mass_fraction: self.acid_mass_fraction(&acid_out),
            gas: gas_final,
            gas_temperature_k: t_out,
            acid: acid_out,
            water_evaporated_mol: evaporated,
            nitrosyl_denitrated_mol: 2.0 * (z + y),
            so2_converted_mol: z + 3.0 * u,
            heat_limited,
            vapour_limited: vapour_limited && !heat_limited,
            exit_water_saturation_ratio,
            acid_exit_temperature_k: t_acid,
            cooler_heat_j,
            heat_rejected_j,
            inlet_enthalpy_j,
            outlet_enthalpy_j,
            energy_residual_j: inlet_enthalpy_j - outlet_enthalpy_j - heat_rejected_j,
            warnings,
        })
    }

    pub(crate) fn acid_limit(&self) -> AcidLimit {
        AcidLimit {
            threshold: self.data.estimates.nitrous_vitriol_stability_mass_fraction,
            acid_kg: self.acid_molar_kg(),
            water_kg: self.water_molar_kg(),
        }
    }

    /// Split an inventory into the kinetic state and untouched other gases.
    pub(crate) fn chamber_state(
        &self,
        gas: &Mixture,
        liquid: &Mixture,
        extra_water: f64,
    ) -> Result<(ChamberState, Mixture), SulfuricError> {
        let sp = &self.species;
        let mut others = Mixture::new();
        for (s, n) in gas.amounts() {
            if ![
                &sp.so2,
                &sp.o2,
                &sp.no,
                &sp.no2,
                &sp.steam,
                &sp.so3,
                &sp.hno3_gas,
            ]
            .contains(&s)
            {
                set(&mut others, s, n.0)?;
            }
        }
        let hno3 = gas.amount(&sp.hno3_gas).0 + liquid.amount(&sp.hno3_liquid).0;
        let so3 = gas.amount(&sp.so3).0;
        let mut state = ChamberState {
            so2: gas.amount(&sp.so2).0,
            // 4 HNO3 -> 4 NO2 + 2 H2O + O2.
            o2: gas.amount(&sp.o2).0 + 0.25 * hno3,
            no: gas.amount(&sp.no).0,
            no2: gas.amount(&sp.no2).0 + hno3,
            water: gas.amount(&sp.steam).0 + liquid.amount(&sp.water).0 + extra_water + 0.5 * hno3,
            acid: liquid.amount(&sp.acid).0,
            nitrosyl: liquid.amount(&sp.nitrosyl).0,
            inert_gas: others.amounts().values().map(|n| n.0).sum(),
        };
        // SO3 + H2O -> H2SO4 (any SO3 present).
        let x = so3.min(state.water);
        state.water -= x;
        state.acid += x;
        if so3 > x {
            return Err(invalid("SO3 without water for hydration"));
        }
        Ok((state, others))
    }

    /// Plug-flow lead chamber at constant temperature and 1 atm. Amounts are
    /// flows (mol/s); the volume is in m3. `liquid` is an optional acid feed
    /// (H2SO4/H2O/NOHSO4 at 298.15 K) whose nitrous compounds are released if
    /// the acid is dilute.
    pub fn chamber(
        &self,
        gas: &Mixture,
        gas_temperature_k: f64,
        liquid: &Mixture,
        conditions: &ChamberConditions,
    ) -> Result<ChamberResult, SulfuricError> {
        let sp = &self.species;
        let c = conditions;
        all_gas(gas, "chamber gas")?;
        only(liquid, &self.liquid_acid_species(), "chamber liquid feed")?;
        if !(c.temperature_k.is_finite() && (273.15..=373.15).contains(&c.temperature_k)) {
            return Err(SulfuricError::OutsideRange(
                "chamber temperature must be 273.15-373.15 K".into(),
            ));
        }
        if !(c.volume_m3.is_finite() && c.volume_m3 >= 0.0)
            || !(c.steam_ratio.is_finite() && (0.0..=50.0).contains(&c.steam_ratio))
            || c.steps == 0
            || c.steps > 1_000_000
        {
            return Err(invalid(
                "chamber volume >= 0, steam ratio 0-50, steps 1-1e6",
            ));
        }
        if !(gas_temperature_k.is_finite() && gas_temperature_k >= 273.15) {
            return Err(invalid("chamber inlet gas temperature"));
        }
        let rate = self.data.no_oxidation.rate_constant(c.temperature_k)?;
        let so2_in = gas.amount(&sp.so2).0;
        let steam = (c.steam_ratio * so2_in - gas.amount(&sp.steam).0).max(0.0);
        let mut steam_feed = Mixture::new();
        set(&mut steam_feed, &sp.water, steam)?;
        let (mut state, others) = self.chamber_state(gas, liquid, steam)?;
        let limit = self.acid_limit();
        state.fast_step(&limit);
        let rt_p = Self::gas_constant() * c.temperature_k / ATMOSPHERE_PA;
        let residence_time_s = if state.dry_gas() > 0.0 {
            c.volume_m3 / (state.dry_gas() * rt_p)
        } else {
            0.0
        };
        let k = rate.k_m6_per_mol2_s;
        let stats = kinetics::integrate(&mut state, c.volume_m3, c.steps, &limit, 40, |s| {
            let q = s.dry_gas() * rt_p;
            if q <= 0.0 {
                return 0.0;
            }
            let no = s.no / q;
            let o2 = s.o2 / q;
            k * no * no * o2
        })?;
        // Empirical chemical loss (data `[nitrous_oxide]`): a fraction of the
        // SO2 oxidised here went by SO2 + 2 NO + H2O -> H2SO4 + N2O instead of
        // by O2. Relative to the integrated O2 path this is 2 NO -> N2O + 1/2 O2
        // (same acid and water). Limited by the NO present at the exit.
        let so2_oxidised = (so2_in - state.so2).max(0.0);
        let n2o = (self.data.nitrous_oxide.per_so2_oxidised() * so2_oxidised).min(0.5 * state.no);
        state.no -= 2.0 * n2o;
        state.o2 += 0.5 * n2o;
        let mut gas_out = others;
        set(&mut gas_out, &sp.so2, state.so2)?;
        set(&mut gas_out, &sp.o2, state.o2)?;
        set(&mut gas_out, &sp.no, state.no)?;
        set(&mut gas_out, &sp.no2, state.no2)?;
        add(&mut gas_out, &sp.n2o, n2o)?;
        let mut acid = Mixture::new();
        set(&mut acid, &sp.acid, state.acid)?;
        set(&mut acid, &sp.water, state.water)?;
        set(&mut acid, &sp.nitrosyl, state.nitrosyl)?;
        let steam_heat_j = steam
            * (self
                .thermal
                .state(&sp.steam, Temperature(373.15))
                .map_err(chemistry)?
                .h_j_per_mol
                - self
                    .thermal
                    .state(&sp.water, Temperature(REFERENCE_K))
                    .map_err(chemistry)?
                    .h_j_per_mol);
        let inlet_enthalpy_j = self.enthalpy_j(gas, gas_temperature_k)?
            + self.enthalpy_j(liquid, REFERENCE_K)?
            + self.enthalpy_j(&steam_feed, REFERENCE_K)?;
        let outlet_enthalpy_j =
            self.enthalpy_j(&gas_out, c.temperature_k)? + self.enthalpy_j(&acid, REFERENCE_K)?;
        let net = inlet_enthalpy_j + steam_heat_j - outlet_enthalpy_j;
        let heat_rejected_j = net.max(0.0);
        let external_heat_j = steam_heat_j + (-net).max(0.0);
        self.check_conservation(&[gas, liquid, &steam_feed], &[&gas_out, &acid], "chamber")?;
        let mut warnings = vec![
            "Model: gas-phase NO oxidation is rate limiting (IUPAC k(T), Atkinson et al. 2004); NO2 + SO2 + H2O assumed instantaneous; mist and wall-film reactions of real chambers are not modelled".into(),
            "Simplification: isothermal plug flow at 1 atm; all water counted as condensed acid (excluded from the gas volume); steam added at the inlet".into(),
            format!("Estimated acid-strength limit: {}", self.data.estimates.nitrous_vitriol_stability_note),
            "Boundary: chamber acid cooled to 298.15 K; NBS solution enthalpy; NOHSO4 enthalpy is an ESTIMATE".into(),
            format!("Empirical N2O loss: {}", self.data.nitrous_oxide.note),
        ];
        if state.nitrosyl > 0.0 {
            warnings.push("Water short: nitrosylsulfuric acid (chamber crystals) formed".into());
        }
        Ok(ChamberResult {
            acid_mass_fraction: self.acid_mass_fraction(&acid),
            gas: gas_out,
            acid,
            steam_feed,
            steam_heat_j,
            external_heat_j,
            heat_rejected_j,
            so2_in_mol: so2_in,
            so2_out_mol: state.so2,
            acid_formed_mol: state.acid - liquid.amount(&sp.acid).0,
            nitrosyl_formed_mol: (state.nitrosyl - liquid.amount(&sp.nitrosyl).0).max(0.0),
            n2o_formed_mol: n2o,
            residence_time_s,
            rate_constant_m6_per_mol2_s: k,
            regimes: stats.regimes.into_iter().collect(),
            profile: stats.profile,
            inlet_enthalpy_j,
            outlet_enthalpy_j,
            energy_residual_j: inlet_enthalpy_j + external_heat_j
                - outlet_enthalpy_j
                - heat_rejected_j,
            warnings,
        })
    }

    /// Transfer units of the absorber internals (CH1a estimates).
    pub fn absorber_transfer_units(
        &self,
        conditions: &NitrousAbsorberConditions,
    ) -> Result<f64, SulfuricError> {
        let e = &self.data.estimates;
        let ntu = match conditions.contactor {
            ContactorDesign::Packed { height_m } => {
                if !(height_m.is_finite() && (0.0..=30.0).contains(&height_m)) {
                    return Err(SulfuricError::OutsideRange(
                        "packed height must be 0-30 m".into(),
                    ));
                }
                height_m * e.absorber_ntu_per_metre_packing
            }
            ContactorDesign::SieveTray | ContactorDesign::BubbleCapTray => {
                if conditions.stages > 128 {
                    return Err(SulfuricError::OutsideRange("at most 128 trays".into()));
                }
                let per = if conditions.contactor == ContactorDesign::SieveTray {
                    e.absorber_ntu_per_sieve_tray
                } else {
                    e.absorber_ntu_per_bubble_cap_tray
                };
                f64::from(conditions.stages) * per
            }
        };
        Ok(ntu)
    }

    /// Gay-Lussac-type absorber: NO + NO2 + 2 H2SO4 -> 2 NOHSO4 + H2O for the
    /// N2O3-equivalent pairs and 2 NO2 + H2SO4 -> NOHSO4 + HNO3 for excess
    /// NO2, each with captured fraction 1 - exp(-NTU). Excess NO passes. The
    /// acid must exceed the estimated stability strength.
    pub fn absorb_nitrous(
        &self,
        gas: &Mixture,
        gas_temperature_k: f64,
        acid_feed: &Mixture,
        conditions: &NitrousAbsorberConditions,
    ) -> Result<AbsorberResult, SulfuricError> {
        let sp = &self.species;
        all_gas(gas, "absorber gas")?;
        only(acid_feed, &self.liquid_acid_species(), "absorber acid")?;
        let t = conditions.temperature_k;
        if !(t.is_finite() && (273.15..=373.15).contains(&t)) {
            return Err(SulfuricError::OutsideRange(
                "absorber temperature must be 273.15-373.15 K".into(),
            ));
        }
        let transfer_units = self.absorber_transfer_units(conditions)?;
        let capture_efficiency = -(-transfer_units).exp_m1();
        let threshold = self.data.estimates.nitrous_vitriol_stability_mass_fraction;
        let strength = self.acid_mass_fraction(acid_feed);
        let acid_too_weak = strength.is_none_or(|w| w < threshold);
        let no = gas.amount(&sp.no).0;
        let no2 = gas.amount(&sp.no2).0;
        let acid = acid_feed.amount(&sp.acid).0;
        // Capacity of the vitriol (estimate): N held <= cap x acid-feed mass.
        let n_kg = self.molar_mass_kg(&sp.n2)? / 2.0;
        let held = acid_feed.amount(&sp.nitrosyl).0 + acid_feed.amount(&sp.hno3_liquid).0;
        let feed_kg = acid_feed.total_mass(&self.elements).map_err(chemistry)?.0;
        let room = (self
            .data
            .estimates
            .absorber_max_vitriol_nitrogen_mass_fraction
            * feed_kg
            / n_kg
            - held)
            .max(0.0);
        let pairs = if acid_too_weak {
            0.0
        } else {
            (capture_efficiency * no.min(no2))
                .min(acid / 2.0)
                .min(room / 2.0)
        };
        // Excess NO2: 2 NO2 + H2SO4 -> NOHSO4 + HNO3 (dissolved), same NTU.
        let excess = if acid_too_weak {
            0.0
        } else {
            (capture_efficiency * (no2 - pairs) / 2.0)
                .min(acid - 2.0 * pairs)
                .min((room - 2.0 * pairs) / 2.0)
        }
        .max(0.0);
        let mut g = gas.clone();
        add(&mut g, &sp.no, -pairs)?;
        add(&mut g, &sp.no2, -pairs - 2.0 * excess)?;
        let mut vitriol = acid_feed.clone();
        add(&mut vitriol, &sp.acid, -2.0 * pairs - excess)?;
        add(&mut vitriol, &sp.nitrosyl, 2.0 * pairs + excess)?;
        add(&mut vitriol, &sp.water, pairs)?;
        add(&mut vitriol, &sp.hno3_liquid, excess)?;
        let inlet_enthalpy_j =
            self.enthalpy_j(gas, gas_temperature_k)? + self.enthalpy_j(acid_feed, REFERENCE_K)?;
        let outlet_enthalpy_j = self.enthalpy_j(&g, t)? + self.enthalpy_j(&vitriol, REFERENCE_K)?;
        let net = inlet_enthalpy_j - outlet_enthalpy_j;
        self.check_conservation(&[gas, acid_feed], &[&g, &vitriol], "absorber")?;
        let mut warnings = vec![
            format!("Estimated transfer units: {}", self.data.estimates.absorber_note),
            format!("Estimated capacity: {}", self.data.estimates.absorber_capacity_note),
            "Simplification: NO + NO2 pairs absorbed as NOHSO4, excess NO2 as NOHSO4 + HNO3, both with the same estimated transfer units; excess NO passes; no back-pressure; no NO oxidation inside the tower; dissolved NOHSO4/HNO3 without solution enthalpy (NOHSO4 H is an ESTIMATE)".into(),
        ];
        if acid_too_weak {
            warnings.push("Absorber acid weaker than the estimated stability strength: nitrous compounds are not retained".into());
        }
        let nitrogen_in_mol = no + no2;
        Ok(AbsorberResult {
            gas: g,
            gas_temperature_k: t,
            vitriol,
            transfer_units,
            capture_efficiency,
            nitrogen_in_mol,
            nitrogen_captured_mol: 2.0 * pairs + 2.0 * excess,
            recovery_fraction: if nitrogen_in_mol > 0.0 {
                (2.0 * pairs + 2.0 * excess) / nitrogen_in_mol
            } else {
                0.0
            },
            acid_too_weak,
            capacity_limited: !acid_too_weak
                && 2.0 * pairs + 2.0 * excess >= room * (1.0 - 1e-12)
                && room < no + no2,
            external_heat_j: (-net).max(0.0),
            heat_rejected_j: net.max(0.0),
            inlet_enthalpy_j,
            outlet_enthalpy_j,
            energy_residual_j: inlet_enthalpy_j + (-net).max(0.0)
                - outlet_enthalpy_j
                - net.max(0.0),
            warnings,
        })
    }
}
