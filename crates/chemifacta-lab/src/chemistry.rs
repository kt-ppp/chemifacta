//! Adapter to M1/M2; core types deliberately do not need serde implementations.
use chemifacta_core::{
    brine_data::BrineDatabase,
    element::ElementTable,
    energy::{mixture_enthalpy, mixture_heat_capacity},
    equilibrium::EquilibriumDatabase,
    mixture::Mixture,
    pitzer::PitzerDatabase,
    provenance::Conditions,
    species::{Phase as CorePhase, Species},
    thermo::ThermoDatabase,
    units::AmountOfSubstance,
};

use crate::{LabError, model::*};

pub(crate) const REFERENCE_K: f64 = 298.15;
pub(crate) const WATER_MOLAR_KG: f64 = 0.018015;

#[derive(Clone)]
pub(crate) struct Chemistry {
    pub brine_mode: bool,
    pub elements: ElementTable,
    pub equilibrium: EquilibriumDatabase,
    pub thermo: ThermoDatabase,
    pub brine: BrineDatabase,
    pub pitzer: PitzerDatabase,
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
            brine_mode: false,
            elements: ElementTable::builtin().map_err(core_error)?,
            equilibrium: EquilibriumDatabase::builtin().map_err(core_error)?,
            thermo: ThermoDatabase::builtin().map_err(core_error)?,
            brine: BrineDatabase::builtin().map_err(core_error)?,
            pitzer: PitzerDatabase::builtin().map_err(core_error)?,
        })
    }

    pub fn manifest(&self) -> ModelManifest {
        // FNV-1a is a change detector, not a security hash. Include numeric data,
        // provenance and validity. Iterators are deterministic ordered maps.
        let bytes = format!(
            "{:?}{:?}{:?}{:?}{:?}",
            self.elements.iter().collect::<Vec<_>>(),
            self.equilibrium.iter().collect::<Vec<_>>(),
            self.thermo.iter().collect::<Vec<_>>(),
            self.brine,
            self.pitzer,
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
                "M6-supported-white-salts-color-observations",
                "M6-nonconsuming-flame-color-assumed-thresholds-and-masking",
                "M6-finite-wet-filter-and-displacement-wash",
                "M6-timed-prescribed-evaporation-global-advance",
                "M6-auto-M2-Davies-capability-fallback-298.15K",
                "M6-unassigned-dry-ion-caloric-mass-proxy",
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
        if self.brine_mode {
            let mut cp = 0.0;
            // Aqueous partial-molar Cp values are inapplicable after the last
            // solvent is removed. Unassigned dry ions remain unidentified;
            // use an explicitly uncalibrated mass proxy, not negative dry Cp.
            let dry_residue = self.water_mol(inventory)? == 0.0;
            let water = self.species("H2O", Phase::Liquid)?;
            let water_cp = mixture_heat_capacity(
                &self.thermo,
                &self.mixture(&[ChemicalAmount {
                    formula: "H2O".into(),
                    phase: Phase::Liquid,
                    mol: 1.0,
                }])?,
                Conditions::standard(),
            )
            .map_err(core_error)?;
            let water_mass = water
                .formula()
                .molar_mass(&self.elements)
                .map_err(core_error)?
                .0;
            for (species, amount) in self.mixture(inventory)?.amounts() {
                let datum = self
                    .thermo
                    .get(species)
                    .and_then(|e| e.heat_capacity.as_ref())
                    .filter(|_| !(dry_residue && species.phase() == CorePhase::Aqueous));
                let molar_cp = if let Some(datum) = datum {
                    datum.at(Conditions::standard()).map_err(core_error)?
                } else {
                    water_cp
                        * species
                            .formula()
                            .molar_mass(&self.elements)
                            .map_err(core_error)?
                            .0
                        / water_mass
                };
                cp += amount.0 * molar_cp;
            }
            return finite(cp, "brine sensible/proxy heat capacity");
        }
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
        if self.brine_mode {
            // Relative sensible energy, not an invented missing formation H.
            // Known reaction formation-H changes are tracked separately by Lab.
            let mut h = self.cp(inventory)? * (temperature_k - REFERENCE_K);
            let gas = self.species("H2O", Phase::Gas)?;
            let mix = self.mixture(inventory)?;
            let gas_h = self
                .thermo
                .get(&gas)
                .and_then(|e| e.enthalpy.as_ref())
                .ok_or_else(|| LabError::Chemistry("missing water vapor Hf".into()))?
                .at(Conditions::standard())
                .map_err(core_error)?;
            let liquid_h = self
                .thermo
                .get(&self.species("H2O", Phase::Liquid)?)
                .and_then(|e| e.enthalpy.as_ref())
                .ok_or_else(|| LabError::Chemistry("missing liquid water Hf".into()))?
                .at(Conditions::standard())
                .map_err(core_error)?;
            h += mix.amount(&gas).0 * (gas_h - liquid_h);
            return finite(h, "brine relative energy");
        }
        let mixture = self.mixture(inventory)?;
        let reference = mixture_enthalpy(&self.thermo, &mixture, Conditions::standard())
            .map_err(core_error)?
            .0;
        finite(
            reference + self.cp(inventory)? * (temperature_k - REFERENCE_K),
            "enthalpy",
        )
    }

    /// None means unevaluated, never an assumed zero reaction enthalpy.
    pub fn reference_formation_h(&self, inventory: &[ChemicalAmount]) -> Option<f64> {
        mixture_enthalpy(
            &self.thermo,
            &self.mixture(inventory).ok()?,
            Conditions::standard(),
        )
        .ok()
        .map(|h| h.0)
    }

    pub fn missing_caloric_data(
        &self,
        inventory: &[ChemicalAmount],
    ) -> Result<Vec<String>, LabError> {
        Ok(self
            .mixture(inventory)?
            .amounts()
            .keys()
            .filter(|s| {
                self.thermo
                    .get(s)
                    .and_then(|e| e.heat_capacity.as_ref())
                    .is_none()
            })
            .map(|s| format!("{s:?}"))
            .collect())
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
        let mut elements_mol: std::collections::BTreeMap<String, f64> = mix
            .element_amounts()
            .map_err(core_error)?
            .into_iter()
            .map(|(k, v)| (k, v.0))
            .collect();
        let mut charge_c = mix.total_charge().map_err(core_error)?.0;
        // MET1b-1 lots: elements and charge, plus the mass of materials
        // whose elements the source did not report ("unresolved:<record>",
        // kg), conserved like an element.
        for lot in bench.lots.values() {
            for (e, n) in lot.element_mol(&self.elements).map_err(core_error)? {
                *elements_mol.entry(e).or_insert(0.0) += n;
            }
            for (record, kg) in lot.unresolved_kg() {
                *elements_mol
                    .entry(format!("unresolved:{record}"))
                    .or_insert(0.0) += kg;
            }
            charge_c += lot.charge(&self.elements).map_err(core_error)?
                * chemifacta_core::units::FARADAY_CONSTANT_C_PER_MOL;
        }
        // ORG1c organic lots (and ORG1d cloths): elements, charge and any
        // mass without a reported composition.
        if !bench.organic_lots.is_empty() || !bench.dye_samples.is_empty() {
            let ledger = crate::organic::ledger()?;
            let cloths = bench.dye_samples.values().map(|c| &c.lot);
            for lot in bench.organic_lots.values().chain(cloths) {
                let organic =
                    |e: chemifacta_core::organic::OrganicError| LabError::Chemistry(e.to_string());
                for (e, n) in lot.element_mol(&ledger, &self.elements).map_err(organic)? {
                    *elements_mol.entry(e).or_insert(0.0) += n;
                }
                for u in lot.unidentified.iter().filter(|u| u.element_mol.is_empty()) {
                    *elements_mol
                        .entry(format!("unresolved:{}", u.label))
                        .or_insert(0.0) += u.mass_kg;
                }
                charge_c += lot.charge_mol(&ledger, &self.elements).map_err(organic)?
                    * chemifacta_core::units::FARADAY_CONSTANT_C_PER_MOL;
            }
        }
        for gas in bench.nitric_gases.values() {
            for (e, n) in gas
                .amounts
                .element_mol(&self.elements)
                .map_err(crate::nitric::nitric)?
            {
                *elements_mol.entry(e).or_insert(0.0) += n;
            }
        }
        for gas in bench.pressure_gases.values() {
            for (e, n) in gas
                .amounts
                .element_mol(&self.elements)
                .map_err(crate::high_pressure::hp)?
            {
                *elements_mol.entry(e).or_insert(0.0) += n;
            }
        }
        // PET1c oil lots and rock samples.
        if !bench.petroleum_lots.is_empty() || !bench.petroleum_rocks.is_empty() {
            let oils: Vec<_> = bench.petroleum_lots.values().collect();
            let rocks: Vec<_> = bench.petroleum_rocks.values().map(|r| &r.lot).collect();
            for (key, n) in
                chemifacta_core::petroleum_refining::totals(&oils, &rocks, &self.elements)
                    .map_err(crate::petroleum::pet)?
            {
                *elements_mol.entry(key).or_insert(0.0) += n;
            }
        }
        for cell in bench.electro_cells.values() {
            for (e, n) in cell.element_mol(&self.elements).map_err(core_error)? {
                *elements_mol.entry(e).or_insert(0.0) += n;
            }
            charge_c += cell.charge(&self.elements).map_err(core_error)?
                * chemifacta_core::units::FARADAY_CONSTANT_C_PER_MOL;
        }
        Ok(ConservedTotals {
            elements_mol,
            charge_c,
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

/// Canonical formula string of a species (as written by `from_mixture`).
pub(crate) fn formula_of(species: &Species) -> String {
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
    formula
}

pub(crate) fn from_mixture(mixture: &Mixture) -> Vec<ChemicalAmount> {
    mixture
        .amounts()
        .iter()
        .map(|(species, n)| ChemicalAmount {
            formula: formula_of(species),
            phase: from_core_phase(species.phase()),
            mol: n.0,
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
