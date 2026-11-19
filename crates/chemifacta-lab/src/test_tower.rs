//! R2 small, finite stripping tower. Concentration assays are explicitly
//! ideal non-consuming probes with scenario resolution/noise, not a certified
//! NH3 analytical instrument. Inference sees readings and known preparation.
use crate::{
    ammonia_recovery::*,
    chemistry::{WATER_MOLAR_KG, core_error},
    *,
};
use chemifacta_core::{ammonia_recovery::AmmoniaRecoveryModel, mixture::Mixture};

pub const TOWER_INLET_CONCENTRATION: &str = "test-tower-inlet-concentration";
pub const TOWER_OUTLET_CONCENTRATION: &str = "test-tower-outlet-concentration";
pub const TOWER_EFFICIENCY: &str = "test-tower-inferred-stage-efficiency";
pub const TOWER_HETP: &str = "test-tower-inferred-hetp";
pub const TOWER_STRIPPING_RECOVERY: &str = "test-tower-measured-stripping-recovery";
pub const PILOT_TOTAL_RECOVERY: &str = "pilot-measured-total-recovery";
/// The pilot's absorber liquid: total ammonia per kg of its water.
pub const PILOT_RECOVERED_CONCENTRATION: &str = "pilot-recovered-concentration";
pub(crate) const CONCENTRATION_METER: &str = "recovery-concentration-meter";

pub fn run_test_tower(
    lab: &mut Lab,
    conditions: &RecoveryConditions,
) -> Result<StepResult, LabError> {
    if conditions.contactor.is_none() {
        return Err(LabError::Invalid(
            "select the test tower internals first".into(),
        ));
    }
    lab.execute(Operation::RunAmmoniaTestTower {
        vessel: FLASK.into(),
        lime_stock: LIME.into(),
        steam_stock: BOILER.into(),
        absorber: ABSORBER.into(),
        conditions: *conditions,
    })
}

impl Lab {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn test_ammonia_tower(
        &self,
        b: &mut Bench,
        vessel: &str,
        lime_stock: &str,
        steam_stock: &str,
        absorber: &str,
        conditions: &RecoveryConditions,
        analytical: bool,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        conditions.validate().map_err(core_error)?;
        if (analytical && conditions.contactor.is_none())
            || conditions.residence_seconds().map_err(core_error)? <= 0.0
        {
            return Err(LabError::Invalid(
                "test tower requires selected internals and positive residence time".into(),
            ));
        }
        let initial = self.vessel(b, vessel)?;
        let initial_mix = self.chemistry.mixture(&initial.inventory)?;
        let allowed = [
            self.chemistry.species("H2O", Phase::Liquid)?,
            self.chemistry.species("NH4+", Phase::Aqueous)?,
            self.chemistry.species("Cl-", Phase::Aqueous)?,
        ];
        if initial_mix
            .amounts()
            .iter()
            .any(|(species, amount)| amount.0 > 1e-12 && !allowed.contains(species))
        {
            return Err(LabError::Invalid(
                "test tower inverse assay requires the known NH4Cl/water preparation".into(),
            ));
        }
        let initial_water_kg = self.chemistry.water_mol(&initial.inventory)? * WATER_MOLAR_KG;
        let inlet_truth = self.total_ammonia_mol(&initial.inventory)? / initial_water_kg;
        let original_absorber_nh3 = self.total_ammonia_mol(&self.vessel(b, absorber)?.inventory)?;
        // Material operation is exactly the shared core model. No research
        // state and no inferred result is supplied to the physical calculation.
        self.distill_ammonia(
            b,
            vessel,
            lime_stock,
            steam_stock,
            absorber,
            conditions,
            analytical,
            r,
        )?;
        let remaining = self.vessel(b, vessel)?;
        let outlet_water_kg = self.chemistry.water_mol(&remaining.inventory)? * WATER_MOLAR_KG;
        let outlet_truth = self.total_ammonia_mol(&remaining.inventory)? / outlet_water_kg;
        let meter = b
            .instruments
            .get(CONCENTRATION_METER)
            .ok_or_else(|| LabError::MissingEquipment(CONCENTRATION_METER.into()))?;
        let reading = |truth, name, rng: &mut u64| {
            crate::instruments::measure(
                truth,
                Unit::MolPerKilogramWater,
                vessel,
                name,
                b.elapsed_s,
                meter,
                rng,
            )
        };
        let inlet = reading(inlet_truth, TOWER_INLET_CONCENTRATION, rng)?;
        let outlet = reading(outlet_truth, TOWER_OUTLET_CONCENTRATION, rng)?;
        r.measurements.extend([inlet.clone(), outlet.clone()]);
        // Below detection there is no identifiable efficiency/HETP. A real
        // blank contributes its zero-compatible inlet reading as the control.
        if inlet.value <= inlet.maximum_error {
            return Ok(());
        }
        let packed = matches!(conditions.contactor, Some(ContactorDesign::Packed { .. }));
        let model = AmmoniaRecoveryModel::builtin().map_err(core_error)?;
        let water_species = self.chemistry.species("H2O", Phase::Liquid)?;
        let steam_species = self.chemistry.species("H2O", Phase::Gas)?;
        let nh4_species = self.chemistry.species("NH4+", Phase::Aqueous)?;
        let nh3_species = self.chemistry.species("NH3", Phase::Aqueous)?;
        let evaluate_inverse = |inverse_feed: &Mixture, parameter: f64| {
            let result = if packed {
                model.strip_with_hetp(inverse_feed, conditions, parameter)
            } else {
                model.strip_with_efficiency(inverse_feed, conditions, parameter)
            }
            .map_err(core_error)?;
            let res_water_kg = result.residual.amount(&water_species).0 * WATER_MOLAR_KG;
            if res_water_kg <= 0.0 {
                return Err(LabError::Invalid(
                    "inverse tower residual contains no liquid water".into(),
                ));
            }
            let res_nh3_mol =
                result.residual.amount(&nh4_species).0 + result.residual.amount(&nh3_species).0;
            Ok::<_, LabError>((res_nh3_mol / res_water_kg, result))
        };
        let infer = |target_conc: f64, input_mol: f64, tol: f64| -> Result<Option<f64>, LabError> {
            let inverse_feed = self.tower_inverse_feed(input_mol, initial_water_kg, conditions)?;
            let (mut lo, mut hi) = if packed { (0.05, 20.0) } else { (0.0, 1.0) };
            let a = evaluate_inverse(&inverse_feed, lo)?.0;
            let z = evaluate_inverse(&inverse_feed, hi)?.0;
            if (a - z).abs() < 1e-10 || target_conc < a.min(z) - tol || target_conc > a.max(z) + tol
            {
                return Ok(None);
            }
            let target = target_conc.clamp(a.min(z), a.max(z));
            for _ in 0..24 {
                let midpoint = 0.5 * (lo + hi);
                let value = evaluate_inverse(&inverse_feed, midpoint)?.0;
                if (value < target) == (z > a) {
                    lo = midpoint;
                } else {
                    hi = midpoint;
                }
            }
            Ok(Some(0.5 * (lo + hi)))
        };
        let measured_input = inlet.value * initial_water_kg;
        let minimum_input = (inlet.value - inlet.maximum_error) * initial_water_kg;
        let maximum_input = (inlet.value + inlet.maximum_error) * initial_water_kg;
        let inferred_mid = infer(outlet.value.max(0.0), measured_input, outlet.maximum_error)?;
        let inverse_mid = self.tower_inverse_feed(measured_input, initial_water_kg, conditions)?;
        let (_, mid_result) = evaluate_inverse(
            &inverse_mid,
            inferred_mid.unwrap_or(if packed { 1.0 } else { 0.5 }),
        )?;
        let condensate_kg = (mid_result.steam_feed.amount(&water_species).0
            - mid_result.vent.amount(&steam_species).0)
            .max(0.0)
            * WATER_MOLAR_KG;

        // Milk water and steam condensation (from the measured inlet/outlet
        // inverse balance) enter the liquid; finite basification dissolution
        // water stays bounded (0..2 mol/mol charged lime), with no hidden state read.
        let measured_fraction = |input_mol: f64, output_concentration: f64, conversion: f64| {
            let lime = 0.5 * input_mol * conditions.lime_stoichiometric_ratio;
            let known_water = initial_water_kg
                + conditions.lime_stage.milk_water_kg(lime)
                + condensate_kg
                + conversion * 2.0 * lime * WATER_MOLAR_KG;
            (1.0 - output_concentration.max(0.0) * known_water / input_mol).clamp(0.0, 1.0)
        };
        let fraction = measured_fraction(measured_input, outlet.value, 0.5);
        let low_fraction =
            measured_fraction(minimum_input, outlet.value + outlet.maximum_error, 1.0);
        let high_fraction =
            measured_fraction(maximum_input, outlet.value - outlet.maximum_error, 0.0);
        let fraction_bound = (fraction - low_fraction)
            .abs()
            .max((high_fraction - fraction).abs())
            .max(1e-10);
        let calibrated = if inlet.calibration == Calibration::Calibrated
            && outlet.calibration == Calibration::Calibrated
        {
            Calibration::Calibrated
        } else {
            Calibration::Uncalibrated
        };
        r.measurements.push(derived_measurement(
            vessel,
            TOWER_STRIPPING_RECOVERY,
            b.elapsed_s,
            fraction,
            Unit::Fraction,
            fraction_bound,
            calibrated,
        ));

        if let (Some(value), Some(low), Some(high)) = (
            inferred_mid,
            infer(
                outlet.value + outlet.maximum_error,
                minimum_input,
                2.0 * outlet.maximum_error,
            )?,
            infer(
                (outlet.value - outlet.maximum_error).max(0.0),
                maximum_input,
                2.0 * outlet.maximum_error,
            )?,
        ) {
            let numeric_allowance = if packed { 20.0 } else { 1.0 } / 2.0_f64.powi(24);
            let bound = (value - low).abs().max((value - high).abs()) + numeric_allowance;
            r.measurements.push(derived_measurement(
                vessel,
                if packed { TOWER_HETP } else { TOWER_EFFICIENCY },
                b.elapsed_s,
                value,
                if packed { Unit::Metre } else { Unit::Fraction },
                bound,
                calibrated,
            ));
        }
        if !analytical {
            let bottle = self.vessel(b, absorber)?;
            let bottle_water_kg = self.chemistry.water_mol(&bottle.inventory)? * WATER_MOLAR_KG;
            let captured_mol =
                (self.total_ammonia_mol(&bottle.inventory)? - original_absorber_nh3).max(0.0);
            if bottle_water_kg <= 0.0 {
                return Ok(());
            }
            let capture = crate::instruments::measure(
                captured_mol / bottle_water_kg,
                Unit::MolPerKilogramWater,
                absorber,
                PILOT_RECOVERED_CONCENTRATION,
                b.elapsed_s,
                meter,
                rng,
            )?;
            let water_ratio = bottle_water_kg / initial_water_kg;
            let total = (water_ratio * capture.value / inlet.value).clamp(0.0, 1.0);
            let error = (water_ratio
                * (capture.maximum_error / inlet.value
                    + capture.value.abs() * inlet.maximum_error
                        / (inlet.value * (inlet.value - inlet.maximum_error))))
                .max(1e-8);
            r.measurements.push(capture);
            r.measurements.push(derived_measurement(
                absorber,
                PILOT_TOTAL_RECOVERY,
                b.elapsed_s,
                total,
                Unit::Fraction,
                error,
                calibrated,
            ));
        }
        Ok(())
    }

    pub(crate) fn total_ammonia_mol(&self, amounts: &[ChemicalAmount]) -> Result<f64, LabError> {
        let mixture = self.chemistry.mixture(amounts)?;
        Ok(mixture
            .amount(&self.chemistry.species("NH4+", Phase::Aqueous)?)
            .0
            + mixture
                .amount(&self.chemistry.species("NH3", Phase::Aqueous)?)
                .0)
    }

    fn tower_inverse_feed(
        &self,
        ammonia_mol: f64,
        water_kg: f64,
        c: &RecoveryConditions,
    ) -> Result<Mixture, LabError> {
        let amount = |formula: &str, phase, mol| ChemicalAmount {
            formula: formula.into(),
            phase,
            mol,
        };
        self.chemistry.mixture(&[
            amount(
                "H2O",
                Phase::Liquid,
                (water_kg
                    + c.lime_stage
                        .milk_water_kg(0.5 * ammonia_mol * c.lime_stoichiometric_ratio))
                    / WATER_MOLAR_KG,
            ),
            amount("NH4+", Phase::Aqueous, ammonia_mol),
            amount("Cl-", Phase::Aqueous, ammonia_mol),
            amount(
                "Ca(OH)2",
                Phase::Solid,
                0.5 * ammonia_mol * c.lime_stoichiometric_ratio,
            ),
        ])
    }
}

pub(crate) fn derived_measurement(
    vessel: &str,
    instrument: &str,
    time_s: f64,
    value: f64,
    unit: Unit,
    bound: f64,
    calibration: Calibration,
) -> Measurement {
    // Equivalent uniform-interval uncertainty proxy for a derived nonlinear
    // result, not a certified distribution or a confidence interval.
    Measurement {
        vessel: vessel.into(),
        instrument: instrument.into(),
        time_s,
        value,
        unit,
        resolution: 1e-8,
        standard_uncertainty: bound / 3.0_f64.sqrt(),
        maximum_error: bound,
        calibration,
    }
}
