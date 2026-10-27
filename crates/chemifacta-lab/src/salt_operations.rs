//! M6 finite-inventory separation and observational models.
use crate::{
    chemistry::{REFERENCE_K, WATER_MOLAR_KG, nonnegative},
    *,
};
use chemifacta_core::{
    aqueous::AqueousResult,
    units::{Pressure, Temperature},
};

/// Game assumptions for a fixed, non-consuming loop probe (not measured LODs).
/// Colors: Royal Society of Chemistry, Flame tests (wooden splint method):
/// https://edu.rsc.org/experiments/flame-tests-the-wooden-splint-method/759.article
/// Thresholds are mol of element per kg solvent (or kg dry sample).
pub const FLAME_ASSUMPTIONS: &str = "Non-consuming fixed loop; Na 1e-5, K/Ca/Ba 1e-4 mol/kg; Na masks weaker colors when Na/K >= 1 or Na/Ca,Ba >= 10; game assumptions, not measured detection limits";

impl Lab {
    pub(super) fn flame_test(
        &self,
        b: &Bench,
        id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        let v = self.vessel(b, id)?;
        let mix = self.chemistry.mixture(&v.inventory)?;
        let totals = mix.element_amounts().map_err(chemistry::core_error)?;
        let water_kg = self.chemistry.water_mol(&v.inventory)? * WATER_MOLAR_KG;
        let basis = if water_kg > 0.0 {
            water_kg
        } else {
            self.chemistry.mass(&v.inventory)?
        };
        r.warnings.push(Warning::FlameProbeApproximation);
        if basis <= 0.0 {
            r.observations.push(Observation {
                vessel: id.into(),
                kind: ObservationKind::NoVisibleChange,
            });
            return Ok(());
        }
        let concentration = |element: &str| totals.get(element).map_or(0.0, |n| n.0 / basis);
        let sodium = concentration("Na");
        // Report interference from the visible bright emission itself. Do not
        // reveal that an otherwise invisible element actually exists.
        let masked = sodium >= 1e-5;
        let mut visible = false;
        for (element, threshold, color, ratio) in [
            ("Na", 1e-5, Color::Yellow, f64::INFINITY),
            ("K", 1e-4, Color::Violet, 1.0),
            ("Ca", 1e-4, Color::OrangeRed, 10.0),
            ("Ba", 1e-4, Color::Green, 10.0),
        ] {
            let c = concentration(element);
            let color_masked = element != "Na" && sodium >= 1e-5 && sodium >= c * ratio;
            if c >= threshold && !color_masked {
                visible = true;
                r.observations.push(Observation {
                    vessel: id.into(),
                    kind: ObservationKind::FlameColor { color },
                });
            }
        }
        if masked {
            r.observations.push(Observation {
                vessel: id.into(),
                kind: ObservationKind::FlameMasked,
            });
        }
        if !visible {
            r.observations.push(Observation {
                vessel: id.into(),
                kind: ObservationKind::NoVisibleChange,
            });
        }
        Ok(())
    }

    pub(super) fn evaporate_for(
        &self,
        b: &mut Bench,
        id: &str,
        seconds: f64,
        power: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        nonnegative(seconds, "evaporation seconds")?;
        nonnegative(power, "evaporation power")?;
        if seconds > 86400.0 {
            return Err(LabError::Invalid(
                "timed evaporation is limited to 86400 s".into(),
            ));
        }
        self.vessel(b, id)?;
        let mut key = "m6-timed-evaporation".to_owned();
        while b.heaters.contains_key(&key) {
            key.push('_');
        }
        b.heaters.insert(
            key.clone(),
            Heater {
                maximum_power_w: power,
                vessel: Some(id.into()),
                power_w: power,
                evaporation_fraction: 1.0,
            },
        );
        // Existing fixed-step dynamics advance every container and existing
        // heater, so other experiments continue during this timed operation.
        self.apply(b, &Operation::Advance { seconds }, r, &mut 0)?;
        b.heaters.remove(&key);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn filter_wet(
        &self,
        b: &mut Bench,
        from: &str,
        filtrate: &str,
        paper: &str,
        retained: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        fraction(retained)?;
        if from == filtrate || from == paper || filtrate == paper {
            return Err(LabError::Invalid(
                "filter requires three distinct containers".into(),
            ));
        }
        self.vessel(b, filtrate)?;
        if self.vessel(b, paper)?.spec.kind != VesselKind::FilterPaper {
            return Err(LabError::Invalid(
                "residue destination must be filter paper".into(),
            ));
        }
        let inventory = &self.vessel(b, from)?.inventory;
        if !inventory
            .iter()
            .any(|a| a.phase == Phase::Solid && a.mol > 0.0)
        {
            return Err(LabError::Invalid(
                "wet filtration requires solid crystals".into(),
            ));
        }
        let has_liquid = inventory
            .iter()
            .any(|a| selected(a.phase, Selection::Liquid) && a.mol > 0.0);
        self.transfer(b, from, paper, 1.0, Selection::Solid, r)?;
        if has_liquid && retained > 0.0 {
            self.transfer(b, from, paper, retained, Selection::Liquid, r)?;
        }
        if has_liquid && retained < 1.0 {
            self.transfer(b, from, filtrate, 1.0, Selection::Liquid, r)?;
        }
        r.warnings.push(Warning::RetainedMotherLiquorApproximation);
        self.equilibrium(b, paper, r)?;
        self.equilibrium(b, filtrate, r)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn wash_crystals(
        &self,
        b: &mut Bench,
        paper: &str,
        wash: &str,
        waste: &str,
        dose_kg: f64,
        displacement: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        fraction(displacement)?;
        if nonnegative(dose_kg, "wash solvent mass")? == 0.0 {
            return Err(LabError::Invalid("positive wash dose required".into()));
        }
        if paper == wash || paper == waste || wash == waste {
            return Err(LabError::Invalid(
                "wash requires three distinct containers".into(),
            ));
        }
        self.vessel(b, waste)?;
        let cake = self.vessel(b, paper)?;
        if cake.spec.kind != VesselKind::FilterPaper
            || !cake
                .inventory
                .iter()
                .any(|a| a.phase == Phase::Solid && a.mol > 0.0)
        {
            return Err(LabError::Invalid(
                "wash requires crystals on filter paper".into(),
            ));
        }
        let held_kg = self.chemistry.water_mol(&cake.inventory)? * WATER_MOLAR_KG;
        if held_kg <= 0.0 {
            return Err(LabError::Invalid(
                "wash requires retained mother liquor; use FilterWet".into(),
            ));
        }
        let stock = self.vessel(b, wash)?;
        if stock
            .inventory
            .iter()
            .any(|a| a.phase == Phase::Solid && a.mol > 0.0)
        {
            return Err(LabError::Invalid(
                "wash stock must be a clear solution".into(),
            ));
        }
        let available = self.chemistry.water_mol(&stock.inventory)? * WATER_MOLAR_KG;
        if dose_kg > available {
            return Err(LabError::Invalid("wash dose exceeds finite stock".into()));
        }
        let replace_kg = (held_kg * displacement).min(dose_kg);
        if replace_kg > 0.0 {
            self.transfer(b, paper, waste, replace_kg / held_kg, Selection::Liquid, r)?;
            self.transfer(b, wash, paper, replace_kg / available, Selection::Liquid, r)?;
        }
        let remaining_dose = dose_kg - replace_kg;
        if remaining_dose > 0.0 {
            let stock_kg =
                self.chemistry.water_mol(&self.vessel(b, wash)?.inventory)? * WATER_MOLAR_KG;
            self.transfer(
                b,
                wash,
                waste,
                (remaining_dose / stock_kg).min(1.0),
                Selection::Liquid,
                r,
            )?;
        }
        r.warnings.push(Warning::WashDisplacementApproximation);
        self.equilibrium(b, paper, r)?;
        self.equilibrium(b, waste, r)
    }

    /// Capability selection, not an unlocked-reaction flag. The M2 route is
    /// automatic only for Auto, with its own data ranges and explicit warning.
    pub(super) fn needs_m2(&self, b: &Bench, id: &str) -> Result<bool, LabError> {
        if self.equilibrium_settings.get(id).is_some_and(|s| {
            s.activity_model != LabActivityModel::Auto
                || s.atmosphere != AtmosphereBoundary::NoExchange
        }) {
            return Ok(false);
        }
        let v = self.vessel(b, id)?;
        let m = self.chemistry.mixture(&v.inventory)?;
        for s in m.amounts().keys() {
            if s.formula().composition().contains_key("Ba")
                || s.formula().composition().contains_key("Ag")
                || s.formula().composition().contains_key("N")
                    && s.formula().composition().get("O") == Some(&3)
            {
                return Ok(true);
            }
            if s.phase() == chemifacta_core::species::Phase::Solid
                && ["Mg(OH)2", "Ca(OH)2"].iter().any(|f| {
                    self.chemistry
                        .species(f, Phase::Solid)
                        .is_ok_and(|x| x == *s)
                })
            {
                return Ok(true);
            }
        }
        let water = self.chemistry.water_mol(&v.inventory)? * WATER_MOLAR_KG;
        if water > 0.0 {
            let mg = m
                .amount(&self.chemistry.species("Mg^2+", Phase::Aqueous)?)
                .0
                / water;
            let oh = m.amount(&self.chemistry.species("OH-", Phase::Aqueous)?).0 / water;
            let ksp = 10.0_f64.powf(
                self.chemistry
                    .equilibrium
                    .log10_k("ksp_brucite", Temperature(REFERENCE_K), Pressure(100000.0))
                    .map_err(chemistry::core_error)?,
            );
            // Conservative capability-selection heuristic, not a solubility law:
            // use the M2 hydroxide network for strongly alkaline feed. At lower
            // alkalinity retain M3a and its explicitly limited phase candidates.
            if oh >= 1e-3 && mg * oh * oh > ksp {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Dissociate M3a's secondary complexes exactly in atoms/charge. M2 then
    /// re-equilibrates all supported species; unsupported solids are not erased.
    pub(super) fn m2_inventory(
        &self,
        inventory: &[ChemicalAmount],
    ) -> Result<Vec<ChemicalAmount>, LabError> {
        let mut result = Vec::new();
        for a in inventory {
            let s = self.chemistry.species(&a.formula, a.phase)?;
            let products = if a.phase == Phase::Aqueous
                && s == self.chemistry.species("MgOH+", Phase::Aqueous)?
            {
                Some(["Mg^2+", "OH-"])
            } else if a.phase == Phase::Aqueous
                && s == self.chemistry.species("MgCO3", Phase::Aqueous)?
            {
                Some(["Mg^2+", "CO3^2-"])
            } else {
                None
            };
            if let Some(products) = products {
                result.extend(products.map(|f| ChemicalAmount {
                    formula: f.into(),
                    phase: Phase::Aqueous,
                    mol: a.mol,
                }));
            } else {
                result.push(a.clone());
            }
        }
        self.chemistry.normalize(&result)
    }

    pub(super) fn record_m2_evaluation(
        &self,
        id: &str,
        vessel: &Vessel,
        solved: &AqueousResult,
        delta: Option<f64>,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        let water_kg = self.chemistry.water_mol(&vessel.inventory)? * WATER_MOLAR_KG;
        let input_ionic = self
            .chemistry
            .mixture(&vessel.inventory)?
            .amounts()
            .iter()
            .filter(|(s, _)| s.phase() == chemifacta_core::species::Phase::Aqueous)
            .map(|(s, n)| 0.5 * n.0 * f64::from(s.formula().charge_number()).powi(2) / water_kg)
            .sum();
        if delta.is_none() {
            r.warnings.push(Warning::ReactionHeatUnevaluated);
        }
        r.warnings.push(Warning::EquilibriumEvaluation(EquilibriumEvaluation {
            vessel: id.into(), settings: self.equilibrium_settings.get(id).cloned().unwrap_or_default(),
            selected_model: LabActivityModel::Davies, temperature_k: vessel.temperature_k,
            temperature_range_k: [REFERENCE_K, REFERENCE_K], input_ionic_strength_mol_per_kg: input_ionic,
            ionic_strength_limit_mol_per_kg: 0.5, evaluated: true,
            output_ionic_strength_mol_per_kg: Some(solved.ionic_strength_mol_per_kg), water_activity: Some(1.0),
            warnings: vec!["M2 Davies capability fallback; dilute-solvent approximation; concentrated results are extrapolations".into()],
            co2_exchange_mol: 0.0, reaction_enthalpy_change_j: delta,
            unevaluated_heat_terms: if delta.is_none() { vec!["Reaction and complex-dissociation heat unevaluated (game simplification)".into()] } else { vec![] },
        }));
        Ok(())
    }
}
