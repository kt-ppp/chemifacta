//! Equilibrium along one explicitly supplied reaction, neutral ideal gases and
//! pure solids only. No automatic reaction discovery, kinetics, melts, aqueous
//! phases, or competing reaction network. Absent pure product solids may form.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::{
    high_temperature::{
        HighTemperatureDatabase, HighTemperatureError, HighTemperatureReaction, finite, positive,
    },
    mixture::{Mixture, MixtureError},
    reaction::Reaction,
    species::{Phase, Species},
    thermo::{GAS_CONSTANT_J_PER_MOL_K, STANDARD_PRESSURE_PA},
    units::{AmountOfSubstance, Pressure, Temperature, Volume},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GasConstraint {
    /// Closed, rigid, isothermal vessel; gas volume excludes solid volume.
    Volume(Volume),
    /// Closed, isobaric, isothermal piston; gas volume may change.
    Pressure(Pressure),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GasSolidOptions {
    pub ln_q_tolerance: f64,
    pub max_iterations: usize,
}

impl Default for GasSolidOptions {
    fn default() -> Self {
        Self {
            ln_q_tolerance: 1e-10,
            max_iterations: 256,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquilibriumLimit {
    Interior,
    LowerBound,
    UpperBound,
    FixedInventory,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GasSolidResult {
    pub inventory: Mixture,
    /// Signed mol of reaction as written; negative means reverse reaction.
    pub extent_mol: f64,
    pub limit: EquilibriumLimit,
    pub partial_pressures: BTreeMap<Species, Pressure>,
    pub total_pressure: Pressure,
    /// ln Q - ln K, where a pure-solid activity is evaluated on its present side.
    /// None for zero gas activities or a reaction with no feasible direction.
    pub ln_q_minus_ln_k: Option<f64>,
    pub thermodynamics: HighTemperatureReaction,
    /// Extent times reaction H. This is an enthalpy difference, not the heat
    /// input of a rigid vessel (which instead needs delta U).
    pub reaction_enthalpy_change_j: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Error)]
pub enum GasSolidError {
    #[error(transparent)]
    Thermo(#[from] HighTemperatureError),
    #[error(transparent)]
    Mixture(#[from] MixtureError),
    #[error("unsupported gas/solid equilibrium input: {0}")]
    Invalid(String),
    #[error("gas/solid equilibrium did not converge after {0} iterations")]
    Convergence(usize),
    #[error("equilibrium extent is below floating-point composition resolution")]
    Resolution,
}

/// Minimize the appropriate thermodynamic potential along one reaction. The
/// derivative RT(ln Q-ln K) is monotone for ideal gases at fixed T,V or T,P.
/// Bisection includes complementarity at finite-solid exhaustion boundaries.
/// Input is never mutated. Inert neutral gases contribute to fixed-P dilution.
pub fn equilibrate(
    initial: &Mixture,
    reaction: &Reaction,
    database: &HighTemperatureDatabase,
    temperature: Temperature,
    constraint: GasConstraint,
    options: &GasSolidOptions,
) -> Result<GasSolidResult, GasSolidError> {
    if !options.ln_q_tolerance.is_finite()
        || options.ln_q_tolerance <= 0.0
        || options.max_iterations == 0
        || options.max_iterations > 10000
    {
        return Err(GasSolidError::Invalid("solver options".into()));
    }
    positive(temperature.0, "temperature")?;
    match constraint {
        GasConstraint::Volume(v) => {
            positive(v.0, "gas volume")?;
        }
        GasConstraint::Pressure(p) => {
            positive(p.0, "gas pressure")?;
        }
    }
    let thermodynamics = database.reaction(reaction, temperature)?;
    let net = reaction
        .net_stoichiometry()
        .map_err(HighTemperatureError::from)?;
    if net.is_empty() {
        return Err(GasSolidError::Invalid("identity reaction".into()));
    }
    for species in initial.amounts().keys().chain(net.keys()) {
        if !matches!(species.phase(), Phase::Gas | Phase::Solid)
            || species.formula().charge_number() != 0
        {
            return Err(GasSolidError::Invalid(
                "neutral gases and pure solids required".into(),
            ));
        }
    }
    let mut stoich = BTreeMap::new();
    let (mut lower, mut upper) = (f64::NEG_INFINITY, f64::INFINITY);
    for (species, n) in net {
        if n.unsigned_abs() > (1_u128 << 53) {
            return Err(GasSolidError::Invalid("coefficient".into()));
        }
        let n = n as f64;
        let bound = initial.amount(&species).0 / n;
        if n > 0.0 {
            lower = lower.max(-bound);
        } else {
            upper = upper.min(-bound);
        }
        stoich.insert(species, n);
    }
    if !lower.is_finite() || !upper.is_finite() || lower > upper {
        return Err(GasSolidError::Invalid(
            "finite extent bounds required".into(),
        ));
    }
    let gas_keys: std::collections::BTreeSet<_> = initial
        .amounts()
        .keys()
        .chain(stoich.keys())
        .filter(|s| s.phase() == Phase::Gas)
        .cloned()
        .collect();
    let amounts_at = |extent: f64| -> Result<Mixture, GasSolidError> {
        let mut result = initial.clone();
        for (species, n) in &stoich {
            let old = initial.amount(species).0;
            let change = n * extent;
            let mut next = finite(old + change, "equilibrium amount")?;
            if next < 0.0 {
                if next < -16.0 * f64::EPSILON * old.abs().max(change.abs()) {
                    return Err(GasSolidError::Invalid("negative inventory".into()));
                }
                next = 0.0;
            }
            result.set_amount(species.clone(), AmountOfSubstance(next))?;
        }
        Ok(result)
    };
    let partials = |inventory: &Mixture| -> Result<BTreeMap<Species, Pressure>, GasSolidError> {
        let total = gas_keys
            .iter()
            .try_fold(0.0, |n, s| finite(n + inventory.amount(s).0, "gas amount"))?;
        let mut result = BTreeMap::new();
        for s in &gas_keys {
            let p = match constraint {
                GasConstraint::Volume(v) => {
                    inventory.amount(s).0 * GAS_CONSTANT_J_PER_MOL_K * temperature.0 / v.0
                }
                GasConstraint::Pressure(p) => {
                    if total > 0.0 {
                        inventory.amount(s).0 / total * p.0
                    } else {
                        0.0
                    }
                }
            };
            result.insert(s.clone(), Pressure(finite(p, "partial pressure")?));
        }
        Ok(result)
    };
    let residual = |extent: f64| -> Result<f64, GasSolidError> {
        let inventory = amounts_at(extent)?;
        let p = partials(&inventory)?;
        let gas_sum = gas_keys
            .iter()
            .try_fold(0.0, |n, s| finite(n + inventory.amount(s).0, "gas amount"))?;
        let mut result = -thermodynamics.ln_k;
        // At a zero-gas fixed-P endpoint, take the one-sided mole-fraction
        // limit. All gas stoichiometries then point into the feasible interval.
        let inward = if extent == lower { 1.0 } else { -1.0 };
        let slope = if gas_sum == 0.0 {
            gas_keys
                .iter()
                .map(|s| stoich.get(s).copied().unwrap_or(0.0) * inward)
                .sum::<f64>()
        } else {
            0.0
        };
        for (s, n) in &stoich {
            if s.phase() != Phase::Gas {
                continue;
            }
            let mut pressure = p.get(s).map_or(0.0, |p| p.0);
            if let GasConstraint::Pressure(total_p) = constraint
                && gas_sum == 0.0
                && slope > 0.0
            {
                pressure = total_p.0 * n * inward / slope;
            }
            if pressure == 0.0 {
                return Ok(if *n > 0.0 {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                });
            }
            // Subtract logarithms instead of dividing tiny pressures by p0.
            result = finite(
                result + n * (pressure.ln() - STANDARD_PRESSURE_PA.ln()),
                "ln Q-ln K",
            )?;
        }
        Ok(result)
    };
    let (extent, limit) = if lower == upper {
        (lower, EquilibriumLimit::FixedInventory)
    } else if residual(lower)? >= -options.ln_q_tolerance {
        (lower, EquilibriumLimit::LowerBound)
    } else if residual(upper)? <= options.ln_q_tolerance {
        (upper, EquilibriumLimit::UpperBound)
    } else {
        let (mut lo, mut hi) = (lower, upper);
        let mut found = None;
        for _ in 0..options.max_iterations {
            let mid = lo / 2.0 + hi / 2.0;
            if mid == lo || mid == hi {
                return Err(GasSolidError::Resolution);
            }
            let r = residual(mid)?;
            if r.abs() <= options.ln_q_tolerance {
                found = Some(mid);
                break;
            }
            if r > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        (
            found.ok_or(GasSolidError::Convergence(options.max_iterations))?,
            EquilibriumLimit::Interior,
        )
    };
    let inventory = amounts_at(extent)?;
    verify_conservation(initial, &inventory)?;
    let partial_pressures = partials(&inventory)?;
    let total_pressure = Pressure(
        partial_pressures
            .values()
            .try_fold(0.0, |a, p| finite(a + p.0, "total pressure"))?,
    );
    let r = if limit == EquilibriumLimit::FixedInventory {
        None
    } else {
        let r = residual(extent)?;
        r.is_finite().then_some(r)
    };
    let reaction_enthalpy_change_j = finite(extent * thermodynamics.delta_h_j_per_mol, "extent H")?;
    let mut warnings = thermodynamics.warnings.clone();
    warnings.push("Single-reaction equilibrium; ideal-gas fugacity=p, pure solid activity=1, no kinetics, competing phases or solid-solution mixing.".into());
    if let GasConstraint::Volume(_) = constraint {
        warnings.push("Rigid-vessel result is isothermal; reaction enthalpy is not rigid-vessel heat input. Solid displacement volume is neglected.".into());
    }
    if let GasConstraint::Pressure(_) = constraint
        && total_pressure.0 == 0.0
    {
        warnings.push("No gas remains: fixed pressure is a one-sided piston limit with vanishing gas volume; reported actual partial pressures are zero.".into());
    }
    Ok(GasSolidResult {
        inventory,
        extent_mol: extent,
        limit,
        partial_pressures,
        total_pressure,
        ln_q_minus_ln_k: r,
        thermodynamics,
        reaction_enthalpy_change_j,
        warnings,
    })
}

fn verify_conservation(before: &Mixture, after: &Mixture) -> Result<(), GasSolidError> {
    let a = before.element_amounts()?;
    let b = after.element_amounts()?;
    for key in a.keys().chain(b.keys()) {
        let x = a.get(key).map_or(0.0, |n| n.0);
        let y = b.get(key).map_or(0.0, |n| n.0);
        if (x - y).abs() > 1e-12 + 1e-11 * x.abs().max(y.abs()) {
            return Err(GasSolidError::Invalid(
                "element conservation residual".into(),
            ));
        }
    }
    Ok(())
}
