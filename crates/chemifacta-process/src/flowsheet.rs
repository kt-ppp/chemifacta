//! Ordered sequential modular solve with automatic backwards-edge tears and
//! damped direct substitution. BTreeMap and declaration order are deterministic.
use crate::{
    Dimensions, Power, ProcessError, ProcessModel, Stream, Unit, UnitResult,
    model::{nonnegative, require},
    stream::mix,
    unit::Balance,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    pub unit: Unit,
    pub dimensions: Dimensions,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Flowsheet {
    pub nodes: Vec<Node>,
}
#[derive(Debug, Clone, Copy)]
pub struct SolveOptions {
    pub max_iterations: usize,
    pub damping: f64,
    pub absolute_tolerance: f64,
    pub relative_tolerance: f64,
}
impl Default for SolveOptions {
    fn default() -> Self {
        Self {
            max_iterations: 400,
            damping: 0.65,
            absolute_tolerance: 1e-12,
            relative_tolerance: 1e-10,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct SteadyState {
    pub streams: BTreeMap<String, Stream>,
    pub units: BTreeMap<String, UnitResult>,
    pub iterations: usize,
    /// Maximum normalized tear residual (<=1 at convergence).
    pub residual: f64,
    pub balance: Balance,
    pub boundary_inputs: Vec<Stream>,
    pub boundary_outputs: Vec<Stream>,
    pub net_power: Power,
}

impl Flowsheet {
    fn validate(&self) -> Result<(BTreeMap<String, usize>, BTreeSet<String>), ProcessError> {
        require(!self.nodes.is_empty(), "empty flowsheet")?;
        let mut producers = BTreeMap::new();
        let mut ids = BTreeSet::new();
        for (i, node) in self.nodes.iter().enumerate() {
            require(
                !node.id.trim().is_empty() && ids.insert(&node.id),
                "empty/duplicate unit id",
            )?;
            node.dimensions.validate()?;
            let (nin, nout) = node.unit.port_counts();
            require(
                node.outputs.len() == nout
                    && if nin == usize::MAX {
                        !node.inputs.is_empty()
                    } else {
                        node.inputs.len() == nin
                    },
                "flowsheet unit port count",
            )?;
            for output in &node.outputs {
                require(
                    !output.trim().is_empty() && producers.insert(output.clone(), i).is_none(),
                    "empty/duplicate stream id",
                )?;
            }
        }
        let mut consumers = BTreeSet::new();
        let mut tears = BTreeSet::new();
        for (i, node) in self.nodes.iter().enumerate() {
            for input in &node.inputs {
                let producer = producers
                    .get(input)
                    .ok_or_else(|| ProcessError::Invalid(format!("unconnected input {input}")))?;
                // One physical output cannot be consumed twice; add a Split.
                require(
                    consumers.insert(input),
                    "stream has multiple consumers; use split unit",
                )?;
                if *producer >= i {
                    tears.insert(input.clone());
                }
            }
        }
        Ok((producers, tears))
    }
    pub fn solve(
        &self,
        model: &ProcessModel,
        options: SolveOptions,
    ) -> Result<SteadyState, ProcessError> {
        self.solve_from(model, options, &BTreeMap::new())
    }
    /// Same solver, with initial tear-stream guesses taken from `initial`
    /// (e.g. a converged start-up state). Tears absent from `initial` start
    /// empty, exactly as in [`Flowsheet::solve`].
    pub fn solve_from(
        &self,
        model: &ProcessModel,
        options: SolveOptions,
        initial: &BTreeMap<String, Stream>,
    ) -> Result<SteadyState, ProcessError> {
        require(
            options.max_iterations > 0
                && options.max_iterations <= 100000
                && options.damping.is_finite()
                && options.damping > 0.0
                && options.damping <= 1.0
                && nonnegative(options.absolute_tolerance)
                && nonnegative(options.relative_tolerance)
                && options.absolute_tolerance > 0.0,
            "invalid steady solver settings",
        )?;
        let (_, tears) = self.validate()?;
        let mut guess: BTreeMap<String, Stream> = tears
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    initial
                        .get(id)
                        .cloned()
                        .unwrap_or_else(|| model.empty_stream()),
                )
            })
            .collect();
        let mut residual = f64::INFINITY;
        let mut cache: BTreeMap<String, (Vec<Stream>, UnitResult)> = BTreeMap::new();
        for iteration in 1..=options.max_iterations {
            let mut streams: BTreeMap<String, Stream> = BTreeMap::new();
            let mut results = BTreeMap::new();
            for node in &self.nodes {
                let ins = node
                    .inputs
                    .iter()
                    .map(|id| {
                        streams
                            .get(id)
                            .or_else(|| guess.get(id))
                            .cloned()
                            .ok_or_else(|| {
                                ProcessError::Invalid(format!("stream unavailable: {id}"))
                            })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let result = if let Some((previous, result)) = cache.get(&node.id) {
                    if previous == &ins {
                        result.clone()
                    } else {
                        node.unit.evaluate(model, node.dimensions, &ins)?
                    }
                } else {
                    node.unit.evaluate(model, node.dimensions, &ins)?
                };
                cache.insert(node.id.clone(), (ins, result.clone()));
                for (id, stream) in node.outputs.iter().zip(&result.outputs) {
                    streams.insert(id.clone(), stream.clone());
                }
                results.insert(node.id.clone(), result);
            }
            residual = 0.0;
            for id in &tears {
                let old = guess
                    .get(id)
                    .ok_or_else(|| ProcessError::Invalid("missing tear guess".into()))?;
                let new = streams
                    .get(id)
                    .ok_or_else(|| ProcessError::Invalid("missing tear output".into()))?;
                residual = residual.max(stream_residual(old, new, options));
            }
            if residual <= 1.0 {
                let (inputs, outputs, net_power) = self.boundary(&streams, &results)?;
                let balance = Balance::between(model, &inputs, &outputs, net_power)?;
                if !balance.closes(1e-8, 1e-8) {
                    return Err(ProcessError::Balance(format!("flowsheet: {balance:?}")));
                }
                return Ok(SteadyState {
                    streams,
                    units: results,
                    iterations: iteration,
                    residual,
                    balance,
                    boundary_inputs: inputs,
                    boundary_outputs: outputs,
                    net_power,
                });
            }
            for id in &tears {
                let old = guess
                    .get(id)
                    .ok_or_else(|| ProcessError::Invalid("missing tear guess".into()))?;
                let new = streams
                    .get(id)
                    .ok_or_else(|| ProcessError::Invalid("missing tear output".into()))?;
                guess.insert(
                    id.clone(),
                    mix(
                        model,
                        &[
                            old.scaled(1.0 - options.damping)?,
                            new.scaled(options.damping)?,
                        ],
                    )?,
                );
            }
        }
        Err(ProcessError::NonConvergence {
            iterations: options.max_iterations,
            residual,
        })
    }
    fn boundary(
        &self,
        streams: &BTreeMap<String, Stream>,
        units: &BTreeMap<String, UnitResult>,
    ) -> Result<(Vec<Stream>, Vec<Stream>, Power), ProcessError> {
        let consumed: BTreeSet<_> = self.nodes.iter().flat_map(|n| n.inputs.iter()).collect();
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        let mut power = 0.0;
        for node in &self.nodes {
            for id in &node.outputs {
                if !consumed.contains(id) {
                    outputs.push(
                        streams
                            .get(id)
                            .cloned()
                            .ok_or_else(|| ProcessError::Invalid("missing outlet".into()))?,
                    );
                }
            }
            let result = units
                .get(&node.id)
                .ok_or_else(|| ProcessError::Invalid("missing unit result".into()))?;
            if let Some(feed) = &result.source_feed {
                inputs.push(feed.clone());
            }
            power += result.external_heat.0 - result.rejected_heat.0;
            if let Some(burn) = &result.combustion {
                inputs.push(burn.reactants.clone());
                outputs.push(burn.flue.clone());
                power += burn.chemical_power.0;
            }
        }
        Ok((inputs, outputs, Power(power)))
    }
}
fn stream_residual(a: &Stream, b: &Stream, o: SolveOptions) -> f64 {
    let keys: BTreeSet<_> = a
        .rates
        .amounts()
        .keys()
        .chain(b.rates.amounts().keys())
        .collect();
    let mut r: f64 = 0.0;
    for s in keys {
        let x = a.rates.amount(s).0;
        let y = b.rates.amount(s).0;
        r = r.max(
            (x - y).abs() / (o.absolute_tolerance + o.relative_tolerance * x.abs().max(y.abs())),
        );
    }
    for (x, y) in [
        (a.temperature.0, b.temperature.0),
        (a.pressure.0, b.pressure.0),
    ] {
        r = r.max(
            (x - y).abs() / (o.absolute_tolerance + o.relative_tolerance * x.abs().max(y.abs())),
        );
    }
    r
}

/// Accounting for an already established steady regime; no startup/holdup model.
/// Inventories are mol (not streams); energy counters retain boundary enthalpy.
#[derive(Debug, Clone, PartialEq)]
pub struct Accumulation {
    pub seconds: f64,
    pub imported: chemifacta_core::mixture::Mixture,
    pub exported: chemifacta_core::mixture::Mixture,
    pub imported_energy_j: f64,
    pub exported_energy_j: f64,
    pub net_energy_j: f64,
}
impl Default for Accumulation {
    fn default() -> Self {
        Self::new()
    }
}
impl Accumulation {
    pub fn new() -> Self {
        Self {
            seconds: 0.0,
            imported: Default::default(),
            exported: Default::default(),
            imported_energy_j: 0.0,
            exported_energy_j: 0.0,
            net_energy_j: 0.0,
        }
    }
    pub fn advance(
        &mut self,
        model: &ProcessModel,
        state: &SteadyState,
        seconds: f64,
    ) -> Result<(), ProcessError> {
        require(nonnegative(seconds), "invalid aggregate duration")?;
        let balance = Balance::between(
            model,
            &state.boundary_inputs,
            &state.boundary_outputs,
            state.net_power,
        )?;
        require(balance.closes(1e-8, 1e-8), "unbalanced aggregate state")?;
        let imported = add_amounts(&self.imported, &state.boundary_inputs, seconds)?;
        let exported = add_amounts(&self.exported, &state.boundary_outputs, seconds)?;
        let time = self.seconds + seconds;
        let energy = self.net_energy_j + state.net_power.0 * seconds;
        let in_energy =
            self.imported_energy_j + boundary_energy(model, &state.boundary_inputs)? * seconds;
        let out_energy =
            self.exported_energy_j + boundary_energy(model, &state.boundary_outputs)? * seconds;
        require(
            [time, energy, in_energy, out_energy]
                .into_iter()
                .all(f64::is_finite),
            "aggregate overflow",
        )?;
        *self = Self {
            seconds: time,
            imported,
            exported,
            imported_energy_j: in_energy,
            exported_energy_j: out_energy,
            net_energy_j: energy,
        };
        Ok(())
    }
}
fn boundary_energy(model: &ProcessModel, streams: &[Stream]) -> Result<f64, ProcessError> {
    streams
        .iter()
        .try_fold(0.0, |h, s| Ok(h + s.enthalpy_flow(model)?.0))
}
fn add_amounts(
    old: &chemifacta_core::mixture::Mixture,
    streams: &[Stream],
    seconds: f64,
) -> Result<chemifacta_core::mixture::Mixture, ProcessError> {
    let mut out = old.clone();
    for stream in streams {
        for (s, n) in stream.rates.amounts() {
            out.set_amount(
                s.clone(),
                chemifacta_core::units::AmountOfSubstance(out.amount(s).0 + n.0 * seconds),
            )
            .map_err(crate::model::chemistry)?;
        }
    }
    Ok(out)
}
