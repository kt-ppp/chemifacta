//! PROC4: finite lime dissolution coupled to acid/base equilibrium and NH3
//! transfer; R1/R2 apparatus correlations and the R3 lime-free preheater.
//!
//! Henry data are inherited from M3a; stage efficiency and contact time are
//! uncalibrated equipment approximations, never research/knowledge bonuses.
//! All inventory boundaries are at 298.15 K except the steam vent. Recovered
//! NH3 is a gas delivery boundary to the downstream absorber: its absorption
//! heat and solvent inventory belong to that downstream operation.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    brine_data::BrineDatabase,
    element::ElementTable,
    high_temperature::HighTemperatureDatabase,
    mixture::Mixture,
    species::{Phase, Species},
    units::{AmountOfSubstance, Temperature},
};

mod column;
mod contactor;
mod lime;
mod preheater;
pub use contactor::{ContactorDesign, ContactorPerformance};
pub use lime::{
    LimeFlow, LimeModelQuality, LimeParticleBin, LimeParticleDistribution, LimeStageConditions,
    lime_solubility_mol_kg,
};
pub use preheater::{Preheated, PreheaterStage, ammonia_and_carbonate, lime_stoichiometric_mol};

const REFERENCE_K: f64 = 298.15;
/// Fixed demonstration apparatus properties, shared across lab/pilot/factory.
/// They are uncalibrated estimates, not player sliders or research bonuses.
pub const STRIPPER_STAGE_EFFICIENCY: f64 = 0.65;
pub const ABSORBER_STAGE_EFFICIENCY: f64 = 0.9;
/// Uncalibrated equipment time scale, not a measured NH3 rate constant.
pub const CONTACT_TIME_SCALE_S: f64 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbsorberConditions {
    /// None preserves the R1 apparatus and its serialized representation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contactor: Option<ContactorDesign>,
    pub temperature_k: f64,
    pub stages: u32,
    pub stage_efficiency: f64,
    /// Existing downstream solvent capacity, relative to feed solvent water.
    /// This is an operating envelope, NOT water silently added to inventory.
    pub water_ratio_kg_per_kg_feed_water: f64,
}
impl Default for AbsorberConditions {
    fn default() -> Self {
        Self {
            contactor: None,
            temperature_k: 298.15,
            stages: 2,
            stage_efficiency: ABSORBER_STAGE_EFFICIENCY,
            water_ratio_kg_per_kg_feed_water: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryConditions {
    /// PROC4: physical solid/liquid contact, independent of gas s/tray or s/m.
    #[serde(default)]
    pub lime_stage: LimeStageConditions,
    /// Physical internals, independent of research or knowledge state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contactor: Option<ContactorDesign>,
    /// Desired Ca(OH)2 / the stoichiometric lime of the liquor at the lime
    /// stage (`lime_stoichiometric_mol`: the lime that frees all ammonia and
    /// precipitates all carbonate; NH4+/2 for an NH4Cl solution). Actual
    /// finite lime limits use.
    pub lime_stoichiometric_ratio: f64,
    pub temperature_k: f64,
    pub stages: u32,
    pub stage_efficiency: f64,
    /// Total fresh steam across all stripping stages / initial solvent water.
    pub steam_ratio_kg_per_kg_water: f64,
    /// Tray seconds per stage; packing seconds per metre (known imposed time).
    /// Legacy/trays: eta*(1-exp(-time/300)); packing: HETP=HOG/approach.
    pub contact_time_s: f64,
    pub absorber: AbsorberConditions,
    /// R3: lime-free pre-heater trays above the lime section (0: none, the
    /// R1..PROC3 still). The vapour rising from the lime section passes
    /// through them; no extra steam. Not written when 0 (older saves).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub preheater_stages: u32,
}
fn is_zero(n: &u32) -> bool {
    *n == 0
}
impl Default for RecoveryConditions {
    fn default() -> Self {
        Self {
            lime_stage: LimeStageConditions::default(),
            contactor: None,
            lime_stoichiometric_ratio: 1.0,
            temperature_k: 353.15,
            stages: 2,
            stage_efficiency: STRIPPER_STAGE_EFFICIENCY,
            steam_ratio_kg_per_kg_water: 0.08,
            contact_time_s: 300.0,
            absorber: AbsorberConditions::default(),
            preheater_stages: 0,
        }
    }
}
impl RecoveryConditions {
    /// Demonstration of more stages/stronger operation, not an unlocked recipe
    /// or a guaranteed/calibrated recovery percentage.
    pub fn improved() -> Self {
        Self {
            lime_stage: LimeStageConditions::default(),
            contactor: None,
            lime_stoichiometric_ratio: 1.1,
            temperature_k: 373.15,
            stages: 32,
            stage_efficiency: STRIPPER_STAGE_EFFICIENCY,
            steam_ratio_kg_per_kg_water: 0.3,
            contact_time_s: 1800.0,
            absorber: AbsorberConditions {
                stages: 32,
                stage_efficiency: ABSORBER_STAGE_EFFICIENCY,
                ..AbsorberConditions::default()
            },
            preheater_stages: 0,
        }
    }
    pub fn validate(&self) -> Result<(), RecoveryError> {
        self.lime_stage.validate()?;
        let positive_range = |x: f64, lo: f64, hi: f64| x.is_finite() && (lo..=hi).contains(&x);
        require(
            positive_range(self.temperature_k, REFERENCE_K, 373.15)
                && positive_range(self.absorber.temperature_k, 273.15, 373.15),
            "stripper must be 298.15..373.15 K; absorber 273.15..373.15 K",
        )?;
        require(
            [self.stages, self.absorber.stages, self.preheater_stages]
                .into_iter()
                .all(|n| n <= 128),
            "stage count exceeds software limit 128",
        )?;
        require(
            [self.stage_efficiency, self.absorber.stage_efficiency]
                .into_iter()
                .all(|x| positive_range(x, 0.0, 1.0)),
            "stage efficiency must be 0..1",
        )?;
        require(
            [
                self.lime_stoichiometric_ratio,
                self.steam_ratio_kg_per_kg_water,
                self.contact_time_s,
                self.absorber.water_ratio_kg_per_kg_feed_water,
            ]
            .into_iter()
            .all(|x| x.is_finite() && x >= 0.0),
            "lime, steam, time and absorber water must be finite and nonnegative",
        )?;
        self.contactor_performance()?;
        self.absorber.contactor_performance()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecoveryResult {
    pub lime_model_quality: Option<LimeModelQuality>,
    pub recovery_fraction: f64,
    /// Stripped NH3 / initial NH4+ plus NH3(aq), before downstream losses.
    pub stripping_recovery_fraction: f64,
    pub recovered_nh3_mol: f64,
    /// NH4+ plus unstripped NH3(aq), as NH3-equivalent mol.
    pub residual_ammonia_mol: f64,
    pub vent_nh3_mol: f64,
    pub stripped_nh3_mol: f64,
    pub lime_required_mol: f64,
    /// All Ca(OH)2 that reacted, including that precipitated as calcite.
    pub lime_consumed_mol: f64,
    /// PROC3: dissolved carbonate precipitated as CaCO3 (0 in `Legacy`).
    pub carbonate_precipitated_mol: f64,
    /// R3: NH3 and CO2 driven off by the pre-heater (0 without one). The
    /// NH3 is included in `stripped_nh3_mol`; the CO2 leaves as CO2(g) in
    /// `recovered` (fully absorbed downstream, a simplification).
    pub preheater_nh3_mol: f64,
    pub preheater_co2_mol: f64,
    /// R3: dissolved carbonate of the liquor where the lime goes in.
    pub lime_stage_carbonate_mol: f64,
    pub preheater_stages: Vec<PreheaterStage>,
    pub steam_kg: f64,
    pub heat_required_j: f64,
    pub rejected_heat_j: f64,
    pub inlet_enthalpy_j: f64,
    pub outlet_enthalpy_j: f64,
    pub energy_residual_j: f64,
    pub residual: Mixture,
    pub recovered: Mixture,
    pub vent: Mixture,
    /// Explicit fresh H2O(l) at 298.15 K, converted to vent H2O(g).
    pub steam_feed: Mixture,
    pub vent_temperature_k: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Error)]
pub enum RecoveryError {
    #[error("unsupported ammonia recovery condition: {0}")]
    Invalid(&'static str),
    #[error("ammonia recovery chemistry: {0}")]
    Chemistry(String),
}
fn chemistry(e: impl std::fmt::Display) -> RecoveryError {
    RecoveryError::Chemistry(e.to_string())
}
fn require(ok: bool, message: &'static str) -> Result<(), RecoveryError> {
    if ok {
        Ok(())
    } else {
        Err(RecoveryError::Invalid(message))
    }
}

/// How the charged lime reacts with the still's feed (docs/core/PROC3.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LimeChemistry {
    /// Current stoichiometric dose/report basis. PROC4 applies the same
    /// finite solid/liquid physics regardless of this historical meter basis.
    #[default]
    CarbonateFirst,
    /// Older NH4+/2 meter/report basis. It does not reinstate instantaneous
    /// dissolution in a core recovery call; scalar legacy flowsheets retain
    /// their separate, explicitly prescribed recovery operation.
    Legacy,
}

#[derive(Debug, Clone)]
pub struct AmmoniaRecoveryModel {
    data: BrineDatabase,
    thermal: HighTemperatureDatabase,
    elements: ElementTable,
    lime: LimeChemistry,
    /// R3c: the pre-heater trays' efficiency of *equivalent internals*
    /// (None: the apparatus correlation, `preheater_stage_efficiency`).
    preheater_efficiency: Option<f64>,
    lime_kinetic_scales: [f64; 2],
}
impl AmmoniaRecoveryModel {
    pub fn builtin() -> Result<Self, RecoveryError> {
        use std::sync::OnceLock;
        static BUILTIN: OnceLock<
            Result<(BrineDatabase, HighTemperatureDatabase, ElementTable), String>,
        > = OnceLock::new();
        let (data, thermal, elements) = BUILTIN
            .get_or_init(|| {
                Ok((
                    BrineDatabase::builtin().map_err(|e| e.to_string())?,
                    HighTemperatureDatabase::builtin().map_err(|e| e.to_string())?,
                    ElementTable::builtin().map_err(|e| e.to_string())?,
                ))
            })
            .as_ref()
            .map_err(|e| RecoveryError::Chemistry(e.clone()))?
            .clone();
        Ok(Self {
            data,
            thermal,
            elements,
            lime: LimeChemistry::default(),
            preheater_efficiency: None,
            lime_kinetic_scales: [1.0; 2],
        })
    }
    /// The same finite model with a historical lime dose/report basis.
    pub fn with_lime_chemistry(mut self, lime: LimeChemistry) -> Self {
        self.lime = lime;
        self
    }
    /// Backend sensitivity study only. These true kinetic multipliers never
    /// enter player reports, recorded observations or serialized apparatus.
    pub fn with_lime_kinetic_scales(
        mut self,
        diffusion: f64,
        surface: f64,
    ) -> Result<Self, RecoveryError> {
        require(
            [diffusion, surface]
                .into_iter()
                .all(|x| x.is_finite() && x > 0.0),
            "invalid lime kinetic sensitivity",
        )?;
        self.lime_kinetic_scales = [diffusion, surface];
        Ok(self)
    }
    /// R3c (docs/core/R3c.md): the same model whose pre-heater trays have
    /// `efficiency` (0..1, the contact-time approach included) instead of
    /// the apparatus correlation. The *equivalent internals* of an estimate
    /// from the player's records (`chemifacta-industry`
    /// `solve_at_estimates`), never an apparatus: a built factory, the
    /// laboratory and the pilot always use the correlation (None).
    pub fn with_equivalent_preheater(
        mut self,
        efficiency: Option<f64>,
    ) -> Result<Self, RecoveryError> {
        require(
            efficiency.is_none_or(|e| e.is_finite() && (0.0..=1.0).contains(&e)),
            "equivalent pre-heater efficiency must be 0..1",
        )?;
        self.preheater_efficiency = efficiency;
        Ok(self)
    }
    pub fn lime_chemistry(&self) -> LimeChemistry {
        self.lime
    }

    /// Transactional finite-inventory operation at 1 atm. Feed must contain
    /// explicit liquid water, ionic NH4Cl and the actual Ca(OH)2(s) charge.
    /// Other species are carried through, provided reference enthalpy exists.
    /// No NH4+ acid/base re-equilibration or concentrated-brine gamma is inferred.
    pub fn recover(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
    ) -> Result<RecoveryResult, RecoveryError> {
        self.calculate(input, None, conditions, true, None)
    }

    /// R3 factory still: the mother liquor passes the pre-heater first; the
    /// lime milk (slaked lime and its water) joins it at the lime stage.
    /// The steam basis is the whole feed water, as in [`Self::recover`].
    pub fn recover_with_lime_milk(
        &self,
        liquor: &Mixture,
        lime_milk: &Mixture,
        conditions: &RecoveryConditions,
    ) -> Result<RecoveryResult, RecoveryError> {
        self.calculate(liquor, Some(lime_milk), conditions, true, None)
    }

    /// R3 / R3d: the pre-heater liquor in countercurrent contact with vapour from
    /// the lime still (using `conditions.lime_stoichiometric_ratio`).
    pub fn preheat(
        &self,
        liquor: &Mixture,
        conditions: &RecoveryConditions,
    ) -> Result<Preheated, RecoveryError> {
        self.preheat_with_lime_ratio(liquor, conditions.lime_stoichiometric_ratio, conditions)
    }

    /// R3d: coupled countercurrent pre-heater evaluation for an explicit lime
    /// stoichiometric ratio (used by the kiln limestone meter so its lime and
    /// milk water match the downstream countercurrent still).
    pub fn preheat_with_lime_ratio(
        &self,
        liquor: &Mixture,
        lime_ratio: f64,
        conditions: &RecoveryConditions,
    ) -> Result<Preheated, RecoveryError> {
        conditions.validate()?;
        require(
            lime_ratio.is_finite() && lime_ratio >= 0.0,
            "pre-heater lime ratio must be finite and nonnegative",
        )?;
        // Pure deterministic memoization of recent coupled pre-heater evaluations:
        // avoids re-solving identical mother-liquor feeds across flowsheet tear
        // iterations when only downstream kiln recycle changes.
        use std::cell::RefCell;
        type PreheatKey = (
            Mixture,
            LimeChemistry,
            u64,
            RecoveryConditions,
            Option<u64>,
            [u64; 2],
        );
        thread_local! {
            static PREHEAT_CACHE: RefCell<Vec<(PreheatKey, Preheated)>> = const { RefCell::new(Vec::new()) };
        }
        let key: PreheatKey = (
            liquor.clone(),
            self.lime,
            lime_ratio.to_bits(),
            *conditions,
            self.preheater_efficiency.map(f64::to_bits),
            self.lime_kinetic_scales.map(f64::to_bits),
        );
        if let Some(hit) = PREHEAT_CACHE.with(|c| {
            c.borrow()
                .iter()
                .find(|(k, _)| k == &key)
                .map(|(_, v)| v.clone())
        }) {
            return Ok(hit);
        }
        let res = self.preheat_with_lime_ratio_uncached(liquor, lime_ratio, conditions)?;
        PREHEAT_CACHE.with(|c| {
            let mut cache = c.borrow_mut();
            if cache.len() >= 16 {
                cache.remove(0);
            }
            cache.push((key, res.clone()));
        });
        Ok(res)
    }

    fn preheat_with_lime_ratio_uncached(
        &self,
        liquor: &Mixture,
        lime_ratio: f64,
        conditions: &RecoveryConditions,
    ) -> Result<Preheated, RecoveryError> {
        let stripper = conditions.contactor_performance()?;
        let pre_eta = self.resolve_preheater_efficiency(conditions)?;
        let water = Species::parse("H2O", Phase::Liquid, &self.elements).map_err(chemistry)?;
        let water_molar_mass = water
            .formula()
            .molar_mass(&self.elements)
            .map_err(chemistry)?
            .0;
        let inp_liq = self.extract_column_input(liquor, None, water_molar_mass)?;
        let active = still_active(conditions, &stripper)
            && conditions.steam_ratio_kg_per_kg_water > 0.0
            && conditions.preheater_stages > 0;
        if !active {
            let mut stages = Vec::with_capacity(conditions.preheater_stages as usize);
            for _ in 0..conditions.preheater_stages {
                stages.push(PreheaterStage {
                    carbonate_mol: inp_liq.c_in,
                    ammonia_mol: inp_liq.n_in,
                    stripped_nh3_mol: 0.0,
                    stripped_co2_mol: 0.0,
                });
            }
            let out_liq = self.build_speciated_mixture(
                liquor,
                inp_liq.n_in,
                inp_liq.c_in,
                inp_liq.ca_aq_in,
                inp_liq.strong_liq_in,
                inp_liq.oxygen_liq_in,
                None,
                None,
                conditions.temperature_k,
                water_molar_mass,
            )?;
            return Ok(Preheated {
                liquor: out_liq,
                stripped_nh3_mol: 0.0,
                stripped_co2_mol: 0.0,
                stages,
                carrier_mol: 0.0,
                stage_efficiency: pre_eta,
            });
        }
        let lime_species =
            Species::parse("Ca(OH)2", Phase::Solid, &self.elements).map_err(chemistry)?;
        let ammonium = Species::parse("NH4+", Phase::Aqueous, &self.elements).map_err(chemistry)?;
        let stoichiometric = |m: &Mixture| -> Result<f64, RecoveryError> {
            match self.lime {
                LimeChemistry::Legacy => Ok(0.5 * m.amount(&ammonium).0),
                LimeChemistry::CarbonateFirst => lime_stoichiometric_mol(m, &self.elements),
            }
        };
        let mut demand = lime_ratio * stoichiometric(liquor)?;
        let mut prev: Option<(f64, f64)> = None;
        let mut warm = (None, None);
        let mut last_pre = None;
        for _ in 0..10 {
            let milk_water_kg = conditions.lime_stage.milk_water_kg(demand);
            let mut milk = Mixture::new();
            if demand > 0.0 {
                milk.set_amount(lime_species.clone(), AmountOfSubstance(demand))
                    .map_err(chemistry)?;
            }
            if milk_water_kg > 0.0 {
                milk.set_amount(
                    water.clone(),
                    AmountOfSubstance(milk_water_kg / water_molar_mass),
                )
                .map_err(chemistry)?;
            }
            let col_inp = self.extract_column_input(liquor, Some(&milk), water_molar_mass)?;
            let out = self.solve_with_contactor_warm(
                &col_inp,
                conditions,
                &stripper,
                pre_eta,
                true,
                Some(&mut warm),
            )?;
            let pre_liq = self.build_speciated_mixture(
                liquor,
                out.pre_n,
                out.pre_c,
                col_inp.ca_aq_in,
                col_inp.strong_liq_in,
                out.pre_ox,
                None,
                None,
                conditions.temperature_k,
                water_molar_mass,
            )?;
            let next_demand = lime_ratio * stoichiometric(&pre_liq)?;
            let res = next_demand - demand;
            last_pre = Some((out, pre_liq));
            if res.abs() <= 1e-10 * (1.0 + next_demand) {
                break;
            }
            let next_guess = if let Some((pd, pr)) = prev
                && (res - pr).abs() > 1e-15 * (1.0 + res.abs())
            {
                let sec = demand - res * (demand - pd) / (res - pr);
                let lo = 0.25 * demand.min(next_demand).max(0.0);
                let hi = 2.0 * demand.max(next_demand) + 1e-12;
                if sec.is_finite() && sec > lo && sec < hi {
                    sec
                } else {
                    next_demand
                }
            } else {
                next_demand
            };
            prev = Some((demand, res));
            demand = next_guess;
        }
        let (out, pre_liq) = last_pre.expect("coupled preheat iterations >= 1");
        Ok(Preheated {
            liquor: pre_liq,
            stripped_nh3_mol: out.preheater_nh3_mol,
            stripped_co2_mol: out.preheater_co2_mol,
            stages: out.preheater_stages,
            carrier_mol: out.g_bot_mol,
            stage_efficiency: pre_eta,
        })
    }

    fn resolve_preheater_efficiency(
        &self,
        conditions: &RecoveryConditions,
    ) -> Result<f64, RecoveryError> {
        match self.preheater_efficiency {
            Some(efficiency) => Ok(efficiency),
            None => conditions.preheater_stage_efficiency(),
        }
    }

    fn extract_column_input(
        &self,
        liquor: &Mixture,
        milk: Option<&Mixture>,
        water_molar_mass: f64,
    ) -> Result<column::ColumnInput, RecoveryError> {
        let sp = preheater::Species7::new(&self.elements)?;
        let ca = Species::parse("Ca^2+", Phase::Aqueous, &self.elements).map_err(chemistry)?;
        let lime = Species::parse("Ca(OH)2", Phase::Solid, &self.elements).map_err(chemistry)?;
        let calcite = Species::parse("CaCO3", Phase::Solid, &self.elements).map_err(chemistry)?;
        let strong_of = |m: &Mixture| -> f64 {
            m.amounts()
                .iter()
                .filter(|(s, _)| s.phase() == Phase::Aqueous && !sp.acid_base(s) && *s != &ca)
                .map(|(s, a)| f64::from(s.formula().charge_number()) * a.0)
                .sum()
        };
        let n = |m: &Mixture, s: &Species| m.amount(s).0;
        let ox_of = |m: &Mixture| -> f64 {
            n(m, &sp.water)
                + 3.0 * (n(m, &sp.bicarbonate) + n(m, &sp.carbonate))
                + 2.0 * n(m, &sp.co2)
                + n(m, &sp.hydroxide)
        };
        let mut solid_lime_in = n(liquor, &lime);
        let mut solid_calcite_in = n(liquor, &calcite);
        let (
            mut milk_water_mol,
            mut milk_n_in,
            mut milk_c_in,
            mut milk_ca_in,
            mut milk_strong_in,
            mut milk_oxygen_in,
        ) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        if let Some(m) = milk {
            solid_lime_in += n(m, &lime);
            solid_calcite_in += n(m, &calcite);
            milk_water_mol = n(m, &sp.water);
            milk_n_in = n(m, &sp.ammonium) + n(m, &sp.ammonia);
            milk_c_in = n(m, &sp.co2) + n(m, &sp.bicarbonate) + n(m, &sp.carbonate);
            milk_ca_in = n(m, &ca);
            milk_strong_in = strong_of(m);
            milk_oxygen_in = 3.0 * (n(m, &sp.bicarbonate) + n(m, &sp.carbonate))
                + 2.0 * n(m, &sp.co2)
                + n(m, &sp.hydroxide);
        }
        let water_liq_kg = n(liquor, &sp.water) * water_molar_mass;
        Ok(column::ColumnInput {
            n_in: n(liquor, &sp.ammonium) + n(liquor, &sp.ammonia),
            c_in: n(liquor, &sp.co2) + n(liquor, &sp.bicarbonate) + n(liquor, &sp.carbonate),
            ca_aq_in: n(liquor, &ca),
            oxygen_liq_in: ox_of(liquor),
            strong_liq_in: strong_of(liquor),
            water_liq_kg,
            solid_lime_in,
            solid_calcite_in,
            milk_water_mol,
            milk_c_in,
            milk_n_in,
            milk_ca_in,
            milk_strong_in,
            milk_oxygen_in,
            water_molar_kg: water_molar_mass,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn build_speciated_mixture(
        &self,
        base: &Mixture,
        n_tot: f64,
        c_tot: f64,
        ca_aq: f64,
        strong_spectator: f64,
        ox_tot: f64,
        solid_lime: Option<f64>,
        solid_calcite: Option<f64>,
        t_k: f64,
        water_molar_mass: f64,
    ) -> Result<Mixture, RecoveryError> {
        let sp = preheater::Species7::new(&self.elements)?;
        let k = preheater::Constants::at(&self.data, t_k)?;
        let spec = preheater::speciate_liquor(
            n_tot,
            c_tot,
            strong_spectator + 2.0 * ca_aq,
            ox_tot,
            &k,
            water_molar_mass,
        )?;
        let mut out = base.clone();
        for (species, mol) in [
            (&sp.water, spec.water),
            (&sp.ammonium, spec.ammonium),
            (&sp.ammonia, spec.ammonia),
            (&sp.co2, spec.co2),
            (&sp.bicarbonate, spec.bicarb),
            (&sp.carbonate, spec.carbonate),
            (&sp.hydrogen, spec.hydrogen),
            (&sp.hydroxide, spec.hydroxide),
        ] {
            out.set_amount(species.clone(), AmountOfSubstance(mol.max(0.0)))
                .map_err(chemistry)?;
        }
        let ca = Species::parse("Ca^2+", Phase::Aqueous, &self.elements).map_err(chemistry)?;
        if ca_aq > 0.0 || base.amount(&ca).0 > 0.0 {
            out.set_amount(ca, AmountOfSubstance(ca_aq.max(0.0)))
                .map_err(chemistry)?;
        }
        if let Some(lime_mol) = solid_lime {
            let lime =
                Species::parse("Ca(OH)2", Phase::Solid, &self.elements).map_err(chemistry)?;
            out.set_amount(lime, AmountOfSubstance(lime_mol.max(0.0)))
                .map_err(chemistry)?;
        }
        if let Some(calcite_mol) = solid_calcite {
            let calcite =
                Species::parse("CaCO3", Phase::Solid, &self.elements).map_err(chemistry)?;
            out.set_amount(calcite, AmountOfSubstance(calcite_mol.max(0.0)))
                .map_err(chemistry)?;
        }
        Ok(out)
    }

    fn solve_with_contactor(
        &self,
        col_inp: &column::ColumnInput,
        conditions: &RecoveryConditions,
        stripper: &ContactorPerformance,
        pre_eta: f64,
        has_dissolution: bool,
    ) -> Result<column::ColumnOutput, RecoveryError> {
        self.solve_with_contactor_warm(
            col_inp,
            conditions,
            stripper,
            pre_eta,
            has_dissolution,
            None,
        )
    }

    fn solve_with_contactor_warm(
        &self,
        col_inp: &column::ColumnInput,
        conditions: &RecoveryConditions,
        stripper: &ContactorPerformance,
        pre_eta: f64,
        has_dissolution: bool,
        warm: Option<&mut (
            Option<column::ColumnWarmStart>,
            Option<column::ColumnWarmStart>,
        )>,
    ) -> Result<column::ColumnOutput, RecoveryError> {
        let total_water_kg = col_inp.water_liq_kg + col_inp.milk_water_mol * col_inp.water_molar_kg;
        let active = still_active(conditions, stripper);
        let g_top_target_mol = if active {
            total_water_kg * conditions.steam_ratio_kg_per_kg_water / col_inp.water_molar_kg
        } else {
            0.0
        };
        require(g_top_target_mol.is_finite(), "steam overflow")?;
        if !has_dissolution || stripper.hetp_m.is_none() {
            let contact_approach = -(-conditions.contact_time_s / CONTACT_TIME_SCALE_S).exp_m1();
            let stripping_eta = if has_dissolution {
                stripper.stage_efficiency * contact_approach
            } else {
                0.0
            };
            let spec = column::ColumnSpec {
                preheater_stages: conditions.preheater_stages,
                stripping_stages: if has_dissolution {
                    conditions.stages
                } else {
                    0
                },
                preheater_eta: pre_eta,
                stripping_eta,
                temperature_k: conditions.temperature_k,
                g_top_target_mol,
                has_dissolution,
                lime_stage: conditions.lime_stage,
                lime_kinetic_scales: self.lime_kinetic_scales,
            };
            return column::solve_column(
                &self.data,
                &self.thermal,
                &self.elements,
                col_inp,
                &spec,
                warm.map(|w| &mut w.0),
            );
        }
        // R2 Packed tower: continuous linear interpolation across integer HETP stages.
        let low = stripper.equivalent_stages.floor() as u32;
        let frac = stripper.equivalent_stages - f64::from(low);
        let solve_n = |n_stages: u32,
                       slot: Option<&mut Option<column::ColumnWarmStart>>|
         -> Result<column::ColumnOutput, RecoveryError> {
            let spec = column::ColumnSpec {
                preheater_stages: conditions.preheater_stages,
                stripping_stages: n_stages,
                preheater_eta: pre_eta,
                stripping_eta: 1.0,
                temperature_k: conditions.temperature_k,
                g_top_target_mol,
                has_dissolution: true,
                lime_stage: conditions.lime_stage,
                lime_kinetic_scales: self.lime_kinetic_scales,
            };
            column::solve_column(
                &self.data,
                &self.thermal,
                &self.elements,
                col_inp,
                &spec,
                slot,
            )
        };
        let (slot_a, slot_b) = match warm {
            Some(pair) => (Some(&mut pair.0), Some(&mut pair.1)),
            None => (None, None),
        };
        let a = solve_n(low, slot_a)?;
        if frac == 0.0 {
            return Ok(a);
        }
        let b = solve_n(low + 1, slot_b)?;
        Ok(lerp_column_output(a, b, frac))
    }

    /// R3 / R3d laboratory "石灰を入れずに蒸留する": `preheater_stages` lime-free
    /// countercurrent stages with net top steam `steam ratio x liquor water`
    /// (total boiler steam = `G_top + condensation`). All driven-off NH3 and CO2
    /// are delivered in `recovered` (to the caller's acid trap and gas wash).
    pub fn strip_without_lime(
        &self,
        liquor: &Mixture,
        conditions: &RecoveryConditions,
    ) -> Result<RecoveryResult, RecoveryError> {
        conditions.validate()?;
        require(
            conditions.preheater_stages > 0,
            "lime-free distillation needs at least one stage",
        )?;
        let species = |f, phase| Species::parse(f, phase, &self.elements).map_err(chemistry);
        let water = species("H2O", Phase::Liquid)?;
        let steam = species("H2O", Phase::Gas)?;
        let gas = species("NH3", Phase::Gas)?;
        let co2_gas = species("CO2", Phase::Gas)?;
        let lime = species("Ca(OH)2", Phase::Solid)?;
        require(
            liquor.amount(&lime).0 == 0.0,
            "lime-free distillation: the flask holds lime",
        )?;
        require(
            liquor.amount(&gas).0 == 0.0 && liquor.amount(&co2_gas).0 == 0.0,
            "feed gases must be separated first",
        )?;
        require(
            liquor.total_charge().map_err(chemistry)?.0.abs() < 1e-7,
            "feed must be charge neutral",
        )?;
        let (total_ammonia, _) = ammonia_and_carbonate(liquor, &self.elements)?;
        let stripper = conditions.contactor_performance()?;
        let pre_eta = self.resolve_preheater_efficiency(conditions)?;
        let water_molar_mass = water
            .formula()
            .molar_mass(&self.elements)
            .map_err(chemistry)?
            .0;
        let col_inp = self.extract_column_input(liquor, None, water_molar_mass)?;
        require(
            col_inp.water_liq_kg.is_finite() && col_inp.water_liq_kg > 0.0,
            "pre-heater needs liquid water",
        )?;
        let out = self.solve_with_contactor(&col_inp, conditions, &stripper, pre_eta, false)?;
        let residual = self.build_speciated_mixture(
            liquor,
            out.bot_n,
            out.bot_c,
            col_inp.ca_aq_in,
            col_inp.strong_liq_in,
            out.bot_ox,
            None,
            None,
            conditions.temperature_k,
            water_molar_mass,
        )?;
        let mut recovered = Mixture::new();
        recovered
            .set_amount(gas, AmountOfSubstance(out.top_nh3_mol))
            .map_err(chemistry)?;
        recovered
            .set_amount(co2_gas, AmountOfSubstance(out.top_co2_mol))
            .map_err(chemistry)?;
        let mut vent = Mixture::new();
        vent.set_amount(steam, AmountOfSubstance(out.g_top_mol))
            .map_err(chemistry)?;
        let mut steam_feed = Mixture::new();
        steam_feed
            .set_amount(water, AmountOfSubstance(out.g_bot_mol))
            .map_err(chemistry)?;
        let inlet_enthalpy_j =
            self.enthalpy(liquor, REFERENCE_K)? + self.enthalpy(&steam_feed, REFERENCE_K)?;
        let outlet_enthalpy_j = self.enthalpy(&residual, REFERENCE_K)?
            + self.enthalpy(&recovered, REFERENCE_K)?
            + self.enthalpy(&vent, out.t_top_k)?;
        let net_heating = outlet_enthalpy_j - inlet_enthalpy_j;
        let rejected_heat_j = (out.steam_boiler_j - net_heating).max(0.0);
        let heat_required_j = net_heating + rejected_heat_j;
        let energy_residual_j =
            inlet_enthalpy_j + heat_required_j - outlet_enthalpy_j - rejected_heat_j;
        require(
            [heat_required_j, rejected_heat_j, energy_residual_j]
                .into_iter()
                .all(f64::is_finite),
            "nonfinite lime-free distillation result",
        )?;
        let (residual_ammonia_mol, lime_stage_carbonate_mol) =
            ammonia_and_carbonate(&residual, &self.elements)?;
        let fraction = if total_ammonia > 0.0 {
            out.top_nh3_mol / total_ammonia
        } else {
            0.0
        };
        let mut warnings = vec![
            R3D_WARNING.into(),
            PREHEATER_WARNING.into(),
            "Estimated partial thermal duty: boiler steam generation less condensation integration and downstream effluent/product cooling to 298.15 K; missing solute Cp/excess H not supplied".into(),
            "Analytical stripping mode: all driven-off NH3 and CO2 delivered downstream (acid trap, gas wash); no acid inventory or absorption heat supplied by core".into(),
        ];
        for id in [
            "henry_nh3",
            "henry_co2",
            "ka_ammonium",
            "ka_carbonic_1",
            "ka_carbonic_2",
            "kw",
        ] {
            for w in self.data.warnings(id).map_err(chemistry)? {
                warnings.push(format!("{id}: {w:?}"));
            }
        }
        Ok(RecoveryResult {
            lime_model_quality: None,
            recovery_fraction: fraction,
            stripping_recovery_fraction: fraction,
            recovered_nh3_mol: out.top_nh3_mol,
            residual_ammonia_mol,
            vent_nh3_mol: 0.0,
            stripped_nh3_mol: out.top_nh3_mol,
            lime_required_mol: 0.0,
            lime_consumed_mol: 0.0,
            carbonate_precipitated_mol: 0.0,
            preheater_nh3_mol: out.preheater_nh3_mol,
            preheater_co2_mol: out.preheater_co2_mol,
            lime_stage_carbonate_mol,
            preheater_stages: out.preheater_stages,
            steam_kg: out.g_bot_mol * water_molar_mass,
            heat_required_j,
            rejected_heat_j,
            inlet_enthalpy_j,
            outlet_enthalpy_j,
            energy_residual_j,
            residual,
            recovered,
            vent,
            steam_feed,
            vent_temperature_k: out.t_top_k,
            warnings,
        })
    }

    /// Same stripping calculation, with all stripped NH3 delivered to a
    /// downstream quantitative analytical trap. The caller MUST provide and
    /// react finite acid; this method does not create an acid reservoir.
    /// Neutral-water absorber conditions do not affect this result.
    pub fn strip(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
    ) -> Result<RecoveryResult, RecoveryError> {
        self.calculate(input, None, conditions, false, None)
    }

    /// Inversion kernel: candidate efficiency is supplied by the caller, not
    /// read from the apparatus correlation. Intended for measured-data fitting.
    pub fn strip_with_efficiency(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
        efficiency: f64,
    ) -> Result<RecoveryResult, RecoveryError> {
        require(
            efficiency.is_finite() && (0.0..=1.0).contains(&efficiency),
            "candidate efficiency must be 0..1",
        )?;
        require(
            !matches!(conditions.contactor, Some(ContactorDesign::Packed { .. })),
            "use candidate HETP for packing",
        )?;
        self.calculate(
            input,
            None,
            conditions,
            false,
            Some(ContactorPerformance {
                stage_efficiency: efficiency,
                equivalent_stages: f64::from(conditions.stages) * efficiency,
                hetp_m: None,
            }),
        )
    }
    /// Inversion kernel with candidate HETP, independent of the true HETP.
    pub fn strip_with_hetp(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
        hetp_m: f64,
    ) -> Result<RecoveryResult, RecoveryError> {
        let Some(ContactorDesign::Packed { height_m }) = conditions.contactor else {
            return Err(RecoveryError::Invalid("candidate HETP requires packing"));
        };
        require(
            hetp_m.is_finite() && hetp_m > 0.0 && height_m / hetp_m <= 4096.0,
            "candidate HETP outside numerical envelope",
        )?;
        self.calculate(
            input,
            None,
            conditions,
            false,
            Some(ContactorPerformance {
                stage_efficiency: 1.0,
                equivalent_stages: height_m / hetp_m,
                hetp_m: Some(hetp_m),
            }),
        )
    }

    fn calculate(
        &self,
        input: &Mixture,
        lime_milk: Option<&Mixture>,
        conditions: &RecoveryConditions,
        include_absorber: bool,
        fitted: Option<ContactorPerformance>,
    ) -> Result<RecoveryResult, RecoveryError> {
        conditions.validate()?;
        let preheating = conditions.preheater_stages > 0;
        require(
            !preheating || (fitted.is_none() && self.lime == LimeChemistry::CarbonateFirst),
            "the pre-heater needs PROC3 lime chemistry and the apparatus correlations",
        )?;
        require(
            lime_milk.is_none() || preheating,
            "a separate lime milk joins the liquor after a pre-heater",
        )?;
        // R3: the still's whole feed (liquor and lime milk).
        let liquor_in = input;
        let combined;
        let feed: &Mixture = match lime_milk {
            None => input,
            Some(milk) => {
                let mut sum = input.clone();
                for (s, n) in milk.amounts() {
                    sum.set_amount(s.clone(), AmountOfSubstance(sum.amount(s).0 + n.0))
                        .map_err(chemistry)?;
                }
                combined = sum;
                &combined
            }
        };
        let input = feed;
        let species = |f, phase| Species::parse(f, phase, &self.elements).map_err(chemistry);
        let water = species("H2O", Phase::Liquid)?;
        let steam = species("H2O", Phase::Gas)?;
        let ammonium = species("NH4+", Phase::Aqueous)?;
        let ammonia = species("NH3", Phase::Aqueous)?;
        let gas = species("NH3", Phase::Gas)?;
        let co2_gas = species("CO2", Phase::Gas)?;
        let water_molar_mass = water
            .formula()
            .molar_mass(&self.elements)
            .map_err(chemistry)?
            .0;
        let water_kg = input.amount(&water).0 * water_molar_mass;
        require(
            water_kg.is_finite() && water_kg > 0.0,
            "finite liquid solvent water required",
        )?;
        require(
            input.amount(&gas).0 == 0.0,
            "feed gaseous NH3 must be separated first",
        )?;
        require(
            input.total_charge().map_err(chemistry)?.0.abs() < 1e-7,
            "feed must be charge neutral",
        )?;
        let total_ammonia = input.amount(&ammonium).0 + input.amount(&ammonia).0;
        let stripper = fitted.unwrap_or(conditions.contactor_performance()?);
        let pre_eta = self.resolve_preheater_efficiency(conditions)?;
        let col_inp = self.extract_column_input(liquor_in, lime_milk, water_molar_mass)?;
        let out = self.solve_with_contactor(&col_inp, conditions, &stripper, pre_eta, true)?;
        let pre_liq_stage = self.build_speciated_mixture(
            liquor_in,
            out.pre_n,
            out.pre_c,
            col_inp.ca_aq_in,
            col_inp.strong_liq_in,
            out.pre_ox,
            None,
            None,
            conditions.temperature_k,
            water_molar_mass,
        )?;
        let pre_nh4 = pre_liq_stage.amount(&ammonium).0;
        let lime_stage_carbonate_mol = out.pre_c + col_inp.milk_c_in;
        // R3c.1: the stated ratio's lime over the liquor's stoichiometric
        // lime (the legacy rule of older saves: over NH4+/2).
        let lime_required_mol = match self.lime {
            LimeChemistry::Legacy => 0.5 * pre_nh4 * conditions.lime_stoichiometric_ratio,
            LimeChemistry::CarbonateFirst => {
                lime_stoichiometric_mol(&pre_liq_stage, &self.elements)?
                    * conditions.lime_stoichiometric_ratio
            }
        };
        require(lime_required_mol.is_finite(), "lime demand overflow")?;
        let absorber = conditions.absorber.contactor_performance()?;
        let residual = self.build_speciated_mixture(
            input,
            out.bot_n,
            out.bot_c,
            out.bot_ca,
            col_inp.strong_liq_in + col_inp.milk_strong_in,
            out.bot_ox,
            Some(out.unreacted_lime_mol),
            Some(col_inp.solid_calcite_in + out.precipitated_calcite_mol),
            conditions.temperature_k,
            water_molar_mass,
        )?;
        let electrolyte = input
            .amounts()
            .iter()
            .any(|(s, a)| s.phase() == Phase::Aqueous && a.0 > 1e-10);
        let lime_model_quality = Some(if electrolyte {
            LimeModelQuality::UnvalidatedElectrolyteExtrapolation
        } else {
            LimeModelQuality::PureWaterReferenceEstimate
        });
        let lime_consumed_mol = out.consumed_lime_mol;
        let carbonate_precipitated_mol = out.precipitated_calcite_mol;
        let preheater_nh3_mol = if preheating {
            out.preheater_nh3_mol
        } else {
            0.0
        };
        let preheater_co2_mol = if preheating {
            out.preheater_co2_mol
        } else {
            0.0
        };
        let stripped = out.top_nh3_mol;
        // R3d: absorber receives post-condensation vapor G_top leaving the top
        // of the still (Coordinator decision 3).
        let steam_top_mol = out.g_top_mol;
        let steam_bot_mol = out.g_bot_mol;
        let steam_kg = steam_bot_mol * water_molar_mass;
        let absorber_h = self
            .data
            .henry_mol_kg_atm("nh3", Temperature(conditions.absorber.temperature_k))
            .map_err(chemistry)?;
        let mut uncaptured = if include_absorber { stripped } else { 0.0 };
        if include_absorber {
            // Fixed TOTAL downstream solvent; fractional stage surrogate
            // interpolates adjacent full finite-inventory solutions.
            let capacity_total =
                absorber_h * water_kg * conditions.absorber.water_ratio_kg_per_kg_feed_water;
            require(capacity_total.is_finite(), "absorber capacity overflow")?;
            uncaptured =
                contactor::fractional_stages(conditions.absorber.stages, &absorber, |stages| {
                    if stages == 0 {
                        return uncaptured;
                    }
                    let capacity = capacity_total / f64::from(stages);
                    let mut uncaptured = uncaptured;
                    for _ in 0..stages {
                        let b = steam_top_mol + capacity - uncaptured;
                        let root = b.hypot(2.0 * uncaptured.sqrt() * steam_top_mol.sqrt());
                        let gas_remaining = if b >= 0.0 {
                            if root + b == 0.0 {
                                0.0
                            } else {
                                uncaptured * (2.0 * steam_top_mol / (root + b))
                            }
                        } else {
                            0.5 * (root - b)
                        };
                        uncaptured -=
                            absorber.stage_efficiency * (uncaptured - gas_remaining).max(0.0);
                    }
                    uncaptured
                });
        }
        let recovered_nh3_mol = stripped - uncaptured;
        let mut recovered = Mixture::new();
        recovered
            .set_amount(gas.clone(), AmountOfSubstance(recovered_nh3_mol))
            .map_err(chemistry)?;
        if preheating {
            // Simplification: the absorber and carbonating tower take up all
            // of the pre-heater's CO2 (like every CO2 stream of the works).
            recovered
                .set_amount(co2_gas.clone(), AmountOfSubstance(preheater_co2_mol))
                .map_err(chemistry)?;
        }
        let mut vent = Mixture::new();
        vent.set_amount(gas, AmountOfSubstance(uncaptured))
            .map_err(chemistry)?;
        vent.set_amount(steam, AmountOfSubstance(steam_top_mol))
            .map_err(chemistry)?;
        let extra_co2_mol = (out.top_co2_mol - preheater_co2_mol).max(0.0);
        if extra_co2_mol > 0.0 {
            vent.set_amount(co2_gas, AmountOfSubstance(extra_co2_mol))
                .map_err(chemistry)?;
        }
        let mut steam_feed = Mixture::new();
        steam_feed
            .set_amount(water, AmountOfSubstance(steam_bot_mol))
            .map_err(chemistry)?;
        let inlet_enthalpy_j =
            self.enthalpy(input, REFERENCE_K)? + self.enthalpy(&steam_feed, REFERENCE_K)?;
        let outlet_enthalpy_j = self.enthalpy(&residual, REFERENCE_K)?
            + self.enthalpy(&recovered, REFERENCE_K)?
            + self.enthalpy(&vent, out.t_top_k)?;
        let net_heating = outlet_enthalpy_j - inlet_enthalpy_j;
        let rejected_heat_j = (out.steam_boiler_j - net_heating).max(0.0);
        let heat_required_j = net_heating + rejected_heat_j;
        let energy_residual_j =
            inlet_enthalpy_j + heat_required_j - outlet_enthalpy_j - rejected_heat_j;
        let remaining = residual.amount(&ammonia).0;
        require(
            [
                heat_required_j,
                rejected_heat_j,
                energy_residual_j,
                recovered_nh3_mol,
                remaining,
            ]
            .into_iter()
            .all(f64::is_finite),
            "nonfinite recovery result",
        )?;
        let mut warnings = vec![
            R3D_WARNING.into(),
            "PROC4: finite particle population and mixed-tank/batch dissolution (3 CSTRs / 64 batch steps before countercurrent stripping), acid-base equilibrium, irreversible carbonate precipitation; apparent concentration K_app=4*s_pure_water^3, NOT thermodynamic Ksp; ideal concentrations, no CaOH+ or reactive-film enhancement, no slow CaCO3 + NH4Cl reaction".into(),
            "PROC4: kinetic defaults are provisional; electrolyte/brine extrapolation is unvalidated; no physical-rate coefficient is inferred from a recovery observation".into(),
            "Simplification: ideal-gas vapor-liquid stage column at 1 atm, gamma_NH3=1, local equilibrium CO2 dehydration; pure-water Antoine vapor pressure (no Raoult salt elevation)".into(),
            "Simplification: stage efficiency and 300 s contact-time scale are uncalibrated equipment parameters; not measured kinetic constants".into(),
            "Simplification: absorber conditions predict downstream capture loss on post-condensation top steam G_top; captured NH3 is delivered as gas, solvent inventory and absorption heat are accounted downstream".into(),
            "Estimated partial thermal duty: boiler steam generation less internal feed-warming condensation heat integration and downstream effluent/product cooling to 298.15 K; missing solute Cp/excess H not supplied".into(),
            "M3a Henry source: pinned USGS PHREEQC phreeqc.dat NH3(g), lines 1248..1253; M12a H: existing NBS/NIST data; independent evaluations are not one consistent Gibbs dataset".into(),
        ];
        if conditions.contactor.is_some() || conditions.absorber.contactor.is_some() {
            warnings.push("R2 engineering estimate: AIChE-1958 tray NTU / Onda-1968 packing correlations at nominal scaled loading; pure-water transport proxies, geometry and HTU-to-HETP conversion are estimates, not calibrated ammonia/brine equipment data".into());
        }
        if !include_absorber {
            warnings.push("Analytical stripping mode: all stripped NH3 delivered to finite acid trap downstream; neutral-water absorber loss bypassed, no acid inventory or acid reaction heat supplied by core".into());
        }
        if preheating {
            warnings.push(PREHEATER_WARNING.into());
        }
        for w in self.data.warnings("henry_nh3").map_err(chemistry)? {
            warnings.push(format!("henry_nh3: {w:?}"));
        }
        Ok(RecoveryResult {
            lime_model_quality,
            recovery_fraction: if total_ammonia > 0.0 {
                recovered_nh3_mol / total_ammonia
            } else {
                0.0
            },
            stripping_recovery_fraction: if total_ammonia > 0.0 {
                stripped / total_ammonia
            } else {
                0.0
            },
            recovered_nh3_mol,
            residual_ammonia_mol: residual.amount(&ammonium).0 + remaining,
            vent_nh3_mol: uncaptured,
            stripped_nh3_mol: stripped,
            lime_required_mol,
            lime_consumed_mol,
            carbonate_precipitated_mol,
            preheater_nh3_mol,
            preheater_co2_mol,
            lime_stage_carbonate_mol,
            preheater_stages: out.preheater_stages,
            steam_kg,
            heat_required_j,
            rejected_heat_j,
            inlet_enthalpy_j,
            outlet_enthalpy_j,
            energy_residual_j,
            residual,
            recovered,
            vent,
            steam_feed,
            vent_temperature_k: out.t_top_k,
            warnings,
        })
    }
    fn enthalpy(&self, inventory: &Mixture, temperature_k: f64) -> Result<f64, RecoveryError> {
        inventory.amounts().iter().try_fold(0.0, |h, (s, n)| {
            Ok(h + n.0
                * self
                    .thermal
                    .state(s, Temperature(temperature_k))
                    .map_err(chemistry)?
                    .h_j_per_mol)
        })
    }
}

fn lerp(a: f64, b: f64, f: f64) -> f64 {
    a + f * (b - a)
}

fn lerp_column_output(
    a: column::ColumnOutput,
    b: column::ColumnOutput,
    f: f64,
) -> column::ColumnOutput {
    let stages = a
        .preheater_stages
        .into_iter()
        .zip(b.preheater_stages)
        .map(|(sa, sb)| PreheaterStage {
            carbonate_mol: lerp(sa.carbonate_mol, sb.carbonate_mol, f),
            ammonia_mol: lerp(sa.ammonia_mol, sb.ammonia_mol, f),
            stripped_nh3_mol: lerp(sa.stripped_nh3_mol, sb.stripped_nh3_mol, f),
            stripped_co2_mol: lerp(sa.stripped_co2_mol, sb.stripped_co2_mol, f),
        })
        .collect();
    column::ColumnOutput {
        preheater_stages: stages,
        pre_n: lerp(a.pre_n, b.pre_n, f),
        pre_c: lerp(a.pre_c, b.pre_c, f),
        pre_ox: lerp(a.pre_ox, b.pre_ox, f),
        bot_n: lerp(a.bot_n, b.bot_n, f),
        bot_c: lerp(a.bot_c, b.bot_c, f),
        bot_ca: lerp(a.bot_ca, b.bot_ca, f),
        bot_ox: lerp(a.bot_ox, b.bot_ox, f),
        top_nh3_mol: lerp(a.top_nh3_mol, b.top_nh3_mol, f),
        top_co2_mol: lerp(a.top_co2_mol, b.top_co2_mol, f),
        preheater_nh3_mol: lerp(a.preheater_nh3_mol, b.preheater_nh3_mol, f),
        preheater_co2_mol: lerp(a.preheater_co2_mol, b.preheater_co2_mol, f),
        g_top_mol: lerp(a.g_top_mol, b.g_top_mol, f),
        g_bot_mol: lerp(a.g_bot_mol, b.g_bot_mol, f),
        t_top_k: lerp(a.t_top_k, b.t_top_k, f),
        t_bot_k: lerp(a.t_bot_k, b.t_bot_k, f),
        unreacted_lime_mol: lerp(a.unreacted_lime_mol, b.unreacted_lime_mol, f),
        consumed_lime_mol: lerp(a.consumed_lime_mol, b.consumed_lime_mol, f),
        precipitated_calcite_mol: lerp(a.precipitated_calcite_mol, b.precipitated_calcite_mol, f),
        steam_boiler_j: lerp(a.steam_boiler_j, b.steam_boiler_j, f),
        cooler_heat_j: lerp(a.cooler_heat_j, b.cooler_heat_j, f),
    }
}

/// Whether the still contacts steam at all (R1: no steam when idle).
fn still_active(conditions: &RecoveryConditions, stripper: &ContactorPerformance) -> bool {
    (if stripper.hetp_m.is_some() {
        stripper.equivalent_stages > 0.0
    } else {
        conditions.stages > 0
    }) && conditions.contact_time_s > 0.0
        && stripper.stage_efficiency > 0.0
}

const R3D_WARNING: &str = "R3d: single countercurrent gas-liquid still column (block-tridiagonal Newton from alternating sweeps); G_top = steam_ratio * feed_water, G_bot = G_top + condensation into liquid; pure-water Antoine vapor pressure (no Raoult salt elevation); no carbamate (NH2COO-); local CO2 dehydration equilibrium [simplification]";

const PREHEATER_WARNING: &str = "R3d pre-heater: lime-free countercurrent equilibrium trays on top of the lime still (M3a PHREEQC Kw, Ka1, Ka2, Ka(NH4+), Henry NH3/CO2; ideal activities, ideal gas 1 atm); no carbamate, local CO2 dehydration equilibrium [simplification], one stage efficiency for NH3 and CO2; driven-off CO2 taken up entirely downstream";
