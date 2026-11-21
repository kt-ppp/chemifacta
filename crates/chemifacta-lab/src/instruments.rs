use crate::{
    LabError,
    chemistry::{finite, nonnegative},
    model::*,
};

pub(crate) fn validate(i: &Instrument) -> Result<(), LabError> {
    if nonnegative(i.resolution, "resolution")? == 0.0 {
        return Err(LabError::Invalid(
            "instrument resolution must be positive".into(),
        ));
    }
    nonnegative(i.random_half_width, "random error half width")?;
    finite(i.systematic_bias, "systematic bias")?;
    finite(i.uncalibrated_bias, "uncalibrated bias")?;
    Ok(())
}

/// SplitMix64, wrapping integer arithmetic. The high 53 bits map to [0,1).
/// Only measurements consume this stream; no simulation operation uses it.
fn uniform(rng: &mut u64) -> f64 {
    *rng = rng.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *rng;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^= x >> 31;
    (x >> 11) as f64 / 9007199254740992.0
}

pub(crate) fn measure(
    truth: f64,
    unit: Unit,
    vessel: &str,
    instrument: &str,
    time_s: f64,
    i: &Instrument,
    rng: &mut u64,
) -> Result<Measurement, LabError> {
    let mut bias = i.systematic_bias;
    if matches!(
        i.kind,
        InstrumentKind::PhMeter | InstrumentKind::Voltmeter | InstrumentKind::Ammeter
    ) && i.calibration == Calibration::Uncalibrated
    {
        bias += i.uncalibrated_bias;
    }
    let error = (2.0 * uniform(rng) - 1.0) * i.random_half_width;
    let value = ((truth + bias + error) / i.resolution).round() * i.resolution;
    finite(value, "measurement")?;
    let standard_uncertainty =
        ((i.random_half_width / 3.0_f64.sqrt()).hypot(i.resolution / 12.0_f64.sqrt())).hypot(bias);
    let maximum_error = i.random_half_width + 0.5 * i.resolution + bias.abs();
    finite(standard_uncertainty, "measurement uncertainty")?;
    finite(maximum_error, "measurement bound")?;
    Ok(Measurement {
        vessel: vessel.into(),
        instrument: instrument.into(),
        time_s,
        value,
        unit,
        resolution: i.resolution,
        standard_uncertainty,
        maximum_error,
        calibration: i.calibration,
    })
}

pub(crate) fn indicate(ph: f64, vessel: &str, indicator: Indicator) -> Option<IndicatorReading> {
    // Merck COLORIZE YOUR LAB, pp.6-8. These are preparation-specific
    // transition intervals, not universal pKas or spectroscopic RGB colors.
    let (low, high, acid, middle, base) = match indicator {
        Indicator::Phenolphthalein => {
            // High-pH fading is outside this first-transition color model.
            if !(0.0..=11.0).contains(&ph) {
                return None;
            }
            (
                8.2,
                9.8,
                Color::Colorless,
                Color::RedViolet,
                Color::RedViolet,
            )
        }
        Indicator::MethylOrange => (3.1, 4.4, Color::Red, Color::Orange, Color::YellowOrange),
        Indicator::BromothymolBlue => (5.8, 7.6, Color::Yellow, Color::Green, Color::Blue),
    };
    if !ph.is_finite() || !(0.0..=14.0).contains(&ph) {
        return None;
    }
    let transition_fraction = ((ph - low) / (high - low)).clamp(0.0, 1.0);
    let color = if transition_fraction == 0.0 {
        acid
    } else if transition_fraction == 1.0 {
        base
    } else {
        middle
    };
    Some(IndicatorReading {
        vessel: vessel.into(),
        indicator,
        color,
        transition_fraction,
    })
}
