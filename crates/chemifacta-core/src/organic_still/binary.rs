//! The bench still for ethanol and water at atmospheric pressure: Rayleigh's
//! measured liquid-vapour strengths (interpolated linearly between the
//! points) and Noyes and Warfel's boiling points (docs/core/ORG1c.md).
//!
//! The still has `N` theoretical stages [simplification: McCabe-Thiele steps
//! at total reflux, no reflux ratio, no heat of mixing]. A pot liquid of
//! ethanol mass fraction x gives a head vapour y_N = f(f(...f(x))); the head
//! thermometer shows that vapour's dew point. The pot follows Rayleigh's
//! equation dW/W = dx/(y_N - x), integrated in ln x, and every amount is a
//! difference of pot contents, so ethanol and water are conserved exactly
//! whatever the integration error.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{
    EnergyBalance, HOLDUP_MATERIAL, REFERENCE_K, RESIDUE_MATERIAL, Receiver,
    SPIRIT_MIXTURE_MATERIAL, StillError, StillRun, VENT_MATERIAL, audit, audit_products,
    data::{self, Thermal},
};
use crate::{
    element::ElementTable,
    formula::Formula,
    ledger::Ledger,
    organic::{OrganicComponent, OrganicLot},
    species::Phase,
};

pub const ETHANOL_RECORD: &str = "substance.ethanol";
pub const WATER_RECORD: &str = crate::metallurgy::lot::WATER_RECORD;

const CELSIUS_ZERO_K: f64 = 273.15;
/// Bisection steps (the interval halves each time).
const BISECTIONS: usize = 80;

/// The measured equilibrium, from pure water to the 96 % mixture.
#[derive(Debug, Clone)]
pub struct Equilibrium {
    liquid: Vec<f64>,
    vapour: Vec<f64>,
    /// (ethanol mass fraction, boiling point K), falling to the azeotrope.
    boiling: Vec<(f64, f64)>,
}

/// Linear interpolation of rising `xs` (the caller keeps `x` in range).
fn interpolate(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    let i = xs.partition_point(|v| *v <= x).clamp(1, xs.len() - 1);
    let (x0, x1, y0, y1) = (xs[i - 1], xs[i], ys[i - 1], ys[i]);
    y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}

impl Equilibrium {
    pub fn measured() -> Result<&'static Self, StillError> {
        static E: OnceLock<Result<Equilibrium, StillError>> = OnceLock::new();
        E.get_or_init(|| {
            let d = data::vle()?;
            let az = d.azeotrope_ethanol_mass_fraction;
            let used = d.equilibrium_points.iter().filter(|p| p.used);
            let liquid = std::iter::once(0.0)
                .chain(used.clone().map(|p| p.liquid))
                .chain(std::iter::once(az))
                .collect();
            let vapour = std::iter::once(0.0)
                .chain(used.map(|p| p.vapour))
                .chain(std::iter::once(az))
                .collect();
            let boiling = d
                .boiling_points_c
                .iter()
                .filter(|p| p[0] <= az * 100.0 + 1e-9)
                .map(|p| (p[0] / 100.0, p[1] + CELSIUS_ZERO_K))
                .collect();
            Ok(Equilibrium {
                liquid,
                vapour,
                boiling,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
    }

    pub fn azeotrope(&self) -> f64 {
        self.liquid[self.liquid.len() - 1]
    }

    fn within(&self, x: f64) -> Result<f64, StillError> {
        if x >= 0.0 && x <= self.azeotrope() + 1e-12 {
            Ok(x.min(self.azeotrope()))
        } else {
            Err(StillError::Range(
                "strength outside the measured equilibrium (above 96 %)",
            ))
        }
    }

    /// Vapour strength over a liquid of ethanol mass fraction `x`.
    pub fn vapour(&self, x: f64) -> Result<f64, StillError> {
        Ok(interpolate(&self.liquid, &self.vapour, self.within(x)?))
    }

    /// The liquid a vapour of strength `y` is in equilibrium with.
    pub fn liquid_for_vapour(&self, y: f64) -> Result<f64, StillError> {
        Ok(interpolate(&self.vapour, &self.liquid, self.within(y)?))
    }

    /// Boiling point of a liquid of strength `x`, K.
    pub fn bubble_k(&self, x: f64) -> Result<f64, StillError> {
        let x = self.within(x)?;
        let i = self
            .boiling
            .partition_point(|p| p.0 <= x)
            .clamp(1, self.boiling.len() - 1);
        let ((x0, t0), (x1, t1)) = (self.boiling[i - 1], self.boiling[i]);
        Ok(t0 + (t1 - t0) * (x - x0) / (x1 - x0))
    }

    /// Dew point of a vapour of strength `y`, K.
    pub fn dew_k(&self, y: f64) -> Result<f64, StillError> {
        self.bubble_k(self.liquid_for_vapour(y)?)
    }

    /// Head vapour of a still of `stages` theoretical stages over a pot of
    /// strength `x` (a fraction of a stage is a fraction of its step).
    pub fn head_vapour(&self, x: f64, stages: f64) -> Result<f64, StillError> {
        if !(stages.is_finite() && stages >= 0.0) {
            return Err(StillError::Input("stages must be nonnegative"));
        }
        let whole = stages.floor();
        let mut z = self.within(x)?;
        for _ in 0..whole as usize {
            z = self.vapour(z)?;
        }
        let part = stages - whole;
        if part > 0.0 {
            z += part * (self.vapour(z)? - z);
        }
        Ok(z)
    }

    /// Head thermometer over a pot of strength `x`, K.
    pub fn head_temperature_k(&self, x: f64, stages: f64) -> Result<f64, StillError> {
        self.dew_k(self.head_vapour(x, stages)?)
    }

    /// Pot strength at which the head reaches `t`, at most `x` (the pot only
    /// weakens as the run goes on).
    fn pot_when_head_reaches(&self, t: f64, x: f64, stages: f64) -> Result<f64, StillError> {
        if t <= self.head_temperature_k(x, stages)? {
            return Ok(x);
        }
        let (mut low, mut high) = (0.0, x);
        for _ in 0..BISECTIONS {
            let mid = 0.5 * (low + high);
            if self.head_temperature_k(mid, stages)? > t {
                low = mid;
            } else {
                high = mid;
            }
        }
        Ok(0.5 * (low + high))
    }

    /// d ln W / d ln x of Rayleigh's equation.
    fn slope(&self, x: f64, stages: f64) -> Result<f64, StillError> {
        let y = self.head_vapour(x, stages)?;
        if y <= x {
            return Err(StillError::Range("no enrichment at this strength"));
        }
        Ok(x / (y - x))
    }

    /// Boil a pot of `mass` kg from strength `from` down to `to`, calling
    /// `step(distillate kg, its ethanol kg, mid strength)` for each Simpson
    /// step. Returns the pot's mass at `to`.
    fn boil_down(
        &self,
        mass: f64,
        from: f64,
        to: f64,
        stages: f64,
        mut step: impl FnMut(f64, f64, f64) -> Result<(), StillError>,
    ) -> Result<f64, StillError> {
        let n = data::settings()?.binary.integration_steps;
        let (u0, u1) = (from.ln(), to.ln());
        let h = (u1 - u0) / f64::from(n);
        let (mut w, mut x) = (mass, from);
        let mut g = self.slope(x, stages)?;
        for i in 1..=n {
            let u = u0 + h * f64::from(i);
            let next_x = if i == n { to } else { u.exp() };
            let mid_x = (u - 0.5 * h).exp();
            let next_g = self.slope(next_x, stages)?;
            let mid_g = self.slope(mid_x, stages)?;
            let next_w = w * (h / 6.0 * (g + 4.0 * mid_g + next_g)).exp();
            step(w - next_w, w * x - next_w * next_x, mid_x)?;
            (w, x, g) = (next_w, next_x, next_g);
        }
        Ok(w)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StillKind {
    /// A plain retort: one equilibrium stage [simplification].
    #[default]
    SimpleRetort,
    /// A still with a fractionating head [provisional number of stages].
    FractionatingColumn,
}

impl StillKind {
    pub fn stages(self) -> Result<f64, StillError> {
        let b = &data::settings()?.binary;
        Ok(match self {
            Self::SimpleRetort => b.simple_retort_stages,
            Self::FractionatingColumn => b.fractionating_column_stages,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BinaryStillSettings {
    pub still: StillKind,
    /// Upper boundaries of the receivers at the still head, rising; the run
    /// stops when the head reaches the last.
    pub cut_temperatures_k: Vec<f64>,
    pub pressure_pa: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefluxSettings {
    pub still: StillKind,
    /// Distillate drawn from the head after the total reflux.
    pub sample_kg: f64,
    pub reflux_s: f64,
    pub pressure_pa: f64,
}

/// Ethanol and water, kg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spirit {
    pub ethanol_kg: f64,
    pub water_kg: f64,
}

impl Spirit {
    pub fn mass_kg(&self) -> f64 {
        self.ethanol_kg + self.water_kg
    }

    /// Ethanol mass fraction (0 for an empty spirit).
    pub fn strength(&self) -> f64 {
        if self.mass_kg() > 0.0 {
            self.ethanol_kg / self.mass_kg()
        } else {
            0.0
        }
    }
}

fn molar_mass_kg(
    record: &str,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<f64, StillError> {
    let formula = ledger
        .get(record)
        .and_then(|r| r.structure.as_ref())
        .and_then(|s| s.formula.as_deref())
        .ok_or_else(|| StillError::Data(format!("no formula for {record}")))?;
    let formula = Formula::parse(formula, elements).map_err(|e| StillError::Data(e.to_string()))?;
    Ok(formula
        .molar_mass(elements)
        .map_err(|e| StillError::Data(e.to_string()))?
        .0)
}

/// The ethanol and water of a lot; anything else in it is refused.
pub fn spirit_of(
    lot: &OrganicLot,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Spirit, StillError> {
    lot.validate(ledger, elements)?;
    if !lot.unidentified.is_empty()
        || !lot.polymers.is_empty()
        || lot
            .components
            .iter()
            .any(|c| c.record != ETHANOL_RECORD && c.record != WATER_RECORD)
    {
        return Err(StillError::Range(
            "the bench still's data cover ethanol and water only",
        ));
    }
    let kg = |record: &str| -> Result<f64, StillError> {
        let mol: f64 = lot
            .components
            .iter()
            .filter(|c| c.record == record)
            .map(|c| c.mol)
            .sum();
        Ok(mol * molar_mass_kg(record, ledger, elements)?)
    };
    Ok(Spirit {
        ethanol_kg: kg(ETHANOL_RECORD)?,
        water_kg: kg(WATER_RECORD)?,
    })
}

/// A lot of ethanol and water (`None` when empty).
pub fn spirit_lot(
    material: &str,
    origin: &str,
    spirit: Spirit,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Option<OrganicLot>, StillError> {
    let mut components = Vec::new();
    for (record, kg) in [
        (ETHANOL_RECORD, spirit.ethanol_kg),
        (WATER_RECORD, spirit.water_kg),
    ] {
        if kg > 0.0 {
            components.push(OrganicComponent {
                record: record.into(),
                phase: Phase::Liquid,
                mol: kg / molar_mass_kg(record, ledger, elements)?,
            });
        }
    }
    if components.is_empty() {
        return Ok(None);
    }
    Ok(Some(OrganicLot::new(
        material,
        origin,
        components,
        Vec::new(),
        ledger,
        elements,
    )?))
}

fn liquid_j(t: &Thermal, s: Spirit, kelvin: f64) -> f64 {
    (s.ethanol_kg * t.ethanol.cp_j_per_kg_k + s.water_kg * t.water.cp_j_per_kg_k)
        * (kelvin - REFERENCE_K)
}

fn vapour_j(t: &Thermal, s: Spirit, kelvin: f64) -> f64 {
    liquid_j(t, s, kelvin)
        + s.ethanol_kg * t.ethanol.latent_j_per_kg
        + s.water_kg * t.water.latent_j_per_kg
}

fn check_charge(
    charge: &OrganicLot,
    pressure_pa: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Spirit, StillError> {
    let p = &data::settings()?.binary;
    if !(pressure_pa >= p.minimum_pressure_pa && pressure_pa <= p.maximum_pressure_pa) {
        return Err(StillError::Range("pressure outside the atmospheric data"));
    }
    let spirit = spirit_of(charge, ledger, elements)?;
    if !(spirit.mass_kg() >= p.minimum_charge_kg && spirit.mass_kg() <= p.maximum_charge_kg) {
        return Err(StillError::Range("charge outside the bench still"));
    }
    if spirit.strength() >= Equilibrium::measured()?.azeotrope() {
        return Err(StillError::Range(
            "strength outside the measured equilibrium (above 96 %)",
        ));
    }
    Ok(spirit)
}

/// What the pot gives over a stretch of a run.
#[derive(Debug, Clone, Copy, Default)]
struct Vapour {
    ethanol_kg: f64,
    water_kg: f64,
    enthalpy_j: f64,
}

impl Vapour {
    fn spirit(&self, share: f64) -> Spirit {
        Spirit {
            ethanol_kg: self.ethanol_kg * share,
            water_kg: self.water_kg * share,
        }
    }
}

/// Boil the pot from (`mass`, `from`) to `to` and collect the vapour with its
/// enthalpy at the head temperature.
fn collect(
    eq: &Equilibrium,
    mass: f64,
    from: f64,
    to: f64,
    stages: f64,
) -> Result<(f64, Vapour), StillError> {
    let thermal = data::thermal()?;
    let mut v = Vapour::default();
    let left = eq.boil_down(mass, from, to, stages, |d, e, x| {
        if d < -1e-15 * mass || e < -1e-15 * mass || d - e < -1e-12 * mass {
            return Err(StillError::Balance(
                "a distillate step took a negative amount".into(),
            ));
        }
        let step = Spirit {
            ethanol_kg: e,
            water_kg: d - e,
        };
        v.ethanol_kg += step.ethanol_kg;
        v.water_kg += step.water_kg;
        v.enthalpy_j += vapour_j(thermal, step, eq.head_temperature_k(x, stages)?);
        Ok(())
    })?;
    Ok((left, v))
}

/// Distil a charge of ethanol and water into temperature cuts.
pub fn distill(
    charge: &OrganicLot,
    settings: &BinaryStillSettings,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<StillRun, StillError> {
    let p = &data::settings()?.binary;
    let spirit = check_charge(charge, settings.pressure_pa, ledger, elements)?;
    let cuts = &settings.cut_temperatures_k;
    if cuts.is_empty() {
        return Err(StillError::Input("choose at least one cut temperature"));
    }
    if cuts
        .iter()
        .any(|t| !(*t >= p.minimum_cut_temperature_k && *t <= p.maximum_cut_temperature_k))
    {
        return Err(StillError::Range(
            "cut temperature outside the still's range",
        ));
    }
    if cuts.windows(2).any(|w| w[0] >= w[1]) {
        return Err(StillError::Input("cut temperatures must rise"));
    }
    let eq = Equilibrium::measured()?;
    let thermal = data::thermal()?;
    let stages = settings.still.stages()?;
    let mut x = spirit.strength();
    let mut mass = spirit.mass_kg();
    let first_drop_k = eq.head_temperature_k(x, stages)?;
    let mut pieces = Vec::with_capacity(cuts.len());
    for &t in cuts {
        let to = eq.pot_when_head_reaches(t, x, stages)?;
        let vapour = if to < x {
            let (left, v) = collect(eq, mass, x, to, stages)?;
            mass = left;
            x = to;
            v
        } else {
            Vapour::default()
        };
        pieces.push(vapour);
    }
    let end_k = eq.bubble_k(x)?;
    let origin = format!("still:{}", charge.origin);
    let (h, v) = (p.holdup_fraction, p.vent_fraction);
    let kept = 1.0 - h - v;
    let mut receivers = Vec::with_capacity(cuts.len());
    let mut lower = None;
    let mut total = Vapour::default();
    for (&upper_k, piece) in cuts.iter().zip(&pieces) {
        total.ethanol_kg += piece.ethanol_kg;
        total.water_kg += piece.water_kg;
        total.enthalpy_j += piece.enthalpy_j;
        receivers.push(Receiver {
            lower_k: lower,
            upper_k,
            lot: spirit_lot(
                SPIRIT_MIXTURE_MATERIAL,
                &origin,
                piece.spirit(kept),
                ledger,
                elements,
            )?,
        });
        lower = Some(upper_k);
    }
    let residue = Spirit {
        ethanol_kg: mass * x,
        water_kg: mass * (1.0 - x),
    };
    let residue_j = liquid_j(thermal, residue, end_k);
    let feed_j = liquid_j(thermal, spirit, REFERENCE_K);
    let energy = EnergyBalance::closed(
        feed_j,
        residue_j + total.enthalpy_j - feed_j,
        liquid_j(thermal, total.spirit(kept), REFERENCE_K),
        residue_j,
        v * total.enthalpy_j,
        liquid_j(thermal, total.spirit(h), REFERENCE_K),
        (1.0 - v) * total.enthalpy_j - liquid_j(thermal, total.spirit(1.0 - v), REFERENCE_K),
    );
    let run = StillRun {
        receivers,
        residue: spirit_lot(RESIDUE_MATERIAL, &origin, residue, ledger, elements)?,
        vent: spirit_lot(VENT_MATERIAL, &origin, total.spirit(v), ledger, elements)?,
        holdup: spirit_lot(HOLDUP_MATERIAL, &origin, total.spirit(h), ledger, elements)?,
        first_drop_k: Some(first_drop_k),
        end_temperature_k: end_k,
        energy,
        assumptions: vec![
            "Rayleigh's (1902) strengths and Noyes and Warfel's boiling points, interpolated linearly".into(),
            "theoretical stages at total reflux; no heat of mixing; constant heat values".into(),
            "provisional shares of the distillate held by the still and lost uncondensed".into(),
        ],
    };
    audit(charge, &run, ledger, elements)?;
    Ok(run)
}

/// A sample drawn from the head after boiling at total reflux.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefluxRun {
    pub sample: OrganicLot,
    pub residue: OrganicLot,
    /// Head thermometer while the sample was drawn.
    pub head_temperature_k: f64,
    pub end_temperature_k: f64,
    pub energy: EnergyBalance,
}

/// Boil at total reflux and draw a small sample from the head: the measured
/// check of the still's stages.
pub fn reflux_sample(
    charge: &OrganicLot,
    settings: &RefluxSettings,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<RefluxRun, StillError> {
    let all = data::settings()?;
    let spirit = check_charge(charge, settings.pressure_pa, ledger, elements)?;
    let r = &all.reflux;
    if !(settings.reflux_s >= r.minimum_reflux_s && settings.reflux_s <= r.maximum_reflux_s) {
        return Err(StillError::Range("reflux time outside the still's range"));
    }
    let m = spirit.mass_kg();
    if !(settings.sample_kg > 0.0 && settings.sample_kg <= r.maximum_sample_fraction * m) {
        return Err(StillError::Range(
            "sample must be a small share of the charge",
        ));
    }
    let x0 = spirit.strength();
    if x0 <= 0.0 {
        return Err(StillError::Range("a reflux check needs a spirit"));
    }
    let eq = Equilibrium::measured()?;
    let thermal = data::thermal()?;
    let stages = settings.still.stages()?;
    // The pot strength at which exactly the sample has come over.
    let target = m - settings.sample_kg;
    let (mut low, mut high) = (0.0, x0);
    for _ in 0..BISECTIONS {
        let mid = 0.5 * (low + high);
        if mid <= 0.0 || eq.boil_down(m, x0, mid, stages, |_, _, _| Ok(()))? < target {
            low = mid;
        } else {
            high = mid;
        }
    }
    let x1 = 0.5 * (low + high);
    let (left, vapour) = collect(eq, m, x0, x1, stages)?;
    let sample = vapour.spirit(1.0);
    let residue = Spirit {
        ethanol_kg: left * x1,
        water_kg: left * (1.0 - x1),
    };
    let end_k = eq.bubble_k(x1)?;
    let origin = format!("still:{}", charge.origin);
    let sample_lot = spirit_lot(SPIRIT_MIXTURE_MATERIAL, &origin, sample, ledger, elements)?
        .ok_or_else(|| StillError::Balance("empty sample".into()))?;
    let residue_lot = spirit_lot(RESIDUE_MATERIAL, &origin, residue, ledger, elements)?
        .ok_or_else(|| StillError::Balance("empty residue".into()))?;
    // The vapour condensed back during total reflux gives all of its heat to
    // the condenser [simplification: the burner runs at its working power].
    let reflux_j = all.time.heater_power_w * settings.reflux_s;
    let feed_j = liquid_j(thermal, spirit, REFERENCE_K);
    let residue_j = liquid_j(thermal, residue, end_k);
    let sample_j = liquid_j(thermal, sample, REFERENCE_K);
    let energy = EnergyBalance::closed(
        feed_j,
        residue_j + vapour.enthalpy_j - feed_j + reflux_j,
        sample_j,
        residue_j,
        0.0,
        0.0,
        vapour.enthalpy_j - sample_j + reflux_j,
    );
    let run = RefluxRun {
        sample: sample_lot,
        residue: residue_lot,
        head_temperature_k: eq.head_temperature_k(x0, stages)?,
        end_temperature_k: end_k,
        energy,
    };
    audit_products(
        charge,
        &[&run.sample, &run.residue],
        &run.energy,
        ledger,
        elements,
    )?;
    Ok(run)
}

/// Specific gravity (15 C, water at 15 C) of a spirit of ethanol mass
/// fraction `strength`, between the table's whole per cents.
pub fn specific_gravity(strength: f64) -> Result<f64, StillError> {
    let table = &data::density()?.specific_gravity;
    if !(0.0..=1.0).contains(&strength) {
        return Err(StillError::Input("strength must lie between 0 and 1"));
    }
    let p = strength * 100.0;
    let i = (p.floor() as usize).min(99);
    Ok(table[i] + (table[i + 1] - table[i]) * (p - i as f64))
}

/// The strength a specific gravity stands for, and how much it changes per
/// unit of gravity. A reading beyond either end of the table has none.
pub fn strength_from_gravity(gravity: f64) -> Result<(f64, f64), StillError> {
    let table = &data::density()?.specific_gravity;
    if !(gravity <= table[0] && gravity >= table[100]) {
        return Err(StillError::Range(
            "specific gravity reading outside the table",
        ));
    }
    // The table falls: the interval whose ends hold the reading.
    let i = table
        .partition_point(|g| *g > gravity)
        .clamp(1, table.len() - 1);
    let (high, low) = (table[i - 1], table[i]);
    let per_percent = high - low;
    let percent = (i - 1) as f64 + (high - gravity) / per_percent;
    Ok((percent / 100.0, 0.01 / per_percent))
}

/// The theoretical stages that make a head sample of strength `distillate`
/// from a pot of strength `pot`, from readings only.
pub fn stages_from_strengths(pot: f64, distillate: f64) -> Result<f64, StillError> {
    let eq = Equilibrium::measured()?;
    let maximum = data::settings()?.binary.maximum_stages;
    if !(pot.is_finite() && distillate.is_finite()) {
        return Err(StillError::Input("strengths must be numbers"));
    }
    if pot <= 0.0 {
        return Err(StillError::Range("a reflux check needs a spirit"));
    }
    if pot >= eq.azeotrope() {
        return Err(StillError::Range(
            "strength outside the measured equilibrium (above 96 %)",
        ));
    }
    // A head sample at or past the 96 % mixture is richer than any still.
    if distillate >= eq.azeotrope() {
        return Err(StillError::Range(
            "richer than any still of the allowed stages",
        ));
    }
    if distillate <= pot {
        return Err(StillError::Range(
            "the distillate is no richer than the pot",
        ));
    }
    if distillate > eq.head_vapour(pot, maximum)? {
        return Err(StillError::Range(
            "richer than any still of the allowed stages",
        ));
    }
    let (mut low, mut high) = (0.0, maximum);
    for _ in 0..BISECTIONS {
        let mid = 0.5 * (low + high);
        if eq.head_vapour(pot, mid)? < distillate {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(0.5 * (low + high))
}
