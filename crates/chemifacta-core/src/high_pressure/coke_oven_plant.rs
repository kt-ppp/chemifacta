//! HP1f-2.1 (docs/design/hp1-highpressure.md "HP1f-2b の答えと HP1f-2.1 の方針",
//! docs/process/HP1f-2.md §10): the ammonia synthesis works on coke-oven gas
//! (「水素の出どころ」：「コークス炉ガス」) and cryogenic air separation.
//!
//! Per mole of raw coke-oven gas from the same cell's coke ovens:
//! - any residual gaseous NH3 is washed out into the water return (prewash);
//! - compressed to 25 atm in 4 stages and washed countercurrently with river
//!   water (CO2 and H2S), then with regenerated 3 wt% ammonia water (steam for
//!   regeneration), then dried over caustic soda;
//! - separated at -110 C (ethylene cut to warehouse), -180 C (methane cut
//!   returned to the coke ovens for underfiring) and -205 C in an 8-stage
//!   liquid-nitrogen wash column (wash tail returned to the coke ovens);
//! - the liquid nitrogen and make-up gaseous nitrogen come from the 200 atm
//!   Linde double-column air separation unit (liquid oxygen to warehouse) and
//!   a 200 atm Linde nitrogen liquefaction cycle;
//! - the purified H2 + N2 is deoxidized over copper, compressed to synthesis
//!   pressure and fed to the HP1b loop; only the purge is washed with water.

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
    ATM_PA, Gas, GasCharge, Gases, HpError, Refusal, STP_MOLAR_VOLUME_M3, add_elements,
    air_plant::{cached_air_unit, oxygen_lot_from},
    air_separation::{self, Liquefied, LiquefierSettings, Machine, to_gases},
    check_elements,
    coke_oven::{self, SeparateSettings},
    coke_oven_params::coke_oven_params,
    compression::{CompressionSettings, Drive, DriveEnergy, compress, drive_energy},
    data_error, molar_mass_kg,
    params::params,
    plant::{LIQUID_AMMONIA_RECORD, PlantConditions, plant_params, wash_purge},
    positive,
    purification::{DryingAgent, deoxidize, dry, mix, saturated_water_mol},
    refused,
    synthesis::CatalystKind,
    synthesis_loop::{LoopSettings, MakeupPoint, solve},
};

const CELSIUS_K: f64 = 273.15;
/// [provisional] Operating conditions of the coke-oven gas train (TOM25).
const WASH_PRESSURE_PA: f64 = 25.0 * ATM_PA;
/// TOM25: 100 m3 water / 8,000 m3 gas -> ~15.6 mol H2O per mol dry gas.
const WATER_WASH_MOL_PER_DRY_MOL: f64 = 15.6;
/// Minimum 3% ammonia water circulation, kg per mol dry gas (TOM25: 10 m3/8,000 m3).
const MIN_AMMONIA_SOLUTION_KG_PER_DRY_MOL: f64 = 0.03;
const ETHYLENE_STAGE_K: f64 = CELSIUS_K - 110.0;
const METHANE_STAGE_K: f64 = CELSIUS_K - 180.0;
const WASH_STAGE_K: f64 = CELSIUS_K - 205.0;
const WASH_STAGES: usize = 8;
const COLD_BOX_FLOW_MOL_S: f64 = 10.0;
const SYNGAS_STAGES: u32 = 4;
const DEOXIDIZER_K: f64 = 673.15;
const N2_LIQUEFIER_PRESSURE_PA: f64 = 200.0 * ATM_PA;

/// Normalized molar composition of 1 mol of raw coke-oven gas, rounded to
/// 1e-9 relative so gases from the same coal share a cached template.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CokeOvenGasComposition {
    pub gases: Gases,
}

fn rounded(x: f64) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let scale = 10f64.powi(8 - x.abs().log10().floor() as i32);
    (x * scale).round() / scale
}

/// Extracts raw coke-oven gas species (mol) from a carbonization gas `Lot`.
pub fn gases_from_lot(lot: &Lot) -> Result<Gases, HpError> {
    let mut raw = Gases::default();
    for c in &lot.components {
        let Component::Chemical {
            formula,
            phase,
            mol,
            ..
        } = c
        else {
            return Err(refused(Refusal::CompositionRange));
        };
        if phase != "g" || !mol.is_finite() || *mol < 0.0 {
            return Err(refused(Refusal::CompositionRange));
        }
        let gas = match formula.as_str() {
            "H2" => Gas::Hydrogen,
            "N2" => Gas::Nitrogen,
            "Ar" => Gas::Argon,
            "O2" => Gas::Oxygen,
            "NH3" => Gas::Ammonia,
            "H2O" => Gas::Water,
            "CO2" => Gas::CarbonDioxide,
            "CO" => Gas::CarbonMonoxide,
            "CH4" => Gas::Methane,
            "C2H4" => Gas::Ethylene,
            "C2H6" => Gas::Ethane,
            "H2S" => Gas::HydrogenSulfide,
            _ => return Err(refused(Refusal::CompositionRange)),
        };
        *raw.get_mut(gas) += *mol;
    }
    Ok(raw)
}

impl CokeOvenGasComposition {
    /// Normalizes raw gas amounts to 1 mol total.
    pub fn from_gases(raw: &Gases) -> Result<Self, HpError> {
        let total = raw.total();
        if !positive(total) {
            return Err(refused(Refusal::NoGas));
        }
        let mut gases = Gases::default();
        for g in Gas::ALL {
            *gases.get_mut(g) = rounded(raw.get(g) / total);
        }
        // Re-normalize slightly so the sum stays 1.0 to rounding.
        let sum = gases.total();
        if !positive(sum) {
            return Err(refused(Refusal::NoGas));
        }
        for g in Gas::ALL {
            *gases.get_mut(g) = rounded(gases.get(g) / sum);
        }
        Ok(Self { gases })
    }

    /// Reads gas species from a carbonization `Lot` (e.g. `result.gas`).
    pub fn from_lot(lot: &Lot) -> Result<(Self, f64), HpError> {
        let raw = gases_from_lot(lot)?;
        let total_mol = raw.total();
        Ok((Self::from_gases(&raw)?, total_mol))
    }

    /// Reference coke-oven gas from USBM Bulletin 510 sample `usbm-b510-390`
    /// (`data/hp/hp1f2b.toml`).
    pub fn reference() -> Result<Self, HpError> {
        let raw = coke_oven::raw_coke_oven_gas(1.0, CELSIUS_K + 20.0)?;
        Self::from_gases(&raw.amounts)
    }

    fn key(&self) -> [u64; 12] {
        let g = &self.gases;
        [
            g.hydrogen.to_bits(),
            g.nitrogen.to_bits(),
            g.argon.to_bits(),
            g.oxygen.to_bits(),
            g.ammonia.to_bits(),
            g.water.to_bits(),
            g.carbon_dioxide.to_bits(),
            g.carbon_monoxide.to_bits(),
            g.methane.to_bits(),
            g.ethylene.to_bits(),
            g.ethane.to_bits(),
            g.hydrogen_sulfide.to_bits(),
        ]
    }
}

fn cached_n2_liquefier() -> Result<&'static Liquefied, HpError> {
    static LIQ: OnceLock<Result<Liquefied, HpError>> = OnceLock::new();
    LIQ.get_or_init(|| {
        air_separation::liquefy_gas(
            &[1.0, 0.0, 0.0],
            &LiquefierSettings {
                machine: Machine::Linde,
                air_mol: 1.0,
                high_pressure_pa: N2_LIQUEFIER_PRESSURE_PA,
                ambient_k: plant_params()?.cooling_water_k,
                flow_mol_s: 10.0,
                engine_fraction: 0.0,
                engine_inlet_k: 0.0,
                precool: true,
            },
        )
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Flows per mole of raw coke-oven gas fed from the coke ovens.
#[derive(Debug, Clone, PartialEq)]
pub struct CokeOvenPlantTemplate {
    pub conditions: PlantConditions,
    pub gas: CokeOvenGasComposition,
    /// Free NH3 washed out of raw gas before compression, into water return.
    pub prewash_ammonia_mol: f64,
    /// River water drawn for the 25 atm CO2/H2S wash, mol.
    pub scrub_water_mol: f64,
    /// Boiler steam to regenerate the 3 wt% ammonia wash solution, kg.
    pub regeneration_steam_kg: f64,
    /// CO2 taken by caustic soda (air pretreatment + cold-box drying), mol.
    pub caustic_co2_mol: f64,
    /// Water taken by caustic soda (cold-box drying), mol.
    pub caustic_water_mol: f64,
    /// Dissolved H2S returned to river water (from water wash + NH3 wash), mol.
    pub hydrogen_sulfide_mol: f64,
    /// Water returned to river (wash water + condensates), mol.
    pub water_returned_mol: f64,
    /// Gas vented to air (water-wash dissolved CO2/gases + NH3-wash CO2 +
    /// cold-box trapped impurities), mol.
    pub vented_process: Gases,
    /// Ethylene cut stored in the warehouse (「エチレン留分」), mol.
    pub ethylene_cut: Gases,
    /// Methane cut + wash tail returned to the coke ovens for underfiring
    /// (「炉へ戻すガス」), mol.
    pub returned_gas: Gases,
    /// Air drawn into the cryogenic air-separation unit (incl. CO2), mol.
    pub air_mol: f64,
    /// Liquid oxygen produced to the warehouse (「酸素」), mol.
    pub liquid_oxygen: Gases,
    /// Unliquefied oxygen product vented to air, mol.
    pub gas_oxygen: Gases,
    /// Liquid nitrogen sent to the CO wash column, mol.
    pub liquid_nitrogen_mol: f64,
    pub deox_drain_mol: f64,
    pub compression_drain_mol: f64,
    pub liquid_ammonia_mol: f64,
    pub liquid_water_mol: f64,
    pub leak: Gases,
    pub purge_vent: Gases,
    pub washed_ammonia_mol: f64,
    pub ammonia_water_water_mol: f64,
    pub purge_scrub_water_mol: f64,
    /// Always electric: 25 atm coke-oven gas wash/compression + air separation
    /// + liquid nitrogen cycle, J per mol raw coke-oven gas.
    pub separation_electric_j: f64,
    /// Synthesis gas compression (25->loop or 1->loop), recycle and NH3
    /// refrigeration, indicated J per mol raw coke-oven gas.
    pub compression_indicated_j: f64,
    pub recycle_indicated_j: f64,
    pub refrigeration_shaft_j: f64,
    pub outlet_ammonia_fraction: f64,
    pub space_velocity_per_h: f64,
    pub catalyst_m3_per_mol_h: f64,
}

impl CokeOvenPlantTemplate {
    pub fn drive_energy(&self, drive: Drive) -> Result<DriveEnergy, HpError> {
        let mechanical = params()?.compression.mechanical_efficiency;
        drive_energy(
            self.compression_indicated_j
                + self.recycle_indicated_j
                + self.refrigeration_shaft_j * mechanical,
            drive,
        )
    }

    pub fn ammonia_kg_per_mol_gas(&self, elements: &ElementTable) -> Result<f64, HpError> {
        Ok(self.liquid_ammonia_mol * molar_mass_kg("NH3", elements)?)
    }

    pub fn ammonia_lot(&self, gas_mol: f64) -> Lot {
        let mut components = vec![Component::Chemical {
            record: LIQUID_AMMONIA_RECORD.into(),
            formula: "NH3".into(),
            phase: "l".into(),
            mol: self.liquid_ammonia_mol * gas_mol,
        }];
        if self.liquid_water_mol > 0.0 {
            components.push(Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: self.liquid_water_mol * gas_mol,
            });
        }
        Lot::new(LIQUID_AMMONIA_RECORD, "", components)
    }

    pub fn ethylene_cut_lot(&self, gas_mol: f64) -> Lot {
        let components = self
            .ethylene_cut
            .iter()
            .filter(|(_, mol)| *mol > 0.0)
            .map(|(g, mol)| Component::Chemical {
                record: g.record().into(),
                formula: g.formula().into(),
                phase: "g".into(),
                mol: mol * gas_mol,
            })
            .collect();
        Lot::new("material.ethylene_fraction", "", components)
    }

    pub fn oxygen_lot(&self, gas_mol: f64) -> Lot {
        oxygen_lot_from(&self.liquid_oxygen, gas_mol)
    }
}

pub fn template(
    conditions: PlantConditions,
    gas: CokeOvenGasComposition,
) -> Result<Arc<CokeOvenPlantTemplate>, HpError> {
    type Key = (PlantConditions, [u64; 12]);
    type Cache = Mutex<BTreeMap<Key, Arc<CokeOvenPlantTemplate>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let conditions = conditions.check()?;
    let key = (conditions, gas.key());
    let cache = CACHE.get_or_init(Cache::default);
    if let Some(found) = cache.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return Ok(found);
    }
    let solved = Arc::new(solve_template(conditions, gas)?);
    if let Ok(mut m) = cache.lock() {
        if m.len() >= 256 {
            m.clear();
        }
        m.insert(key, solved.clone());
    }
    Ok(solved)
}

fn solve_template(
    conditions: PlantConditions,
    gas: CokeOvenGasComposition,
) -> Result<CokeOvenPlantTemplate, HpError> {
    let p = plant_params()?;
    let elements = ElementTable::builtin().map_err(data_error)?;
    let water_k = p.cooling_water_k;
    let pressure = f64::from(conditions.pressure_atm) * ATM_PA;
    let bed_k = f64::from(conditions.bed_c) + 273.15;

    let mut feed = gas.gases;
    let prewash_nh3 = std::mem::replace(&mut feed.ammonia, 0.0);
    let dry_feed_mol = (feed.total() - feed.water).max(1e-12);
    let feed_charge = GasCharge::new(feed, ATM_PA, CELSIUS_K + 20.0)?;
    let ww = coke_oven::water_wash(
        &feed_charge,
        WASH_PRESSURE_PA,
        water_k,
        WATER_WASH_MOL_PER_DRY_MOL * dry_feed_mol,
    )?;

    let aw_params = &coke_oven_params()?.ammonia_wash;
    let nh3_molar = molar_mass_kg("NH3", &elements)?;
    let demand = aw_params.ammonia_per_co2_mol * ww.gas.amounts.carbon_dioxide
        + aw_params.ammonia_per_h2s_mol * ww.gas.amounts.hydrogen_sulfide;
    let solution_kg = (demand * 1.5 * nh3_molar / aw_params.solution_ammonia_mass_fraction)
        .max(MIN_AMMONIA_SOLUTION_KG_PER_DRY_MOL * dry_feed_mol);
    let aw = coke_oven::ammonia_wash(&ww.gas, solution_kg, water_k)?;

    let per_oh = params()?.desiccant.caustic_soda_water_per_hydroxide;
    let co2_est = aw.gas.amounts.carbon_dioxide;
    let h2o_est = aw.gas.amounts.water;
    let agent_mol = (2.0 * co2_est + (h2o_est + co2_est) / per_oh * 1.1).max(1e-6);
    let dr = dry(&aw.gas, DryingAgent::CausticSoda, agent_mol)?;

    // Choose the smallest standard liquid-nitrogen wash rate that meets the
    // synthesis catalyst's 0.02 % CO limit.
    let mut separated = None;
    let mut ln2_mol = 0.0;
    for share in [0.035, 0.045, 0.06, 0.08] {
        let candidate_ln2 = share * dry_feed_mol;
        let sep = coke_oven::separate(
            &dr.gas,
            &SeparateSettings {
                flow_mol_s: COLD_BOX_FLOW_MOL_S,
                ethylene_k: ETHYLENE_STAGE_K,
                methane_k: METHANE_STAGE_K,
                wash_k: WASH_STAGE_K,
                wash_stages: WASH_STAGES,
                liquid_nitrogen_mol: candidate_ln2,
                expand_hydrogen: true,
                precool: false,
            },
        )?;
        if coke_oven::synthesis_grade(&sep.hydrogen) {
            separated = Some(sep);
            ln2_mol = candidate_ln2;
            break;
        }
    }
    let sep = separated.ok_or_else(|| refused(Refusal::CarbonMonoxide))?;

    let air_unit = cached_air_unit()?;
    let n2_per_air = to_gases(&air_unit.nitrogen);
    let h2_in = sep.hydrogen.amounts.hydrogen;
    let n2_in = sep.hydrogen.amounts.nitrogen;
    let o2_in = sep.hydrogen.amounts.oxygen;
    let denom = 3.0 * n2_per_air.nitrogen + 2.0 * n2_per_air.oxygen;
    let air_mol = (h2_in - 2.0 * o2_in - 3.0 * (n2_in - ln2_mol)) / denom;
    if !(air_mol > 0.0) || air_mol * n2_per_air.nitrogen <= ln2_mol {
        return Err(refused(Refusal::NoGas));
    }
    let gas_n2_mol = Gases {
        nitrogen: air_mol * n2_per_air.nitrogen - ln2_mol,
        oxygen: air_mol * n2_per_air.oxygen,
        argon: air_mol * n2_per_air.argon,
        ..Gases::default()
    };
    let n2_liq = cached_n2_liquefier()?;
    let liq_yield = n2_liq.liquid[0];
    if !(liq_yield > 0.0) {
        return Err(refused(Refusal::ColdShort));
    }
    let ln2_electric_j = ln2_mol / liq_yield * n2_liq.electric_j;

    let n2_charge = GasCharge::new(gas_n2_mol, ATM_PA, water_k)?;
    let h2_charge = GasCharge::new(sep.hydrogen.amounts, ATM_PA, water_k)?;
    let mixed = mix(&h2_charge, &n2_charge)?;
    let deox = deoxidize(&mixed, DEOXIDIZER_K)?;
    let mut cooled = deox.gas.amounts;
    let cooled_held = saturated_water_mol(cooled.total() - cooled.water, water_k, ATM_PA)?;
    let deox_drain = (cooled.water - cooled_held).max(0.0);
    cooled.water -= deox_drain;
    let cooled_charge = GasCharge::new(cooled, ATM_PA, water_k)?;
    let compressed = compress(
        &cooled_charge,
        &CompressionSettings {
            outlet_pa: pressure,
            stages: SYNGAS_STAGES,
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
    let purge = wash_purge(state.purge, water_k, pressure, &elements)?;

    let mut ww_vent = ww.released;
    let ww_h2s = std::mem::replace(&mut ww_vent.hydrogen_sulfide, 0.0);
    let mut vented_process = ww_vent
        .plus(&sep.trapped_impurities)
        .plus(&Gases::of(&[(Gas::CarbonDioxide, aw.carbon_dioxide_taken_mol)]));
    // Any trace CO2 in trapped_impurities came from dry gas; already in trapped_impurities.
    let _ = &mut vented_process;
    let total_h2s = ww_h2s + aw.hydrogen_sulfide_taken_mol;
    let water_returned_mol =
        ww.water_out_mol + ww.condensate_water_mol + (aw.water_out_mol - aw.water_in_mol);
    let returned_gas = sep.methane_cut.amounts.plus(&sep.wash_tail.amounts);
    let liquid_oxygen = to_gases(&air_unit.liquid_oxygen).scaled(air_mol);
    let gas_oxygen = to_gases(&air_unit.oxygen).scaled(air_mol);
    let air_co2 = air_unit.pretreated.carbon_dioxide_mol * air_mol;

    let template = CokeOvenPlantTemplate {
        conditions,
        gas,
        prewash_ammonia_mol: prewash_nh3,
        scrub_water_mol: WATER_WASH_MOL_PER_DRY_MOL * dry_feed_mol,
        regeneration_steam_kg: aw.regeneration_steam_kg,
        caustic_co2_mol: dr.carbon_dioxide_taken_mol + air_co2,
        caustic_water_mol: dr.water_taken_mol,
        hydrogen_sulfide_mol: total_h2s,
        water_returned_mol,
        vented_process,
        ethylene_cut: sep.ethylene_cut.amounts,
        returned_gas,
        air_mol,
        liquid_oxygen,
        gas_oxygen,
        liquid_nitrogen_mol: ln2_mol,
        deox_drain_mol: deox_drain,
        compression_drain_mol: compressed.drain_water_mol,
        liquid_ammonia_mol: state.liquid_ammonia_mol,
        liquid_water_mol: state.liquid_water_mol,
        leak: state.leak,
        purge_vent: purge.vent,
        washed_ammonia_mol: purge.washed_ammonia_mol,
        ammonia_water_water_mol: purge.ammonia_water_water_mol,
        purge_scrub_water_mol: purge.scrub_water_mol,
        separation_electric_j: ww.net_electric_j()
            + sep.precool_electric_j
            + air_unit.electric_j * air_mol
            + ln2_electric_j,
        compression_indicated_j: compressed.indicated_j,
        recycle_indicated_j: state.recycle_indicated_j,
        refrigeration_shaft_j: state.refrigeration_work_j,
        outlet_ammonia_fraction: state.outlet_ammonia_fraction(),
        space_velocity_per_h: state.space_velocity_per_h,
        catalyst_m3_per_mol_h: catalyst_m3,
    };
    balance(&template, air_unit, &elements)?;
    Ok(template)
}

fn balance(
    t: &CokeOvenPlantTemplate,
    air_unit: &super::air_separation::Plant,
    elements: &ElementTable,
) -> Result<(), HpError> {
    let water = |mol: f64| Gases {
        water: mol,
        ..Gases::default()
    };
    let mut before = t.gas.gases.element_mol(elements)?;
    let mut air_in = to_gases(&air_unit.pretreated.air).scaled(t.air_mol);
    air_in.carbon_dioxide += t.air_mol * air_unit.pretreated.carbon_dioxide_mol;
    add_elements(&mut before, &air_in.element_mol(elements)?);
    add_elements(
        &mut before,
        &water(t.scrub_water_mol + t.purge_scrub_water_mol).element_mol(elements)?,
    );

    let mut after = t.vented_process.element_mol(elements)?;
    for gas in [
        t.ethylene_cut,
        t.returned_gas,
        t.liquid_oxygen,
        t.gas_oxygen,
        water(
            t.water_returned_mol
                + t.caustic_water_mol
                + t.deox_drain_mol
                + t.compression_drain_mol,
        ),
        Gases {
            carbon_dioxide: t.caustic_co2_mol,
            hydrogen_sulfide: t.hydrogen_sulfide_mol,
            ammonia: t.prewash_ammonia_mol,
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
    check_elements(&before, &after, 1e-6, "coke-oven ammonia works")
}
