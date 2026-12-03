//! HP1f-2.1 (docs/design/hp1-high-pressure.md "HP1f-2b の答えと HP1f-2.1 の方針"):
//! the ammonia synthesis works on electrolytic hydrogen from a salt
//! electrolysis works and nitrogen from cryogenic air separation (「窒素の出どころ」：
//! 「空気の分離」).
//!
//! Per mole of dry hydrogen in the washed cell gas:
//! - the cell gas is washed (cooled) by cooling water, a share is lost
//!   (HP1b's plant hydrogen recovery) and the rest is mixed with air-separation
//!   nitrogen to 3 H2 : 1 N2 after catalytic deoxidation of the trace oxygen;
//! - the cryogenic double-column Linde unit (200 atm, ammonia precooled) draws
//!   part of its oxygen as liquid oxygen for the warehouse (「酸素」) and
//!   returns the rest as gas; its CO2 pretreatment consumes warehouse caustic;
//! - the synthesis gas is compressed in stages, cooled, and fed before the
//!   separator of the HP1b loop; only the purge is washed with water.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    ATM_PA, GasCharge, Gases, HpError, Refusal, STP_MOLAR_VOLUME_M3, add_elements,
    air_separation::{self, Columns, LiquidDraw, Machine, Plant, PlantSettings, to_gases},
    check_elements,
    compression::{CompressionSettings, Drive, DriveEnergy, compress, drive_energy},
    data_error, molar_mass_kg,
    params::params,
    plant::{LIQUID_AMMONIA_RECORD, PlantConditions, plant_params, wash_purge},
    positive,
    purification::{deoxidize, mix, saturated_water_mol},
    refused,
    synthesis::CatalystKind,
    synthesis_loop::{LoopSettings, MakeupPoint, solve},
};

/// [provisional] Operating settings of the works' Linde double-column air
/// separation unit (200 atm, ammonia precooled, 40 % of the oxygen drawn as
/// liquid oxygen so nitrogen purity stays near 99 % and oxygen near 98 %).
const AIR_SEP_PRESSURE_PA: f64 = 200.0 * ATM_PA;
const AIR_SEP_FLOW_MOL_S: f64 = 10.0;
const AIR_SEP_LOWER_STAGES: usize = 20;
const AIR_SEP_UPPER_STAGES: usize = 30;
const AIR_SEP_OXYGEN_LIQUID_SHARE: f64 = 0.40;
/// [provisional] Temperature of the copper deoxidizer bed, K (HP1b).
const DEOXIDIZER_K: f64 = 673.15;

/// Solved once for 1 mol of dry air (deterministic).
pub(crate) fn unit_air_separation(
    nitrogen_liquid_share: f64,
    oxygen_liquid_share: f64,
    pressure_pa: f64,
) -> Result<Plant, HpError> {
    air_separation::separate_with_draw(
        &PlantSettings {
            machine: Machine::Linde,
            columns: Columns::Double,
            air_mol: 1.0,
            high_pressure_pa: pressure_pa,
            ambient_k: plant_params()?.cooling_water_k,
            flow_mol_s: AIR_SEP_FLOW_MOL_S,
            stages_first: AIR_SEP_LOWER_STAGES,
            stages_second: AIR_SEP_UPPER_STAGES,
            engine_fraction: 0.0,
            engine_inlet_k: 0.0,
            precool: true,
            single_boil_up: 0.0,
        },
        LiquidDraw {
            nitrogen_fraction: nitrogen_liquid_share,
            oxygen_fraction: oxygen_liquid_share,
        },
    )
}

pub(crate) fn cached_air_unit() -> Result<&'static Plant, HpError> {
    static UNIT: OnceLock<Result<Plant, HpError>> = OnceLock::new();
    UNIT.get_or_init(|| unit_air_separation(0.0, AIR_SEP_OXYGEN_LIQUID_SHARE, AIR_SEP_PRESSURE_PA))
        .as_ref()
        .map_err(Clone::clone)
}

/// Raw dry air (including atmospheric CO2) per mole entering the air unit.
pub fn raw_air_per_mol() -> Result<Gases, HpError> {
    let air_unit = cached_air_unit()?;
    let mut g = to_gases(&air_unit.pretreated.air);
    g.carbon_dioxide += air_unit.pretreated.carbon_dioxide_mol;
    Ok(g)
}

/// Liquid-oxygen product lot (`"species.legacy_053"`) from component moles.
pub fn oxygen_lot_from(liquid_oxygen: &Gases, scale: f64) -> Lot {
    let components = liquid_oxygen
        .iter()
        .filter(|(_, mol)| *mol > 0.0)
        .map(|(g, mol)| crate::metallurgy::lot::Component::Chemical {
            record: g.record().into(),
            formula: g.formula().into(),
            phase: "l".into(),
            mol: mol * scale,
        })
        .collect();
    Lot::new("species.legacy_053", "", components)
}

/// Flows per mole of dry hydrogen in the washed cell gas.
#[derive(Debug, Clone, PartialEq)]
pub struct AirSepPlantTemplate {
    pub conditions: PlantConditions,
    pub washed_water_mol: f64,
    pub vented: Gases,
    /// Air drawn into the air-separation unit (including CO2), mol.
    pub air_mol: f64,
    /// CO2 removed from the air by warehouse caustic (2 NaOH + CO2).
    pub carbon_dioxide_mol: f64,
    /// Liquid oxygen produced to the warehouse (N2/O2/Ar), mol.
    pub liquid_oxygen: Gases,
    /// Unliquefied oxygen product vented to the air, mol.
    pub gas_oxygen: Gases,
    /// Water condensed after deoxidation and stage cooling, mol.
    pub deox_drain_mol: f64,
    pub compression_drain_mol: f64,
    pub liquid_ammonia_mol: f64,
    pub liquid_water_mol: f64,
    pub leak: Gases,
    pub purge_vent: Gases,
    pub washed_ammonia_mol: f64,
    pub ammonia_water_water_mol: f64,
    pub scrub_water_mol: f64,
    /// Always electric: compressor + ammonia precooling of the air-separation
    /// cold box, J per mol H2.
    pub air_separation_electric_j: f64,
    /// Synthesis compression, recycle and ammonia refrigeration work.
    pub compression_indicated_j: f64,
    pub recycle_indicated_j: f64,
    pub refrigeration_shaft_j: f64,
    pub outlet_ammonia_fraction: f64,
    pub space_velocity_per_h: f64,
    pub catalyst_m3_per_mol_h: f64,
}

impl AirSepPlantTemplate {
    /// Electricity or steam of the synthesis drive (compressor, recycle and
    /// NH3 condenser refrigeration), per mole of hydrogen.
    pub fn drive_energy(&self, drive: Drive) -> Result<DriveEnergy, HpError> {
        let mechanical = params()?.compression.mechanical_efficiency;
        drive_energy(
            self.compression_indicated_j
                + self.recycle_indicated_j
                + self.refrigeration_shaft_j * mechanical,
            drive,
        )
    }

    pub fn ammonia_kg_per_mol(&self, elements: &ElementTable) -> Result<f64, HpError> {
        Ok(self.liquid_ammonia_mol * molar_mass_kg("NH3", elements)?)
    }

    pub fn ammonia_lot(&self, hydrogen_mol: f64) -> Lot {
        let mut components = vec![crate::metallurgy::lot::Component::Chemical {
            record: LIQUID_AMMONIA_RECORD.into(),
            formula: "NH3".into(),
            phase: "l".into(),
            mol: self.liquid_ammonia_mol * hydrogen_mol,
        }];
        if self.liquid_water_mol > 0.0 {
            components.push(crate::metallurgy::lot::Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: self.liquid_water_mol * hydrogen_mol,
            });
        }
        Lot::new(LIQUID_AMMONIA_RECORD, "", components)
    }

    pub fn oxygen_lot(&self, hydrogen_mol: f64) -> Lot {
        oxygen_lot_from(&self.liquid_oxygen, hydrogen_mol)
    }
}

pub fn template(conditions: PlantConditions) -> Result<Arc<AirSepPlantTemplate>, HpError> {
    type Cache = Mutex<BTreeMap<PlantConditions, Arc<AirSepPlantTemplate>>>;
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

fn solve_template(conditions: PlantConditions) -> Result<AirSepPlantTemplate, HpError> {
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
    let air_unit = cached_air_unit()?;
    let n2_per_air = to_gases(&air_unit.nitrogen);
    let denom = 3.0 * n2_per_air.nitrogen + 2.0 * n2_per_air.oxygen;
    if !positive(denom) {
        return Err(refused(Refusal::NoGas));
    }
    let air_mol = kept.amounts.hydrogen / denom;
    let n2_charge = GasCharge::new(n2_per_air.scaled(air_mol), ATM_PA, water_k)?;
    let mixed = mix(&kept, &n2_charge)?;
    let deox = deoxidize(&mixed, DEOXIDIZER_K)?;
    // Cool back to cooling water temperature before compressing.
    let mut cooled = deox.gas.amounts;
    let cooled_held = saturated_water_mol(cooled.total() - cooled.water, water_k, ATM_PA)?;
    let deox_drain = (cooled.water - cooled_held).max(0.0);
    cooled.water -= deox_drain;
    let cooled_charge = GasCharge::new(cooled, ATM_PA, water_k)?;
    let compressed = compress(
        &cooled_charge,
        &CompressionSettings {
            outlet_pa: pressure,
            stages: p.compression_stages,
            cooling_k: water_k,
        },
    )?;
    let makeup = GasCharge::new(compressed.gas.amounts, pressure, water_k)?;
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
    let purge = wash_purge(state.purge, water_k, pressure, &elements)?;
    let liquid_oxygen = to_gases(&air_unit.liquid_oxygen).scaled(air_mol);
    let gas_oxygen = to_gases(&air_unit.oxygen).scaled(air_mol);
    let co2_mol = air_unit.pretreated.carbon_dioxide_mol * air_mol;
    let template = AirSepPlantTemplate {
        conditions,
        washed_water_mol: held,
        vented: lost.amounts,
        air_mol,
        carbon_dioxide_mol: co2_mol,
        liquid_oxygen,
        gas_oxygen,
        deox_drain_mol: deox_drain,
        compression_drain_mol: compressed.drain_water_mol,
        liquid_ammonia_mol: state.liquid_ammonia_mol,
        liquid_water_mol: state.liquid_water_mol,
        leak: state.leak,
        purge_vent: purge.vent,
        washed_ammonia_mol: purge.washed_ammonia_mol,
        ammonia_water_water_mol: purge.ammonia_water_water_mol,
        scrub_water_mol: purge.scrub_water_mol,
        air_separation_electric_j: air_unit.electric_j * air_mol,
        compression_indicated_j: compressed.indicated_j,
        recycle_indicated_j: state.recycle_indicated_j,
        refrigeration_shaft_j: state.refrigeration_work_j,
        outlet_ammonia_fraction: state.outlet_ammonia_fraction(),
        space_velocity_per_h: state.space_velocity_per_h,
        catalyst_m3_per_mol_h: catalyst_m3,
    };
    balance(&template, air_unit, &washed.amounts, &elements)?;
    Ok(template)
}

fn balance(
    t: &AirSepPlantTemplate,
    air_unit: &Plant,
    washed: &Gases,
    elements: &ElementTable,
) -> Result<(), HpError> {
    let water = |mol: f64| Gases {
        water: mol,
        ..Gases::default()
    };
    let mut before = washed.element_mol(elements)?;
    let mut air_in = to_gases(&air_unit.pretreated.air).scaled(t.air_mol);
    air_in.carbon_dioxide += t.carbon_dioxide_mol;
    add_elements(&mut before, &air_in.element_mol(elements)?);
    add_elements(
        &mut before,
        &water(t.scrub_water_mol).element_mol(elements)?,
    );

    let mut after = t.vented.element_mol(elements)?;
    for gas in [
        water(t.deox_drain_mol + t.compression_drain_mol),
        Gases {
            carbon_dioxide: t.carbon_dioxide_mol,
            ..Gases::default()
        },
        t.liquid_oxygen,
        t.gas_oxygen,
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
    check_elements(&before, &after, 1e-6, "air-sep ammonia works")
}
