//! Generic conservative operations, using M12a enthalpies and M3a equilibrium.
//! Flow amounts always mean mol/s, never vessel inventories.
use std::collections::BTreeMap;

use crate::{
    MolarFlow, Power, ProcessError, ProcessModel, Stream, UnitResult,
    fuel::Combustion,
    model::{chemistry, fraction, nonnegative, require},
};
use chemifacta_core::{
    ammonia_recovery::{
        AmmoniaRecoveryModel, LimeChemistry, RecoveryConditions, lime_stoichiometric_mol,
    },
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

fn soda_equilibrium_data(proc5: bool) -> Result<&'static BrineDatabase, ProcessError> {
    static ORIGINAL: std::sync::OnceLock<BrineDatabase> = std::sync::OnceLock::new();
    static PURIFICATION: std::sync::OnceLock<BrineDatabase> = std::sync::OnceLock::new();
    let cache = if proc5 { &PURIFICATION } else { &ORIGINAL };
    if let Some(data) = cache.get() {
        return Ok(data);
    }
    let text = include_str!("../../../data/process/soda-brine.toml");
    let data = if proc5 {
        BrineDatabase::with_purification(text)
    } else {
        BrineDatabase::from_toml(text)
    }
    .map_err(chemistry)?;
    let _ = cache.set(data);
    Ok(cache.get().expect("initialized immutable data"))
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChemicalUnit {
    /// Shared R1 core model. Outputs: recovered NH3 gas, residual liquor,
    /// NH3/steam vent. Fresh boiler water is an explicit source feed.
    /// R3 (`conditions.preheater_stages > 0`): inputs are the liquor and the
    /// lime milk (added after the pre-heater); a fourth outlet carries the
    /// pre-heater's CO2 gas.
    AmmoniaRecovery {
        conditions: Box<RecoveryConditions>,
        /// PROC3 carbonate-first liming, or the legacy rule of older saves.
        lime_chemistry: LimeChemistry,
        /// R3c: the pre-heater trays' efficiency of equivalent internals
        /// (`SodaSettings::equivalent_preheater_efficiency`); None: the
        /// apparatus correlation (every built works).
        preheater_efficiency: Option<f64>,
    },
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
    /// PROC5: raw salts/water, lime milk, recycled soda, and finite wash.
    /// Outputs clarified brine and wet sludge; chemistry is the shared core.
    BrinePurification {
        conditions: Box<chemifacta_core::brine_purification::PurificationSettings>,
        input_charge_tolerance_c: f64,
    },
    /// All of one phase goes to outlet one, everything else to outlet two.
    PhaseSplit { phase: Phase },
    /// Remaining stream then reagent. Soda is a homogeneous product split;
    /// lime carries its proportional water; unburnt kiln cores stay in the still.
    ReagentSplit {
        species: Species,
        target_mol_s: f64,
        homogeneous: bool,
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
        /// PROC1: carbon already in the charge that burns in the same furnace
        /// (the empirical excess of the black-ash mixing coal). `Some(w)`: the
        /// hot solids keep carbon at mass fraction `w` (a measured analysis of
        /// the product); the rest burns to CO2 with air and counts as fuel at
        /// `efficiency`, so purchased fuel covers only the remainder.
        charge_carbon_retained_mass_fraction: Option<f64>,
    },
    /// PROC1 engine house with a steam-heated operation: one boiler raises
    /// steam for the steam engines that drive the listed machines, and the
    /// engines' exhaust steam heats `operation` (Lunge 1880 III pp.26-27, 37).
    /// Inputs: the operation's, then one pass-through stream per drive.
    /// Outputs: the operation's, then the same pass-through streams unchanged
    /// (pressure is not carried by streams; the work is computed, not stored).
    /// `feed_lift` acts on the operation's first input (its feed is pumped).
    /// Boiler heat = max(engine steam heat, operation heat + indicated work).
    EngineHouse {
        operation: Box<ChemicalUnit>,
        boiler_efficiency: f64,
        carbon_price_per_kg: f64,
        engine: SteamEngine,
        drives: Vec<Drive>,
        feed_lift: Option<Drive>,
        /// PROC2: the works' other machines (pumps, vacuum pumps, mill,
        /// agitators, hoists, transmission friction), whose indicated work is
        /// counted per mol of CO2 in one driven stream. None in PROC1.
        auxiliary: Option<Auxiliary>,
    },
    /// PROC2 limestone charge of the lime kiln, metered from the demand.
    /// Inputs: the still's ammonium liquor, the calciner CO2 (both passed
    /// through unchanged). Outputs: the same two, then the limestone (an
    /// explicit source feed of CaCO3(s) at 298.15 K):
    /// max(lime_ratio x NH4+/2, co2_target - calciner CO2) / decomposed_fraction.
    LimestoneCharge {
        lime_ratio: f64,
        additional_lime_mol_s: f64,
        decomposed_fraction: f64,
        co2_target_mol_s: f64,
        /// R3: the still's pre-heater (the same core stages on the same
        /// liquor): the lime is metered on the pre-heated NH4+ and the
        /// pre-heater's CO2 counts toward the tower target.
        preheater: Option<Box<RecoveryConditions>>,
        /// R3c: as `AmmoniaRecovery::preheater_efficiency` (the meter
        /// computes the same pre-heater as the still).
        preheater_efficiency: Option<f64>,
        /// R3c.1: the still's lime chemistry. PROC3 meters the ratio over the
        /// liquor's stoichiometric lime (`lime_stoichiometric_mol`); the
        /// legacy rule of older saves over NH4+/2.
        lime_chemistry: LimeChemistry,
    },
    /// PROC4: pass the kiln solids through and meter fresh slaking water.
    /// Water = CaO hydration water + free water for the selected milk w.
    LimeMilkWater { solids_mass_fraction: f64 },
    /// PROC2 filter: all of `solid` goes to the cake (outlet 1) with
    /// `water_kg_per_kg_solid` of liquid water taken from the liquor; every
    /// other species stays in the filtrate (outlet 2): the cake is washed.
    FilterCake {
        solid: Species,
        water_kg_per_kg_solid: f64,
        mixed_solids: bool,
    },
}

/// PROC2 auxiliary drives of an engine house (docs/process/PROC2.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Auxiliary {
    /// Index into the engine house's drives (and pass-through streams).
    pub drive_index: usize,
    /// Indicated work per mol of CO2(g) in that stream, J/mol.
    pub indicated_j_per_mol_co2: f64,
}

/// Steam engine of the engine house (PROC1, docs/process/PROC1.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SteamEngine {
    /// Boiler steam consumed per joule of indicated work, kg/J.
    pub steam_kg_per_indicated_j: f64,
}

/// A machine driven by the engine house, acting on one pass-through stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drive {
    /// One-stage adiabatic compression of an ideal gas (constant Cp at the
    /// inlet temperature) by `pressure_ratio`. `co2_mole_fraction` is the CO2
    /// content of the gas actually drawn: the remainder is air nitrogen that
    /// the model's pure-CO2 stream does not carry, compressed all the same.
    /// Indicated (steam-side) work = gas work / `machine_efficiency`.
    Compress {
        pressure_ratio: f64,
        co2_mole_fraction: f64,
        machine_efficiency: f64,
    },
    /// Lift of the whole stream mass by `head_m`; indicated work = m g h /
    /// `machine_efficiency`.
    Lift {
        head_m: f64,
        machine_efficiency: f64,
    },
}

/// PROC2 limestone meter: relative numerical margin on the CO2 shortfall.
pub const CO2_METER_MARGIN: f64 = 1e-6;
/// Standard gravity, m/s^2.
const GRAVITY: f64 = 9.80665;

impl ChemicalUnit {
    pub fn port_counts(&self) -> (usize, usize) {
        match self {
            Self::AmmoniaRecovery { conditions, .. } => {
                if conditions.preheater_stages > 0 {
                    (2, 4)
                } else {
                    (1, 3)
                }
            }
            Self::Roaster { .. }
            | Self::Glover { .. }
            | Self::LeadChamber { .. }
            | Self::NitrousAbsorber { .. } => (2, 2),
            Self::AcidDraw { .. } => (1, 2),
            Self::MixAt { .. } => (usize::MAX, 1),
            Self::BrinePurification { .. } => (5, 2),
            Self::PhaseSplit { .. } | Self::ReagentSplit { .. } => (1, 2),
            Self::Select { .. }
            | Self::Makeup { .. }
            | Self::EvaporateWater { .. }
            | Self::FilterCake { .. } => (1, 2),
            Self::LimeMilkWater { .. } => (1, 2),
            Self::LimestoneCharge { .. } => (2, 3),
            Self::Fired { operation, .. } => operation.port_counts(),
            Self::EngineHouse {
                operation, drives, ..
            } => {
                let (i, o) = operation.port_counts();
                (
                    i.saturating_add(drives.len()),
                    o.saturating_add(drives.len()),
                )
            }
            _ => (1, 1),
        }
    }
    /// PROC1: indicated (steam-side) work per second of an engine house's
    /// drives, W, for its full input list. Zero for every other unit.
    pub fn indicated_work_w(
        &self,
        model: &ProcessModel,
        inputs: &[Stream],
    ) -> Result<f64, ProcessError> {
        let Self::EngineHouse {
            operation,
            drives,
            feed_lift,
            auxiliary,
            ..
        } = self
        else {
            return Ok(0.0);
        };
        let (nin, _) = operation.port_counts();
        require(
            nin != usize::MAX && nin > 0 && inputs.len() == nin + drives.len(),
            "engine house port count",
        )?;
        let feed = match feed_lift {
            // R3: a still with a separate lime milk pumps both inputs.
            Some(lift @ Drive::Lift { .. }) if nin > 1 => {
                inputs[..nin].iter().try_fold(0.0, |w, s| {
                    Ok::<_, ProcessError>(w + drive_work(model, lift, s)?)
                })?
            }
            Some(lift @ Drive::Lift { .. }) => drive_work(model, lift, &inputs[0])?,
            Some(Drive::Compress { .. }) => {
                return Err(ProcessError::Invalid(
                    "engine house feed must be lifted".into(),
                ));
            }
            None => 0.0,
        };
        let aux = match auxiliary {
            Some(a) => {
                require(
                    a.drive_index < drives.len() && nonnegative(a.indicated_j_per_mol_co2),
                    "invalid auxiliary drives",
                )?;
                let co2 = model.species("CO2", Phase::Gas)?;
                inputs[nin + a.drive_index].rates.amount(&co2).0 * a.indicated_j_per_mol_co2
            }
            None => 0.0,
        };
        drives
            .iter()
            .zip(&inputs[nin..])
            .try_fold(feed + aux, |w, (drive, stream)| {
                Ok(w + drive_work(model, drive, stream)?)
            })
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
            charge_carbon_retained_mass_fraction,
        } = self
        {
            require(
                fraction(*efficiency) && *efficiency > 0.0 && nonnegative(*carbon_price_per_kg),
                "invalid fired utility",
            )?;
            require(
                charge_carbon_retained_mass_fraction.is_none_or(|w| fraction(w) && w < 1.0),
                "invalid retained charge carbon fraction",
            )?;
            require(
                !matches!(
                    operation.as_ref(),
                    Self::Fired { .. } | Self::EngineHouse { .. }
                ),
                "nested fired utilities",
            )?;
            let mut r = operation.evaluate(model, inputs)?;
            // PROC1: excess charge carbon burns in this furnace (Lunge 1880
            // II p.403); it leaves the hot product and replaces bought fuel.
            let mut charge_burn = 0.0;
            if let Some(w) = charge_carbon_retained_mass_fraction {
                let carbon = model.species("C", Phase::Solid)?;
                let out = r
                    .outputs
                    .first_mut()
                    .ok_or_else(|| ProcessError::Invalid("charge carbon outlet".into()))?;
                let mut other_solids_kg = 0.0;
                for (s, n) in out.rates.amounts() {
                    if s.phase() == Phase::Solid && *s != carbon {
                        other_solids_kg += n.0
                            * s.formula()
                                .molar_mass(&model.elements)
                                .map_err(chemistry)?
                                .0;
                    }
                }
                let present = out.rates.amount(&carbon).0;
                let retained = w / (1.0 - w) * other_solids_kg / model.molar_mass("C")?;
                charge_burn = (present - retained).max(0.0);
                if charge_burn > 0.0 {
                    // The burnt carbon no longer leaves hot with the product.
                    let h = db
                        .state(&carbon, out.temperature)
                        .map_err(chemistry)?
                        .h_j_per_mol;
                    out.set_flow(carbon, MolarFlow(present - charge_burn))?;
                    r.external_heat.0 -= charge_burn * h;
                }
            }
            if r.external_heat.0 > 0.0 || charge_burn > 0.0 {
                let need = r.external_heat.0.max(0.0);
                let dh = carbon_combustion_enthalpy(model, db)?;
                let total = need / (*efficiency * -dh);
                let bought = (total - charge_burn).max(0.0);
                let burnt = bought + charge_burn;
                let lhv = burnt * -dh;
                r.combustion = Some(graphite_combustion(
                    model,
                    bought,
                    burnt,
                    lhv,
                    *carbon_price_per_kg,
                )?);
                r.rejected_heat.0 += lhv - r.external_heat.0;
                r.external_heat = Power(0.0);
            }
            r.warnings.push("Game simplification: pure graphite fuel, constant furnace efficiency; no nitrogen/ash/CO, air preheat, pressure work or heat integration".into());
            if charge_carbon_retained_mass_fraction.is_some() {
                r.warnings.push("PROC1 empirical: excess charge carbon beyond the measured retained fraction burns in the furnace and counts as fuel at the furnace efficiency".into());
            }
            check(model, inputs, &r)?;
            return Ok(r);
        }
        if let Self::EngineHouse {
            operation,
            boiler_efficiency,
            carbon_price_per_kg,
            engine,
            ..
        } = self
        {
            require(
                fraction(*boiler_efficiency)
                    && *boiler_efficiency > 0.0
                    && nonnegative(*carbon_price_per_kg)
                    && engine.steam_kg_per_indicated_j.is_finite()
                    && engine.steam_kg_per_indicated_j > 0.0,
                "invalid engine house",
            )?;
            require(
                !matches!(
                    operation.as_ref(),
                    Self::Fired { .. } | Self::EngineHouse { .. }
                ),
                "nested fired utilities",
            )?;
            let (nin, _) = operation.port_counts();
            require(nin != usize::MAX, "engine house operation port count")?;
            let work = self.indicated_work_w(model, inputs)?;
            let mut r = operation.evaluate(model, &inputs[..nin])?;
            // Boiler water at 298.15 K raised to steam at 373.15 K (the still's
            // own steam basis; boiler pressure and superheat are not modelled).
            let steam_h = db
                .state(&model.species("H2O", Phase::Gas)?, Temperature(373.15))
                .map_err(chemistry)?
                .h_j_per_mol
                - db.state(&model.species("H2O", Phase::Liquid)?, Temperature(298.15))
                    .map_err(chemistry)?
                    .h_j_per_mol;
            let engine_steam_heat =
                work * engine.steam_kg_per_indicated_j / model.molar_mass("H2O")? * steam_h;
            let process_heat = r.external_heat.0.max(0.0);
            // Exhaust steam (engine steam heat - work) heats the operation first.
            let boiler_heat = engine_steam_heat.max(process_heat + work);
            if boiler_heat > 0.0 {
                let dh = carbon_combustion_enthalpy(model, db)?;
                let n = boiler_heat / (*boiler_efficiency * -dh);
                let lhv = n * -dh;
                r.combustion = Some(graphite_combustion(model, n, n, lhv, *carbon_price_per_kg)?);
                // Work ends as heat in the cooled gas/liquid; surplus exhaust is
                // condensed (closed boiler-water loop). Both are rejected heat.
                r.rejected_heat.0 += lhv - process_heat;
                r.external_heat.0 -= process_heat;
            }
            r.outputs.extend(inputs[nin..].iter().cloned());
            r.warnings.push(format!(
                "PROC1: engine house, indicated work {work:.6e} W; boiler heat = max(engine steam heat, operation heat + work); exhaust steam heats the operation; no steam pressure/superheat, engine radiation or steam-side water balance"
            ));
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
            Self::AmmoniaRecovery {
                conditions,
                lime_chemistry,
                preheater_efficiency,
            } => {
                for stream in inputs {
                    require(
                        (stream.temperature.0 - 298.15).abs() < 1e-10
                            && (stream.pressure.0 - 101325.0).abs() < 1e-6,
                        "ammonia recovery requires 298.15 K, 1 atm input boundary",
                    )?;
                }
                let core = AmmoniaRecoveryModel::builtin()
                    .map_err(chemistry)?
                    .with_lime_chemistry(*lime_chemistry)
                    .with_equivalent_preheater(*preheater_efficiency)
                    .map_err(chemistry)?;
                let result = if conditions.preheater_stages > 0 {
                    core.recover_with_lime_milk(&input.rates, &inputs[1].rates, conditions)
                } else {
                    core.recover(&input.rates, conditions)
                }
                .map_err(chemistry)?;
                let boundary = |rates, temperature| Stream {
                    rates,
                    temperature: Temperature(temperature),
                    pressure: input.pressure,
                };
                if conditions.preheater_stages > 0 {
                    // The recovered gas splits into the ammonia line and the
                    // pre-heater's CO2 (both 298.15 K, already separated).
                    let co2 = model.species("CO2", Phase::Gas)?;
                    let mut ammonia = result.recovered.clone();
                    ammonia
                        .set_amount(co2.clone(), AmountOfSubstance(0.0))
                        .map_err(chemistry)?;
                    let mut carbon = Mixture::new();
                    carbon
                        .set_amount(co2.clone(), result.recovered.amount(&co2))
                        .map_err(chemistry)?;
                    r.outputs = vec![
                        boundary(ammonia, 298.15),
                        boundary(result.residual, 298.15),
                        boundary(result.vent, result.vent_temperature_k),
                        boundary(carbon, 298.15),
                    ];
                } else {
                    r.outputs = vec![
                        boundary(result.recovered, 298.15),
                        boundary(result.residual, 298.15),
                        boundary(result.vent, result.vent_temperature_k),
                    ];
                }
                r.residence_time_s = Some(conditions.residence_seconds().map_err(chemistry)?);
                r.source_feed = Some(boundary(result.steam_feed, 298.15));
                r.rejected_heat = Power(result.rejected_heat_j);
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
                let proc5 = enabled_solids.iter().any(|s| s == "brucite");
                let data = soda_equilibrium_data(proc5)?;
                let result = equilibrate(
                    &BrineInput {
                        inventory: input.scaled(1.0 / water)?.rates,
                        temperature: *temperature,
                        gas: GasBoundary::None,
                    },
                    data,
                    &model.pitzer,
                    &model.elements,
                    &BrineOptions {
                        enabled_solids: enabled_solids.clone(),
                        tolerance: if proc5 { 1e-13 } else { 1e-11 },
                        reuse_activity_state: proc5,
                        input_charge_tolerance_c: if proc5 {
                            chemifacta_core::brine_purification::chained_charge_bound(
                                &input.scaled(1.0 / water)?.rates,
                            )
                            .map_err(chemistry)?
                        } else {
                            1e-8
                        },
                        ..BrineOptions::default()
                    },
                )
                .map_err(chemistry)?;
                let mut out = input.clone();
                out.rates = if proc5 {
                    crate::brine_purification::boundary_components(&result.inventory, model)?
                } else {
                    result.inventory
                };
                out = out.scaled(water)?;
                if proc5 {
                    r.warnings.push("PROC5 Simplification: Mg complex enthalpy omitted; constituent-ion transport boundary; frozen impurity solids use estimated constant Cp".into());
                }
                r.outputs.push(out);
                r.warnings.extend(result.warnings);
                for (id, warnings) in result.data_warnings {
                    for warning in warnings {
                        r.warnings.push(format!("{id}: {warning:?}"));
                    }
                }
                r.warnings.push("Estimated: process-local constant-DeltaH nahcolite van't Hoff, 288.15..308.15 K only; incomplete NH4/NH3 Pitzer interactions. Composition frozen on return to reference boundary; gross heating/cooling duty unresolved because aqueous Cp are missing".into());
            }
            Self::BrinePurification {
                conditions,
                input_charge_tolerance_c,
            } => {
                let raw = crate::brine_purification::sum(&inputs[..4])?;
                let wash = inputs[4].water_kg_s(model)?;
                require(
                    (inputs[4].mass_flow(model)?.0 - wash).abs() < 1e-10,
                    "wash must be pure water",
                )?;
                let result =
                    chemifacta_core::brine_purification::purify_with_input_charge_tolerance(
                        &raw,
                        chemifacta_core::brine_purification::PurificationCharge {
                            wash_water_kg: wash,
                            ..Default::default()
                        },
                        conditions,
                        soda_equilibrium_data(true)?,
                        &model.pitzer,
                        &model.elements,
                        *input_charge_tolerance_c,
                    )
                    .map_err(chemistry)?;
                for m in [&result.clarified, &result.sludge] {
                    let mut out = model.empty_stream();
                    out.rates = crate::brine_purification::boundary_components(m, model)?;
                    r.outputs.push(out);
                }
                r.warnings.extend(result.warnings);
                r.warnings.push("PROC5 Simplification: Mg complex enthalpy omitted through a conservative constituent-ion boundary representation".into());
                r.residence_time_s = Some(conditions.settling_time_s);
            }
            Self::PhaseSplit { phase } => {
                let mut selected = input.scaled(0.0)?;
                let mut rest = input.scaled(0.0)?;
                for (s, n) in input.rates.amounts() {
                    let out = if s.phase() == *phase {
                        &mut selected
                    } else {
                        &mut rest
                    };
                    out.set_flow(s.clone(), MolarFlow(n.0))?;
                }
                r.outputs = vec![selected, rest];
            }
            Self::ReagentSplit {
                species,
                target_mol_s,
                homogeneous,
            } => {
                require(nonnegative(*target_mol_s), "invalid reagent split")?;
                let available = input.rates.amount(species).0;
                let fraction = if available > 0.0 {
                    (target_mol_s / available).min(1.0)
                } else {
                    0.0
                };
                let mut reagent = input.scaled(0.0)?;
                let mut rest = input.clone();
                for (s, n) in input.rates.amounts() {
                    let take = if *homogeneous
                        || s == species
                        || (s.phase() == Phase::Liquid
                            && s.formula() == model.species("H2O", Phase::Liquid)?.formula())
                    {
                        fraction
                    } else {
                        0.0
                    };
                    reagent.set_flow(s.clone(), MolarFlow(n.0 * take))?;
                    rest.set_flow(s.clone(), MolarFlow(n.0 * (1.0 - take)))?;
                }
                r.outputs = vec![rest, reagent];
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
            Self::LimeMilkWater {
                solids_mass_fraction,
            } => {
                require(
                    solids_mass_fraction.is_finite() && (0.01..=0.5).contains(solids_mass_fraction),
                    "invalid lime milk w",
                )?;
                let cao = model.species("CaO", Phase::Solid)?;
                let water = model.species("H2O", Phase::Liquid)?;
                let lime_mol = input.rates.amount(&cao).0;
                let free_water =
                    lime_mol * model.molar_mass("Ca(OH)2")? * (1.0 - solids_mass_fraction)
                        / solids_mass_fraction;
                let mut feed = model.empty_stream();
                feed.set_flow(
                    water,
                    MolarFlow(lime_mol + free_water / model.molar_mass("H2O")?),
                )?;
                r.source_feed = Some(feed.clone());
                r.outputs = vec![input.clone(), feed];
            }
            Self::LimestoneCharge {
                lime_ratio,
                additional_lime_mol_s,
                decomposed_fraction,
                co2_target_mol_s,
                preheater,
                preheater_efficiency,
                lime_chemistry,
            } => {
                require(
                    nonnegative(*lime_ratio)
                        && nonnegative(*additional_lime_mol_s)
                        && fraction(*decomposed_fraction)
                        && *decomposed_fraction > 0.0
                        && nonnegative(*co2_target_mol_s),
                    "invalid limestone charge",
                )?;
                let co2 = model.species("CO2", Phase::Gas)?;
                let ammonium = model.species("NH4+", Phase::Aqueous)?;
                // R3c.1: the lime term is the ratio over the liquor's
                // stoichiometric lime (all ammonia freed, all carbonate
                // precipitated; core `lime_stoichiometric_mol`), or over
                // NH4+/2 for the legacy lime chemistry.
                let stoichiometric =
                    |liquor: &chemifacta_core::mixture::Mixture| match lime_chemistry {
                        LimeChemistry::Legacy => Ok(0.5 * liquor.amount(&ammonium).0),
                        LimeChemistry::CarbonateFirst => {
                            lime_stoichiometric_mol(liquor, &model.elements).map_err(chemistry)
                        }
                    };
                let (lime, gas) = if let Some(c) =
                    preheater.as_ref().filter(|c| c.preheater_stages > 0)
                {
                    // R3d: coupled countercurrent pre-heater on the liquor as in
                    // the still; its CO2 returns to the tower with the still gas.
                    let p = AmmoniaRecoveryModel::builtin()
                        .map_err(chemistry)?
                        .with_lime_chemistry(*lime_chemistry)
                        .with_equivalent_preheater(*preheater_efficiency)
                        .map_err(chemistry)?
                        .preheat_with_lime_ratio(&input.rates, *lime_ratio, c)
                        .map_err(chemistry)?;
                    (
                        lime_ratio * stoichiometric(&p.liquor)?,
                        (co2_target_mol_s - inputs[1].rates.amount(&co2).0 - p.stripped_co2_mol)
                            .max(0.0)
                            * (1.0 + CO2_METER_MARGIN),
                    )
                } else {
                    (
                        lime_ratio * stoichiometric(&input.rates)?,
                        // 1 ppm numerical margin (not a physical value): the
                        // converged recycle must not fall short of the target
                        // by the tear tolerance, or the CO2 makeup would buy
                        // micrograms.
                        (co2_target_mol_s - inputs[1].rates.amount(&co2).0).max(0.0)
                            * (1.0 + CO2_METER_MARGIN),
                    )
                };
                let mut feed = model.empty_stream();
                feed.set_flow(
                    model.species("CaCO3", Phase::Solid)?,
                    MolarFlow((lime + additional_lime_mol_s).max(gas) / decomposed_fraction),
                )?;
                r.outputs = vec![input.clone(), inputs[1].clone(), feed.clone()];
                r.source_feed = Some(feed);
                r.warnings.push("PROC2: limestone metered to max(still lime demand, tower CO2 shortfall) / decomposed fraction; finite lime dissolution is accounted in the downstream still".into());
            }
            Self::FilterCake {
                solid,
                water_kg_per_kg_solid,
                mixed_solids,
            } => {
                require(
                    nonnegative(*water_kg_per_kg_solid) && solid.phase() == Phase::Solid,
                    "invalid filter cake",
                )?;
                let water = model.species("H2O", Phase::Liquid)?;
                let solid_mol = input.rates.amount(solid).0;
                let solid_kg = solid_mol
                    * solid
                        .formula()
                        .molar_mass(&model.elements)
                        .map_err(chemistry)?
                        .0;
                let cake_water = solid_kg * water_kg_per_kg_solid / model.molar_mass("H2O")?;
                let liquor_water = input.rates.amount(&water).0;
                require(
                    cake_water <= liquor_water,
                    "filter cake needs more water than the liquor holds",
                )?;
                let mut cake = input.scaled(0.0)?;
                cake.set_flow(solid.clone(), MolarFlow(solid_mol))?;
                cake.set_flow(water.clone(), MolarFlow(cake_water))?;
                let mut filtrate = input.clone();
                if *mixed_solids {
                    for (s, n) in input
                        .rates
                        .amounts()
                        .iter()
                        .filter(|(s, _)| s.phase() == Phase::Solid)
                    {
                        cake.set_flow(s.clone(), MolarFlow(n.0))?;
                        filtrate.set_flow(s.clone(), MolarFlow(0.0))?;
                    }
                    r.warnings.push("PROC5: mixed solids are captured together; no species-perfect product purification".into());
                }
                filtrate.set_flow(solid.clone(), MolarFlow(0.0))?;
                filtrate.set_flow(water, MolarFlow(liquor_water - cake_water))?;
                r.outputs = vec![cake, filtrate];
                r.warnings.push("PROC2 empirical: cake holds measured adhering water, washed free of solutes (displacement washing idealised)".into());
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
            Self::Fired { .. } | Self::EngineHouse { .. } => {
                return Err(ProcessError::Invalid("utility dispatch".into()));
            }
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
/// C(graphite) + O2(g) -> CO2(g) at 298.15 K, J/mol (negative).
fn carbon_combustion_enthalpy(
    model: &ProcessModel,
    db: &chemifacta_core::high_temperature::HighTemperatureDatabase,
) -> Result<f64, ProcessError> {
    let h = |f: &str, p: Phase| -> Result<f64, ProcessError> {
        Ok(db
            .state(&model.species(f, p)?, Temperature(298.15))
            .map_err(chemistry)?
            .h_j_per_mol)
    };
    let dh = h("CO2", Phase::Gas)? - h("C", Phase::Solid)? - h("O2", Phase::Gas)?;
    require(dh < 0.0, "nonexothermic carbon fuel")?;
    Ok(dh)
}
/// Combustion record: `bought` mol/s of graphite enter as fuel, `burnt` mol/s
/// (bought + charge carbon) burn with O2 from air to CO2.
fn graphite_combustion(
    model: &ProcessModel,
    bought: f64,
    burnt: f64,
    lhv: f64,
    carbon_price_per_kg: f64,
) -> Result<Combustion, ProcessError> {
    let mut reactants = model.empty_stream();
    reactants.set_flow(model.species("C", Phase::Solid)?, MolarFlow(bought))?;
    reactants.set_flow(model.species("O2", Phase::Gas)?, MolarFlow(burnt))?;
    let mut flue = model.empty_stream();
    flue.set_flow(model.species("CO2", Phase::Gas)?, MolarFlow(burnt))?;
    Ok(Combustion {
        reactants,
        flue,
        oxygen_from_air: MolarFlow(burnt),
        co2: crate::MassFlow(burnt * model.molar_mass("CO2")?),
        lower_heating_power: Power(lhv),
        chemical_power: Power(0.0),
        fuel_cost_per_s: bought * model.molar_mass("C")? * carbon_price_per_kg,
    })
}
/// Indicated work (W) of one drive on its pass-through stream.
fn drive_work(model: &ProcessModel, drive: &Drive, stream: &Stream) -> Result<f64, ProcessError> {
    match *drive {
        Drive::Compress {
            pressure_ratio,
            co2_mole_fraction,
            machine_efficiency,
        } => {
            require(
                pressure_ratio.is_finite()
                    && pressure_ratio >= 1.0
                    && fraction(co2_mole_fraction)
                    && co2_mole_fraction > 0.0
                    && fraction(machine_efficiency)
                    && machine_efficiency > 0.0,
                "invalid compression drive",
            )?;
            let db = model.thermochemistry.as_ref().ok_or_else(|| {
                ProcessError::Invalid("compression requires standard enthalpy mode".into())
            })?;
            let cp = |s: &Species| -> Result<f64, ProcessError> {
                db.state(s, stream.temperature)
                    .map_err(chemistry)?
                    .cp_j_per_mol_k
                    .ok_or_else(|| ProcessError::Invalid(format!("missing Cp: {s:?}")))
            };
            let co2 = model.species("CO2", Phase::Gas)?;
            let nitrogen = model.species("N2", Phase::Gas)?;
            let (mut n, mut ncp) = (0.0, 0.0);
            for (s, a) in stream.rates.amounts() {
                if a.0 == 0.0 {
                    continue;
                }
                require(
                    s.phase() == Phase::Gas,
                    "compression drive needs a gas stream",
                )?;
                n += a.0;
                ncp += a.0 * cp(s)?;
            }
            let inert = stream.rates.amount(&co2).0 * (1.0 - co2_mole_fraction) / co2_mole_fraction;
            n += inert;
            ncp += inert * cp(&nitrogen)?;
            if n <= 0.0 {
                return Ok(0.0);
            }
            let cp_mix = ncp / n;
            let r = chemifacta_core::thermo::GAS_CONSTANT_J_PER_MOL_K;
            require(cp_mix > r, "invalid gas heat capacity")?;
            let exponent = r / cp_mix;
            let gas = n * cp_mix * stream.temperature.0 * (pressure_ratio.powf(exponent) - 1.0);
            Ok(gas / machine_efficiency)
        }
        Drive::Lift {
            head_m,
            machine_efficiency,
        } => {
            require(
                nonnegative(head_m) && fraction(machine_efficiency) && machine_efficiency > 0.0,
                "invalid lift drive",
            )?;
            Ok(stream.mass_flow(model)?.0 * GRAVITY * head_m / machine_efficiency)
        }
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
