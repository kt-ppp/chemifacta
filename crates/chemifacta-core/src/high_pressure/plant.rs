//! HP1d (docs/design/hp1-high-pressure.md, docs/process/HP1d.md): the works
//! that make ammonia from the hydrogen of a salt electrolysis works, with
//! HP1b's chemistry. Per mole of dry hydrogen in the cell gas:
//! - the cell gas is washed (cooled) by cooling water, a share of the washed
//!   gas is lost (HP1b's plant hydrogen recovery) and the rest burns in air
//!   to 3 H2 : 1 N2 (the cell gas holds no air, so nothing is deoxidized);
//! - the synthesis gas is compressed in stages, the stage coolers draining
//!   its water, and the air's carbon dioxide is taken up by caustic soda
//!   liquor [simplification: completely, its heat not counted];
//! - the loop (HP1b) condenses the ammonia at -10 C, the make-up joining
//!   before the separator so that its last water leaves with the liquid;
//! - only the purge is washed with water: its ammonia, but for the share
//!   left in the gas, becomes ammonia water; the washed purge and the leak
//!   go to the air.
//!
//! A [`PlantTemplate`] is solved once for each pressure and bed temperature
//! (as the electrolysis works' cell house templates); a day's flows are the
//! hydrogen times the template. A day below the works' size is taken as the
//! same loop at a smaller flow [simplification].

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

use super::{
    ATM_PA, GasCharge, Gases, HpError, Refusal, STP_MOLAR_VOLUME_M3, add_elements, check_elements,
    compression::{CompressionSettings, Drive, DriveEnergy, compress, drive_energy},
    data_error, eos, molar_mass_kg,
    params::params,
    positive,
    purification::{Washed, burn_hydrogen, dry_air, saturated_water_mol, wash},
    refused,
    synthesis::CatalystKind,
    synthesis_loop::{LoopSettings, MakeupPoint, solve},
    thermo::thermo,
};

pub const PLANT_SOURCE: &str = include_str!("../../../../data/hp/plant.toml");

/// Records of the liquid ammonia and its last water (as the HP1b bench).
pub const LIQUID_AMMONIA_RECORD: &str = "species.legacy_032";
const WATER_RECORD: &str = "species.legacy_001";
const SODIUM_CARBONATE_RECORD: &str = "species.legacy_027";

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantParams {
    pub cooling_water_k: f64,
    pub wash_water_rise_k: f64,
    pub compression_stages: u32,
    pub condenser_k: f64,
    pub purge_fraction: f64,
    pub leak_per_makeup: f64,
    pub pressure_drop_atm: f64,
    pub makeup_space_velocity_per_h: f64,
    pub purge_residual_ammonia_fraction: f64,
    pub ammonia_water_mass_fraction: f64,
    pub minimum_pressure_atm: u32,
    pub maximum_pressure_atm: u32,
    pub minimum_bed_c: u32,
    pub maximum_bed_c: u32,
}

pub fn plant_params() -> Result<&'static PlantParams, HpError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        schema_version: u32,
        plant: PlantParams,
    }
    static P: OnceLock<Result<PlantParams, HpError>> = OnceLock::new();
    P.get_or_init(|| {
        let file: File = toml::from_str(PLANT_SOURCE).map_err(data_error)?;
        let p = file.plant;
        let share = |x: f64| x.is_finite() && x > 0.0 && x < 1.0;
        if !(file.schema_version == 1
            && positive(p.cooling_water_k)
            && positive(p.wash_water_rise_k)
            && positive(p.condenser_k)
            && p.condenser_k < p.cooling_water_k
            && share(p.purge_fraction)
            && share(p.leak_per_makeup)
            && positive(p.pressure_drop_atm)
            && positive(p.makeup_space_velocity_per_h)
            && share(p.purge_residual_ammonia_fraction)
            && share(p.ammonia_water_mass_fraction)
            && p.minimum_pressure_atm < p.maximum_pressure_atm
            && p.minimum_bed_c < p.maximum_bed_c)
        {
            return Err(data_error("invalid ammonia works settings"));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The works' conditions the player chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantConditions {
    pub pressure_atm: u32,
    pub bed_c: u32,
}

impl PlantConditions {
    /// Refused outside the works' ranges.
    pub fn check(self) -> Result<Self, HpError> {
        let p = plant_params()?;
        if !(p.minimum_pressure_atm..=p.maximum_pressure_atm).contains(&self.pressure_atm) {
            return Err(refused(Refusal::PressureRange));
        }
        if !(p.minimum_bed_c..=p.maximum_bed_c).contains(&self.bed_c) {
            return Err(refused(Refusal::TemperatureRange));
        }
        Ok(self)
    }
}

/// The cell gas (hydrogen and steam at the cell's temperature and 1 atm)
/// cooled by the wash water, as much as warms it by the set rise.
pub fn wash_cell_gas(hydrogen_mol: f64, steam_mol: f64, cell_k: f64) -> Result<Washed, HpError> {
    let p = plant_params()?;
    if !(positive(hydrogen_mol) && steam_mol.is_finite() && steam_mol >= 0.0) {
        return Err(refused(Refusal::NoGas));
    }
    let feed = GasCharge::new(
        Gases {
            hydrogen: hydrogen_mol,
            water: steam_mol,
            ..Gases::default()
        },
        ATM_PA,
        cell_k,
    )?;
    let held = saturated_water_mol(hydrogen_mol, p.cooling_water_k, ATM_PA)?;
    let washed = Gases {
        hydrogen: hydrogen_mol,
        water: held,
        ..Gases::default()
    };
    let t = thermo()?;
    let out_k = p.cooling_water_k + p.wash_water_rise_k;
    let heat = eos::enthalpy(&feed.amounts, feed.temperature_k, ATM_PA)?
        - eos::enthalpy(&washed, p.cooling_water_k, ATM_PA)?
        - (steam_mol - held) * t.liquid_water_enthalpy(out_k)?;
    let water =
        heat / (t.liquid_water_enthalpy(out_k)? - t.liquid_water_enthalpy(p.cooling_water_k)?);
    // Enough that the cooled gas never needs more than it gets.
    wash(&feed, water.max(held + 1e-9), p.cooling_water_k)
}

/// The works' flows per mole of dry hydrogen in the washed cell gas.
#[derive(Debug, Clone, PartialEq)]
pub struct PlantTemplate {
    pub conditions: PlantConditions,
    /// Water vapour in the washed gas, mol per mol of hydrogen.
    pub washed_water_mol: f64,
    /// The hydrogen recovery's loss, to the air.
    pub vented: Gases,
    /// Dry air to the burner.
    pub air: Gases,
    /// Hydrogen burnt to make the nitrogen.
    pub hydrogen_burnt_mol: f64,
    pub burner_water_mol: f64,
    pub compression_drain_mol: f64,
    /// Carbon dioxide taken up by the caustic liquor.
    pub carbon_dioxide_mol: f64,
    /// The liquid drawn from the separator.
    pub liquid_ammonia_mol: f64,
    pub liquid_water_mol: f64,
    pub leak: Gases,
    /// The purge after its wash.
    pub purge_vent: Gases,
    /// Ammonia washed out of the purge, and the ammonia water's water.
    pub washed_ammonia_mol: f64,
    pub ammonia_water_water_mol: f64,
    /// River water into the purge scrubber.
    pub scrub_water_mol: f64,
    /// Compression: the gas work, J; the recycle compressor's; and the
    /// refrigerating machine's shaft work.
    pub compression_indicated_j: f64,
    pub recycle_indicated_j: f64,
    pub refrigeration_shaft_j: f64,
    /// Heat to the cooling water (burner, compressor coolers, converter and
    /// condenser), and the heat the loop's exchangers give back to the gas.
    pub heat_to_cooling_j: f64,
    pub feed_heating_j: f64,
    pub outlet_ammonia_fraction: f64,
    pub space_velocity_per_h: f64,
    /// Catalyst bed per mole of hydrogen an hour, m3.
    pub catalyst_m3_per_mol_h: f64,
}

impl PlantTemplate {
    /// Electricity or steam of the drive for the compressor, the recycle
    /// compressor and the refrigerating machine, per mole of hydrogen.
    pub fn drive_energy(&self, drive: Drive) -> Result<DriveEnergy, HpError> {
        let mechanical = params()?.compression.mechanical_efficiency;
        drive_energy(
            self.compression_indicated_j
                + self.recycle_indicated_j
                + self.refrigeration_shaft_j * mechanical,
            drive,
        )
    }

    /// Pure ammonia in the liquid, kg per mole of hydrogen.
    pub fn ammonia_kg_per_mol(&self, elements: &ElementTable) -> Result<f64, HpError> {
        Ok(self.liquid_ammonia_mol * molar_mass_kg("NH3", elements)?)
    }

    /// The liquid ammonia of `hydrogen_mol` as a lot.
    pub fn ammonia_lot(&self, hydrogen_mol: f64) -> Lot {
        let mut components = vec![chemical(
            LIQUID_AMMONIA_RECORD,
            "NH3",
            "l",
            self.liquid_ammonia_mol * hydrogen_mol,
        )];
        if self.liquid_water_mol > 0.0 {
            components.push(chemical(
                WATER_RECORD,
                "H2O",
                "l",
                self.liquid_water_mol * hydrogen_mol,
            ));
        }
        Lot::new(LIQUID_AMMONIA_RECORD, "", components)
    }
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

/// Fused iron catalyst (HP1b's composition) of `kg`.
pub fn fused_catalyst_lot(kg: f64, elements: &ElementTable) -> Result<Lot, HpError> {
    if !positive(kg) {
        return Err(refused(Refusal::Input));
    }
    let c = &params()?.catalyst;
    let mut components = Vec::new();
    for (record, formula, share) in [
        ("substance.iron", "Fe", c.fused_iron_fraction),
        ("substance.potassium_oxide", "K2O", c.fused_potash_fraction),
        ("substance.alumina", "Al2O3", c.fused_alumina_fraction),
    ] {
        components.push(chemical(
            record,
            formula,
            "s",
            kg * share / molar_mass_kg(formula, elements)?,
        ));
    }
    Ok(Lot::new("material.fused_iron_catalyst", "", components))
}

/// A portion of caustic soda liquor after it has taken up
/// `carbon_dioxide_mol`: two of its NaOH (as ions) make the carbonate
/// [simplification: kept as sodium carbonate].
pub fn carbonated_liquor(portion: &Lot, carbon_dioxide_mol: f64) -> Result<Lot, HpError> {
    if !(carbon_dioxide_mol.is_finite() && carbon_dioxide_mol >= 0.0) {
        return Err(refused(Refusal::Input));
    }
    let need = 2.0 * carbon_dioxide_mol;
    let mut out = portion.clone();
    for ion in ["Na+", "OH-"] {
        let mut left = need;
        for c in &mut out.components {
            if let Component::Chemical { formula, mol, .. } = c
                && formula == ion
            {
                let take = mol.min(left);
                *mol -= take;
                left -= take;
            }
        }
        if left > 1e-9 * need.max(1e-12) {
            return Err(refused(Refusal::DesiccantShort));
        }
    }
    out.components
        .retain(|c| !matches!(c, Component::Chemical { mol, .. } if *mol <= 0.0));
    if carbon_dioxide_mol > 0.0 {
        out.components.push(chemical(
            SODIUM_CARBONATE_RECORD,
            "Na2CO3",
            "s",
            carbon_dioxide_mol,
        ));
        out.components
            .push(chemical(WATER_RECORD, "H2O", "l", carbon_dioxide_mol));
    }
    Ok(out)
}

/// The template of `conditions`, solved once and kept.
pub fn template(conditions: PlantConditions) -> Result<Arc<PlantTemplate>, HpError> {
    type Cache = Mutex<BTreeMap<PlantConditions, Arc<PlantTemplate>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let conditions = conditions.check()?;
    let cache = CACHE.get_or_init(Cache::default);
    if let Some(found) = cache.lock().ok().and_then(|m| m.get(&conditions).cloned()) {
        return Ok(found);
    }
    let solved = Arc::new(solve_template(conditions)?);
    if let Ok(mut m) = cache.lock() {
        m.insert(conditions, solved.clone());
    }
    Ok(solved)
}

fn solve_template(conditions: PlantConditions) -> Result<PlantTemplate, HpError> {
    let p = plant_params()?;
    let water_k = p.cooling_water_k;
    let pressure = f64::from(conditions.pressure_atm) * ATM_PA;
    let bed_k = f64::from(conditions.bed_c) + 273.15;
    let held = saturated_water_mol(1.0, water_k, ATM_PA)?;
    let washed = GasCharge::new(
        Gases {
            hydrogen: 1.0,
            water: held,
            ..Gases::default()
        },
        ATM_PA,
        water_k,
    )?;
    let (kept, lost) = washed.split(params()?.purification.plant_hydrogen_recovery)?;
    let air_share = dry_air()?;
    let air_mol = kept.amounts.hydrogen / (2.0 * air_share.oxygen + 3.0 * air_share.nitrogen);
    let air = GasCharge::new(air_share.scaled(air_mol), ATM_PA, water_k)?;
    let burnt = burn_hydrogen(&kept, &air, water_k)?;
    let compressed = compress(
        &burnt.gas,
        &CompressionSettings {
            outlet_pa: pressure,
            stages: p.compression_stages,
            cooling_k: water_k,
        },
    )?;
    let mut dry = compressed.gas.amounts;
    let carbon_dioxide = std::mem::replace(&mut dry.carbon_dioxide, 0.0);
    let makeup = GasCharge::new(dry, pressure, water_k)?;
    let catalyst_m3 = makeup.amounts.total() * STP_MOLAR_VOLUME_M3 / p.makeup_space_velocity_per_h;
    let state = solve(
        &makeup,
        &LoopSettings {
            pressure_pa: pressure,
            bed_k,
            catalyst: CatalystKind::FusedIron,
            catalyst_volume_m3: catalyst_m3,
            condenser_k: p.condenser_k,
            cooling_water_k: water_k,
            purge_fraction: p.purge_fraction,
            leak_per_makeup: p.leak_per_makeup,
            pressure_drop_pa: p.pressure_drop_atm * ATM_PA,
            makeup: MakeupPoint::BeforeSeparator,
        },
    )?;
    let elements = ElementTable::builtin().map_err(data_error)?;
    let PurgeWash {
        vent,
        washed_ammonia_mol: washed_ammonia,
        ammonia_water_water_mol: water_water,
        scrub_water_mol: scrub_water,
    } = wash_purge(state.purge, water_k, pressure, &elements)?;
    let template = PlantTemplate {
        conditions,
        washed_water_mol: held,
        vented: lost.amounts,
        air: air.amounts,
        hydrogen_burnt_mol: 2.0 * air.amounts.oxygen,
        burner_water_mol: burnt.liquid_water_mol,
        compression_drain_mol: compressed.drain_water_mol,
        carbon_dioxide_mol: carbon_dioxide,
        liquid_ammonia_mol: state.liquid_ammonia_mol,
        liquid_water_mol: state.liquid_water_mol,
        leak: state.leak,
        purge_vent: vent,
        washed_ammonia_mol: washed_ammonia,
        ammonia_water_water_mol: water_water,
        scrub_water_mol: scrub_water,
        compression_indicated_j: compressed.indicated_j,
        recycle_indicated_j: state.recycle_indicated_j,
        refrigeration_shaft_j: state.refrigeration_work_j,
        heat_to_cooling_j: burnt.heat_released_j
            + compressed.cooler_heat_j
            + state.converter_heat_removed_j
            + state.condenser_heat_j,
        feed_heating_j: state.feed_heating_j,
        outlet_ammonia_fraction: state.outlet_ammonia_fraction(),
        space_velocity_per_h: state.space_velocity_per_h,
        catalyst_m3_per_mol_h: catalyst_m3,
    };
    balance(&template, &washed.amounts, &elements)?;
    Ok(template)
}

/// The purge after its wash, the ammonia washed out of it, the ammonia
/// water's water and the river water the scrubber takes.
pub(super) struct PurgeWash {
    pub vent: Gases,
    pub washed_ammonia_mol: f64,
    pub ammonia_water_water_mol: f64,
    pub scrub_water_mol: f64,
}

/// The purge's wash: the gas keeps a set share of ammonia and leaves
/// saturated with water at the loop pressure.
pub(super) fn wash_purge(
    purge: Gases,
    water_k: f64,
    pressure: f64,
    elements: &ElementTable,
) -> Result<PurgeWash, HpError> {
    let p = plant_params()?;
    let others = purge.total() - purge.ammonia - purge.water;
    let y = p.purge_residual_ammonia_fraction;
    let kept_ammonia = (y / (1.0 - y) * others).min(purge.ammonia);
    let mut vent = purge;
    vent.ammonia = kept_ammonia;
    vent.water = saturated_water_mol(others + kept_ammonia, water_k, pressure)?;
    let washed_ammonia = purge.ammonia - kept_ammonia;
    let share = p.ammonia_water_mass_fraction;
    let water_water = washed_ammonia * molar_mass_kg("NH3", elements)? * (1.0 - share)
        / share
        / molar_mass_kg("H2O", elements)?;
    let scrub_water = water_water + vent.water - purge.water;
    Ok(PurgeWash {
        vent,
        washed_ammonia_mol: washed_ammonia,
        ammonia_water_water_mol: water_water,
        scrub_water_mol: scrub_water,
    })
}

/// Elements: the washed gas, the air and the scrubber's water against all
/// that leaves, to the loop's tolerance.
fn balance(t: &PlantTemplate, washed: &Gases, elements: &ElementTable) -> Result<(), HpError> {
    let water = |mol: f64| Gases {
        water: mol,
        ..Gases::default()
    };
    let mut before = washed.element_mol(elements)?;
    add_elements(&mut before, &t.air.element_mol(elements)?);
    add_elements(
        &mut before,
        &water(t.scrub_water_mol).element_mol(elements)?,
    );
    let mut after = t.vented.element_mol(elements)?;
    for gas in [
        water(t.burner_water_mol + t.compression_drain_mol),
        Gases {
            carbon_dioxide: t.carbon_dioxide_mol,
            ..Gases::default()
        },
        Gases {
            ammonia: t.liquid_ammonia_mol,
            water: t.liquid_water_mol,
            ..Gases::default()
        },
        t.leak,
        t.purge_vent,
        Gases {
            ammonia: t.washed_ammonia_mol,
            water: t.ammonia_water_water_mol,
            ..Gases::default()
        },
    ] {
        add_elements(&mut after, &gas.element_mol(elements)?);
    }
    check_elements(&before, &after, 1e-6, "ammonia works")
}
