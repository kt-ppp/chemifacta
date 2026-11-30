//! HP1f-1.1 (docs/design/hp1-high-pressure.md "HP1f の方針" and the answers;
//! docs/process/HP1f-1.md): the ammonia works that make their own synthesis
//! gas from coke, with the HP1f-1 chemistry. Per kg of a coke:
//! - a water gas and a producer generator, their coke shared so that the dry
//!   synthesis gas has 3 H2 : 1 N2;
//! - the shift at 450 C with 3 steam per dry gas, the exchangers returning a
//!   share of the steam left over;
//! - the water wash at 25 atm with the cooling water, taking what leaves
//!   0.5 % CO2;
//! - compression to the loop pressure, the copper liquor wash at 10 C (its
//!   liquor 1.3 times the least) and its regeneration at 70 C, the gas given
//!   off going back before the shift;
//! - the last CO2 into caustic liquor, and the HP1d loop with its purge wash;
//!   a share of the ammonia is lost with the copper liquor.
//!
//! A template is solved once for each pressure, bed temperature and coke
//! composition (rounded to 1e-9, so cokes of one source share it); a day's
//! flows are the coke times the template. A day below the works' size is the
//! same works at a smaller flow [simplification].

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Component};

use super::{
    ATM_PA, GasCharge, Gases, HpError, Refusal, STP_MOLAR_VOLUME_M3, add_elements, check_elements,
    coal_gas::{self, CokeCharge, CopperLiquor, Generator},
    compression::{CompressionSettings, Drive, DriveEnergy, compress, drive_energy},
    data_error, molar_mass_kg,
    params::params,
    plant::{PlantConditions, plant_params, wash_purge},
    positive,
    purification::mix,
    refused,
    synthesis::CatalystKind,
    synthesis_loop::{LoopSettings, MakeupPoint, solve},
};

/// [provisional] The works' fixed conditions of the gas train (the bench's
/// defaults and the sources' rounded values).
pub const SHIFT_INLET_K: f64 = 723.15;
pub const SHIFT_STEAM_PER_DRY_GAS: f64 = 3.0;
pub const SCRUB_PRESSURE_PA: f64 = 25.0 * ATM_PA;
pub const COPPER_WASH_K: f64 = 283.15;
pub const REGENERATION_K: f64 = 343.15;
/// [provisional] Copper liquor round the washer over the least that carries
/// the CO.
pub const LIQUOR_OVER_LEAST: f64 = 1.3;
/// [provisional] Stages from the wash pressure to the loop pressure.
const SYNGAS_STAGES: u32 = 4;
/// Wanted H2 : N2 of the dry synthesis gas.
const HYDROGEN_PER_NITROGEN: f64 = 3.0;
/// Producer share of the coke searched between these.
const PRODUCER_SHARE_RANGE: (f64, f64) = (0.05, 0.75);

/// The coke's burnable matter per kg of the coke lot, mol, rounded to 1e-9
/// relative.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CokeComposition {
    pub carbon_mol_per_kg: f64,
    pub hydrogen_mol_per_kg: f64,
    pub oxygen_mol_per_kg: f64,
    pub nitrogen_mol_per_kg: f64,
    pub sulfur_mol_per_kg: f64,
}

fn rounded(x: f64) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let scale = 10f64.powi(8 - x.abs().log10().floor() as i32);
    (x * scale).round() / scale
}

impl CokeComposition {
    /// Of `charge`, the coke of `kg` of lot.
    pub fn of(charge: &CokeCharge, kg: f64) -> Result<Self, HpError> {
        if !positive(kg) {
            return Err(refused(Refusal::Input));
        }
        Ok(Self {
            carbon_mol_per_kg: rounded(charge.carbon_mol / kg),
            hydrogen_mol_per_kg: rounded(charge.hydrogen_mol / kg),
            oxygen_mol_per_kg: rounded(charge.oxygen_mol / kg),
            nitrogen_mol_per_kg: rounded(charge.nitrogen_mol / kg),
            sulfur_mol_per_kg: rounded(charge.sulfur_mol / kg),
        })
    }

    /// The bench's coke (data/hp/hp1f.toml), for sizing before any coke is
    /// held [provisional].
    pub fn reference() -> Result<Self, HpError> {
        let b = coal_gas::params()?.bench;
        let elements = ElementTable::builtin().map_err(data_error)?;
        let per = |share: f64, symbol: &str| -> Result<f64, HpError> {
            Ok(rounded(share / molar_mass_kg(symbol, &elements)?))
        };
        Ok(Self {
            carbon_mol_per_kg: per(b.coke_carbon, "C")?,
            hydrogen_mol_per_kg: per(b.coke_hydrogen, "H")?,
            oxygen_mol_per_kg: per(b.coke_oxygen, "O")?,
            nitrogen_mol_per_kg: per(b.coke_nitrogen, "N")?,
            sulfur_mol_per_kg: per(b.coke_sulfur, "S")?,
        })
    }

    fn charge(&self, kg: f64) -> CokeCharge {
        CokeCharge {
            carbon_mol: self.carbon_mol_per_kg * kg,
            hydrogen_mol: self.hydrogen_mol_per_kg * kg,
            oxygen_mol: self.oxygen_mol_per_kg * kg,
            nitrogen_mol: self.nitrogen_mol_per_kg * kg,
            sulfur_mol: self.sulfur_mol_per_kg * kg,
            ash: Vec::new(),
        }
    }

    fn key(&self) -> [u64; 5] {
        [
            self.carbon_mol_per_kg.to_bits(),
            self.hydrogen_mol_per_kg.to_bits(),
            self.oxygen_mol_per_kg.to_bits(),
            self.nitrogen_mol_per_kg.to_bits(),
            self.sulfur_mol_per_kg.to_bits(),
        ]
    }
}

/// The works' flows per kg of coke (mol unless named).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CoalPlantTemplate {
    pub conditions: PlantConditions,
    pub coke: CokeComposition,
    /// Share of the coke fed to the producer (the rest to the water gas).
    pub producer_share: f64,
    /// Producer coke carbon lost in the ash.
    pub ash_carbon_mol: f64,
    /// The generators' air and the water gas's blow gas.
    pub air: Gases,
    pub blow_gas: Gases,
    /// The coke's sulphur, into the generators' wash water.
    pub hydrogen_sulfide_mol: f64,
    /// Fresh boiler steam: into the generators and the shift.
    pub generator_steam_mol: f64,
    pub shift_steam_mol: f64,
    pub shift_outlet_k: f64,
    /// Boiler steam heating the copper liquor, kg.
    pub regeneration_steam_kg: f64,
    /// River water through the CO2 wash, and what it carries off to the air.
    pub scrub_water_mol: f64,
    pub released: Gases,
    /// All water going back to the river: condensates and the wash water.
    pub water_returned_mol: f64,
    /// CO2 left after the washes, into caustic liquor.
    pub caustic_co2_mol: f64,
    /// CO of the gas going into the loop, mole fraction.
    pub makeup_co_fraction: f64,
    pub makeup_h2_per_n2: f64,
    /// The liquid drawn from the separator, less the ammonia lost.
    pub liquid_ammonia_mol: f64,
    pub liquid_water_mol: f64,
    /// Ammonia lost with the copper liquor, to the air.
    pub ammonia_loss_mol: f64,
    pub leak: Gases,
    pub purge_vent: Gases,
    pub washed_ammonia_mol: f64,
    pub ammonia_water_water_mol: f64,
    pub purge_scrub_water_mol: f64,
    /// Work to be done by the drive, J, as indicated work: the CO2 wash's
    /// compressor, pump and water wheel, the synthesis gas compressor, the
    /// recycle compressor and the refrigerating machines.
    pub wash_indicated_j: f64,
    pub compression_indicated_j: f64,
    pub recycle_indicated_j: f64,
    pub refrigeration_indicated_j: f64,
    pub outlet_ammonia_fraction: f64,
    pub space_velocity_per_h: f64,
    /// Synthesis catalyst bed per kg of coke an hour, m3.
    pub catalyst_m3_per_kg_h: f64,
}

impl CoalPlantTemplate {
    pub fn indicated_j(&self) -> f64 {
        self.wash_indicated_j
            + self.compression_indicated_j
            + self.recycle_indicated_j
            + self.refrigeration_indicated_j
    }

    /// Electricity or engine steam for all the compression, per kg coke.
    pub fn drive_energy(&self, drive: Drive) -> Result<DriveEnergy, HpError> {
        drive_energy(self.indicated_j(), drive)
    }

    /// Pure ammonia in the liquid, kg per kg of coke.
    pub fn ammonia_kg_per_kg_coke(&self, elements: &ElementTable) -> Result<f64, HpError> {
        Ok(self.liquid_ammonia_mol * molar_mass_kg("NH3", elements)?)
    }

    /// Process and heating steam from the boiler, kg per kg of coke.
    pub fn process_steam_kg(&self, elements: &ElementTable) -> Result<f64, HpError> {
        Ok(
            (self.generator_steam_mol + self.shift_steam_mol) * molar_mass_kg("H2O", elements)?
                + self.regeneration_steam_kg,
        )
    }

    /// The generators' and the producer's ash carbon as lot components, per
    /// kg of coke (the lot's own ash goes beside it).
    pub fn ash_carbon(&self, kg: f64) -> Component {
        Component::Phase {
            species: crate::metallurgy::thermo::Species::Carbon,
            mol: self.ash_carbon_mol * kg,
        }
    }
}

/// The steady gas train for a producer share `s`, to the loop's make-up.
struct Train {
    s: f64,
    ash_carbon: f64,
    air: Gases,
    blow: Gases,
    sulfide: f64,
    generator_steam: f64,
    shift_steam: f64,
    shift_outlet_k: f64,
    regeneration_steam_kg: f64,
    scrub_water: f64,
    released: Gases,
    water_returned: f64,
    caustic_co2: f64,
    makeup: GasCharge,
    wash_indicated_j: f64,
    compression_indicated_j: f64,
    copper_refrigeration_j: f64,
}

fn dry(g: &Gases) -> f64 {
    g.total() - g.water
}

fn train(
    coke: &CokeComposition,
    s: f64,
    pressure: f64,
    water_k: f64,
    elements: &ElementTable,
) -> Result<Train, HpError> {
    let water_gas = coal_gas::generate(Generator::WaterGas, &coke.charge(1.0 - s), water_k)?;
    let producer = coal_gas::generate(Generator::ProducerGas, &coke.charge(s), water_k)?;
    let generated = mix(&water_gas.gas, &producer.gas)?;
    let c = coal_gas::params()?;
    let mechanical = params()?.compression.mechanical_efficiency;
    // The gas given off by the copper liquor goes back before the shift.
    let mut back = Gases::default();
    for _ in 0..200 {
        let feed = generated.amounts.plus(&back);
        let vapour_in = feed.water;
        let feed = GasCharge::new(feed, ATM_PA, water_k)?;
        let shifted = coal_gas::shift(&feed, SHIFT_STEAM_PER_DRY_GAS, SHIFT_INLET_K, water_k)?;
        let wash_water = coal_gas::water_for_residual(
            &shifted.gas,
            SCRUB_PRESSURE_PA,
            water_k,
            c.scrub.works_residual_carbon_dioxide,
        )?;
        let washed = coal_gas::scrub(&shifted.gas, SCRUB_PRESSURE_PA, water_k, wash_water)?;
        let pressed = compress(
            &washed.gas,
            &CompressionSettings {
                outlet_pa: pressure,
                stages: SYNGAS_STAGES,
                cooling_k: water_k,
            },
        )?;
        // The least copper from a wash with plenty, then the works' round.
        let plenty = CopperLiquor::lean(1.0e6, REGENERATION_K)?;
        let least = coal_gas::copper_wash(&pressed.gas, &plenty, COPPER_WASH_K)?;
        let lean = CopperLiquor::lean(
            LIQUOR_OVER_LEAST * least.least_copper_mol / copper_per_litre()?,
            REGENERATION_K,
        )?;
        let copper = coal_gas::copper_wash(&pressed.gas, &lean, COPPER_WASH_K)?;
        let regenerated = coal_gas::regenerate(&copper.liquor, REGENERATION_K, COPPER_WASH_K)?;
        let next = regenerated.released;
        let moved = (next.total() - back.total()).abs()
            + (next.carbon_monoxide - back.carbon_monoxide).abs();
        back = next;
        if moved <= 1e-12 * dry(&generated.amounts) {
            // Fresh steam: what reacts and the part of the rest not
            // returned, and no less than keeps the cooled gas saturated.
            let held = shifted.gas.amounts.water;
            let fresh = shifted
                .works_steam_mol()?
                .max(shifted.converted_mol + held - vapour_in);
            let shift_condensate = vapour_in + fresh - shifted.converted_mol - held;
            let mut gas = copper.gas.amounts;
            let caustic_co2 = std::mem::replace(&mut gas.carbon_dioxide, 0.0);
            let makeup = GasCharge::new(gas, pressure, water_k)?;
            // Cooling the gas and liquor from the cooling water to the wash
            // temperature, and the heat of taking the CO up.
            let capacity =
                params()?.water.liquid_heat_capacity_j_per_mol_k / molar_mass_kg("H2O", elements)?;
            let heat = c.copper.ln_k_b_k * super::GAS_CONSTANT * copper.absorbed.carbon_monoxide
                + lean.mass_kg(elements)? * capacity * (water_k - COPPER_WASH_K).max(0.0);
            let refrigeration = heat * (water_k - COPPER_WASH_K).max(0.0)
                / COPPER_WASH_K
                / params()?.separation.refrigeration_carnot_fraction;
            let water_returned = water_gas.condensate_water_mol
                + producer.condensate_water_mol
                + shift_condensate
                + washed.condensate_water_mol
                + washed.water_out_mol
                + pressed.drain_water_mol;
            return Ok(Train {
                s,
                ash_carbon: producer.ash_carbon_mol,
                air: water_gas.air.plus(&producer.air),
                blow: water_gas.blow_gas,
                sulfide: water_gas.hydrogen_sulfide_mol + producer.hydrogen_sulfide_mol,
                generator_steam: water_gas.steam_fed_mol + producer.steam_fed_mol,
                shift_steam: fresh,
                shift_outlet_k: shifted.outlet_k,
                regeneration_steam_kg: regenerated.steam_kg,
                scrub_water: wash_water,
                released: washed.released,
                water_returned,
                caustic_co2,
                makeup,
                wash_indicated_j: washed.net_work_j() * mechanical,
                compression_indicated_j: pressed.indicated_j,
                copper_refrigeration_j: refrigeration * mechanical,
            });
        }
    }
    Err(refused(Refusal::NotConverged))
}

fn copper_per_litre() -> Result<f64, HpError> {
    Ok(CopperLiquor::lean(1.0, REGENERATION_K)?.copper_mol)
}

fn solve_template(
    conditions: PlantConditions,
    coke: CokeComposition,
) -> Result<CoalPlantTemplate, HpError> {
    let p = plant_params()?;
    let water_k = p.cooling_water_k;
    let pressure = f64::from(conditions.pressure_atm) * ATM_PA;
    let bed_k = f64::from(conditions.bed_c) + 273.15;
    let elements = ElementTable::builtin().map_err(data_error)?;
    // The producer share for 3 H2 : 1 N2 (the ratio falls as it rises),
    // by secant steps kept inside the bracket.
    let excess =
        |t: &Train| t.makeup.amounts.hydrogen / t.makeup.amounts.nitrogen - HYDROGEN_PER_NITROGEN;
    let low = train(&coke, PRODUCER_SHARE_RANGE.0, pressure, water_k, &elements)?;
    let high = train(&coke, PRODUCER_SHARE_RANGE.1, pressure, water_k, &elements)?;
    let (mut a, mut fa) = (low.s, excess(&low));
    let (mut b, mut fb) = (high.s, excess(&high));
    if !(fa > 0.0 && fb < 0.0) {
        return Err(refused(Refusal::CompositionRange));
    }
    let mut found = low;
    for _ in 0..60 {
        let mut m = (a * fb - b * fa) / (fb - fa);
        if !(m > a && m < b) {
            m = 0.5 * (a + b);
        }
        let t = train(&coke, m, pressure, water_k, &elements)?;
        let fm = excess(&t);
        found = t;
        if fm.abs() < 1e-10 {
            break;
        }
        if fm > 0.0 {
            a = m;
            fa = fm;
            fb *= 0.5;
        } else {
            b = m;
            fb = fm;
            fa *= 0.5;
        }
    }
    let t = found;
    let makeup = &t.makeup;
    let catalyst_m3 = makeup.amounts.total() * STP_MOLAR_VOLUME_M3 / p.makeup_space_velocity_per_h;
    let state = solve(
        makeup,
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
    let loss = (coal_gas::params()?.copper.ammonia_loss_kg_per_t_ammonia / 1000.0
        * state.liquid_ammonia_mol)
        .min(state.liquid_ammonia_mol);
    let template = CoalPlantTemplate {
        conditions,
        coke,
        producer_share: t.s,
        ash_carbon_mol: t.ash_carbon,
        air: t.air,
        blow_gas: t.blow,
        hydrogen_sulfide_mol: t.sulfide,
        generator_steam_mol: t.generator_steam,
        shift_steam_mol: t.shift_steam,
        shift_outlet_k: t.shift_outlet_k,
        regeneration_steam_kg: t.regeneration_steam_kg,
        scrub_water_mol: t.scrub_water,
        released: t.released,
        water_returned_mol: t.water_returned,
        caustic_co2_mol: t.caustic_co2,
        makeup_co_fraction: makeup.amounts.carbon_monoxide / dry(&makeup.amounts),
        makeup_h2_per_n2: makeup.amounts.hydrogen / makeup.amounts.nitrogen,
        liquid_ammonia_mol: state.liquid_ammonia_mol - loss,
        liquid_water_mol: state.liquid_water_mol,
        ammonia_loss_mol: loss,
        leak: state.leak,
        purge_vent: purge.vent,
        washed_ammonia_mol: purge.washed_ammonia_mol,
        ammonia_water_water_mol: purge.ammonia_water_water_mol,
        purge_scrub_water_mol: purge.scrub_water_mol,
        wash_indicated_j: t.wash_indicated_j,
        compression_indicated_j: t.compression_indicated_j,
        recycle_indicated_j: state.recycle_indicated_j,
        refrigeration_indicated_j: state.refrigeration_work_j
            * params()?.compression.mechanical_efficiency
            + t.copper_refrigeration_j,
        outlet_ammonia_fraction: state.outlet_ammonia_fraction(),
        space_velocity_per_h: state.space_velocity_per_h,
        catalyst_m3_per_kg_h: catalyst_m3,
    };
    balance(&template, &elements)?;
    Ok(template)
}

/// Elements: the coke, the generators' air and all the water in, against all
/// that leaves, to the loop's tolerance.
fn balance(t: &CoalPlantTemplate, elements: &ElementTable) -> Result<(), HpError> {
    let water = |mol: f64| Gases {
        water: mol,
        ..Gases::default()
    };
    let mut before: BTreeMap<String, f64> = BTreeMap::new();
    for (element, n) in [
        ("C", t.coke.carbon_mol_per_kg),
        ("H", t.coke.hydrogen_mol_per_kg),
        ("O", t.coke.oxygen_mol_per_kg),
        ("N", t.coke.nitrogen_mol_per_kg),
        ("S", t.coke.sulfur_mol_per_kg),
    ] {
        if n != 0.0 {
            *before.entry(element.to_owned()).or_insert(0.0) += n;
        }
    }
    add_elements(&mut before, &t.air.element_mol(elements)?);
    add_elements(
        &mut before,
        &water(
            t.generator_steam_mol + t.shift_steam_mol + t.scrub_water_mol + t.purge_scrub_water_mol,
        )
        .element_mol(elements)?,
    );
    let mut after: BTreeMap<String, f64> = BTreeMap::new();
    for gas in [
        t.blow_gas,
        t.released,
        water(t.water_returned_mol),
        Gases {
            carbon_dioxide: t.caustic_co2_mol,
            ..Gases::default()
        },
        Gases {
            ammonia: t.liquid_ammonia_mol + t.ammonia_loss_mol,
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
    for (element, n) in [
        ("C", t.ash_carbon_mol),
        ("H", 2.0 * t.hydrogen_sulfide_mol),
        ("S", t.hydrogen_sulfide_mol),
    ] {
        if n != 0.0 {
            *after.entry(element.to_owned()).or_insert(0.0) += n;
        }
    }
    check_elements(&before, &after, 1e-6, "coal ammonia works")
}

/// The template of `conditions` for a coke, solved once and kept.
pub fn template(
    conditions: PlantConditions,
    coke: CokeComposition,
) -> Result<Arc<CoalPlantTemplate>, HpError> {
    type Key = (PlantConditions, [u64; 5]);
    type Cache = Mutex<BTreeMap<Key, Arc<CoalPlantTemplate>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let conditions = conditions.check()?;
    let key = (conditions, coke.key());
    let cache = CACHE.get_or_init(Cache::default);
    if let Some(found) = cache.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return Ok(found);
    }
    let solved = Arc::new(solve_template(conditions, coke)?);
    if let Ok(mut m) = cache.lock() {
        // Bounded: a long run with ever-changing coke keeps the newest.
        if m.len() >= 256 {
            m.clear();
        }
        m.insert(key, solved.clone());
    }
    Ok(solved)
}
