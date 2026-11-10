//! Generic conservative operations, using M12a enthalpies and M3a equilibrium.
//! Flow amounts always mean mol/s, never vessel inventories.
use std::collections::BTreeMap;

use crate::{
    MolarFlow, Power, ProcessError, ProcessModel, Stream, UnitResult,
    fuel::Combustion,
    model::{chemistry, fraction, nonnegative, require},
};
use chemifacta_core::{
    ammonia_recovery::{AmmoniaRecoveryModel, RecoveryConditions},
    brine::{BrineInput, BrineOptions, GasBoundary, equilibrate},
    brine_data::BrineDatabase,
    gas_solid::{self, GasConstraint, GasSolidOptions},
    mixture::Mixture,
    reaction::Reaction,
    species::{Phase, Species},
    sulfuric_acid::{
        ChamberConditions, GloverConditions, NitrousAbsorberConditions, RoasterConditions,
        SulfuricAcidModel,
    },
    units::{AmountOfSubstance, Pressure, Temperature},
};

#[derive(Debug, Clone, PartialEq)]
pub enum ChemicalUnit {
    /// Shared R1 core model. Outputs: recovered NH3 gas, residual liquor,
    /// NH3/steam vent. Fresh boiler water is an explicit source feed.
    AmmoniaRecovery { conditions: RecoveryConditions },
    /// Controlled outlet temperature; heat is accounted, not an adiabatic mixer.
    MixAt { temperature: Temperature },
    /// Finite single-reaction gas/solid equilibrium, then a fractional approach
    /// to that equilibrium. Conversion is an explicit uncalibrated kinetic proxy.
    GasSolid {
        reaction: Reaction,
        temperature: Temperature,
        approach: f64,
    },
    /// Specified sequential reaction extents. Every reaction is balanced and
    /// evaluated at 298.15 K; intermediate high-T properties are NOT invented.
    React {
        reactions: Vec<Reaction>,
        conversion: f64,
        temperature: Temperature,
    },
    /// Chemistry at `temperature`, followed by a composition-frozen return to
    /// 298.15 K. Only net boundary H is resolved; gross aqueous thermal duty is not.
    AqueousEquilibrium {
        temperature: Temperature,
        enabled_solids: Vec<String>,
    },
    /// First outlet receives selected species; second gets the remainder.
    Select {
        fractions: BTreeMap<Species, f64>,
        otherwise: f64,
    },
    /// Pure-species recycle + fresh supply = target; surplus goes to outlet 2.
    /// Fresh material is an explicit source_feed, never silently created.
    Makeup { species: Species, target_mol_s: f64 },
    /// Remove finite water; residue at 298.15 K, vapor at specified temperature.
    EvaporateWater {
        removal_fraction: f64,
        vapor_temperature: Temperature,
    },
    /// CH1a roaster with nitre pot. Inputs: solid feed (S/FeS2/NaNO3) and
    /// nitre-pot acid, both 298.15 K. Outputs: burner gas, cooled residue.
    /// Air is an explicit source feed. Requires ProcessModel::lead_chamber.
    Roaster { conditions: RoasterConditions },
    /// CH1a denitrating/concentrating tower. Inputs: hot gas, acid (298.15 K).
    /// Outputs: gas at its exit temperature, cooled strong acid.
    Glover { conditions: GloverConditions },
    /// CH1a plug-flow lead chamber. Inputs: gas, optional acid feed (may be
    /// empty). Outputs: exit gas, chamber acid (298.15 K). Fresh boiler water
    /// is an explicit source feed; its steam-raising duty is external heat.
    LeadChamber { conditions: ChamberConditions },
    /// CH1a nitrous-gas absorber. Inputs: gas, strong acid. Outputs: exit
    /// gas, nitrous vitriol (298.15 K).
    NitrousAbsorber {
        conditions: NitrousAbsorberConditions,
    },
    /// Draw a proportional cut containing `h2so4_mol_s` H2SO4(l) (or all of
    /// it, if less is present). Outputs: drawn, remainder.
    AcidDraw { h2so4_mol_s: f64 },
    /// Pure graphite fuel surrogate with stoichiometric O2 and explicit flue.
    /// Chemical formation energy is already in stream H, so chemical_power=0.
    Fired {
        operation: Box<ChemicalUnit>,
        efficiency: f64,
        carbon_price_per_kg: f64,
    },
}

impl ChemicalUnit {
    pub fn port_counts(&self) -> (usize, usize) {
        match self {
            Self::AmmoniaRecovery { .. } => (1, 3),
            Self::Roaster { .. }
            | Self::Glover { .. }
            | Self::LeadChamber { .. }
            | Self::NitrousAbsorber { .. } => (2, 2),
            Self::AcidDraw { .. } => (1, 2),
            Self::MixAt { .. } => (usize::MAX, 1),
            Self::Select { .. } | Self::Makeup { .. } | Self::EvaporateWater { .. } => (1, 2),
            Self::Fired { operation, .. } => operation.port_counts(),
            _ => (1, 1),
        }
    }
    pub fn evaluate(
        &self,
        model: &ProcessModel,
        inputs: &[Stream],
    ) -> Result<UnitResult, ProcessError> {
        let db = model.thermochemistry.as_ref().ok_or_else(|| {
            ProcessError::Invalid(
                "chemical units require ProcessModel::soda standard enthalpy mode".into(),
            )
        })?;
        let (nin, _) = self.port_counts();
        require(
            if nin == usize::MAX {
                !inputs.is_empty()
            } else {
                inputs.len() == nin
            },
            "chemical unit port count",
        )?;
        for stream in inputs {
            stream.enthalpy_flow(model)?;
        }
        if let Self::Fired {
            operation,
            efficiency,
            carbon_price_per_kg,
        } = self
        {
            require(
                fraction(*efficiency) && *efficiency > 0.0 && nonnegative(*carbon_price_per_kg),
                "invalid fired utility",
            )?;
            require(
                !matches!(operation.as_ref(), Self::Fired { .. }),
                "nested fired utilities",
            )?;
            let mut r = operation.evaluate(model, inputs)?;
            if r.external_heat.0 > 0.0 {
                let carbon = model.species("C", Phase::Solid)?;
                let oxygen = model.species("O2", Phase::Gas)?;
                let co2 = model.species("CO2", Phase::Gas)?;
                let dh = db
                    .state(&co2, Temperature(298.15))
                    .map_err(chemistry)?
                    .h_j_per_mol
                    - db.state(&carbon, Temperature(298.15))
                        .map_err(chemistry)?
                        .h_j_per_mol
                    - db.state(&oxygen, Temperature(298.15))
                        .map_err(chemistry)?
                        .h_j_per_mol;
                require(dh < 0.0, "nonexothermic carbon fuel")?;
                let n = r.external_heat.0 / (*efficiency * -dh);
                let mut reactants = model.empty_stream();
                reactants.set_flow(carbon, MolarFlow(n))?;
                reactants.set_flow(oxygen, MolarFlow(n))?;
                let mut flue = model.empty_stream();
                flue.set_flow(co2, MolarFlow(n))?;
                let lhv = n * -dh;
                r.rejected_heat.0 += lhv - r.external_heat.0;
                r.external_heat = Power(0.0);
                r.combustion = Some(Combustion {
                    reactants,
                    flue,
                    oxygen_from_air: MolarFlow(n),
                    co2: crate::MassFlow(n * model.molar_mass("CO2")?),
                    lower_heating_power: Power(lhv),
                    chemical_power: Power(0.0),
                    fuel_cost_per_s: n * model.molar_mass("C")? * carbon_price_per_kg,
                });
            }
            r.warnings.push("Game simplification: pure graphite fuel, constant furnace efficiency; no nitrogen/ash/CO, air preheat, pressure work or heat integration".into());
            check(model, inputs, &r)?;
            return Ok(r);
        }
        let mut r = UnitResult {
            outputs: Vec::new(), source_feed: None, external_heat: Power(0.0),
            rejected_heat: Power(0.0), combustion: None, residence_time_s: None,
            warnings: vec!["M12b: additive standard formation/sensible H; no excess solution enthalpy; finite boundary streams".into()],
        };
        let input = &inputs[0];
        match self {
            Self::AmmoniaRecovery { conditions } => {
                require(
                    (input.temperature.0 - 298.15).abs() < 1e-10
                        && (input.pressure.0 - 101325.0).abs() < 1e-6,
                    "ammonia recovery requires 298.15 K, 1 atm input boundary",
                )?;
                let result = AmmoniaRecoveryModel::builtin()
                    .map_err(chemistry)?
                    .recover(&input.rates, conditions)
                    .map_err(chemistry)?;
                let boundary = |rates, temperature| Stream {
                    rates,
                    temperature: Temperature(temperature),
                    pressure: input.pressure,
                };
                r.outputs = vec![
                    boundary(result.recovered, 298.15),
                    boundary(result.residual, 298.15),
                    boundary(result.vent, result.vent_temperature_k),
                ];
                r.source_feed = Some(boundary(result.steam_feed, 298.15));
                r.rejected_heat = Power(result.rejected_heat_j);
                r.residence_time_s = Some(conditions.contact_time_s * f64::from(conditions.stages));
                r.warnings.extend(result.warnings);
            }
            Self::Roaster { conditions } => {
                let sulfuric = sulfuric(model)?;
                reference_boundary(&inputs[..2], "roaster inputs")?;
                let result = sulfuric
                    .roast(&inputs[0].rates, &inputs[1].rates, conditions)
                    .map_err(chemistry)?;
                r.outputs = vec![
                    boundary(input, result.gas, result.gas_temperature_k),
                    boundary(input, result.residue, 298.15),
                ];
                r.source_feed = Some(boundary(input, result.air_feed, 298.15));
                r.rejected_heat = Power(result.heat_rejected_j);
                r.warnings.extend(result.warnings);
            }
            Self::Glover { conditions } => {
                let sulfuric = sulfuric(model)?;
                reference_boundary(&inputs[1..2], "Glover acid")?;
                let result = sulfuric
                    .glover(
                        &inputs[0].rates,
                        inputs[0].temperature.0,
                        &inputs[1].rates,
                        conditions,
                    )
                    .map_err(chemistry)?;
                r.outputs = vec![
                    boundary(input, result.gas, result.gas_temperature_k),
                    boundary(input, result.acid, 298.15),
                ];
                r.rejected_heat = Power(result.heat_rejected_j);
                r.warnings.extend(result.warnings);
            }
            Self::LeadChamber { conditions } => {
                let sulfuric = sulfuric(model)?;
                reference_boundary(&inputs[1..2], "chamber acid feed")?;
                let result = sulfuric
                    .chamber(
                        &inputs[0].rates,
                        inputs[0].temperature.0,
                        &inputs[1].rates,
                        conditions,
                    )
                    .map_err(chemistry)?;
                r.outputs = vec![
                    boundary(input, result.gas, conditions.temperature_k),
                    boundary(input, result.acid, 298.15),
                ];
                r.source_feed = Some(boundary(input, result.steam_feed, 298.15));
                r.rejected_heat = Power(result.heat_rejected_j);
                r.residence_time_s = Some(result.residence_time_s);
                r.warnings.extend(result.warnings);
            }
            Self::NitrousAbsorber { conditions } => {
                let sulfuric = sulfuric(model)?;
                reference_boundary(&inputs[1..2], "absorber acid")?;
                let result = sulfuric
                    .absorb_nitrous(
                        &inputs[0].rates,
                        inputs[0].temperature.0,
                        &inputs[1].rates,
                        conditions,
                    )
                    .map_err(chemistry)?;
                r.outputs = vec![
                    boundary(input, result.gas, result.gas_temperature_k),
                    boundary(input, result.vitriol, 298.15),
                ];
                r.rejected_heat = Power(result.heat_rejected_j);
                r.warnings.extend(result.warnings);
            }
            Self::AcidDraw { h2so4_mol_s } => {
                require(nonnegative(*h2so4_mol_s), "invalid acid draw")?;
                let acid = input
                    .rates
                    .amount(&model.species("H2SO4", Phase::Liquid)?)
                    .0;
                let f = if acid > 0.0 {
                    (h2so4_mol_s / acid).min(1.0)
                } else {
                    0.0
                };
                if acid < *h2so4_mol_s {
                    r.warnings
                        .push("Acid draw: less acid available than requested".into());
                }
                r.outputs = vec![input.scaled(f)?, input.scaled(1.0 - f)?];
            }
            Self::MixAt { temperature } => {
                let mut out = model.empty_stream();
                out.temperature = *temperature;
                out.pressure = input.pressure;
                for stream in inputs {
                    require(
                        (stream.pressure.0 - out.pressure.0).abs() < 1e-6,
                        "chemical mixer pressure mismatch",
                    )?;
                    for (s, n) in stream.rates.amounts() {
                        add(&mut out, s, n.0)?;
                    }
                }
                r.outputs.push(out);
            }
            Self::GasSolid {
                reaction,
                temperature,
                approach,
            } => {
                require(fraction(*approach), "invalid equilibrium approach")?;
                let result = gas_solid::equilibrate(
                    &input.rates,
                    reaction,
                    db,
                    *temperature,
                    GasConstraint::Pressure(input.pressure),
                    &GasSolidOptions::default(),
                )
                .map_err(chemistry)?;
                let mut out = input.scaled(1.0 - approach)?;
                out.temperature = *temperature;
                for (s, n) in result.inventory.amounts() {
                    add(&mut out, s, n.0 * approach)?;
                }
                let thermal = db.reaction(reaction, *temperature).map_err(chemistry)?;
                r.warnings.extend(thermal.warnings);
                r.warnings.push(format!("{:?}: finite gas/solid equilibrium at {} K; approach={approach}; rate/phase stability not validated", thermal.classification, temperature.0));
                r.outputs.push(out);
            }
            Self::React {
                reactions,
                conversion,
                temperature,
            } => {
                require(
                    !reactions.is_empty() && fraction(*conversion),
                    "invalid specified reactor",
                )?;
                let mut out = input.clone();
                for reaction in reactions {
                    let h = db
                        .reaction(reaction, Temperature(298.15))
                        .map_err(chemistry)?;
                    r.warnings.extend(h.warnings);
                    let maximum = out
                        .rates
                        .max_extent(reaction)
                        .map_err(chemistry)?
                        .ok_or_else(|| {
                            ProcessError::Invalid("reaction has no consuming species".into())
                        })?;
                    out.rates
                        .apply_extent(reaction, AmountOfSubstance(maximum.0 * conversion))
                        .map_err(chemistry)?;
                }
                out.temperature = *temperature;
                r.outputs.push(out);
                r.warnings.push("Game simplification: specified extent, not chemical-equilibrium/kinetic proof; sequential intermediates evaluated only at 298.15 K".into());
            }
            Self::AqueousEquilibrium {
                temperature,
                enabled_solids,
            } => {
                require(
                    (288.15..=308.15).contains(&temperature.0),
                    "M12b Estimated nahcolite temperature range is 288.15..308.15 K",
                )?;
                require(
                    (input.temperature.0 - 298.15).abs() < 1e-10,
                    "aqueous boundary must be 298.15 K",
                )?;
                let water = input.water_kg_s(model)?;
                require(water > 0.0, "aqueous equilibrium requires solvent water")?;
                let data =
                    BrineDatabase::from_toml(include_str!("../../../data/process/soda-brine.toml"))
                        .map_err(chemistry)?;
                let result = equilibrate(
                    &BrineInput {
                        inventory: input.scaled(1.0 / water)?.rates,
                        temperature: *temperature,
                        gas: GasBoundary::None,
                    },
                    &data,
                    &model.pitzer,
                    &model.elements,
                    &BrineOptions {
                        enabled_solids: enabled_solids.clone(),
                        ..BrineOptions::default()
                    },
                )
                .map_err(chemistry)?;
                let mut out = input.clone();
                out.rates = result.inventory;
                out = out.scaled(water)?;
                r.outputs.push(out);
                r.warnings.extend(result.warnings);
                for (id, warnings) in result.data_warnings {
                    for warning in warnings {
                        r.warnings.push(format!("{id}: {warning:?}"));
                    }
                }
                r.warnings.push("Estimated: process-local constant-DeltaH nahcolite van't Hoff, 288.15..308.15 K only; incomplete NH4/NH3 Pitzer interactions. Composition frozen on return to reference boundary; gross heating/cooling duty unresolved because aqueous Cp are missing".into());
            }
            Self::Select {
                fractions,
                otherwise,
            } => {
                require(
                    fraction(*otherwise) && fractions.values().copied().all(fraction),
                    "invalid selected fraction",
                )?;
                let mut a = input.scaled(0.0)?;
                let mut b = a.clone();
                for (s, n) in input.rates.amounts() {
                    let f = fractions.get(s).copied().unwrap_or(*otherwise);
                    a.set_flow(s.clone(), MolarFlow(n.0 * f))?;
                    b.set_flow(s.clone(), MolarFlow(n.0 * (1.0 - f)))?;
                }
                r.outputs = vec![a, b];
                r.warnings.push("Game simplification: specified component capture; no cake entrainment, solubility or separation kinetics inferred".into());
            }
            Self::Makeup {
                species,
                target_mol_s,
            } => {
                require(
                    nonnegative(*target_mol_s)
                        && input.rates.amounts().keys().all(|s| s == species),
                    "makeup requires pure selected species and finite target",
                )?;
                let available = input.rates.amount(species).0;
                let fresh = (target_mol_s - available).max(0.0);
                let mut feed = model.empty_stream();
                feed.set_flow(species.clone(), MolarFlow(fresh))?;
                let mut out = model.empty_stream();
                out.set_flow(species.clone(), MolarFlow(*target_mol_s))?;
                let mut surplus = model.empty_stream();
                surplus.set_flow(
                    species.clone(),
                    MolarFlow((available - target_mol_s).max(0.0)),
                )?;
                r.source_feed = Some(feed);
                r.outputs = vec![out, surplus];
            }
            Self::EvaporateWater {
                removal_fraction,
                vapor_temperature,
            } => {
                require(fraction(*removal_fraction), "invalid water removal")?;
                let water = model.species("H2O", Phase::Liquid)?;
                let amount = input.rates.amount(&water).0;
                let mut residue = input.clone();
                residue.temperature = Temperature(298.15);
                residue.set_flow(water, MolarFlow(amount * (1.0 - removal_fraction)))?;
                let mut vapor = model.empty_stream();
                vapor.temperature = *vapor_temperature;
                vapor.set_flow(
                    model.species("H2O", Phase::Gas)?,
                    MolarFlow(amount * removal_fraction),
                )?;
                r.outputs = vec![residue, vapor];
                r.warnings.push("Game simplification: imposed evaporation and frozen solute composition; no boiling/flash/solubility selection".into());
            }
            Self::Fired { .. } => return Err(ProcessError::Invalid("utility dispatch".into())),
        }
        let hin = enthalpy(model, inputs)?
            + r.source_feed
                .as_ref()
                .map_or(Ok(0.0), |s| s.enthalpy_flow(model).map(|h| h.0))?;
        r.external_heat = Power(enthalpy(model, &r.outputs)? - hin + r.rejected_heat.0);
        check(model, inputs, &r)?;
        Ok(r)
    }
}
fn sulfuric(model: &ProcessModel) -> Result<&SulfuricAcidModel, ProcessError> {
    model.sulfuric.as_ref().ok_or_else(|| {
        ProcessError::Invalid("lead-chamber units require ProcessModel::lead_chamber".into())
    })
}
fn reference_boundary(streams: &[Stream], what: &str) -> Result<(), ProcessError> {
    for s in streams {
        require(
            (s.temperature.0 - 298.15).abs() < 1e-10 && (s.pressure.0 - 101325.0).abs() < 1e-6,
            &format!("{what} must be at 298.15 K, 1 atm"),
        )?;
    }
    Ok(())
}
fn boundary(like: &Stream, rates: Mixture, temperature_k: f64) -> Stream {
    Stream {
        rates,
        temperature: Temperature(temperature_k),
        pressure: like.pressure,
    }
}
fn add(stream: &mut Stream, s: &Species, n: f64) -> Result<(), ProcessError> {
    stream.set_flow(s.clone(), MolarFlow(stream.rates.amount(s).0 + n))
}
fn enthalpy(model: &ProcessModel, streams: &[Stream]) -> Result<f64, ProcessError> {
    streams
        .iter()
        .try_fold(0.0, |h, s| Ok(h + s.enthalpy_flow(model)?.0))
}
fn check(model: &ProcessModel, inputs: &[Stream], r: &UnitResult) -> Result<(), ProcessError> {
    let balance = r.balance(model, inputs)?;
    if balance.closes(1e-8, 1e-8) {
        Ok(())
    } else {
        Err(ProcessError::Balance(format!("chemical unit: {balance:?}")))
    }
}

/// Utility for reference ports, explicit and separate from a gas-solid EOS.
pub fn reference_pressure() -> Pressure {
    Pressure(101325.0)
}
