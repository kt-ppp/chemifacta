//! NOTE2d (docs/research/NOTE2d.md): the blank test of a chemical analysis —
//! the same operation run with no sample, so its reading shows what the
//! reagents and the apparatus add. The model's reagents add nothing (no
//! hidden errors are modelled yet), so only the apparatus' own errors show
//! [provisional]. The analytical reagents are outside the bench's books, as
//! they are for a sample, so a blank takes time only: as long as the analysis
//! (and the steps a worked result needs first) [provisional].
//!
//! The ammonia assay of the fertilizer bench is a back titration whose blank
//! reads the whole standard volume, not nothing, so it has no blank here.

use crate::{Bench, Instrument, Lab, LabError, Measurement, Operation, StepResult, Unit};

/// Where the blank's reading stands when the analysis' own place is the
/// sample's container (the rubber bench).
pub const BLANK_PLACE: &str = "blank";

/// Whether `of` is an analysis with a blank test.
pub fn has_blank(of: &Operation) -> bool {
    matches!(
        of,
        Operation::CalculateIronFraction { .. }
            | Operation::CalculatePhosphorusFraction { .. }
            | Operation::TitrateFertilizerAcid { .. }
            | Operation::TitrateLot { .. }
            | Operation::TitrateCatholyte { .. }
            | Operation::AssayAvailableChlorine { .. }
            | Operation::AnalyseCellGas { .. }
            | Operation::HpTitrateAmmonia { .. }
            | Operation::HpMeasureGasWater { .. }
            | Operation::HpAnalyseGas { .. }
            | Operation::CoalAnalyseGas { .. }
            | Operation::CoalMeasureCarbonMonoxide { .. }
            | Operation::AssayCombinedSulphur { .. }
            | Operation::NitricTitrate { .. }
    )
}

/// How long the blank of `of` takes (s); `None` without a blank.
pub fn blank_seconds(of: &Operation) -> Option<f64> {
    match of {
        Operation::CalculateIronFraction { .. } => Some(crate::metallurgy::BLANK_IRON_SECONDS),
        Operation::CalculatePhosphorusFraction { .. } => {
            crate::fertilizer::blank_phosphorus_seconds()
        }
        Operation::TitrateFertilizerAcid { .. } => crate::fertilizer::operation_seconds(of),
        Operation::TitrateLot { .. } => crate::soap::operation_seconds(of),
        Operation::TitrateCatholyte { .. }
        | Operation::AssayAvailableChlorine { .. }
        | Operation::AnalyseCellGas { .. } => crate::chlor_alkali::operation_seconds(of),
        Operation::HpTitrateAmmonia { .. }
        | Operation::HpMeasureGasWater { .. }
        | Operation::HpAnalyseGas { .. }
        | Operation::CoalAnalyseGas { .. }
        | Operation::CoalMeasureCarbonMonoxide { .. } => {
            crate::high_pressure::operation_seconds(of)
        }
        Operation::AssayCombinedSulphur { .. } => crate::rubber::assay_seconds(),
        Operation::NitricTitrate { .. } => crate::nitric::operation_seconds(of),
        _ => None,
    }
}

/// A gravimetric result with no sample: the residue is the difference of the
/// two weighings of the empty vessel (their own errors only), worked as the
/// fraction of a sample of `sample_kg`.
pub(crate) fn gravimetric(
    factor: f64,
    sample_kg: f64,
    balance: &Instrument,
    time_s: f64,
    vessel: &str,
    instrument: &str,
    rng: &mut u64,
) -> Result<Measurement, LabError> {
    positive(sample_kg)?;
    let mut weigh = || {
        crate::instruments::measure(
            0.0,
            Unit::Kilogram,
            vessel,
            instrument,
            time_s,
            balance,
            rng,
        )
    };
    let (before, after) = (weigh()?, weigh()?);
    let per_kg = factor / sample_kg;
    let resolution = (per_kg * balance.resolution).max(f64::MIN_POSITIVE);
    Ok(Measurement {
        vessel: vessel.into(),
        instrument: instrument.into(),
        time_s,
        value: (after.value - before.value) * per_kg,
        unit: Unit::Fraction,
        resolution,
        standard_uncertainty: (before
            .standard_uncertainty
            .hypot(after.standard_uncertainty)
            * per_kg)
            .max(resolution / 12.0_f64.sqrt()),
        maximum_error: (before.maximum_error + after.maximum_error) * per_kg,
        calibration: before.calibration,
    })
}

/// A blank is worked for the sample's own mass or volume.
pub(crate) fn positive(amount: f64) -> Result<(), LabError> {
    if amount.is_finite() && amount > 0.0 {
        Ok(())
    } else {
        Err(LabError::Invalid(
            "a blank needs the sample's amount".into(),
        ))
    }
}

impl Lab {
    pub(crate) fn run_blank(
        &self,
        b: &mut Bench,
        of: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let seconds = blank_seconds(of)
            .ok_or_else(|| LabError::Invalid("this operation has no blank test".into()))?;
        match of {
            Operation::CalculateIronFraction {
                balance, sample_kg, ..
            } => self.blank_iron(b, balance, *sample_kg, seconds, r, rng),
            Operation::CalculatePhosphorusFraction {
                sample_kg, as_p2o5, ..
            } => self.blank_phosphorus(b, *sample_kg, *as_p2o5, seconds, r, rng),
            Operation::TitrateFertilizerAcid { .. } => {
                self.blank_fertilizer_titration(b, seconds, r, rng)
            }
            Operation::TitrateLot {
                sample_kg, method, ..
            } => self.blank_soap_titration(b, *sample_kg, *method, seconds, r, rng),
            Operation::TitrateCatholyte { sample_kg, .. } => {
                self.blank_catholyte(b, *sample_kg, seconds, r, rng)
            }
            Operation::AssayAvailableChlorine { sample_kg, .. } => {
                self.blank_available_chlorine(b, *sample_kg, seconds, r, rng)
            }
            Operation::AnalyseCellGas { .. } => self.blank_cell_gas(b, seconds, r, rng),
            Operation::HpTitrateAmmonia {
                sample_m3, acid_m3, ..
            } => self.blank_ammonia(b, *sample_m3, *acid_m3, seconds, r, rng),
            Operation::HpMeasureGasWater { sample_m3, .. } => {
                self.blank_gas_water(b, *sample_m3, seconds, r, rng)
            }
            Operation::HpAnalyseGas { .. } => self.blank_hempel(b, seconds, r, rng),
            Operation::CoalAnalyseGas { .. } => self.blank_coal_hempel(b, seconds, r, rng),
            Operation::CoalMeasureCarbonMonoxide { sample_m3, .. } => {
                self.blank_carbon_monoxide(b, *sample_m3, seconds, r, rng)
            }
            Operation::AssayCombinedSulphur { .. } => self.blank_sulphur(b, seconds, r, rng),
            Operation::NitricTitrate { lot, sample_kg } => {
                self.blank_nitric_titration(b, lot, *sample_kg, seconds, r, rng)
            }
            _ => Err(LabError::Invalid("this operation has no blank test".into())),
        }
    }
}
