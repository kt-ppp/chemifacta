//! Making synthesis gas at atmospheric pressure and cleaning it:
//! - electrolytic hydrogen as collected (wet, with a little air drawn in),
//!   and the hydrogen of the ELEC2 salt cell's cathode gas;
//! - washing: the gas is cooled by water and leaves saturated at the water's
//!   temperature [simplification];
//! - deoxidizing over heated copper: 2 H2 + O2 -> 2 H2O, completely;
//! - nitrogen by burning hydrogen in air (the burner keeps hydrogen in
//!   excess), the water condensed; the argon of the air stays in the gas;
//! - drying with quicklime (water) or solid caustic soda (carbon dioxide and
//!   water), each leaving a residual water vapour pressure;
//! - mixing gases at one pressure.
//!
//! Heat is the gas's real-gas enthalpy change. The drying agents' heat goes
//! to the room and is not counted [simplification].

use serde::{Deserialize, Serialize};

use crate::{
    electro::water_saturation_pressure_pa,
    element::ElementTable,
    ledger::Ledger,
    metallurgy::lot::{Component, Lot},
};

use super::{
    ATM_PA, Gas, GasCharge, Gases, HpError, Refusal, add_elements, check_elements, data_error, eos,
    params::params, positive, refused, thermo::property, thermo::thermo,
};

/// Dry air (mole fractions), ICT vol. I p.393: N2, O2, Ar and CO2,
/// normalized without the 1.2e-4 of hydrogen and rare gases.
pub fn dry_air() -> Result<Gases, HpError> {
    let ledger = Ledger::builtin().map_err(data_error)?;
    let v = property(&ledger, "ict1.dry_air.composition")?;
    let sum: f64 = v.iter().sum();
    Ok(Gases::of(&[
        (Gas::Nitrogen, v[0] / sum),
        (Gas::Oxygen, v[1] / sum),
        (Gas::Argon, v[2] / sum),
        (Gas::CarbonDioxide, v[3] / sum),
    ]))
}

/// Water vapour the `dry_mol` of other gases can hold at `t` and
/// `pressure`: ideal water vapour over pure water. Below 0 C all water
/// freezes out [simplification]; above 100 C and below the vapour pressure,
/// no limit.
pub fn saturated_water_mol(dry_mol: f64, t: f64, pressure: f64) -> Result<f64, HpError> {
    if t < 273.15 {
        return Ok(0.0);
    }
    if t > 373.15 {
        return Ok(f64::INFINITY);
    }
    let psat = water_saturation_pressure_pa(t).map_err(data_error)?;
    if psat >= pressure {
        return Ok(f64::INFINITY);
    }
    Ok(psat / (pressure - psat) * dry_mol.max(0.0))
}

/// A mixture of hydrogen and oxygen this rich in both is not stored,
/// mixed or compressed.
pub fn check_explosive(gas: &Gases) -> Result<(), HpError> {
    let limit = params()?.purification.explosive_fraction;
    if gas.fraction(Gas::Oxygen) > limit && gas.fraction(Gas::Hydrogen) > limit {
        return Err(refused(Refusal::ExplosiveMixture));
    }
    Ok(())
}

/// Air at 1 atm and `t`.
pub fn air(mol: f64, t: f64) -> Result<GasCharge, HpError> {
    if !(mol.is_finite() && mol > 0.0) {
        return Err(refused(Refusal::Input));
    }
    GasCharge::new(dry_air()?.scaled(mol), ATM_PA, t)
}

/// Electrolytic hydrogen as it is collected over water at `t` and 1 atm,
/// with air drawn into the holder (`air_leak` = share of the dry gas) and
/// saturated with water.
pub fn electrolytic_hydrogen(
    hydrogen_mol: f64,
    air_leak: f64,
    t: f64,
) -> Result<GasCharge, HpError> {
    if !(hydrogen_mol.is_finite() && hydrogen_mol > 0.0 && (0.0..0.5).contains(&air_leak)) {
        return Err(refused(Refusal::Input));
    }
    let air_mol = hydrogen_mol * air_leak / (1.0 - air_leak);
    let mut gas = dry_air()?.scaled(air_mol);
    gas.hydrogen += hydrogen_mol;
    let water = saturated_water_mol(gas.total(), t, ATM_PA)?;
    if !water.is_finite() {
        return Err(refused(Refusal::TemperatureRange));
    }
    gas.water += water;
    check_explosive(&gas)?;
    GasCharge::new(gas, ATM_PA, t)
}

/// The hydrogen of an ELEC2 cathode gas lot (hydrogen and steam only) at
/// the cell's temperature and 1 atm.
pub fn cathode_gas(lot: &Lot, cell_k: f64) -> Result<GasCharge, HpError> {
    let mut gas = Gases::default();
    for c in &lot.components {
        match c {
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if phase == "g" && formula == "H2" => gas.hydrogen += mol,
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if phase == "g" && formula == "H2O" => gas.water += mol,
            _ => return Err(refused(Refusal::CompositionRange)),
        }
    }
    if !positive(gas.hydrogen) {
        return Err(refused(Refusal::NoGas));
    }
    GasCharge::new(gas, ATM_PA, cell_k)
}

fn conserve(
    before: &[&Gases],
    liquid_water_before: f64,
    after: &[&Gases],
    liquid_water_after: f64,
    what: &str,
) -> Result<(), HpError> {
    let elements = ElementTable::builtin().map_err(data_error)?;
    let sum = |list: &[&Gases], water: f64| -> Result<_, HpError> {
        let mut all = Gases::of(&[(Gas::Water, water)]);
        for g in list {
            all = all.plus(g);
        }
        all.element_mol(&elements)
    };
    check_elements(
        &sum(before, liquid_water_before)?,
        &sum(after, liquid_water_after)?,
        1e-10,
        what,
    )
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Washed {
    pub gas: GasCharge,
    /// The wash water running off (more than put in when the gas gave up
    /// water), and its temperature.
    pub water_out_mol: f64,
    pub water_out_k: f64,
    pub heat_to_water_j: f64,
}

/// Washes (cools) the gas with `water_mol` of water at `water_k`.
pub fn wash(feed: &GasCharge, water_mol: f64, water_k: f64) -> Result<Washed, HpError> {
    let p = params()?;
    let c = &p.compression;
    if !(water_mol.is_finite() && water_mol > 0.0) {
        return Err(refused(Refusal::Input));
    }
    if !(c.minimum_cooling_k..=c.maximum_cooling_k).contains(&water_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    // Ammonia would dissolve in the water; scrubbing it out is not modelled.
    if feed.amounts.ammonia > 0.0 {
        return Err(refused(Refusal::CompositionRange));
    }
    let pressure = feed.pressure_pa;
    let mut gas = feed.amounts;
    let held = saturated_water_mol(gas.total() - gas.water, water_k, pressure)?;
    if !held.is_finite() {
        return Err(refused(Refusal::PressureRange));
    }
    let water_out = water_mol + gas.water - held;
    if !positive(water_out) {
        return Err(refused(Refusal::WashWaterShort));
    }
    gas.water = held;
    let t = thermo()?;
    let h_in = eos::enthalpy(&feed.amounts, feed.temperature_k, pressure)?
        + water_mol * t.liquid_water_enthalpy(water_k)?;
    let h_gas = eos::enthalpy(&gas, water_k, pressure)?;
    let per_mol = (h_in - h_gas) / water_out;
    let water_out_k = water_k
        + (per_mol - t.liquid_water_enthalpy(water_k)?) / p.water.liquid_heat_capacity_j_per_mol_k;
    if (water_out_k - water_k).abs() > p.purification.wash_maximum_water_rise_k {
        return Err(refused(Refusal::WashWaterShort));
    }
    conserve(&[&feed.amounts], water_mol, &[&gas], water_out, "wash")?;
    Ok(Washed {
        gas: GasCharge::new(gas, pressure, water_k)?,
        water_out_mol: water_out,
        water_out_k,
        heat_to_water_j: water_out
            * p.water.liquid_heat_capacity_j_per_mol_k
            * (water_out_k - water_k),
    })
}

/// 2 H2 + O2 -> 2 H2O for all the oxygen.
pub(crate) fn oxygen_to_water(gas: &Gases) -> Result<(Gases, f64), HpError> {
    let o2 = gas.oxygen;
    if gas.hydrogen < 2.0 * o2 {
        return Err(refused(Refusal::OxygenLeft));
    }
    let mut out = *gas;
    out.oxygen = 0.0;
    out.hydrogen -= 2.0 * o2;
    out.water += 2.0 * o2;
    Ok((out, 2.0 * o2))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deoxidized {
    pub gas: GasCharge,
    pub water_made_mol: f64,
    /// Heat taken out of the bed (negative: supplied to keep it hot), J.
    pub heat_removed_j: f64,
}

/// Passes the gas over heated copper at `bed_k`.
pub fn deoxidize(feed: &GasCharge, bed_k: f64) -> Result<Deoxidized, HpError> {
    let p = &params()?.purification;
    if !(p.deoxidizer_minimum_k..=p.deoxidizer_maximum_k).contains(&bed_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if feed.amounts.fraction(Gas::Oxygen) > p.deoxidizer_maximum_o2_fraction {
        return Err(refused(Refusal::DeoxidizerOverheats));
    }
    let (gas, made) = oxygen_to_water(&feed.amounts)?;
    let heat = eos::enthalpy(&feed.amounts, feed.temperature_k, feed.pressure_pa)?
        - eos::enthalpy(&gas, bed_k, feed.pressure_pa)?;
    conserve(&[&feed.amounts], 0.0, &[&gas], 0.0, "deoxidizer")?;
    Ok(Deoxidized {
        gas: GasCharge::new(gas, feed.pressure_pa, bed_k)?,
        water_made_mol: made,
        heat_removed_j: heat,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Burnt {
    pub gas: GasCharge,
    pub liquid_water_mol: f64,
    /// Heat given to the cooler, J.
    pub heat_released_j: f64,
}

/// Burns hydrogen with air at the burner, hydrogen in excess, and cools the
/// gas to `cooling_k`, condensing the water. Nitrogen oxides are not formed
/// [simplification]. A mixture of 3 H2 to 1 N2 takes about 2.76 mol of
/// hydrogen per mol of air.
pub fn burn_hydrogen(
    hydrogen: &GasCharge,
    air: &GasCharge,
    cooling_k: f64,
) -> Result<Burnt, HpError> {
    let p = params()?;
    let c = &p.compression;
    if !(c.minimum_cooling_k..=c.maximum_cooling_k).contains(&cooling_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let pressure = hydrogen.pressure_pa;
    if (air.pressure_pa - pressure).abs() > 1e-6 * pressure || pressure > p.eos.ideal_below_pa {
        return Err(refused(Refusal::PressureRange));
    }
    let mixed = hydrogen.amounts.plus(&air.amounts);
    if !positive(mixed.oxygen) {
        return Err(refused(Refusal::Input));
    }
    if mixed.hydrogen < p.purification.burner_minimum_h2_per_o2 * mixed.oxygen {
        return Err(refused(Refusal::OxygenLeft));
    }
    let (mut gas, _) = oxygen_to_water(&mixed)?;
    let held = saturated_water_mol(gas.total() - gas.water, cooling_k, pressure)?;
    let liquid = (gas.water - held).max(0.0);
    gas.water -= liquid;
    let heat = eos::enthalpy(&hydrogen.amounts, hydrogen.temperature_k, pressure)?
        + eos::enthalpy(&air.amounts, air.temperature_k, pressure)?
        - eos::enthalpy(&gas, cooling_k, pressure)?
        - liquid * thermo()?.liquid_water_enthalpy(cooling_k)?;
    conserve(
        &[&hydrogen.amounts, &air.amounts],
        0.0,
        &[&gas],
        liquid,
        "burner",
    )?;
    Ok(Burnt {
        gas: GasCharge::new(gas, pressure, cooling_k)?,
        liquid_water_mol: liquid,
        heat_released_j: heat,
    })
}

/// Mixes two gases held at the same pressure, adiabatically.
pub fn mix(a: &GasCharge, b: &GasCharge) -> Result<GasCharge, HpError> {
    let pressure = a.pressure_pa;
    if (b.pressure_pa - pressure).abs() > 1e-3 * pressure {
        return Err(refused(Refusal::PressureRange));
    }
    let gas = a.amounts.plus(&b.amounts);
    check_explosive(&gas)?;
    let target = eos::enthalpy(&a.amounts, a.temperature_k, pressure)?
        + eos::enthalpy(&b.amounts, b.temperature_k, pressure)?;
    let low = a.temperature_k.min(b.temperature_k) - 20.0;
    let high = a.temperature_k.max(b.temperature_k) + 20.0;
    let t = eos::solve_temperature(target, low.max(200.0), high.min(1800.0), |t| {
        eos::enthalpy(&gas, t, pressure)
    })?;
    GasCharge::new(gas, pressure, t)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DryingAgent {
    Quicklime,
    CausticSoda,
}

impl DryingAgent {
    /// Ledger record and formula of the fresh agent.
    pub fn record(self) -> (&'static str, &'static str) {
        match self {
            DryingAgent::Quicklime => ("species.legacy_024", "CaO"),
            DryingAgent::CausticSoda => ("substance.sodium_hydroxide", "NaOH"),
        }
    }
}

/// What the drying agent charged has become, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct SpentAgent {
    /// CaO or NaOH left.
    pub fresh_mol: f64,
    pub calcium_hydroxide_mol: f64,
    pub sodium_carbonate_mol: f64,
    /// Water held by the caustic soda.
    pub water_mol: f64,
}

impl SpentAgent {
    fn gases_equivalent(
        &self,
        agent: DryingAgent,
        elements: &ElementTable,
    ) -> Result<std::collections::BTreeMap<String, f64>, HpError> {
        let mut lot = Vec::new();
        let (record, formula) = agent.record();
        lot.push((record, formula, "s", self.fresh_mol));
        lot.push((
            "species.legacy_025",
            "Ca(OH)2",
            "s",
            self.calcium_hydroxide_mol,
        ));
        lot.push((
            "species.legacy_027",
            "Na2CO3",
            "s",
            self.sodium_carbonate_mol,
        ));
        lot.push(("species.legacy_001", "H2O", "l", self.water_mol));
        agent_lot(&lot).element_mol(elements).map_err(data_error)
    }

    /// The spent agent as a lot.
    pub fn lot(&self, agent: DryingAgent) -> Lot {
        let (record, formula) = agent.record();
        agent_lot(&[
            (record, formula, "s", self.fresh_mol),
            (
                "species.legacy_025",
                "Ca(OH)2",
                "s",
                self.calcium_hydroxide_mol,
            ),
            (
                "species.legacy_027",
                "Na2CO3",
                "s",
                self.sodium_carbonate_mol,
            ),
            ("species.legacy_001", "H2O", "l", self.water_mol),
        ])
    }
}

fn agent_lot(parts: &[(&str, &str, &str, f64)]) -> Lot {
    let components = parts
        .iter()
        .filter(|(_, _, _, n)| *n > 0.0)
        .map(|(record, formula, phase, mol)| Component::Chemical {
            record: (*record).into(),
            formula: (*formula).into(),
            phase: (*phase).into(),
            mol: *mol,
        })
        .collect();
    let material = parts.first().map_or("species.legacy_024", |p| p.0);
    Lot::new(material, "", components)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dried {
    pub gas: GasCharge,
    pub spent: SpentAgent,
    pub water_taken_mol: f64,
    pub carbon_dioxide_taken_mol: f64,
}

/// Passes the gas, at its pressure and near room temperature, over
/// `agent_mol` of fresh quicklime or caustic soda. Refused when the agent
/// cannot take everything up.
pub fn dry(feed: &GasCharge, agent: DryingAgent, agent_mol: f64) -> Result<Dried, HpError> {
    let p = &params()?.desiccant;
    if !(agent_mol.is_finite() && agent_mol > 0.0) {
        return Err(refused(Refusal::Input));
    }
    if !(p.minimum_temperature_k..=p.maximum_temperature_k).contains(&feed.temperature_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let mut gas = feed.amounts;
    let carbon_dioxide = match agent {
        DryingAgent::Quicklime => 0.0,
        DryingAgent::CausticSoda => std::mem::replace(&mut gas.carbon_dioxide, 0.0),
    };
    let residual = match agent {
        DryingAgent::Quicklime => p.quicklime_residual_pa,
        DryingAgent::CausticSoda => p.caustic_soda_residual_pa,
    };
    let y = (residual / feed.pressure_pa).min(1.0);
    let dry_mol = gas.total() - gas.water;
    let target = y / (1.0 - y) * dry_mol;
    let taken = (gas.water - target).max(0.0);
    gas.water -= taken;
    let spent = match agent {
        DryingAgent::Quicklime => {
            if taken > agent_mol {
                return Err(refused(Refusal::DesiccantShort));
            }
            SpentAgent {
                fresh_mol: agent_mol - taken,
                calcium_hydroxide_mol: taken,
                ..SpentAgent::default()
            }
        }
        DryingAgent::CausticSoda => {
            let fresh = agent_mol - 2.0 * carbon_dioxide;
            let held = taken + carbon_dioxide;
            if fresh < 0.0 || held > fresh * p.caustic_soda_water_per_hydroxide {
                return Err(refused(Refusal::DesiccantShort));
            }
            SpentAgent {
                fresh_mol: fresh,
                sodium_carbonate_mol: carbon_dioxide,
                water_mol: held,
                ..SpentAgent::default()
            }
        }
    };
    let elements = ElementTable::builtin().map_err(data_error)?;
    let mut before = feed.amounts.element_mol(&elements)?;
    let fresh = SpentAgent {
        fresh_mol: agent_mol,
        ..SpentAgent::default()
    };
    add_elements(&mut before, &fresh.gases_equivalent(agent, &elements)?);
    let mut after = gas.element_mol(&elements)?;
    add_elements(&mut after, &spent.gases_equivalent(agent, &elements)?);
    check_elements(&before, &after, 1e-10, "drying")?;
    Ok(Dried {
        gas: GasCharge::new(gas, feed.pressure_pa, feed.temperature_k)?,
        spent,
        water_taken_mol: taken,
        carbon_dioxide_taken_mol: carbon_dioxide,
    })
}

/// The wash, deoxidizer and dryer train of a plant on electrolytic
/// hydrogen. A share of the hydrogen is lost (vented after the wash).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RecoverySettings {
    pub wash_water_mol: f64,
    pub water_k: f64,
    pub deoxidizer_k: f64,
    pub agent: DryingAgent,
    pub agent_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recovered {
    pub wash: Washed,
    pub vented: Gases,
    pub deoxidized: Deoxidized,
    /// The deoxidized gas cooled to the water temperature, with the water
    /// condensed there.
    pub cooled_water_mol: f64,
    pub cooler_heat_j: f64,
    pub dried: Dried,
}

pub fn recover_hydrogen(feed: &GasCharge, s: &RecoverySettings) -> Result<Recovered, HpError> {
    let recovery = params()?.purification.plant_hydrogen_recovery;
    let wash = wash(feed, s.wash_water_mol, s.water_k)?;
    let (kept, lost) = wash.gas.split(recovery)?;
    let deoxidized = deoxidize(&kept, s.deoxidizer_k)?;
    // Cool back to the water temperature before the dryer.
    let pressure = kept.pressure_pa;
    let mut cool = deoxidized.gas.amounts;
    let held = saturated_water_mol(cool.total() - cool.water, s.water_k, pressure)?;
    let condensed = (cool.water - held).max(0.0);
    cool.water -= condensed;
    let cooler_heat = eos::enthalpy(&deoxidized.gas.amounts, s.deoxidizer_k, pressure)?
        - eos::enthalpy(&cool, s.water_k, pressure)?
        - condensed * thermo()?.liquid_water_enthalpy(s.water_k)?;
    let dried = dry(
        &GasCharge::new(cool, pressure, s.water_k)?,
        s.agent,
        s.agent_mol,
    )?;
    Ok(Recovered {
        wash,
        vented: lost.amounts,
        deoxidized,
        cooled_water_mol: condensed,
        cooler_heat_j: cooler_heat,
        dried,
    })
}
