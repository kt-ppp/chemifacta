//! Adapter to M1/M2; core types deliberately do not need serde implementations.
use chemifacta_core::{
    element::ElementTable,
    energy::{mixture_enthalpy, mixture_heat_capacity},
    equilibrium::EquilibriumDatabase,
    mixture::Mixture,
    provenance::Conditions,
    species::{Phase as CorePhase, Species},
    thermo::ThermoDatabase,
    units::AmountOfSubstance,
};

use crate::{LabError, model::*};

pub(crate) const REFERENCE_K: f64 = 298.15;
pub(crate) const WATER_MOLAR_KG: f64 = 0.018015;

pub(crate) struct Chemistry {
    pub elements: ElementTable,
    pub equilibrium: EquilibriumDatabase,
    pub thermo: ThermoDatabase,
}

pub(crate) fn core_error(error: impl std::fmt::Display) -> LabError {
    LabError::Chemistry(error.to_string())
}

pub(crate) fn finite(value: f64, name: &str) -> Result<f64, LabError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(LabError::Invalid(format!("{name} must be finite")))
    }
}

pub(crate) fn nonnegative(value: f64, name: &str) -> Result<f64, LabError> {
    finite(value, name)?;
    if value >= 0.0 {
        Ok(value)
    } else {
        Err(LabError::Invalid(format!("{name} must be nonnegative")))
    }
}

impl Chemistry {
    pub fn builtin() -> Result<Self, LabError> {
        Ok(Self {
            elements: ElementTable::builtin().map_err(core_error)?,
            equilibrium: EquilibriumDatabase::builtin().map_err(core_error)?,
            thermo: ThermoDatabase::builtin().map_err(core_error)?,
        })
    }

    pub fn manifest(&self) -> ModelManifest {
        // FNV-1a is a change detector, not a security hash. Include numeric data,
        // provenance and validity. Iterators are deterministic ordered maps.
        let bytes = format!(
            "{:?}{:?}{:?}",
            self.elements.iter().collect::<Vec<_>>(),
            self.equilibrium.iter().collect::<Vec<_>>(),
            self.thermo.iter().collect::<Vec<_>>()
        );
        let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        ModelManifest {
            model_version: "chemifacta-lab/0.1.0/model-1".into(),
            core_data_fingerprint: format!("fnv1a64:{hash:016x}"),
            models: [
                "M2-ideal-aqueous-298.15K-1bar",
                "M2-NBS-constant-Cp-288.15..308.15K",
                "lumped-Newton-UA-exact-1s",
                "prescribed-water-evaporation",
                "perfect-phase-filter",
                "SplitMix64-uniform-errors",
                "Merck-indicator-ranges",
                "AgCl-white-only",
            ]
            .map(str::to_owned)
            .to_vec(),
        }
    }

    pub fn species(&self, formula: &str, phase: Phase) -> Result<Species, LabError> {
        Species::parse(formula, to_core_phase(phase), &self.elements).map_err(core_error)
    }

    pub fn mixture(&self, inventory: &[ChemicalAmount]) -> Result<Mixture, LabError> {
        let mut result = Mixture::new();
        for entry in inventory {
            nonnegative(entry.mol, "amount mol")?;
            let s = self.species(&entry.formula, entry.phase)?;
            let next = result.amount(&s).0 + entry.mol;
            result
                .set_amount(s, AmountOfSubstance(next))
                .map_err(core_error)?;
        }
        Ok(result)
    }

    pub fn water_mol(&self, inventory: &[ChemicalAmount]) -> Result<f64, LabError> {
        Ok(self
            .mixture(inventory)?
            .amount(&self.species("H2O", Phase::Liquid)?)
            .0)
    }

    pub fn mass(&self, inventory: &[ChemicalAmount]) -> Result<f64, LabError> {
        Ok(self
            .mixture(inventory)?
            .total_mass(&self.elements)
            .map_err(core_error)?
            .0)
    }

    pub fn cp(&self, inventory: &[ChemicalAmount]) -> Result<f64, LabError> {
        mixture_heat_capacity(
            &self.thermo,
            &self.mixture(inventory)?,
            Conditions::standard(),
        )
        .map_err(core_error)
    }

    pub fn enthalpy(
        &self,
        inventory: &[ChemicalAmount],
        temperature_k: f64,
    ) -> Result<f64, LabError> {
        let mixture = self.mixture(inventory)?;
        let reference = mixture_enthalpy(&self.thermo, &mixture, Conditions::standard())
            .map_err(core_error)?
            .0;
        finite(
            reference + self.cp(inventory)? * (temperature_k - REFERENCE_K),
            "enthalpy",
        )
    }

    pub fn volume(&self, inventory: &[ChemicalAmount]) -> Result<f64, LabError> {
        // Dilute volume = water mass / 1000 kg/m3. Solute partial volumes absent.
        Ok(self.water_mol(inventory)? * WATER_MOLAR_KG / 1000.0)
    }

    pub fn occupied_volume(&self, inventory: &[ChemicalAmount]) -> Result<f64, LabError> {
        let solid: Vec<_> = inventory
            .iter()
            .filter(|a| a.phase == Phase::Solid)
            .cloned()
            .collect();
        // Explicit game proxy, not a claimed density for any particular solid.
        Ok(self.volume(inventory)? + self.mass(&solid)? / 2500.0)
    }

    pub fn totals(&self, bench: &Bench) -> Result<ConservedTotals, LabError> {
        let mut all = bench.escaped.clone();
        for vessel in bench.vessels.values() {
            all.extend(vessel.inventory.clone());
        }
        let mix = self.mixture(&all)?;
        Ok(ConservedTotals {
            elements_mol: mix
                .element_amounts()
                .map_err(core_error)?
                .into_iter()
                .map(|(k, v)| (k, v.0))
                .collect(),
            charge_c: mix.total_charge().map_err(core_error)?.0,
        })
    }

    pub fn bench_enthalpy(&self, bench: &Bench) -> Result<f64, LabError> {
        let mut sum = bench.escaped_enthalpy_j;
        for v in bench.vessels.values() {
            sum += self.enthalpy(&v.inventory, v.temperature_k)?
                + v.spec.heat_capacity_j_per_k * (v.temperature_k - REFERENCE_K);
        }
        finite(sum, "bench enthalpy")
    }

    pub fn normalize(&self, inventory: &[ChemicalAmount]) -> Result<Vec<ChemicalAmount>, LabError> {
        Ok(from_mixture(&self.mixture(inventory)?))
    }
}

pub(crate) fn from_mixture(mixture: &Mixture) -> Vec<ChemicalAmount> {
    mixture
        .amounts()
        .iter()
        .map(|(species, n)| {
            let mut formula = String::new();
            for (symbol, count) in species.formula().composition() {
                formula.push_str(symbol);
                if *count != 1 {
                    formula.push_str(&count.to_string());
                }
            }
            let charge = species.formula().charge_number();
            if charge != 0 {
                formula.push('^');
                formula.push_str(&charge.unsigned_abs().to_string());
                formula.push(if charge > 0 { '+' } else { '-' });
            }
            ChemicalAmount {
                formula,
                phase: from_core_phase(species.phase()),
                mol: n.0,
            }
        })
        .collect()
}

fn to_core_phase(phase: Phase) -> CorePhase {
    match phase {
        Phase::Solid => CorePhase::Solid,
        Phase::Liquid => CorePhase::Liquid,
        Phase::Gas => CorePhase::Gas,
        Phase::Aqueous => CorePhase::Aqueous,
    }
}

fn from_core_phase(phase: CorePhase) -> Phase {
    match phase {
        CorePhase::Solid => Phase::Solid,
        CorePhase::Liquid => Phase::Liquid,
        CorePhase::Gas => Phase::Gas,
        CorePhase::Aqueous => Phase::Aqueous,
    }
}
