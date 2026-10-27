//! Closed dilute-solution speciation at 298.15 K, 1 bar.
//!
//! Concentrations are mol/L. Molality is approximated by molarity with 1 L of
//! solvent = 1 kg; water activity is one. No complexes, gas reservoir or redox.
//! All solvent atoms are nevertheless carried in the returned M1 inventory.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::{
    element::ElementTable,
    equilibrium::EquilibriumDatabase,
    mixture::{Mixture, MixtureError},
    species::{Phase, Species},
    units::{AmountOfSubstance, Pressure, Temperature, Volume},
};

const LN10: f64 = std::f64::consts::LN_10;
const COMPONENTS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityModel {
    Ideal,
    Davies,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EquilibriumWarning {
    /// Davies is an empirical approximation, unreliable above about 0.5 mol/kg.
    DaviesOutsideRange { ionic_strength_mol_per_kg: f64 },
    /// Molarity is used numerically as molality, and solvent activity is one.
    DiluteSolventApproximation,
}

#[derive(Debug, Clone)]
pub struct SolverOptions {
    pub activity_model: ActivityModel,
    pub max_iterations: usize,
    pub max_activity_iterations: usize,
    pub tolerance: f64,
}

impl Default for SolverOptions {
    fn default() -> Self {
        Self {
            activity_model: ActivityModel::Ideal,
            max_iterations: 160,
            max_activity_iterations: 100,
            tolerance: 1e-12,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AqueousInput {
    pub inventory: Mixture,
    pub volume: Volume,
    pub temperature: Temperature,
    pub pressure: Pressure,
}

impl AqueousInput {
    /// Creates an explicitly accounted solvent inventory. 1 L = 1 kg solvent;
    /// M(H2O)=0.018015 kg/mol is the M1 rounded molar-mass approximation.
    pub fn water(volume: Volume, elements: &ElementTable) -> Result<Self, AqueousError> {
        if !volume.0.is_finite() || volume.0 <= 0.0 {
            return Err(AqueousError::InvalidInput("volume must be positive".into()));
        }
        let mut inventory = Mixture::new();
        inventory.set_amount(
            parse("H2O", Phase::Liquid, elements)?,
            AmountOfSubstance(volume.0 * 1000.0 / 0.018015),
        )?;
        Ok(Self {
            inventory,
            volume,
            temperature: Temperature(298.15),
            pressure: Pressure(100_000.0),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AqueousResult {
    pub inventory: Mixture,
    pub concentrations_mol_per_litre: BTreeMap<Species, f64>,
    pub activities: BTreeMap<Species, f64>,
    /// log10(IAP/Ksp), including absent phases (-infinity for zero IAP).
    pub saturation_indices: BTreeMap<String, f64>,
    pub ph: f64,
    pub ionic_strength_mol_per_kg: f64,
    pub warnings: Vec<EquilibriumWarning>,
    pub iterations: usize,
}

#[derive(Debug, Error)]
pub enum AqueousError {
    #[error("invalid aqueous input: {0}")]
    InvalidInput(String),
    #[error("unsupported species: {0:?}")]
    UnsupportedSpecies(Species),
    #[error("aqueous model is only valid at 298.15 K and 100000 Pa")]
    OutsideRange,
    #[error("missing equilibrium constant {0}")]
    MissingConstant(String),
    #[error("equilibrium did not converge ({0})")]
    NonConvergence(&'static str),
    #[error("element or charge conservation failed: {0}")]
    Conservation(String),
    #[error(transparent)]
    Mixture(#[from] MixtureError),
}

#[derive(Clone)]
struct Solute {
    species: Species,
    component: Option<usize>,
    /// log10(a_i) = log_k + component_activity + h * log10(a_H).
    h: f64,
    log_k: f64,
    charge: f64,
}

struct Solid {
    id: &'static str,
    species: Species,
    components: Vec<(usize, f64)>,
    products: Vec<(usize, f64)>,
    log_k: f64,
    scale: f64,
}

struct Model {
    solutes: Vec<Solute>,
    solids: Vec<Solid>,
    totals: [f64; COMPONENTS],
    columns: BTreeMap<usize, usize>,
    charge_scale: f64,
}

fn parse(formula: &str, phase: Phase, elements: &ElementTable) -> Result<Species, AqueousError> {
    Species::parse(formula, phase, elements).map_err(|e| AqueousError::InvalidInput(e.to_string()))
}

/// Davies log10(gamma), z integer, I in mol/kg. Returns an extrapolation with
/// a warning through `equilibrate` when I > 0.5. A=0.509 at 25 C.
pub fn davies_log10_gamma(charge: i32, ionic_strength: f64) -> Result<f64, AqueousError> {
    if !ionic_strength.is_finite() || ionic_strength < 0.0 {
        return Err(AqueousError::InvalidInput("invalid ionic strength".into()));
    }
    let root = ionic_strength.sqrt();
    Ok(-0.509 * f64::from(charge).powi(2) * (root / (1.0 + root) - 0.3 * ionic_strength))
}

fn model(
    input: &AqueousInput,
    db: &EquilibriumDatabase,
    elements: &ElementTable,
) -> Result<Model, AqueousError> {
    let k = |id: &str| {
        db.log10_k(id, input.temperature, input.pressure)
            .map_err(|_| AqueousError::MissingConstant(id.to_owned()))
    };
    let ka1 = k("ka_carbonic_1")?;
    let ka2 = k("ka_carbonic_2")?;
    let mut solutes = Vec::new();
    let mut add = |formula: &str, component: Option<usize>, h: f64, log_k: f64| {
        let species = parse(formula, Phase::Aqueous, elements)?;
        solutes.push(Solute {
            charge: f64::from(species.formula().charge_number()),
            species,
            component,
            h,
            log_k,
        });
        Ok::<_, AqueousError>(())
    };
    add("H+", None, 1.0, 0.0)?; // 0
    add("OH-", None, -1.0, k("kw")?)?; // 1
    for (component, formula) in [
        "Na+", "K+", "Ca^2+", "Mg^2+", "Ba^2+", "Ag+", "Cl-", "NO3-", "SO4^2-",
    ]
    .iter()
    .enumerate()
    {
        add(formula, Some(component), 0.0, 0.0)?;
    }
    add("HSO4-", Some(8), 1.0, -k("ka_bisulfate")?)?; // 11
    add("CO2", Some(9), 0.0, 0.0)?; // 12
    add("HCO3-", Some(9), -1.0, ka1)?; // 13
    add("CO3^2-", Some(9), -2.0, ka1 + ka2)?; // 14
    add("C2H4O2", Some(10), 0.0, 0.0)?; // 15: acetic acid only
    add("C2H3O2-", Some(10), -1.0, k("ka_acetic")?)?; // 16
    add("NH3", Some(11), 0.0, 0.0)?; // 17
    add("NH4+", Some(11), 1.0, -k("ka_ammonium")?)?; // 18
    let mut solids = Vec::new();
    for (id, formula, components, products) in [
        (
            "ksp_agcl",
            "AgCl",
            vec![(5, 1.0), (6, 1.0)],
            vec![(7, 1.0), (8, 1.0)],
        ),
        (
            "ksp_baso4",
            "BaSO4",
            vec![(4, 1.0), (8, 1.0)],
            vec![(6, 1.0), (10, 1.0)],
        ),
        (
            "ksp_calcite",
            "CaCO3",
            vec![(2, 1.0), (9, 1.0)],
            vec![(4, 1.0), (14, 1.0)],
        ),
        (
            "ksp_portlandite",
            "Ca(OH)2",
            vec![(2, 1.0)],
            vec![(4, 1.0), (1, 2.0)],
        ),
        (
            "ksp_brucite",
            "Mg(OH)2",
            vec![(3, 1.0)],
            vec![(5, 1.0), (1, 2.0)],
        ),
    ] {
        solids.push(Solid {
            id,
            species: parse(formula, Phase::Solid, elements)?,
            components,
            products,
            log_k: k(id)?,
            scale: 1.0,
        });
    }
    let mut totals = [0.0; COMPONENTS];
    let water = parse("H2O", Phase::Liquid, elements)?;
    for (species, amount) in input.inventory.amounts() {
        if *species == water {
            continue;
        }
        if let Some(solute) = solutes.iter().find(|s| s.species == *species) {
            if let Some(component) = solute.component {
                totals[component] += amount.0;
            }
        } else if let Some(solid) = solids.iter().find(|s| s.species == *species) {
            for (component, coefficient) in &solid.components {
                totals[*component] += amount.0 * coefficient;
            }
        } else {
            return Err(AqueousError::UnsupportedSpecies(species.clone()));
        }
    }
    for total in &mut totals {
        *total /= input.volume.0 * 1000.0;
        if !total.is_finite() {
            return Err(AqueousError::InvalidInput("component overflow".into()));
        }
    }
    let columns = totals
        .iter()
        .enumerate()
        .filter(|(_, t)| **t > 0.0)
        .enumerate()
        .map(|(column, (component, _))| (component, column + 1))
        .collect();
    for solid in &mut solids {
        solid.scale = solid
            .components
            .iter()
            .map(|(c, n)| totals[*c] / n)
            .fold(f64::INFINITY, f64::min);
    }
    let charge_scale = totals.iter().sum::<f64>().max(1e-7);
    Ok(Model {
        solutes,
        solids,
        totals,
        columns,
        charge_scale,
    })
}

type Equations = (Vec<f64>, Vec<Vec<f64>>, State);

struct State {
    concentrations: Vec<f64>,
    log_activities: Vec<f64>,
    ionic_strength: f64,
}

impl Model {
    fn state(&self, x: &[f64], ionic: f64, activity: ActivityModel) -> Result<State, AqueousError> {
        let mut concentrations = Vec::new();
        let mut log_activities = Vec::new();
        let mut strength = 0.0;
        for s in &self.solutes {
            let log_a = match s.component {
                Some(c) => self
                    .columns
                    .get(&c)
                    .map(|col| x[*col] + s.h * x[0] + s.log_k)
                    .unwrap_or(f64::NEG_INFINITY),
                None => s.h * x[0] + s.log_k,
            };
            let gamma = match activity {
                ActivityModel::Ideal => 0.0,
                ActivityModel::Davies => davies_log10_gamma(s.charge as i32, ionic)?,
            };
            let c = 10.0_f64.powf(log_a - gamma);
            if !c.is_finite() {
                return Err(AqueousError::NonConvergence("concentration overflow"));
            }
            strength += 0.5 * c * s.charge * s.charge;
            concentrations.push(c);
            log_activities.push(log_a);
        }
        if !strength.is_finite() {
            return Err(AqueousError::NonConvergence("ionic strength overflow"));
        }
        Ok(State {
            concentrations,
            log_activities,
            ionic_strength: strength,
        })
    }

    // At a fixed proton activity every dissolved component has a closed-form
    // partition. Bracket electroneutrality first so Newton starts on all mass
    // balances even for strongly buffered mixtures with very different pKas.
    fn initial(&self, ionic: f64, activity: ActivityModel) -> Result<Vec<f64>, AqueousError> {
        let partition = |log_h: f64| -> Result<Vec<f64>, AqueousError> {
            let mut x = vec![log_h; self.columns.len() + 1];
            for (component, column) in &self.columns {
                let mut terms = Vec::new();
                for s in self
                    .solutes
                    .iter()
                    .filter(|s| s.component == Some(*component))
                {
                    let gamma = if activity == ActivityModel::Davies {
                        davies_log10_gamma(s.charge as i32, ionic)?
                    } else {
                        0.0
                    };
                    terms.push(s.h * log_h + s.log_k - gamma);
                }
                let maximum = terms.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let sum = terms
                    .iter()
                    .map(|t| 10.0_f64.powf(t - maximum))
                    .sum::<f64>();
                x[*column] = self.totals[*component].log10() - maximum - sum.log10();
            }
            Ok(x)
        };
        let mut low = -100.0;
        let mut high = 100.0;
        for _ in 0..100 {
            let mid = (low + high) * 0.5;
            let x = partition(mid)?;
            let state = self.state(&x, ionic, activity)?;
            let charge = self
                .solutes
                .iter()
                .zip(&state.concentrations)
                .map(|(s, c)| s.charge * c)
                .sum::<f64>();
            if charge > 0.0 {
                high = mid;
            } else {
                low = mid;
            }
        }
        partition((low + high) * 0.5)
    }

    fn saturation(&self, solid: &Solid, state: &State) -> f64 {
        solid
            .products
            .iter()
            .map(|(s, n)| state.log_activities[*s] * n)
            .sum::<f64>()
            - solid.log_k
    }

    fn equations(
        &self,
        x: &[f64],
        active: &[usize],
        ionic: f64,
        activity: ActivityModel,
    ) -> Result<Equations, AqueousError> {
        let state = self.state(x, ionic, activity)?;
        let size = self.columns.len() + 1 + active.len();
        let mut r = vec![0.0; size];
        let mut j = vec![vec![0.0; size]; size];
        for (s, c) in self.solutes.iter().zip(&state.concentrations) {
            let mut derivatives = vec![(0, LN10 * c * s.h)];
            if let Some(col) = s.component.and_then(|c| self.columns.get(&c)) {
                derivatives.push((*col, LN10 * c));
            }
            r[0] += s.charge * c / self.charge_scale;
            for (col, dc) in &derivatives {
                j[0][*col] += s.charge * dc / self.charge_scale;
            }
            if let Some(component) = s.component
                && let Some(col) = self.columns.get(&component)
            {
                r[*col] += c / self.totals[component];
                for (v, dc) in &derivatives {
                    j[*col][*v] += dc / self.totals[component];
                }
            }
        }
        for col in self.columns.values() {
            r[*col] -= 1.0;
        }
        let start = self.columns.len() + 1;
        for (offset, index) in active.iter().enumerate() {
            let solid = &self.solids[*index];
            let col = start + offset;
            for (component, n) in &solid.components {
                let row = self.columns[component];
                r[row] += n * x[col] * solid.scale / self.totals[*component];
                j[row][col] = n * solid.scale / self.totals[*component];
            }
            r[col] = self.saturation(solid, &state);
            for (s, n) in &solid.products {
                let solute = &self.solutes[*s];
                j[col][0] += n * solute.h;
                if let Some(c) = solute.component {
                    j[col][self.columns[&c]] += n;
                }
            }
        }
        Ok((r, j, state))
    }

    fn solve_fixed(
        &self,
        active: &[usize],
        ionic: f64,
        options: &SolverOptions,
    ) -> Result<(Vec<f64>, State, usize), AqueousError> {
        let mut x = self.initial(ionic, options.activity_model)?;
        x.resize(x.len() + active.len(), 0.0);
        for iteration in 0..options.max_iterations {
            let (r, j, state) = self.equations(&x, active, ionic, options.activity_model)?;
            let norm = r.iter().map(|v| v.abs()).fold(0.0, f64::max);
            if norm < options.tolerance {
                return Ok((x, state, iteration + 1));
            }
            let delta = linear_solve(j, r.iter().map(|r| -r).collect())?;
            let max_step = delta[..self.columns.len() + 1]
                .iter()
                .map(|d| d.abs())
                .fold(0.0, f64::max);
            let mut step = if max_step > 4.0 { 4.0 / max_step } else { 1.0 };
            let mut accepted = false;
            for _ in 0..48 {
                let next: Vec<_> = x.iter().zip(&delta).map(|(v, d)| v + step * d).collect();
                if next.iter().all(|v| v.is_finite())
                    && let Ok((new_r, _, _)) =
                        self.equations(&next, active, ionic, options.activity_model)
                    && new_r.iter().map(|v| v.abs()).fold(0.0, f64::max) < norm
                {
                    x = next;
                    accepted = true;
                    break;
                }
                step *= 0.5;
            }
            if !accepted {
                return Err(AqueousError::NonConvergence("Newton line search"));
            }
        }
        Err(AqueousError::NonConvergence("Newton iteration limit"))
    }
}

fn linear_solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Result<Vec<f64>, AqueousError> {
    let n = b.len();
    for k in 0..n {
        let pivot = (k..n)
            .max_by(|i, j| a[*i][k].abs().total_cmp(&a[*j][k].abs()))
            .ok_or(AqueousError::NonConvergence("empty Jacobian"))?;
        if !a[pivot][k].is_finite() || a[pivot][k].abs() < 1e-25 {
            return Err(AqueousError::NonConvergence("singular Jacobian"));
        }
        a.swap(k, pivot);
        b.swap(k, pivot);
        for i in k + 1..n {
            let factor = a[i][k] / a[k][k];
            let (previous, following) = a.split_at_mut(i);
            for (target, pivot_value) in following[0].iter_mut().zip(&previous[k]).skip(k + 1) {
                *target -= factor * pivot_value;
            }
            b[i] -= factor * b[k];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        x[i] = (b[i] - (i + 1..n).map(|col| a[i][col] * x[col]).sum::<f64>()) / a[i][i];
        if !x[i].is_finite() {
            return Err(AqueousError::NonConvergence("nonfinite Newton step"));
        }
    }
    Ok(x)
}

/// Solve equilibrium in the supported, fixed reaction network. Solids may
/// nucleate without a seed, and may dissolve completely; kinetics are absent.
pub fn equilibrate(
    input: &AqueousInput,
    db: &EquilibriumDatabase,
    elements: &ElementTable,
    options: &SolverOptions,
) -> Result<AqueousResult, AqueousError> {
    if input.temperature.0 != 298.15 || input.pressure.0 != 100_000.0 {
        return Err(AqueousError::OutsideRange);
    }
    if !input.volume.0.is_finite()
        || input.volume.0 <= 0.0
        || !options.tolerance.is_finite()
        || !(1e-14..=1e-6).contains(&options.tolerance)
    {
        return Err(AqueousError::InvalidInput(
            "invalid volume or solver tolerance".into(),
        ));
    }
    let water = parse("H2O", Phase::Liquid, elements)?;
    if input.inventory.amount(&water).0 <= 0.0 {
        return Err(AqueousError::InvalidInput(
            "explicit liquid-water inventory required".into(),
        ));
    }
    let initial_charge = input.inventory.total_charge()?.0;
    if initial_charge.abs() > 1e-8 {
        return Err(AqueousError::InvalidInput(
            "input must be electroneutral (tolerance 1e-8 C)".into(),
        ));
    }
    let model = model(input, db, elements)?;
    let mut active = Vec::new();
    let mut seen = BTreeSet::new();
    let mut total_iterations = 0;
    let mut ionic = 0.0;
    let mut final_state = None;
    // Active-set decisions use saturation and solid nonnegativity, never a recipe flag.
    for _ in 0..64 {
        if !seen.insert(active.clone()) {
            return Err(AqueousError::NonConvergence("solid active-set cycle"));
        }
        let mut solved = None;
        for _ in 0..options.max_activity_iterations {
            let (x, state, iterations) = model.solve_fixed(&active, ionic, options)?;
            total_iterations += iterations;
            if options.activity_model == ActivityModel::Ideal
                || (state.ionic_strength - ionic).abs() <= 1e-12 * state.ionic_strength.max(1e-7)
            {
                solved = Some((x, state));
                break;
            }
            ionic = 0.5 * (ionic + state.ionic_strength);
        }
        let (x, state) = solved.ok_or(AqueousError::NonConvergence("Davies iteration limit"))?;
        let start = model.columns.len() + 1;
        if let Some(offset) = active
            .iter()
            .enumerate()
            .find_map(|(o, _)| (x[start + o] < -options.tolerance).then_some(o))
        {
            active.remove(offset);
            continue;
        }
        if let Some(index) = model.solids.iter().enumerate().find_map(|(i, s)| {
            (!active.contains(&i) && s.scale > 0.0 && model.saturation(s, &state) > 1e-8)
                .then_some(i)
        }) {
            active.push(index);
            active.sort_unstable();
            continue;
        }
        final_state = Some((x, state));
        break;
    }
    let (x, state) = final_state.ok_or(AqueousError::NonConvergence("solid iteration limit"))?;
    let litres = input.volume.0 * 1000.0;
    let mut inventory = Mixture::new();
    let mut concentrations = BTreeMap::new();
    let mut activities = BTreeMap::new();
    for ((s, c), a) in model
        .solutes
        .iter()
        .zip(&state.concentrations)
        .zip(&state.log_activities)
    {
        inventory.set_amount(s.species.clone(), AmountOfSubstance(c * litres))?;
        concentrations.insert(s.species.clone(), *c);
        activities.insert(s.species.clone(), 10.0_f64.powf(*a));
    }
    let start = model.columns.len() + 1;
    for (offset, index) in active.iter().enumerate() {
        let solid = &model.solids[*index];
        inventory.set_amount(
            solid.species.clone(),
            AmountOfSubstance(x[start + offset].max(0.0) * solid.scale * litres),
        )?;
    }
    let before = input.inventory.element_amounts()?;
    let nonwater = inventory.element_amounts()?;
    let water_mol = before.get("O").map_or(0.0, |v| v.0) - nonwater.get("O").map_or(0.0, |v| v.0);
    if !water_mol.is_finite() || water_mol <= 0.0 {
        return Err(AqueousError::InvalidInput("insufficient solvent".into()));
    }
    inventory.set_amount(water, AmountOfSubstance(water_mol))?;
    let after = inventory.element_amounts()?;
    for (element, amount) in &before {
        let got = after.get(element).map_or(0.0, |v| v.0);
        if (got - amount.0).abs() > 1e-10 + 2e-10 * amount.0.abs() {
            return Err(AqueousError::Conservation(element.clone()));
        }
    }
    if (inventory.total_charge()?.0 - initial_charge).abs()
        > 1e-8 + litres * model.charge_scale * options.tolerance * 200_000.0
    {
        return Err(AqueousError::Conservation("charge".into()));
    }
    let mut warnings = vec![EquilibriumWarning::DiluteSolventApproximation];
    if options.activity_model == ActivityModel::Davies && state.ionic_strength > 0.5 {
        warnings.push(EquilibriumWarning::DaviesOutsideRange {
            ionic_strength_mol_per_kg: state.ionic_strength,
        });
    }
    Ok(AqueousResult {
        inventory,
        concentrations_mol_per_litre: concentrations,
        activities,
        saturation_indices: model
            .solids
            .iter()
            .map(|s| (s.id.to_owned(), model.saturation(s, &state)))
            .collect(),
        ph: -x[0],
        ionic_strength_mol_per_kg: state.ionic_strength,
        warnings,
        iterations: total_iterations,
    })
}
