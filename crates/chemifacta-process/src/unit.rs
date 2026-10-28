use crate::{
    Dimensions, MassFlow, MolarFlow, Power, ProcessError, ProcessModel, Stream,
    fuel::Combustion,
    model::{fraction, nonnegative, require},
    stream::mix,
};
use chemifacta_core::{species::Phase, units::Temperature};

#[derive(Debug, Clone, PartialEq)]
pub struct Heater {
    pub fuel_id: String,
    pub fuel_kg_s: f64,
    pub efficiency: f64,
    pub hot_side_k: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Unit {
    Chemical(crate::chemical_unit::ChemicalUnit),
    Intake(Stream),
    Mix,
    Clarify {
        settling_velocity_m_s: f64,
        sludge_liquid_fraction: f64,
    },
    Evaporate {
        heater: Heater,
        temperature: Temperature,
        water_removal_fraction: f64,
    },
    Crystallize {
        temperature: Temperature,
    },
    Separate {
        retained_liquid_fraction: f64,
    },
    /// Two inputs: cake and wash. One equilibrium contact stage with an
    /// explicitly bypassed fraction of wash; cake retains its initial water.
    Wash {
        contact_efficiency: f64,
    },
    Dry {
        heater: Heater,
    },
    /// Outputs: purge, recycle (in this order).
    Split {
        purge_fraction: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnitResult {
    pub outputs: Vec<Stream>,
    /// Explicit source boundary for Intake; included in unit conservation.
    pub source_feed: Option<Stream>,
    /// Reservoir heat to process (positive heating, negative cooling).
    /// Combustion-heated units report zero; fuel is a separate energy input.
    pub external_heat: Power,
    /// Fuel energy not transferred/used. Nonnegative; counted outside streams.
    pub rejected_heat: Power,
    pub combustion: Option<Combustion>,
    pub warnings: Vec<String>,
    pub residence_time_s: Option<f64>,
}
impl UnitResult {
    pub fn balance(
        &self,
        model: &ProcessModel,
        inputs: &[Stream],
    ) -> Result<Balance, ProcessError> {
        let mut ins = inputs.to_vec();
        if let Some(feed) = &self.source_feed {
            ins.push(feed.clone());
        }
        let mut outs = self.outputs.clone();
        let mut power = self.external_heat.0 - self.rejected_heat.0;
        if let Some(burn) = &self.combustion {
            ins.push(burn.reactants.clone());
            outs.push(burn.flue.clone());
            power += burn.chemical_power.0;
        }
        Balance::between(model, &ins, &outs, Power(power))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Balance {
    pub element_residual_mol_s: std::collections::BTreeMap<String, f64>,
    pub charge_residual_c_s: f64,
    pub mass_residual_kg_s: f64,
    pub energy_residual_w: f64,
    pub largest_element_flow_mol_s: f64,
    pub largest_energy_flow_w: f64,
}
impl Balance {
    /// Inputs + net heat/chemical power = outputs. All boundary streams, including
    /// vapor, effluent, fuel surrogate and oxygen, must be supplied.
    pub fn between(
        model: &ProcessModel,
        inputs: &[Stream],
        outputs: &[Stream],
        net_power: Power,
    ) -> Result<Self, ProcessError> {
        require(net_power.0.is_finite(), "nonfinite balance power")?;
        let mut out = Self {
            element_residual_mol_s: Default::default(),
            charge_residual_c_s: 0.0,
            mass_residual_kg_s: 0.0,
            energy_residual_w: net_power.0,
            largest_element_flow_mol_s: 0.0,
            largest_energy_flow_w: net_power.0.abs(),
        };
        for (streams, sign) in [(inputs, 1.0), (outputs, -1.0)] {
            for s in streams {
                s.validate()?;
                for (e, n) in s.rates.element_amounts().map_err(crate::model::chemistry)? {
                    *out.element_residual_mol_s.entry(e).or_default() += sign * n.0;
                    out.largest_element_flow_mol_s = out.largest_element_flow_mol_s.max(n.0.abs());
                }
                out.charge_residual_c_s +=
                    sign * s.rates.total_charge().map_err(crate::model::chemistry)?.0;
                out.mass_residual_kg_s += sign * s.mass_flow(model)?.0;
                let h = s.enthalpy_flow(model)?.0;
                out.energy_residual_w += sign * h;
                out.largest_energy_flow_w = out.largest_energy_flow_w.max(h.abs());
            }
        }
        require(
            out.element_residual_mol_s.values().all(|x| x.is_finite())
                && [
                    out.charge_residual_c_s,
                    out.mass_residual_kg_s,
                    out.energy_residual_w,
                ]
                .into_iter()
                .all(f64::is_finite),
            "balance overflow",
        )?;
        Ok(out)
    }
    pub fn closes(&self, absolute: f64, relative: f64) -> bool {
        nonnegative(absolute)
            && nonnegative(relative)
            && self
                .element_residual_mol_s
                .values()
                .all(|x| x.abs() <= absolute + relative * self.largest_element_flow_mol_s)
            && self.charge_residual_c_s.abs()
                <= 1e-5 + 96485.333 * (absolute + relative * self.largest_element_flow_mol_s)
            && self.mass_residual_kg_s.abs()
                <= absolute + relative * self.largest_element_flow_mol_s
            && self.energy_residual_w.abs() <= 1e-5 + relative * self.largest_energy_flow_w
    }
}

impl Unit {
    pub fn port_counts(&self) -> (usize, usize) {
        match self {
            Self::Chemical(unit) => unit.port_counts(),
            Self::Intake(_) => (0, 1),
            Self::Mix => (usize::MAX, 1),
            Self::Crystallize { .. } => (1, 1),
            Self::Wash { .. } => (2, 2),
            _ => (1, 2),
        }
    }
    pub fn evaluate(
        &self,
        model: &ProcessModel,
        dimensions: Dimensions,
        inputs: &[Stream],
    ) -> Result<UnitResult, ProcessError> {
        dimensions.validate()?;
        if let Self::Chemical(unit) = self {
            return unit.evaluate(model, inputs);
        }
        let (nin, _) = self.port_counts();
        require(
            if nin == usize::MAX {
                !inputs.is_empty()
            } else {
                inputs.len() == nin
            },
            "unit input port count",
        )?;
        for s in inputs {
            s.validate()?;
        }
        let mut r = UnitResult {
            outputs: vec![],
            source_feed: None,
            external_heat: Power(0.0),
            rejected_heat: Power(0.0),
            combustion: None,
            warnings: vec![if model.thermochemistry.is_some() {
                "M12b standard formation/sensible enthalpy; no excess solution heat".into()
            } else {
                "M7 caloric proxy: common Cp; no heats of solution/crystallization; see data/process/README.md".into()
            }],
            residence_time_s: None,
        };
        // Intake owns its source boundary and has no artificial material creation:
        // it is counted as an external feed in flowsheet-wide conservation.
        if let Self::Intake(s) = self {
            s.validate()?;
            r.outputs.push(s.clone());
            r.source_feed = Some(s.clone());
            return Ok(r);
        }
        let input = inputs
            .first()
            .ok_or_else(|| ProcessError::Invalid("empty unit input".into()))?;
        match self {
            Self::Chemical(_) => {
                return Err(ProcessError::Invalid("chemical unit dispatch".into()));
            }
            Self::Intake(_) => {}
            Self::Mix => r.outputs.push(mix(model, inputs)?),
            Self::Split { purge_fraction } => {
                require(fraction(*purge_fraction), "invalid purge fraction")?;
                r.outputs = vec![
                    input.scaled(*purge_fraction)?,
                    input.scaled(1.0 - purge_fraction)?,
                ];
            }
            Self::Separate {
                retained_liquid_fraction,
            } => {
                require(
                    fraction(*retained_liquid_fraction),
                    "invalid mother liquor retention",
                )?;
                r.outputs = partition(input, |p| {
                    if p == Phase::Solid {
                        1.0
                    } else {
                        *retained_liquid_fraction
                    }
                })?;
                r.warnings.push("Perfect solid capture; retained fraction of uniform mother liquor, not cake moisture or filtration kinetics".into());
            }
            Self::Clarify {
                settling_velocity_m_s,
                sludge_liquid_fraction,
            } => {
                require(
                    nonnegative(*settling_velocity_m_s) && fraction(*sludge_liquid_fraction),
                    "invalid settling setting",
                )?;
                let volume_flow = input.mass_flow(model)?.0 / model.parameters.water_density_kg_m3;
                let residence = if volume_flow > 0.0 {
                    dimensions.working_volume_m3() / volume_flow
                } else {
                    0.0
                };
                require(residence.is_finite(), "residence time overflow")?;
                let capture =
                    1.0 - (-settling_velocity_m_s * residence / dimensions.liquid_depth_m()).exp();
                let mut parts = partition(input, |p| {
                    if p == Phase::Solid {
                        capture
                    } else {
                        *sludge_liquid_fraction
                    }
                })?;
                parts.swap(0, 1); // clarified liquid, sludge
                r.outputs = parts;
                r.residence_time_s = Some(residence);
                r.warnings.push("Settling capture=1-exp(-v*t/depth); all solids share an uncalibrated settling velocity; solution density=1000 kg/m3 proxy".into());
            }
            Self::Crystallize { temperature } => {
                let mut cooled = input.clone();
                cooled.temperature = *temperature;
                cooled.validate()?;
                let (eq, warnings) = model.equilibrate(&cooled)?;
                r.outputs.push(eq);
                r.warnings.extend(warnings);
            }
            Self::Wash { contact_efficiency } => {
                require(
                    fraction(*contact_efficiency),
                    "invalid wash contact efficiency",
                )?;
                let wash = &inputs[1];
                require(
                    wash.rates
                        .amounts()
                        .keys()
                        .all(|s| s.phase() != Phase::Solid && s.phase() != Phase::Gas),
                    "wash must be liquid solution",
                )?;
                let original_water = input.water_kg_s(model)?;
                let contacted = wash.scaled(*contact_efficiency)?;
                let bypass = wash.scaled(1.0 - contact_efficiency)?;
                let bath = mix(model, &[input.clone(), contacted])?;
                let (bath, warnings) = model.equilibrate(&bath)?;
                r.warnings.extend(warnings);
                let water = bath.water_kg_s(model)?;
                let retain = if water > 0.0 {
                    (original_water / water).min(1.0)
                } else {
                    0.0
                };
                let parts = partition(&bath, |p| if p == Phase::Solid { 1.0 } else { retain })?;
                r.outputs = vec![parts[0].clone(), mix(model, &[parts[1].clone(), bypass])?];
                r.warnings.push("Single equilibrium contact wash: displacement=contact_water/(cake_water+contact_water); finite wash bypass; perfect solids capture; crystals may dissolve".into());
            }
            Self::Evaporate {
                heater,
                temperature,
                water_removal_fraction,
            } => {
                require(
                    fraction(*water_removal_fraction),
                    "invalid evaporation fraction",
                )?;
                heat_and_evaporate(
                    model,
                    dimensions,
                    input,
                    heater,
                    *temperature,
                    *water_removal_fraction,
                    &mut r,
                )?;
            }
            Self::Dry { heater } => {
                heat_and_evaporate(
                    model,
                    dimensions,
                    input,
                    heater,
                    input.temperature,
                    1.0,
                    &mut r,
                )?;
                r.warnings.push("Only free solvent water removed; hydrated crystal water retained; anhydrous ionic residue not assigned fictional salts".into());
            }
        }
        if r.combustion.is_none() {
            let hin = inputs.iter().try_fold(0.0, |h, s| {
                Ok::<_, ProcessError>(h + s.enthalpy_flow(model)?.0)
            })?;
            let hout = r.outputs.iter().try_fold(0.0, |h, s| {
                Ok::<_, ProcessError>(h + s.enthalpy_flow(model)?.0)
            })?;
            r.external_heat = Power(hout - hin);
        }
        for s in &r.outputs {
            s.validate()?;
        }
        let balance = r.balance(model, inputs)?;
        if !balance.closes(1e-8, 1e-8) {
            return Err(ProcessError::Balance(format!("unit: {balance:?}")));
        }
        Ok(r)
    }
}

pub(crate) fn partition(
    input: &Stream,
    fraction_for: impl Fn(Phase) -> f64,
) -> Result<Vec<Stream>, ProcessError> {
    let mut a = input.scaled(0.0)?;
    let mut b = a.clone();
    for (s, n) in input.rates.amounts() {
        let fraction = fraction_for(s.phase());
        require(
            crate::model::fraction(fraction),
            "partition fraction outside 0..1",
        )?;
        a.set_flow(s.clone(), MolarFlow(n.0 * fraction))?;
        b.set_flow(s.clone(), MolarFlow(n.0 * (1.0 - fraction)))?;
    }
    Ok(vec![a, b])
}

fn heat_and_evaporate(
    model: &ProcessModel,
    dimensions: Dimensions,
    input: &Stream,
    heater: &Heater,
    target: Temperature,
    fraction_to_remove: f64,
    r: &mut UnitResult,
) -> Result<(), ProcessError> {
    require(
        nonnegative(heater.fuel_kg_s)
            && fraction(heater.efficiency)
            && heater.hot_side_k.is_finite()
            && heater.hot_side_k > 0.0
            && target.0.is_finite()
            && (input.temperature.0..=373.15).contains(&target.0),
        "invalid heater/target; heater cannot cool",
    )?;
    let burn = model
        .fuel(&heater.fuel_id)?
        .burn(model, MassFlow(heater.fuel_kg_s))?;
    let ua = model.parameters.heat_transfer_w_m2_k * dimensions.heating_area_m2();
    let available = (burn.lower_heating_power.0 * heater.efficiency)
        .min(ua * (heater.hot_side_k - target.0).max(0.0));
    let mass = input.mass_flow(model)?.0;
    let cp = model.parameters.heat_capacity_j_kg_k;
    let sensible = (target.0 - input.temperature.0) * mass * cp;
    let mut liquid = input.clone();
    let mut vapor = input.scaled(0.0)?;
    let t = if available >= sensible || mass == 0.0 {
        target.0
    } else {
        input.temperature.0 + available / (mass * cp)
    };
    liquid.temperature = Temperature(t);
    vapor.temperature = Temperature(t);
    let evaporated = ((available - sensible).max(0.0) / model.parameters.latent_heat_j_kg)
        .min(input.water_kg_s(model)? * fraction_to_remove);
    let water = model.species("H2O", Phase::Liquid)?;
    let water_moles = input.rates.amount(&water).0;
    let evaporated_moles = if evaporated >= input.water_kg_s(model)? {
        water_moles
    } else {
        (evaporated / model.molar_mass("H2O")?).min(water_moles)
    };
    liquid.set_flow(water, MolarFlow(water_moles - evaporated_moles))?;
    vapor.set_flow(
        model.species("H2O", Phase::Gas)?,
        MolarFlow(evaporated_moles),
    )?;
    let used = liquid.enthalpy_flow(model)?.0 + vapor.enthalpy_flow(model)?.0
        - input.enthalpy_flow(model)?.0;
    let rejected = burn.lower_heating_power.0 - used;
    require(
        rejected.is_finite() && rejected >= -1e-6,
        "heater energy overflow",
    )?;
    r.rejected_heat = Power(rejected.max(0.0));
    r.outputs = vec![liquid, vapor];
    r.combustion = Some(burn);
    r.warnings.push("Fuel LHV and UA*deltaT limit heat; constant-L energy-limited surface evaporation, not a boiling/vapor-pressure/flash model; excess fuel heat rejected".into());
    Ok(())
}
