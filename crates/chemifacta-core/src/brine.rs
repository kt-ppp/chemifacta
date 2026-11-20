//! Molality-based solid/liquid/gas equilibrium. This opt-in API leaves M2's
//! dilute, fixed-volume aqueous API unchanged. No solution volume is inferred.
use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::{
    aqueous::davies_log10_gamma,
    brine_data::{BrineDataError, BrineDataWarning, BrineDatabase},
    element::ElementTable,
    mixture::{Mixture, MixtureError},
    pitzer::{PitzerDatabase, PitzerError},
    species::{Phase, Species},
    thermo::GAS_CONSTANT_J_PER_MOL_K,
    units::{AmountOfSubstance, Mass, Pressure, Temperature, Volume},
};

pub use crate::brine_partition::{
    BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG, EVAPORATION_SOLIDS, SupersaturatedBrinePartition,
    dissolve_evaporite_solids, evaporation_brine_options, pack_evaporite_bookkeeping_solids,
    partition_supersaturated_brine,
};

const COMPONENTS: [&str; 8] = ["Na", "K", "Mg", "Ca", "Cl", "S", "C", "N"];
const LN10: f64 = std::f64::consts::LN_10;
const ATM_PA: f64 = 101325.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityModel {
    Ideal,
    /// The M2 25 C Davies expression; rejected at other temperatures.
    Davies,
    Pitzer,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GasBoundary {
    None,
    /// Constant partial pressures; exchanged gas is returned as signed mol.
    Open {
        co2: Option<Pressure>,
        nh3: Option<Pressure>,
    },
    /// Finite ideal gas in a fixed headspace, coupled to dissolved totals.
    /// Initial CO2(g)/NH3(g) are included in `inventory`.
    Closed {
        volume: Volume,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrineInput {
    /// Complete inventory, including explicit H2O(l), solids and finite gases.
    pub inventory: Mixture,
    pub temperature: Temperature,
    pub gas: GasBoundary,
}

impl BrineInput {
    /// Use the same element table for solvent molar mass and inventory mass.
    pub fn water(mass: Mass, elements: &ElementTable) -> Result<Self, BrineError> {
        if !mass.0.is_finite() || mass.0 <= 0.0 {
            return Err(BrineError::Invalid("positive solvent mass required".into()));
        }
        let water = species("H2O", Phase::Liquid, elements)?;
        let mw = water
            .formula()
            .molar_mass(elements)
            .map_err(|e| BrineError::Invalid(e.to_string()))?
            .0;
        let mut inventory = Mixture::new();
        inventory.set_amount(water, AmountOfSubstance(mass.0 / mw))?;
        Ok(Self {
            inventory,
            temperature: Temperature(298.15),
            gas: GasBoundary::None,
        })
    }
}

#[derive(Debug, Clone)]
pub struct BrineOptions {
    pub activity_model: ActivityModel,
    /// Candidate equilibrium phases, including phases allowed to nucleate.
    /// An input solid must be enabled explicitly. Other supported phases can be
    /// opted in by their database IDs; no phase is silently extrapolated in T.
    pub enabled_solids: Vec<String>,
    pub max_iterations: usize,
    pub max_activity_iterations: usize,
    pub tolerance: f64,
    /// Boundary charge tolerance in C. Default preserves M3's strict input
    /// rule; chained equilibria may explicitly use the solver's output bound.
    pub input_charge_tolerance_c: f64,
    /// Local Newton/phase warm starts between activity iterations. Opt-in keeps
    /// legacy notebook/fixture rounding unchanged; no state crosses a solve.
    pub reuse_activity_state: bool,
}
impl Default for BrineOptions {
    fn default() -> Self {
        Self {
            activity_model: ActivityModel::Pitzer,
            enabled_solids: ["halite", "sylvite", "gypsum", "anhydrite"]
                .map(str::to_owned)
                .to_vec(),
            max_iterations: 160,
            max_activity_iterations: 240,
            tolerance: 1e-11,
            input_charge_tolerance_c: 1e-8,
            reuse_activity_state: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrineResult {
    pub inventory: Mixture,
    pub molalities: BTreeMap<String, f64>,
    pub activities: BTreeMap<String, f64>,
    pub log10_gammas: BTreeMap<String, f64>,
    pub solvent_mass: Mass,
    /// No validated density law is bundled. Never use molality as molarity.
    pub solution_volume: Option<Volume>,
    pub water_activity: f64,
    pub ph: f64,
    pub ionic_strength_mol_per_kg: f64,
    pub saturation_indices: BTreeMap<String, f64>,
    pub gas_partial_pressures: BTreeMap<String, Pressure>,
    /// Positive = gas entered the modeled inventory from the open reservoir.
    pub reservoir_exchange_mol: BTreeMap<String, f64>,
    pub warnings: Vec<String>,
    pub data_warnings: BTreeMap<String, Vec<BrineDataWarning>>,
    pub iterations: usize,
}

#[derive(Debug, Error)]
pub enum BrineError {
    #[error("invalid brine input: {0}")]
    Invalid(String),
    #[error("unsupported species or disabled solid: {0:?}")]
    UnsupportedSpecies(Species),
    #[error("brine equilibrium did not converge: {0}")]
    NonConvergence(&'static str),
    #[error("brine conservation failure: {0}")]
    Conservation(String),
    #[error(transparent)]
    Data(#[from] BrineDataError),
    #[error(transparent)]
    Pitzer(#[from] PitzerError),
    #[error(transparent)]
    Mixture(#[from] MixtureError),
}

fn species(f: &str, phase: Phase, e: &ElementTable) -> Result<Species, BrineError> {
    Species::parse(f, phase, e).map_err(|err| BrineError::Invalid(err.to_string()))
}
fn atom(s: &Species, element: &str) -> f64 {
    s.formula()
        .composition()
        .get(element)
        .copied()
        .map_or(0.0, f64::from)
}
fn water_offset(s: &Species) -> f64 {
    atom(s, "O") - 2.0 * atom(s, "C") - 4.0 * atom(s, "S")
}

struct Solute {
    key: String,
    species: Species,
    /// Powers of primary component activities, followed by proton power.
    components: Vec<(usize, f64)>,
    proton: f64,
    water: f64,
    log_k: f64,
    charge: f64,
}
struct Solid {
    id: String,
    species: Species,
    products: Vec<(usize, f64)>,
    water: f64,
    log_k: f64,
    scale: f64,
}
struct Model {
    solutes: Vec<Solute>,
    solids: Vec<Solid>,
    totals: [f64; 8],
    columns: BTreeMap<usize, usize>,
    open: BTreeMap<usize, f64>,
    gas: BTreeMap<usize, (usize, f64)>, // component -> (neutral solute, mol / activity)
    water_moles: f64,
    mw: f64,
    water: Species,
    initial_kg: f64,
    charge_scale: f64,
    data_warnings: BTreeMap<String, Vec<BrineDataWarning>>,
}

fn model(
    input: &BrineInput,
    db: &BrineDatabase,
    e: &ElementTable,
    options: &BrineOptions,
) -> Result<Model, BrineError> {
    if !input.temperature.0.is_finite() || !(273.15..=373.15).contains(&input.temperature.0) {
        return Err(BrineError::Invalid(
            "temperature outside 273.15..373.15 K".into(),
        ));
    }
    if !options.tolerance.is_finite() || !(1e-13..=1e-7).contains(&options.tolerance) {
        return Err(BrineError::Invalid("invalid residual tolerance".into()));
    }
    if options.activity_model == ActivityModel::Davies && input.temperature.0 != 298.15 {
        return Err(BrineError::Invalid(
            "Davies only supported at 298.15 K".into(),
        ));
    }
    let water = species("H2O", Phase::Liquid, e)?;
    let mw = water
        .formula()
        .molar_mass(e)
        .map_err(|err| BrineError::Invalid(err.to_string()))?
        .0;
    let initial_kg = input.inventory.amount(&water).0 * mw;
    if initial_kg <= 0.0 {
        return Err(BrineError::Invalid(
            "explicit solvent water required".into(),
        ));
    }
    let q = input.inventory.total_charge()?.0;
    if !options.input_charge_tolerance_c.is_finite() || options.input_charge_tolerance_c < 1e-8 {
        return Err(BrineError::Invalid("input charge tolerance".into()));
    }
    if q.abs() > options.input_charge_tolerance_c {
        return Err(BrineError::Invalid(format!(
            "electroneutral inventory required ({} C); residual={q:e} C",
            options.input_charge_tolerance_c
        )));
    }
    let atoms = input.inventory.element_amounts()?;
    let totals = COMPONENTS.map(|c| atoms.get(c).map_or(0.0, |n| n.0));
    let mut used_constants = BTreeSet::new();
    let mut k = |id: &str| {
        used_constants.insert(id.to_owned());
        db.log10_k(id, input.temperature)
    };
    let mut open = BTreeMap::new();
    if let GasBoundary::Open { co2, nh3 } = &input.gas {
        for (c, p, id) in [(6, co2, "henry_co2"), (7, nh3, "henry_nh3")] {
            if let Some(p) = p {
                if !p.0.is_finite() || p.0 <= 0.0 || p.0 > ATM_PA {
                    return Err(BrineError::Invalid(
                        "open gas partial pressure must be in (0, 101325] Pa".into(),
                    ));
                }
                open.insert(c, k(id)? + (p.0 / ATM_PA).log10());
            }
        }
    }
    if let GasBoundary::Closed { volume } = input.gas
        && (!volume.0.is_finite() || volume.0 <= 0.0)
    {
        return Err(BrineError::Invalid(
            "headspace volume must be positive".into(),
        ));
    }
    let columns = totals
        .iter()
        .enumerate()
        .filter(|(i, n)| **n > 0.0 || open.contains_key(i))
        .enumerate()
        .map(|(col, (c, _))| (c, col + 1))
        .collect::<BTreeMap<_, _>>();
    let mut solutes = Vec::new();
    let mut add =
        |key: &str, comp: Vec<(usize, f64)>, proton, water, log_k| -> Result<(), BrineError> {
            if comp.iter().all(|(c, _)| columns.contains_key(c)) {
                let species = species(key, Phase::Aqueous, e)?;
                solutes.push(Solute {
                    key: key.into(),
                    charge: f64::from(species.formula().charge_number()),
                    species,
                    components: comp,
                    proton,
                    water,
                    log_k,
                });
            }
            Ok(())
        };
    add("H+", vec![], 1.0, 0.0, 0.0)?;
    add("OH-", vec![], -1.0, 1.0, k("kw")?)?;
    for (c, f) in ["Na+", "K+", "Mg^2+", "Ca^2+", "Cl-", "SO4^2-", "CO2", "NH3"]
        .iter()
        .enumerate()
    {
        add(f, vec![(c, 1.0)], 0.0, 0.0, 0.0)?;
    }
    if columns.contains_key(&5) {
        add("HSO4-", vec![(5, 1.0)], 1.0, 0.0, -k("ka_bisulfate")?)?;
    }
    if columns.contains_key(&6) {
        let k1 = k("ka_carbonic_1")?;
        let k2 = k("ka_carbonic_2")?;
        add("HCO3-", vec![(6, 1.0)], -1.0, 1.0, k1)?;
        add("CO3^2-", vec![(6, 1.0)], -2.0, 1.0, k1 + k2)?;
    }
    if columns.contains_key(&7) {
        add("NH4+", vec![(7, 1.0)], 1.0, 0.0, -k("ka_ammonium")?)?;
    }
    if columns.contains_key(&2) {
        add("MgOH+", vec![(2, 1.0)], -1.0, 1.0, k("mg_hydrolysis")?)?;
        if columns.contains_key(&6) {
            add(
                "MgCO3",
                vec![(2, 1.0), (6, 1.0)],
                -2.0,
                1.0,
                k("mg_carbonate")? + k("ka_carbonic_1")? + k("ka_carbonic_2")?,
            )?;
        }
    }
    let mut solids = Vec::new();
    let mut ids = BTreeSet::new();
    for id in &options.enabled_solids {
        if !ids.insert(id) {
            return Err(BrineError::Invalid("duplicate candidate phase".into()));
        }
        let phase = db
            .phase(id)
            .ok_or_else(|| BrineError::Invalid(format!("missing phase {id}")))?;
        let s = species(&phase.formula, Phase::Solid, e)?;
        // Only evaluate constants for phases whose elements actually exist.
        if COMPONENTS
            .iter()
            .enumerate()
            .any(|(c, a)| atom(&s, a) > 0.0 && !columns.contains_key(&c))
        {
            continue;
        }
        let mut products = Vec::new();
        for (f, n) in &phase.products {
            let index = solutes.iter().position(|s| s.key == *f).ok_or_else(|| {
                BrineError::Invalid(format!("unsupported dissolution product {f}"))
            })?;
            products.push((index, *n));
        }
        let scale = COMPONENTS
            .iter()
            .enumerate()
            .filter_map(|(c, a)| {
                let count = atom(&s, a);
                (count > 0.0 && !open.contains_key(&c)).then_some(totals[c] / count)
            })
            .fold(f64::INFINITY, f64::min);
        if !scale.is_finite() || scale <= 0.0 {
            return Err(BrineError::Invalid(
                "phase requires at least one finite conserved component".into(),
            ));
        }
        solids.push(Solid {
            id: id.clone(),
            species: s,
            products,
            water: phase.water_coefficient,
            log_k: k(id)?,
            scale,
        });
    }
    let mut gas = BTreeMap::new();
    if let GasBoundary::Closed { volume } = input.gas {
        for (c, key, id) in [(6, "CO2", "henry_co2"), (7, "NH3", "henry_nh3")] {
            if let Some(index) = solutes.iter().position(|s| s.key == key) {
                let coefficient = ATM_PA * volume.0
                    / (GAS_CONSTANT_J_PER_MOL_K * input.temperature.0 * 10_f64.powf(k(id)?));
                if !coefficient.is_finite() {
                    return Err(BrineError::Invalid("gas capacity overflow".into()));
                }
                gas.insert(c, (index, coefficient));
            }
        }
    }
    let mut water_moles = 0.0;
    for (s, n) in input.inventory.amounts() {
        let allowed = s == &water
            || solutes.iter().any(|v| &v.species == s)
            || solids.iter().any(|v| &v.species == s)
            || (matches!(input.gas, GasBoundary::Closed { .. })
                && ["CO2", "NH3"]
                    .into_iter()
                    .any(|f| species(f, Phase::Gas, e).is_ok_and(|v| v == *s)));
        if !allowed {
            return Err(BrineError::UnsupportedSpecies(s.clone()));
        }
        water_moles += water_offset(s) * n.0;
    }
    if !water_moles.is_finite() || water_moles <= 0.0 || totals.iter().any(|n| !n.is_finite()) {
        return Err(BrineError::Invalid("invalid water/component totals".into()));
    }
    let charge_scale = totals.iter().sum::<f64>().max(1e-7);
    let data_warnings = used_constants
        .iter()
        .map(|id| Ok((id.clone(), db.warnings(id)?)))
        .collect::<Result<BTreeMap<_, _>, BrineDataError>>()?;
    Ok(Model {
        solutes,
        solids,
        totals,
        columns,
        open,
        gas,
        water_moles,
        mw,
        water,
        initial_kg,
        charge_scale,
        data_warnings,
    })
}

struct State {
    molalities: Vec<f64>,
    log_activities: Vec<f64>,
    solvent_kg: f64,
}
struct FixedActivity {
    gammas: Vec<f64>,
    log_aw: f64,
}
type Equations = (Vec<f64>, Vec<Vec<f64>>, State);
impl Model {
    fn water_column(&self) -> usize {
        self.columns.len() + 1
    }
    fn base_size(&self) -> usize {
        self.columns.len() + 2
    }
    fn state(&self, x: &[f64], a: &FixedActivity) -> Result<State, BrineError> {
        let mut molalities = Vec::new();
        let mut log_activities = Vec::new();
        for (i, s) in self.solutes.iter().enumerate() {
            let log = s.log_k
                + s.proton * x[0]
                + s.water * a.log_aw
                + s.components
                    .iter()
                    .map(|(c, n)| n * x[self.columns[c]])
                    .sum::<f64>();
            let m = 10_f64.powf(log - a.gammas[i]);
            if !m.is_finite() || (m == 0.0 && log.is_finite()) {
                return Err(BrineError::NonConvergence("molality overflow/underflow"));
            }
            molalities.push(m);
            log_activities.push(log);
        }
        let solvent_kg = 10_f64.powf(x[self.water_column()]);
        if !solvent_kg.is_finite() || solvent_kg <= 0.0 {
            return Err(BrineError::NonConvergence("solvent mass overflow"));
        }
        Ok(State {
            molalities,
            log_activities,
            solvent_kg,
        })
    }
    fn initial(&self, a: &FixedActivity) -> Result<Vec<f64>, BrineError> {
        let partition = |h: f64| -> Result<Vec<f64>, BrineError> {
            let mut x = vec![0.0; self.base_size()];
            x[0] = h;
            x[self.water_column()] = self.initial_kg.log10();
            for (c, col) in &self.columns {
                if let Some(v) = self.open.get(c) {
                    x[*col] = *v;
                    continue;
                }
                let terms = self
                    .solutes
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.components == vec![(*c, 1.0)])
                    .map(|(i, s)| s.proton * h + s.water * a.log_aw + s.log_k - a.gammas[i])
                    .collect::<Vec<_>>();
                let maximum = terms.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let mut capacity =
                    self.initial_kg * terms.iter().map(|t| 10_f64.powf(t - maximum)).sum::<f64>();
                if let Some((_, v)) = self.gas.get(c) {
                    capacity += v * 10_f64.powf(-maximum);
                }
                x[*col] = (self.totals[*c] / capacity).log10() - maximum;
            }
            Ok(x)
        };
        let (mut lo, mut hi) = (-90.0, 90.0);
        for _ in 0..100 {
            let mid = (lo + hi) * 0.5;
            let x = partition(mid)?;
            let state = self.state(&x, a)?;
            let q = self
                .solutes
                .iter()
                .zip(state.molalities)
                .map(|(s, m)| s.charge * m)
                .sum::<f64>();
            if q > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        partition((lo + hi) * 0.5)
    }
    fn saturation(&self, s: &Solid, state: &State, a: &FixedActivity) -> f64 {
        s.products
            .iter()
            .map(|(i, n)| state.log_activities[*i] * n)
            .sum::<f64>()
            + s.water * a.log_aw
            - s.log_k
    }
    fn equations(
        &self,
        x: &[f64],
        active: &[usize],
        a: &FixedActivity,
    ) -> Result<Equations, BrineError> {
        let state = self.state(x, a)?;
        let size = self.base_size() + active.len();
        let mut r = vec![0.0; size];
        let mut j = vec![vec![0.0; size]; size];
        let w = self.water_column();
        r[w] = state.solvent_kg / self.mw / self.water_moles - 1.0;
        j[w][w] = LN10 * state.solvent_kg / self.mw / self.water_moles;
        for (i, s) in self.solutes.iter().enumerate() {
            let n = state.molalities[i] * state.solvent_kg;
            let mut d = vec![(0, LN10 * n * s.proton), (w, LN10 * n)];
            for (c, p) in &s.components {
                d.push((self.columns[c], LN10 * n * p));
            }
            r[0] += s.charge * n / self.charge_scale;
            for (col, v) in &d {
                j[0][*col] += s.charge * v / self.charge_scale;
            }
            for (c, col) in &self.columns {
                if self.open.contains_key(c) {
                    continue;
                }
                let count = atom(&s.species, COMPONENTS[*c]);
                r[*col] += count * n / self.totals[*c];
                for (v, dn) in &d {
                    j[*col][*v] += count * dn / self.totals[*c];
                }
            }
            let offset = water_offset(&s.species);
            r[w] += offset * n / self.water_moles;
            for (v, dn) in &d {
                j[w][*v] += offset * dn / self.water_moles;
            }
        }
        for (c, col) in &self.columns {
            if let Some(target) = self.open.get(c) {
                r[*col] = x[*col] - target;
                j[*col][*col] = 1.0;
            } else {
                r[*col] -= 1.0;
            }
        }
        for (c, (i, capacity)) in &self.gas {
            let col = self.columns[c];
            let n = capacity * 10_f64.powf(state.log_activities[*i]);
            r[col] += n / self.totals[*c];
            j[col][col] += LN10 * n / self.totals[*c];
        }
        for (offset, index) in active.iter().enumerate() {
            let s = &self.solids[*index];
            let col = self.base_size() + offset;
            let n = x[col] * s.scale;
            for (c, row) in &self.columns {
                if self.open.contains_key(c) {
                    continue;
                }
                let count = atom(&s.species, COMPONENTS[*c]);
                r[*row] += count * n / self.totals[*c];
                j[*row][col] = count * s.scale / self.totals[*c];
            }
            let offset_water = water_offset(&s.species);
            r[w] += offset_water * n / self.water_moles;
            j[w][col] = offset_water * s.scale / self.water_moles;
            r[col] = self.saturation(s, &state, a);
            for (i, p) in &s.products {
                let solute = &self.solutes[*i];
                j[col][0] += p * solute.proton;
                for (c, v) in &solute.components {
                    j[col][self.columns[c]] += p * v;
                }
            }
        }
        if r.iter().chain(j.iter().flatten()).any(|v| !v.is_finite()) {
            return Err(BrineError::NonConvergence("nonfinite residual"));
        }
        Ok((r, j, state))
    }
    fn solve_fixed(
        &self,
        active: &[usize],
        a: &FixedActivity,
        options: &BrineOptions,
        initial: Option<&[f64]>,
    ) -> Result<(Vec<f64>, State, usize), BrineError> {
        let mut x = if let Some(x) = initial.filter(|x| x.len() == self.base_size() + active.len())
        {
            x.to_vec()
        } else {
            let mut x = self.initial(a)?;
            x.resize(self.base_size() + active.len(), 0.0);
            x
        };
        for iteration in 0..options.max_iterations {
            let (r, j, state) = self.equations(&x, active, a)?;
            let norm = r.iter().map(|v| v.abs()).fold(0.0, f64::max);
            if norm < options.tolerance {
                return Ok((x, state, iteration + 1));
            }
            let delta = linear_solve(j, r.iter().map(|v| -v).collect())?;
            let largest = delta[..self.base_size()]
                .iter()
                .map(|v| v.abs())
                .fold(0.0, f64::max);
            let mut step = if largest > 3.0 { 3.0 / largest } else { 1.0 };
            let mut accepted = false;
            for _ in 0..50 {
                let next = x
                    .iter()
                    .zip(&delta)
                    .map(|(v, d)| v + step * d)
                    .collect::<Vec<_>>();
                if let Ok((r, _, _)) = self.equations(&next, active, a)
                    && r.iter().map(|v| v.abs()).fold(0.0, f64::max) < norm
                {
                    x = next;
                    accepted = true;
                    break;
                }
                step *= 0.5;
            }
            if !accepted {
                return Err(BrineError::NonConvergence("Newton line search"));
            }
        }
        Err(BrineError::NonConvergence("Newton iteration limit"))
    }
    fn solve_phases(
        &self,
        a: &FixedActivity,
        options: &BrineOptions,
        initial: Option<&(Vec<f64>, Vec<usize>)>,
    ) -> Result<(Vec<f64>, State, Vec<usize>, usize), BrineError> {
        let mut active = initial.map(|(_, a)| a.clone()).unwrap_or_default();
        let mut seed = initial.map(|(x, _)| x.clone());
        let mut seen = BTreeSet::new();
        let mut iterations = 0;
        for _ in 0..128 {
            if !seen.insert(active.clone()) {
                return Err(BrineError::NonConvergence("solid active set cycle"));
            }
            let (x, state, n) = self
                .solve_fixed(&active, a, options, seed.as_deref())
                .or_else(|_| self.solve_fixed(&active, a, options, None))?;
            seed = None;
            iterations += n;
            if let Some(offset) = active
                .iter()
                .enumerate()
                .find_map(|(o, _)| (x[self.base_size() + o] < -options.tolerance).then_some(o))
            {
                active.remove(offset);
                continue;
            }
            // Most supersaturated first avoids selecting incompatible hydrates.
            let candidate = self
                .solids
                .iter()
                .enumerate()
                .filter(|(i, _)| !active.contains(i))
                .map(|(i, s)| (i, self.saturation(s, &state, a)))
                .filter(|(_, si)| *si > 1e-8)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = candidate {
                active.push(i);
                active.sort_unstable();
                continue;
            }
            return Ok((x, state, active, iterations));
        }
        Err(BrineError::NonConvergence("phase iteration limit"))
    }
}

fn linear_solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Result<Vec<f64>, BrineError> {
    let n = b.len();
    for k in 0..n {
        let pivot = (k..n)
            .max_by(|i, j| a[*i][k].abs().total_cmp(&a[*j][k].abs()))
            .ok_or(BrineError::NonConvergence("empty Jacobian"))?;
        if a[pivot][k].abs() < 1e-25 {
            return Err(BrineError::NonConvergence("singular Jacobian"));
        }
        a.swap(k, pivot);
        b.swap(k, pivot);
        for i in k + 1..n {
            let factor = a[i][k] / a[k][k];
            let (previous, following) = a.split_at_mut(i);
            for (target, pivot) in following[0].iter_mut().zip(&previous[k]).skip(k + 1) {
                *target -= factor * pivot;
            }
            b[i] -= factor * b[k];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        x[i] = (b[i] - (i + 1..n).map(|c| a[i][c] * x[c]).sum::<f64>()) / a[i][i];
        if !x[i].is_finite() {
            return Err(BrineError::NonConvergence("nonfinite Newton step"));
        }
    }
    Ok(x)
}

/// Solve at specified temperature. Partial pressure fugacity = pressure is an
/// explicit ideal-gas approximation; headspace water vapour is not modeled.
/// Every inventory is checked for element/charge conservation, including signed
/// CO2/NH3 transfer in open systems. Inputs are unchanged even on errors.
pub fn equilibrate(
    input: &BrineInput,
    db: &BrineDatabase,
    pitzer: &PitzerDatabase,
    e: &ElementTable,
    options: &BrineOptions,
) -> Result<BrineResult, BrineError> {
    let model = model(input, db, e, options)?;
    let mut a = FixedActivity {
        gammas: vec![0.0; model.solutes.len()],
        log_aw: 0.0,
    };
    let mut iterations = 0;
    let mut final_state = None;
    let mut warnings = Vec::new();
    let mut warm = None;
    for _ in 0..options.max_activity_iterations {
        let (x, state, active, n) = model
            .solve_phases(&a, options, warm.as_ref())
            .or_else(|_| model.solve_phases(&a, options, None))?;
        if options.reuse_activity_state {
            warm = Some((x.clone(), active.clone()));
        }
        iterations += n;
        let molalities = model
            .solutes
            .iter()
            .zip(&state.molalities)
            .map(|(s, m)| (s.key.clone(), *m))
            .collect::<BTreeMap<_, _>>();
        let ionic = model
            .solutes
            .iter()
            .zip(&state.molalities)
            .map(|(s, m)| 0.5 * m * s.charge * s.charge)
            .sum::<f64>();
        let (new_gammas, new_aw) = match options.activity_model {
            ActivityModel::Ideal => (vec![0.0; model.solutes.len()], 0.0),
            ActivityModel::Davies => {
                let gs = model
                    .solutes
                    .iter()
                    .map(|s| {
                        davies_log10_gamma(s.charge as i32, ionic)
                            .map_err(|err| BrineError::Invalid(err.to_string()))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                (gs, 0.0)
            }
            ActivityModel::Pitzer => {
                let activity = pitzer.evaluate_without_missing(&molalities, input.temperature)?;
                let gs =
                    model
                        .solutes
                        .iter()
                        .map(|s| {
                            activity.log10_gammas.get(&s.key).copied().ok_or_else(|| {
                                BrineError::Invalid(format!("missing gamma {}", s.key))
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                (gs, activity.water_activity.log10())
            }
        };
        let error = new_gammas
            .iter()
            .zip(&a.gammas)
            .map(|(u, v)| (u - v).abs())
            .fold((new_aw - a.log_aw).abs(), f64::max);
        if error <= 2e-11 {
            final_state = Some((x, state, active, ionic, molalities));
            break;
        }
        for (old, new) in a.gammas.iter_mut().zip(new_gammas) {
            *old = 0.6 * *old + 0.4 * new;
        }
        a.log_aw = 0.6 * a.log_aw + 0.4 * new_aw;
    }
    let (x, state, active, ionic, molalities) =
        final_state.ok_or(BrineError::NonConvergence("activity iteration limit"))?;
    if options.activity_model == ActivityModel::Pitzer {
        // Missing short-range parameters remain explicit model warnings.
        warnings = pitzer.missing_interactions_for(&molalities)?;
    }
    let mut inventory = Mixture::new();
    let mut activities = BTreeMap::new();
    let mut gammas = BTreeMap::new();
    for (i, s) in model.solutes.iter().enumerate() {
        inventory.set_amount(
            s.species.clone(),
            AmountOfSubstance(state.molalities[i] * state.solvent_kg),
        )?;
        activities.insert(s.key.clone(), 10_f64.powf(state.log_activities[i]));
        gammas.insert(s.key.clone(), a.gammas[i]);
    }
    inventory.set_amount(
        model.water.clone(),
        AmountOfSubstance(state.solvent_kg / model.mw),
    )?;
    for (offset, index) in active.iter().enumerate() {
        let s = &model.solids[*index];
        inventory.set_amount(
            s.species.clone(),
            AmountOfSubstance(x[model.base_size() + offset].max(0.0) * s.scale),
        )?;
    }
    let mut gas_partial_pressures = BTreeMap::new();
    for (c, (i, capacity)) in &model.gas {
        let key = if *c == 6 { "CO2" } else { "NH3" };
        let n = capacity * 10_f64.powf(state.log_activities[*i]);
        inventory.set_amount(species(key, Phase::Gas, e)?, AmountOfSubstance(n))?;
        if let GasBoundary::Closed { volume } = input.gas {
            gas_partial_pressures.insert(
                key.into(),
                Pressure(n * GAS_CONSTANT_J_PER_MOL_K * input.temperature.0 / volume.0),
            );
        }
    }
    let mut exchange: BTreeMap<String, f64> = BTreeMap::new();
    let before = input.inventory.element_amounts()?;
    let after = inventory.element_amounts()?;
    for c in model.open.keys() {
        let key = if *c == 6 { "CO2" } else { "NH3" };
        exchange.insert(
            key.into(),
            after.get(COMPONENTS[*c]).map_or(0.0, |n| n.0)
                - before.get(COMPONENTS[*c]).map_or(0.0, |n| n.0),
        );
        if let GasBoundary::Open { co2, nh3 } = &input.gas
            && let Some(p) = if *c == 6 { co2 } else { nh3 }
        {
            gas_partial_pressures.insert(key.into(), *p);
        }
    }
    for key in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
        let mut expected = before.get(key).map_or(0.0, |n| n.0);
        for (f, n) in &exchange {
            expected += atom(&species(f, Phase::Gas, e)?, key) * n;
        }
        let got = after.get(key).map_or(0.0, |n| n.0);
        if (got - expected).abs() > 2e-9 + 2e-9 * expected.abs() {
            return Err(BrineError::Conservation(key.clone()));
        }
    }
    if inventory.total_charge()?.0.abs() > 2e-7 + model.charge_scale * options.tolerance * 200000.0
    {
        return Err(BrineError::Conservation("charge".into()));
    }
    if options.activity_model == ActivityModel::Davies && ionic > 0.5 {
        warnings.push("Davies extrapolated above 0.5 mol/kg".into());
    }
    if options.activity_model != ActivityModel::Pitzer {
        warnings.push(
            "ideal solvent activity a_w=1; this option is a dilute reference approximation".into(),
        );
    }
    warnings.push("temperature evaluation interval is an application bound, not a guarantee of experimental validation for every mixture; see brine_data source notes".into());
    if !matches!(input.gas, GasBoundary::None) {
        warnings.push("gas fugacity = partial pressure; no water vapour, gas nonideality or pressure correction".into());
    }
    warnings.sort();
    warnings.dedup();
    Ok(BrineResult {
        inventory,
        molalities,
        activities,
        log10_gammas: gammas,
        solvent_mass: Mass(state.solvent_kg),
        solution_volume: None,
        water_activity: 10_f64.powf(a.log_aw),
        ph: -x[0],
        ionic_strength_mol_per_kg: ionic,
        saturation_indices: model
            .solids
            .iter()
            .map(|s| (s.id.clone(), model.saturation(s, &state, &a)))
            .collect(),
        gas_partial_pressures,
        reservoir_exchange_mol: exchange,
        warnings,
        data_warnings: model.data_warnings,
        iterations,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaporationResult {
    pub remaining: BrineInput,
    pub removed_water: Mixture,
}
/// Explicit isothermal removal of solvent before re-equilibration. This mass
/// operation supplies no latent heat model; the caller must account for heating.
pub fn evaporate_water(
    input: &BrineInput,
    removed: Mass,
    e: &ElementTable,
) -> Result<EvaporationResult, BrineError> {
    if !removed.0.is_finite() || removed.0 < 0.0 {
        return Err(BrineError::Invalid("invalid removed mass".into()));
    }
    let water = species("H2O", Phase::Liquid, e)?;
    let mw = water
        .formula()
        .molar_mass(e)
        .map_err(|err| BrineError::Invalid(err.to_string()))?
        .0;
    let previous = input.inventory.amount(&water).0;
    let n = removed.0 / mw;
    if n >= previous {
        return Err(BrineError::Invalid(
            "evaporation must leave liquid solvent".into(),
        ));
    }
    let mut remaining = input.clone();
    remaining
        .inventory
        .set_amount(water.clone(), AmountOfSubstance(previous - n))?;
    let mut removed_water = Mixture::new();
    removed_water.set_amount(water, AmountOfSubstance(n))?;
    Ok(EvaporationResult {
        remaining,
        removed_water,
    })
}
