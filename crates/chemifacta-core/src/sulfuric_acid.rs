//! CH1a: sulfuric acid from roasted sulfur/pyrite by the lead-chamber process.
//!
//! One chemistry for laboratory (bell jar), pilot and factory scale: the same
//! functions act on finite inventories (mol) or on flows (mol/s).
//!
//! * Thermochemistry: M12a plus the CH1a supplement
//!   ([`HighTemperatureDatabase::sulfuric_acid`]). Liquid H2SO4 + H2O mixtures
//!   additionally carry the NBS integral solution enthalpy (298.15 K data).
//! * Kinetics: the rate-limiting step is 2 NO + O2 -> 2 NO2 with the IUPAC
//!   third-order k(T) (Atkinson et al. 2004). NO2 is assumed to oxidise SO2
//!   instantly (SO2 + NO2 + H2O -> H2SO4 + NO) while SO2, water and dilute acid
//!   are available. Above an estimated acid strength NO2 is instead locked up
//!   as nitrosylsulfuric acid (chamber crystals). Mist/wall-film chemistry of
//!   real chambers is NOT modelled.
//! * No research flag exists anywhere in this module: identical inputs give
//!   identical chemistry, before or after any research.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::{
    element::ElementTable,
    equilibrium::EquilibriumDatabase,
    high_temperature::HighTemperatureDatabase,
    mixture::Mixture,
    species::{Phase, Species},
    thermo::GAS_CONSTANT_J_PER_MOL_K,
    units::{AmountOfSubstance, Temperature},
};

pub mod aqueous;
pub mod bell_jar;
pub mod data;
mod kinetics;
pub mod units;

pub use bell_jar::{BellJarConditions, BellJarObservation, BellJarResult};
pub use data::{RateConstant, SulfuricData};
pub use kinetics::{ChamberProfilePoint, Regime};
pub use units::{
    AbsorberResult, ChamberConditions, ChamberResult, GloverConditions, GloverResult,
    NitrousAbsorberConditions, RoasterConditions, RoasterResult, SulfurSource,
};

pub const REFERENCE_K: f64 = 298.15;
pub const ATMOSPHERE_PA: f64 = 101_325.0;

#[derive(Debug, Error)]
pub enum SulfuricError {
    #[error("invalid sulfuric-acid input or data: {0}")]
    Invalid(String),
    #[error("outside the supported range: {0}")]
    OutsideRange(String),
    #[error("chemistry: {0}")]
    Chemistry(String),
    #[error("conservation check failed: {0}")]
    Conservation(String),
}

pub(crate) fn invalid(message: &str) -> SulfuricError {
    SulfuricError::Invalid(message.to_owned())
}
pub(crate) fn chemistry(e: impl std::fmt::Display) -> SulfuricError {
    SulfuricError::Chemistry(e.to_string())
}

/// Species identities used by the model (M1 identity = formula + phase).
#[derive(Debug, Clone)]
pub struct SulfurSpecies {
    pub sulfur: Species,
    pub pyrite: Species,
    pub hematite: Species,
    pub so2: Species,
    pub so3: Species,
    pub o2: Species,
    pub n2: Species,
    pub no: Species,
    pub no2: Species,
    /// Exit-gas product of the empirical chamber reduction (CH1a.1).
    pub n2o: Species,
    pub hno3_gas: Species,
    /// Nitric acid dissolved in strong acid (nitrous vitriol), reference H only.
    pub hno3_liquid: Species,
    pub steam: Species,
    pub water: Species,
    pub acid: Species,
    pub nitre: Species,
    pub nitre_cake: Species,
    pub nitrosyl: Species,
    pub sodium_sulfate: Species,
    pub h_ion: Species,
    pub oh_ion: Species,
    pub na_ion: Species,
    pub cl_ion: Species,
    pub ba_ion: Species,
    pub so2_aq: Species,
    pub hso3_ion: Species,
    pub so3_ion: Species,
    pub hso4_ion: Species,
    pub so4_ion: Species,
    pub barium_sulfite: Species,
    pub barium_sulfate: Species,
}

impl SulfurSpecies {
    fn new(elements: &ElementTable) -> Result<Self, SulfuricError> {
        let p = |f: &str, phase| Species::parse(f, phase, elements).map_err(chemistry);
        use Phase::{Aqueous as A, Gas as G, Liquid as L, Solid as S};
        Ok(Self {
            sulfur: p("S", S)?,
            pyrite: p("FeS2", S)?,
            hematite: p("Fe2O3", S)?,
            so2: p("SO2", G)?,
            so3: p("SO3", G)?,
            o2: p("O2", G)?,
            n2: p("N2", G)?,
            no: p("NO", G)?,
            no2: p("NO2", G)?,
            n2o: p("N2O", G)?,
            hno3_gas: p("HNO3", G)?,
            hno3_liquid: p("HNO3", L)?,
            steam: p("H2O", G)?,
            water: p("H2O", L)?,
            acid: p("H2SO4", L)?,
            nitre: p("NaNO3", S)?,
            nitre_cake: p("NaHSO4", S)?,
            nitrosyl: p("NOHSO4", S)?,
            sodium_sulfate: p("Na2SO4", S)?,
            h_ion: p("H+", A)?,
            oh_ion: p("OH-", A)?,
            na_ion: p("Na+", A)?,
            cl_ion: p("Cl-", A)?,
            ba_ion: p("Ba^2+", A)?,
            so2_aq: p("SO2", A)?,
            hso3_ion: p("HSO3-", A)?,
            so3_ion: p("SO3^2-", A)?,
            hso4_ion: p("HSO4-", A)?,
            so4_ion: p("SO4^2-", A)?,
            barium_sulfite: p("BaSO3", S)?,
            barium_sulfate: p("BaSO4", S)?,
        })
    }
}

/// Shared CH1a model. Construct once and reuse; it holds only immutable data.
#[derive(Debug, Clone)]
pub struct SulfuricAcidModel {
    pub thermal: HighTemperatureDatabase,
    pub elements: ElementTable,
    pub data: SulfuricData,
    /// M2 constants reused unchanged: kw, ka_bisulfate, ksp_baso4.
    pub equilibrium: EquilibriumDatabase,
    pub species: SulfurSpecies,
    acid_molar_kg: f64,
    water_molar_kg: f64,
}

impl SulfuricAcidModel {
    pub fn builtin() -> Result<Self, SulfuricError> {
        let elements = ElementTable::builtin().map_err(chemistry)?;
        let species = SulfurSpecies::new(&elements)?;
        let mm = |s: &Species| {
            s.formula()
                .molar_mass(&elements)
                .map(|m| m.0)
                .map_err(chemistry)
        };
        Ok(Self {
            acid_molar_kg: mm(&species.acid)?,
            water_molar_kg: mm(&species.water)?,
            thermal: HighTemperatureDatabase::sulfuric_acid().map_err(chemistry)?,
            data: SulfuricData::builtin()?,
            equilibrium: EquilibriumDatabase::builtin().map_err(chemistry)?,
            elements,
            species,
        })
    }

    pub fn molar_mass_kg(&self, species: &Species) -> Result<f64, SulfuricError> {
        species
            .formula()
            .molar_mass(&self.elements)
            .map(|m| m.0)
            .map_err(chemistry)
    }
    pub fn acid_molar_kg(&self) -> f64 {
        self.acid_molar_kg
    }
    pub fn water_molar_kg(&self) -> f64 {
        self.water_molar_kg
    }

    /// Mass fraction of H2SO4 in the liquid H2SO4 + H2O of an inventory
    /// (NOHSO4 and other species are excluded). None without acid.
    pub fn acid_mass_fraction(&self, m: &Mixture) -> Option<f64> {
        let a = m.amount(&self.species.acid).0 * self.acid_molar_kg;
        let w = m.amount(&self.species.water).0 * self.water_molar_kg;
        (a > 0.0).then(|| a / (a + w))
    }

    /// Water (mol) to add to `acid_mol` of H2SO4 for a target mass fraction.
    pub fn water_for_mass_fraction(&self, acid_mol: f64, fraction: f64) -> f64 {
        acid_mol * self.acid_molar_kg * (1.0 - fraction) / (fraction * self.water_molar_kg)
    }

    /// Liquid-acid solution enthalpy term (J) of an inventory, 298.15 K data.
    pub fn solution_enthalpy_j(&self, m: &Mixture) -> Result<f64, SulfuricError> {
        self.data.solution_enthalpy.mixture_j(
            m.amount(&self.species.acid).0,
            m.amount(&self.species.water).0,
        )
    }

    /// Standard formation + sensible H of every species at one temperature,
    /// plus the H2SO4-H2O solution enthalpy. Missing data are errors.
    pub fn enthalpy_j(&self, m: &Mixture, temperature_k: f64) -> Result<f64, SulfuricError> {
        let mut h = self.solution_enthalpy_j(m)?;
        for (s, n) in m.amounts() {
            h += n.0
                * self
                    .thermal
                    .state(s, Temperature(temperature_k))
                    .map_err(chemistry)?
                    .h_j_per_mol;
        }
        if h.is_finite() {
            Ok(h)
        } else {
            Err(invalid("nonfinite enthalpy"))
        }
    }

    /// Element and charge totals must match between two sets of inventories.
    pub fn check_conservation(
        &self,
        inputs: &[&Mixture],
        outputs: &[&Mixture],
        context: &str,
    ) -> Result<(), SulfuricError> {
        let mut totals: BTreeMap<String, f64> = BTreeMap::new();
        let mut scale: f64 = 0.0;
        let mut charge = 0.0;
        for (sign, set) in [(1.0, inputs), (-1.0, outputs)] {
            for m in set {
                for (e, n) in m.element_amounts().map_err(chemistry)? {
                    *totals.entry(e).or_default() += sign * n.0;
                    scale = scale.max(n.0.abs());
                }
                charge += sign * m.total_charge().map_err(chemistry)?.0;
            }
        }
        let tolerance = 1e-12 + 1e-10 * scale;
        for (e, residual) in &totals {
            if residual.abs() > tolerance {
                return Err(SulfuricError::Conservation(format!(
                    "{context}: element {e} residual {residual} mol"
                )));
            }
        }
        if charge.abs() > 1e-6 * (1.0 + scale) {
            return Err(SulfuricError::Conservation(format!(
                "{context}: charge residual {charge} C"
            )));
        }
        Ok(())
    }

    pub(crate) fn gas_constant() -> f64 {
        GAS_CONSTANT_J_PER_MOL_K
    }
}

pub(crate) fn add(m: &mut Mixture, s: &Species, n: f64) -> Result<(), SulfuricError> {
    let value = m.amount(s).0 + n;
    // Tiny negative values are roundoff of an exact consumption.
    let value = if value < 0.0 && value > -1e-12 * (1.0 + n.abs()) {
        0.0
    } else {
        value
    };
    m.set_amount(s.clone(), AmountOfSubstance(value))
        .map_err(chemistry)
}
pub(crate) fn set(m: &mut Mixture, s: &Species, n: f64) -> Result<(), SulfuricError> {
    m.set_amount(s.clone(), AmountOfSubstance(n.max(0.0)))
        .map_err(chemistry)
}
