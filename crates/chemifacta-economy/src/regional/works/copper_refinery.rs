//! ELEC3d (docs/process/ELEC3.md 14): the copper refineries.
//!
//! * The fire refinery ("火の精錬所") takes the warehouse's cement copper, melts it in a
//!   reverberatory hearth, blows it with air, skims the slag, poles it with charcoal until
//!   its oxygen is low, and casts anode copper. The hearth is the core's `FireHearth` (the
//!   MET2b-1 model); its largest charge is 100 kg, so one representative heat is simulated
//!   and its products and gases are scaled to the day's charge [simplification: every heat of
//!   the day is the same heat; the heats are not timed].
//! * The electrolytic refinery ("電解精錬所") takes the warehouse's anode copper (or the
//!   blister bought from the merchants), dissolves it in a copper sulphate and sulphuric acid
//!   bath with direct current from a power house, and gives refined copper (the cathode's
//!   gain), anode slime, and, from the bath's daily bleed, bluestone and nickel vitriol. It is
//!   one aggregated cell (the core's `RefiningCell`): its tanks are alike and carry the same
//!   current density, so one cell of the sum of their areas is the same cell.
//!
//! [simplification] The bath and the starter sheets stay in the works' state; the first fill
//! is bought from outside (it enters the works' account when the works is built). The anode
//! that is not dissolved goes back to the warehouse as anode copper (no anode scrap is
//! modelled); copper in the plates, the bath and the slime is work in progress and is not
//! given a financial value. The fire refinery's slag goes to the land with the copper it holds.

use super::kilns::ash_record;
use super::power_house::{PowerPool, terrain_cell};
use super::superphosphate::acid_lot_from_stock;
use super::*;
use chemifacta_core::{
    copper_fire::FireHearth,
    electro::{
        FARADAY_C_PER_MOL,
        copper_refining::{
            Inv, RefiningCell, Sp,
            bleed::{add_to_bath, bleed_bath, bleed_fraction_for_copper, make_up_to},
            lots as cr_lots,
            params::params as refining_params,
            species::{CRUDE_ANODE, SLIME},
        },
    },
    metallurgy::lot::{Component, species_molar_mass_formula},
};
use chemifacta_environment::{Chemical, Micrograms, Phase, Stock};

const REFINED_MATERIAL: &str = "material.refined_copper";
/// Latent heat of the charge's water leaving as steam at the hearth, J per mol [簡略化].
const WATER_LATENT_J_PER_MOL: f64 = 40_660.0;

/// The fire refinery's settings (data/economy/works.toml `[fire_refinery]`): all
/// [provisional], none from a profit target.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireRefinerySettings {
    /// The representative heat's charge, kg (at most the hearth's 100 kg).
    pub heat_kg: f64,
    /// The hearth's temperature, K (the model's range is 1400 to 1500 K).
    pub temperature_k: f64,
    /// One blow with air, hours (one run of the hearth is at most 8 hours), and the blows at
    /// most: the blow goes on until the iron left in the metal is under `target_fe_share`.
    pub blow_hours: f64,
    pub max_blows: u32,
    /// The iron left in the metal when the blow stops, as a share of its mass.
    pub target_fe_share: f64,
    /// One dose of the poling charcoal, as a share of the metal's mass (as carbon, hydrogen
    /// and oxygen of the charcoal).
    pub pole_dose_share: f64,
    /// Doses at most.
    pub max_doses: u32,
    /// The cuprous oxide the poling leaves in the metal, as a share of its mass.
    pub target_cu2o_share: f64,
    /// Share of the fuel's heat that heats the charge [provisional: no source was found].
    pub hearth_efficiency: f64,
    /// The smallest charge a day takes, kg.
    pub min_kg_per_day: f64,
}
impl FireRefinerySettings {
    pub(super) fn validate(&self) -> Result<()> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        ensure(
            pos(self.heat_kg)
                && self.heat_kg <= 100.0
                && (1400.0..=1500.0).contains(&self.temperature_k)
                && pos(self.blow_hours)
                && self.blow_hours <= 8.0
                && self.max_blows > 0
                && pos(self.target_fe_share)
                && self.target_fe_share < 0.05
                && pos(self.pole_dose_share)
                && self.pole_dose_share < 0.1
                && self.max_doses > 0
                && pos(self.target_cu2o_share)
                && self.target_cu2o_share < 0.05
                && pos(self.hearth_efficiency)
                && self.hearth_efficiency <= 1.0
                && pos(self.min_kg_per_day),
            "invalid fire refinery settings",
        )
    }
}

/// The electrolytic refinery's settings (`[electrolytic_refinery]`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectrolyticRefinerySettings {
    /// The smallest anode copper a day takes, kg (it keeps the current density over the
    /// cell's lower limit with one tank).
    pub min_kg_per_day: f64,
    /// Anode taken above the copper the current dissolves (the anode's own impurities fall
    /// as slime), as a share; what is not dissolved goes back to the warehouse.
    pub anode_margin: f64,
}
impl ElectrolyticRefinerySettings {
    pub(super) fn validate(&self) -> Result<()> {
        ensure(
            self.min_kg_per_day.is_finite()
                && self.min_kg_per_day > 0.0
                && self.anode_margin.is_finite()
                && self.anode_margin >= 1.0
                && self.anode_margin <= 1.5,
            "invalid electrolytic refinery settings",
        )
    }
}

/// What a fire refinery made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireRefineryRecord {
    /// Cement copper taken, kg, and the copper in it, kg.
    pub charge_kg: f64,
    pub copper_in_charge_kg: f64,
    /// Anode copper made, kg, and the copper in it, kg.
    pub anode_kg: f64,
    pub copper_in_anode_kg: f64,
    /// Slag to the land, kg, and the copper in it, kg.
    pub slag_kg: f64,
    pub copper_in_slag_kg: f64,
    /// Charcoal for the poling (with its ash), kg, and the coal burnt for heat, kg.
    pub charcoal_kg: f64,
    pub coal_kg: f64,
    /// The heats of the hearth's size the day's charge is (one representative heat scaled).
    pub heats: f64,
}

fn is_zero_f(x: &f64) -> bool {
    *x == 0.0
}
fn is_zero_u(x: &u64) -> bool {
    *x == 0
}

/// What stopped an electrolytic refinery's day short.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElectrolyticLimit {
    Power,
    Anode,
}
impl ElectrolyticLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Power => "power",
            Self::Anode => "anode",
        }
    }
}

/// What an electrolytic refinery made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectrolyticRecord {
    pub tanks: u32,
    /// Hours the current ran and its size, A.
    pub hours: f64,
    pub current_a: f64,
    /// Mean cell voltage, V, and the direct current's energy and power.
    pub voltage_v: f64,
    pub kwh: f64,
    pub power_kw: f64,
    /// Anode copper taken (and returned undissolved, kg), kg.
    pub anode_kg: f64,
    pub anode_returned_kg: f64,
    /// Refined copper made (the cathode's gain), kg, and its copper, kg.
    pub refined_kg: f64,
    pub copper_in_refined_kg: f64,
    /// Share of the cathode current that went to copper.
    pub copper_efficiency: f64,
    pub slime_kg: f64,
    /// Share of the bath drawn off, and what came of it, kg.
    pub bleed_share: f64,
    pub bluestone_kg: f64,
    pub nickel_vitriol_kg: f64,
    pub mother_liquor_kg: f64,
    /// The make-up: sulphuric acid (as H2SO4) and river water, kg.
    pub acid_kg: f64,
    pub water_kg: f64,
    /// Blister bought from the merchants today, kg, and its price (not written when none).
    #[serde(default, skip_serializing_if = "is_zero_f")]
    pub blister_kg: f64,
    #[serde(default, skip_serializing_if = "is_zero_u")]
    pub blister_silver: u64,
    /// Why the day was shorter than 24 hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<ElectrolyticLimit>,
}

/// An electrolytic refinery's state: its tanks, the bath they hold and the starter sheets
/// that stay in them (the bath and the sheets are in the works' account).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElectrolyticState {
    pub tanks: u32,
    pub bath: Lot,
    pub starter: Lot,
    /// Whether the works buys the blister it lacks from the smelters' merchants (the warehouse's
    /// anode copper and blister come first).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub buy_blister: bool,
}

fn core<T>(r: std::result::Result<T, chemifacta_core::electro::Error>) -> Result<T> {
    r.map_err(error)
}

/// kg of anode copper one tank dissolves in a day at the works' current density.
fn tank_kg_per_day(elements: &ElementTable) -> Result<f64> {
    let w = &core(refining_params())?.works;
    let amps = w.current_density_a_per_m2 * w.tank_area_m2;
    Ok(amps * 86_400.0 / (2.0 * FARADAY_C_PER_MOL) * core(Sp::Cu.kg_per_mol(elements))?)
}

impl ElectrolyticState {
    /// The tanks for `grams_per_day` of anode copper, each with its bath and starter sheets.
    pub fn new(grams_per_day: u64) -> Result<Self> {
        let e = elements()?;
        let p = core(refining_params())?;
        let kg = grams_per_day as f64 / 1000.0;
        let tanks = (kg / tank_kg_per_day(e)?).ceil().max(1.0) as u32;
        let b = &p.bench;
        let bench_kg =
            b.water_kg + b.chalcanthite_kg + b.oil_of_vitriol_kg + b.hydrochloric_acid_kg;
        let f = f64::from(tanks) * p.works.tank_bath_m3 * p.works.bath_density_kg_per_m3 / bench_kg;
        let bath = core(cr_lots::prepare_bath(
            &[
                core(cr_lots::water(b.water_kg * f, e))?,
                core(cr_lots::chalcanthite(b.chalcanthite_kg * f, e))?,
                core(cr_lots::oil_of_vitriol(b.oil_of_vitriol_kg * f, e))?,
                core(cr_lots::hydrochloric_acid(b.hydrochloric_acid_kg * f, e))?,
            ],
            e,
        ))?;
        let starter = core(cr_lots::starter_sheet(
            f64::from(tanks) * p.works.tank_starter_kg,
            e,
        ))?;
        Ok(Self {
            tanks,
            bath,
            starter,
            buy_blister: false,
        })
    }
}

fn element_kg(lot: &Lot, symbol: &str, e: &ElementTable) -> Result<f64> {
    let mol = lot.element_mol(e).map_err(error)?;
    Ok(mol.get(symbol).copied().unwrap_or(0.0)
        * species_molar_mass_formula(symbol, e).map_err(error)?)
}

fn add_into(into: &mut BTreeMap<String, f64>, from: &BTreeMap<String, f64>, k: f64) {
    for (s, n) in from {
        *into.entry(s.clone()).or_default() += n * k;
    }
}

/// The elements of gases given as formulas and mol.
fn gas_elements(gas: &BTreeMap<String, f64>) -> Result<BTreeMap<String, f64>> {
    let e = elements()?;
    let mut out = BTreeMap::new();
    for (formula, mol) in gas {
        let f = Formula::parse(formula, e).map_err(error)?;
        for (el, a) in f.composition() {
            *out.entry(el.clone()).or_default() += f64::from(*a) * mol;
        }
    }
    Ok(out)
}

fn close(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) -> bool {
    a.keys().chain(b.keys()).all(|k| {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        (x - y).abs() <= 1e-7 * x.abs().max(y.abs()).max(1e-9)
    })
}

/// One representative heat: what it takes and gives, per heat.
struct Heat {
    anode: Lot,
    slag: Lot,
    /// All the gases, mol by formula.
    gas: BTreeMap<String, f64>,
    /// Oxygen taken from the furnace air, mol O.
    air_o_mol: f64,
    /// The charcoal's organic matter put into the bath, as lots of the unit's composition, kg.
    reductant_kg: f64,
    /// Heat the fuel gives the hearth, J: what the charge takes (heating the copper, steam from
    /// its water) over the hearth's efficiency, less the heat the oxidation gives in the bath.
    heat_j: f64,
}

fn run_heat(
    f: &FireRefinerySettings,
    charge: &Lot,
    reductant_unit: &Lot,
    e: &ElementTable,
) -> Result<Heat> {
    let mut hearth = core(FireHearth::new(f.temperature_k))?;
    let mut gas: BTreeMap<String, f64> = BTreeMap::new();
    let mut air = 0.0;
    let mut heat = 0.0;
    let charged = core(hearth.charge(std::slice::from_ref(charge), e))?;
    air += charged.air_oxygen_mol;
    add_into(&mut gas, &charged.gas_mol, 1.0);
    // The heat the charge takes (heating the copper, steam from its water) and, below, the heat
    // the oxidation of the metals gives back.
    heat += (charged.copper_heating_j
        + charged.gas_mol.get("H2O").copied().unwrap_or(0.0) * WATER_LATENT_J_PER_MOL)
        / f.hearth_efficiency;
    let fe_kg_per_mol = species_molar_mass_formula("Fe", e).map_err(error)?;
    for _ in 0..f.max_blows {
        let blow = core(hearth.run(f.blow_hours * 3600.0, true, e))?;
        air += blow.oxygen_absorbed_mol;
        add_into(&mut gas, &blow.gas_mol, 1.0);
        heat -= blow.heat_released_j;
        let metal_kg = core(hearth.mass_kg(e))?;
        if hearth.partition().imp_metal[0] * fe_kg_per_mol <= f.target_fe_share * metal_kg {
            break;
        }
    }
    let mut slag_lots = Vec::new();
    if hearth.partition().slag_mol() > 0.0 {
        slag_lots.push(core(hearth.skim(e))?.slag);
    }
    // Poling: doses of the charcoal until the metal's cuprous oxide is down to the target.
    let unit_kg = reductant_unit.mass_kg(e).map_err(error)?;
    let cu2o_kg_per_mol = species_molar_mass_formula("Cu2O", e).map_err(error)?;
    let mut reductant_kg = 0.0;
    for _ in 0..f.max_doses {
        let metal_kg = core(hearth.mass_kg(e))?;
        if hearth.partition().cu2o_metal * cu2o_kg_per_mol <= f.target_cu2o_share * metal_kg {
            break;
        }
        let dose_kg = f.pole_dose_share * metal_kg;
        let dose = reductant_unit.scaled(dose_kg / unit_kg);
        let poled = core(hearth.pole(&dose, e))?;
        reductant_kg += dose_kg;
        air += poled.air_oxygen_mol;
        add_into(&mut gas, &poled.gas_mol, 1.0);
        heat -= poled.heat_released_j;
    }
    if hearth.partition().slag_mol() > 0.0 {
        slag_lots.push(core(hearth.skim(e))?.slag);
    }
    let anode = core(hearth.cast_anode())?;
    let mut slag: Option<Lot> = None;
    for l in slag_lots {
        slag = Some(match slag {
            Some(held) => held.merged(&l).map_err(error)?,
            None => l,
        });
    }
    let slag = slag.unwrap_or_else(|| {
        Lot::new(
            chemifacta_core::copper_fire::SLAG,
            "fire-refinery",
            Vec::new(),
        )
    });
    Ok(Heat {
        anode,
        slag,
        gas,
        air_o_mol: air,
        reductant_kg,
        heat_j: heat.max(0.0),
    })
}

impl RegionalIndustry {
    /// Cement copper in the warehouse (the day can start; the coal, charcoal and funds are
    /// found by the day).
    pub(super) fn fire_refinery_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.works_item_kg(CEMENT_COPPER)? <= 0.0 {
            return Ok(Err(WorksReason::NoCopperCharge));
        }
        Ok(Ok(()))
    }

    /// One working day of a fire refinery (see the module notes).
    pub(super) fn fire_refinery_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let f = &settings.fire_refinery;
        let pos = works.position;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let Some(held) = self.works_store.get(CEMENT_COPPER).cloned() else {
            return Ok(Err(WorksReason::NoCopperCharge));
        };
        let held_kg = lot_kg(&held)?;
        let plan = self.plan_item(at.road, at.region, CEMENT_COPPER, rate_kg, pos)?;
        if plan.kg < f.min_kg_per_day.min(held_kg) || plan.kg <= 0.0 {
            return Ok(Err(WorksReason::NoCopperCharge));
        }
        let k = plan.kg / f.heat_kg;
        // The charcoal's organic matter (its ash stays on the land).
        let Some(charcoal) = self.works_store.get(CHARCOAL).cloned() else {
            return Ok(Err(WorksReason::NoCharcoal));
        };
        let organic = without_ash(&charcoal);
        let (organic_kg, charcoal_kg) = (lot_kg(&organic)?, lot_kg(&charcoal)?);
        if organic_kg <= 0.0 {
            return Ok(Err(WorksReason::NoCharcoal));
        }
        let unit = organic.scaled(1.0 / organic_kg);
        // One representative heat of the cement copper's composition.
        let charge_unit = held.scaled(f.heat_kg / held_kg);
        let heat = run_heat(f, &charge_unit, &unit, e)?;
        let charcoal_need_kg = heat.reductant_kg * k * charcoal_kg / organic_kg;
        let charcoal_plan = self.plan_item(at.road, at.region, CHARCOAL, charcoal_need_kg, pos)?;
        if charcoal_plan.kg + 1e-9 < charcoal_need_kg {
            return Ok(Err(WorksReason::NoCharcoal));
        }
        // The coal for the hearth's heat.
        let Some((combustion, reach)) =
            self.fuel_supply(KilnFuel::Coal, at.road, at.region, pos)?
        else {
            return Ok(Err(WorksReason::NoFuel));
        };
        let coal_need_kg = heat.heat_j * k / combustion;
        if coal_need_kg > reach + 1e-9 {
            return Ok(Err(WorksReason::NoFuel));
        }
        let coal_plan = self.fuel_take(KilnFuel::Coal, coal_need_kg, at.road, at.region, pos)?;
        let freight = charge_value(plan.freight + charcoal_plan.freight + coal_plan.freight())?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        // Take what the day uses.
        let cement = self
            .store_take_parts(CEMENT_COPPER, &plan.parts)?
            .ok_or_else(|| error("fire refinery charge"))?;
        let charge_kg = lot_kg(&cement)?;
        let charcoal_lot = self
            .store_take_parts(CHARCOAL, &charcoal_plan.parts)?
            .ok_or_else(|| error("fire refinery charcoal"))?;
        let coal = if coal_need_kg > 0.0 {
            self.take_fuel(&coal_plan)?
        } else {
            None
        };
        // The charcoal's ash goes to the land; its organic matter was the poling.
        let organic_taken = lot_kg(&without_ash(&charcoal_lot))?;
        let used_organic_share = if organic_taken > 0.0 {
            heat.reductant_kg * k / organic_taken
        } else {
            0.0
        };
        let ash = ash_of(&charcoal_lot, ash_record(KilnFuel::Charcoal));
        self.release_lot(
            works.id,
            "fire-refinery-charcoal-ash",
            ReleaseTo::Land,
            pos,
            ash,
            day,
        )?;
        // Charcoal not poled (rounding of the plan) is put back.
        let spare = without_ash(&charcoal_lot).scaled((1.0 - used_organic_share).max(0.0));
        if lot_kg(&spare).unwrap_or(0.0) > 0.0 {
            self.store_add_at(CHARCOAL, spare, Some(pos))?;
        }

        // Scale the representative heat to the day's charge and check the balance.
        let anode = heat.anode.scaled(k);
        let slag = heat.slag.scaled(k);
        let mut gas = BTreeMap::new();
        add_into(&mut gas, &heat.gas, k);
        let air_o = heat.air_o_mol * k;
        let used = without_ash(&charcoal_lot).scaled(used_organic_share);
        let mut into = cement.element_mol(e).map_err(error)?;
        add_into(&mut into, &used.element_mol(e).map_err(error)?, 1.0);
        add_into(&mut into, &BTreeMap::from([("O".to_owned(), air_o)]), 1.0);
        let mut out = anode.element_mol(e).map_err(error)?;
        add_into(&mut out, &slag.element_mol(e).map_err(error)?, 1.0);
        add_into(&mut out, &gas_elements(&gas)?, 1.0);
        if !close(&into, &out) {
            return Err(error(format!(
                "fire refinery balance: in {into:?} out {out:?}"
            )));
        }
        self.works_account
            .inputs
            .add_elements(&BTreeMap::from([("O".to_owned(), air_o)]));
        self.emit_flue(
            works,
            "fire-refinery-gas",
            kilns::gas_list(&gas)?,
            day,
            emissions,
        )?;
        let coal_kg = match coal {
            Some(c) => {
                let kg = lot_kg(&c)?;
                self.burn_fuel(works, KilnFuel::Coal, &c, day, emissions)?;
                kg
            }
            None => 0.0,
        };
        let anode_kg = lot_kg(&anode)?;
        let slag_kg = lot_kg(&slag)?;
        let record = FireRefineryRecord {
            charge_kg,
            copper_in_charge_kg: element_kg(&cement, "Cu", e)?,
            anode_kg,
            copper_in_anode_kg: element_kg(&anode, "Cu", e)?,
            slag_kg,
            copper_in_slag_kg: element_kg(&slag, "Cu", e)?,
            charcoal_kg: charcoal_lot_kg(&charcoal_lot)?,
            coal_kg,
            heats: k,
        };
        self.store_add_at(ANODE_COPPER, anode, Some(pos))?;
        self.release_lot(
            works.id,
            "fire-refinery-slag",
            ReleaseTo::Land,
            pos,
            slag,
            day,
        )?;
        let mut out = WorksRecord::empty(day);
        out.input_kg = charge_kg;
        if anode_kg > 0.0 {
            out.outputs_kg.insert(ANODE_COPPER.into(), anode_kg);
        }
        out.fire_refinery = Some(record);
        Ok(Ok((out, freight)))
    }
}

fn charcoal_lot_kg(lot: &Lot) -> Result<f64> {
    lot_kg(lot)
}

/// The cell's current for `kg` of copper dissolved in a day, A.
fn current_for(kg: f64, e: &ElementTable) -> Result<f64> {
    Ok(kg / core(Sp::Cu.kg_per_mol(e))? * 2.0 * FARADAY_C_PER_MOL / 86_400.0)
}

impl RegionalIndustry {
    /// Anode copper or blister in the warehouse and a power house with something to give.
    pub(super) fn electrolytic_ready(
        &self,
        works: &Works,
        region: &Region,
        pool: &PowerPool,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let Some(state) = &works.electrolytic else {
            return Err(error("electrolytic refinery without state"));
        };
        // A refinery set to buy blister may start with an empty warehouse (the day's purchase
        // is refused there when no road reaches the city).
        if !state.buy_blister
            && self.works_item_kg(ANODE_COPPER)? + self.works_item_kg(BLISTER_COPPER)? <= 0.0
        {
            return Ok(Err(WorksReason::NoAnodeCopper));
        }
        if pool
            .plan(terrain_cell(region, works.position)?, 1.0, 24.0)?
            .hours
            <= 0.0
        {
            return Ok(Err(WorksReason::NoPower));
        }
        Ok(Ok(()))
    }

    /// One working day of an electrolytic refinery (see the module notes). The returned
    /// freight includes the power houses' fuel.
    pub(super) fn electrolytic_day(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
        pool: &mut PowerPool,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let s = &settings.electrolytic_refinery;
        let p = core(refining_params())?;
        let pos = works.position;
        let cell_at = terrain_cell(at.region, pos)?;
        let state = works
            .electrolytic
            .clone()
            .ok_or_else(|| error("electrolytic refinery without state"))?;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let area = f64::from(state.tanks) * p.works.tank_area_m2;
        // The current that dissolves the works' rate; the anode held may be less.
        let current = current_for(rate_kg, e)?;
        let held_kg = self.works_item_kg(ANODE_COPPER)? + self.works_item_kg(BLISTER_COPPER)?;
        // The blister the works buys for what the warehouse lacks (delivered from the city).
        let terms = crate::BlisterTerms::bundled()?;
        let city_rate = if state.buy_blister {
            at.road.per_kg(at.region, at.road.city, pos)?
        } else {
            None
        };
        let buy_kg = match city_rate {
            Some(_) => ((rate_kg * s.anode_margin - held_kg).max(0.0)).min(terms.daily_cap_kg),
            None => 0.0,
        };
        let want_kg = (rate_kg * s.anode_margin).min(held_kg + buy_kg);
        if want_kg <= 0.0 {
            return Ok(Err(WorksReason::NoAnodeCopper));
        }
        let bought = if buy_kg > 0.0 {
            Some(core(cr_lots::crude_anode(
                chemifacta_core::electro::copper_refining::AnodeGradeName::Blister,
                buy_kg,
                e,
            ))?)
        } else {
            None
        };
        let mut hours = 24.0 * (want_kg / (rate_kg * s.anode_margin)).min(1.0);
        let mut limit = (hours < 24.0 - 1e-9).then_some(ElectrolyticLimit::Anode);
        // The anode: the fire-refined copper first, then the bought blister.
        let mut parts: Vec<(&str, ItemPlan)> = Vec::new();
        let mut left = (want_kg - buy_kg).max(0.0);
        for item in [ANODE_COPPER, BLISTER_COPPER] {
            if left <= 0.0 {
                break;
            }
            let plan = self.plan_item(at.road, at.region, item, left, pos)?;
            left -= plan.kg;
            if plan.kg > 0.0 {
                parts.push((item, plan));
            }
        }
        // The bath, its day's cell. A trial cell gives the voltage the power house is asked.
        let make_cell = |anode: &Lot| -> Result<RefiningCell> {
            core(RefiningCell::new(
                anode,
                &state.starter,
                &state.bath,
                area,
                p.works.gap_m,
                p.works.temperature_k,
                e,
            ))
        };
        let mut anode_lot: Option<Lot> = None;
        for (item, plan) in &parts {
            let lot = self
                .dry_store_take(item, plan.kg)?
                .ok_or_else(|| error("electrolytic refinery anode"))?;
            anode_lot = Some(match anode_lot {
                Some(l) => l.merged(&lot).map_err(error)?,
                None => lot,
            });
        }
        let anode_lot = match (anode_lot, &bought) {
            (Some(l), Some(b)) => l.merged(b).map_err(error)?,
            (Some(l), None) => l,
            (None, Some(b)) => b.clone(),
            (None, None) => return Err(error("electrolytic refinery anode")),
        };
        // Anode plates must be crude copper of the cell's species (the fire refinery's anodes
        // and the merchant's blister are).
        let mut trial = make_cell(&anode_lot)?;
        let first = core(trial.run(current, hours * 3600.0, p.works.temperature_k, e))?;
        let voltage = 0.5 * (first.start_voltage.terminal_v + first.end_voltage.terminal_v);
        let kw = current * voltage / 1000.0;
        let power = pool.plan(cell_at, kw, hours)?;
        if power.hours + 1e-9 < hours {
            hours = power.hours;
            limit = Some(ElectrolyticLimit::Power);
        }
        if hours <= 0.05 {
            return Ok(Err(WorksReason::NoPower));
        }
        // The power houses' fuel (the works' own river water for the make-up is drawn below).
        let mut need: BTreeMap<KilnFuel, f64> = BTreeMap::new();
        let mut fuels = BTreeMap::new();
        let mut run_parts = Vec::new();
        for part in &power.parts {
            let supply = &pool.supplies[part.index];
            let mut kg = 0.0;
            if part.steam_kg > 0.0 {
                let fuel = supply.fuel;
                let Some((combustion, _)) =
                    self.cached_fuel(&mut fuels, fuel, at.road, at.region, pos)?
                else {
                    return Ok(Err(WorksReason::NoPower));
                };
                kg = Self::steam_fuel_kg(part.steam_kg, combustion)?;
                *need.entry(fuel).or_default() += kg;
            }
            run_parts.push((*part, kg));
        }
        let mut freight = parts.iter().map(|(_, plan)| plan.freight).sum::<f64>();
        let (blister_silver, blister_kg) = match (&bought, city_rate) {
            (Some(b), Some(rate)) => {
                let kg = lot_kg(b)?;
                freight += kg * rate;
                let silver = element_kg(b, "Ag", e)?;
                let gold = element_kg(b, "Au", e)?;
                let copper = element_kg(b, "Cu", e)?;
                (
                    charge_value(terms.price(1.0, copper / kg, silver / kg, gold / kg) * kg)?,
                    kg,
                )
            }
            _ => (0, 0.0),
        };
        for (fuel, kg) in &need {
            let reach = fuels
                .get(fuel)
                .copied()
                .flatten()
                .map_or(0.0, |(_, reach)| reach);
            if *kg > reach + 1e-6 {
                return Ok(Err(WorksReason::NoPower));
            }
            if *kg > 0.0 {
                freight += self
                    .fuel_take(*fuel, *kg, at.road, at.region, pos)?
                    .freight();
            }
        }
        if charge_value(freight)?.saturating_add(blister_silver) > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let node = self.water_node_at_works(pos)?;
        if !self.day_water_fits(pool, &run_parts, (node, 0))? {
            return Ok(Err(WorksReason::NoPower));
        }

        // The anode leaves the warehouse (it was found; its copper is already in the account).
        let mut taken: Option<Lot> = None;
        for (item, plan) in &parts {
            let lot = self
                .store_take_parts(item, &plan.parts)?
                .ok_or_else(|| error("electrolytic refinery anode"))?;
            taken = Some(match taken {
                Some(l) => l.merged(&lot).map_err(error)?,
                None => lot,
            });
        }
        let taken = match (taken, bought) {
            (Some(l), Some(b)) => {
                self.works_account.inputs.add_lot(&b)?;
                l.merged(&b).map_err(error)?
            }
            (Some(l), None) => l,
            (None, Some(b)) => {
                self.works_account.inputs.add_lot(&b)?;
                b
            }
            (None, None) => return Err(error("electrolytic refinery anode")),
        };
        let anode_kg = lot_kg(&taken)?;
        let mut cell = make_cell(&taken)?;
        let report = core(cell.run(current, hours * 3600.0, p.works.temperature_k, e))?;
        let run_hours = report.run_s / 3600.0;
        let voltage_mean = 0.5 * (report.start_voltage.terminal_v + report.end_voltage.terminal_v);
        let kwh = current * voltage_mean * run_hours / 1000.0;

        // The power houses.
        for (part, fuel_kg) in &run_parts {
            self.run_supply(pool, part, *fuel_kg, at.road, at.region)?;
        }

        // The cell's products: the cathode's gain, the slime, the anode left, the bath.
        let mut cathode = cell.cathode.clone();
        let starter_cu = core(Inv::from_lot(&state.starter))?.get(Sp::Cu);
        cathode
            .take(Sp::Cu, starter_cu)
            .map_err(|_| error("cathode"))?;
        let refined = cathode.lot(REFINED_MATERIAL, "");
        let slime = cell.slime.lot(SLIME, "");
        let anode_left = cell.anode.lot(CRUDE_ANODE, "");
        let bath_after = cell.bath.lot(core_bath(), "");
        let bath_before_cu = core(Inv::from_lot(&state.bath))?.get(Sp::Cu2Plus);
        let bath_after_cu = core(Inv::from_lot(&bath_after))?.get(Sp::Cu2Plus);
        // The hydrogen at the cathode and the oxygen the bath took from the air: the cell's
        // own element change (its elements are those of the lots before and after).
        let mut before = taken.element_mol(e).map_err(error)?;
        add_into(&mut before, &state.bath.element_mol(e).map_err(error)?, 1.0);
        add_into(
            &mut before,
            &state.starter.element_mol(e).map_err(error)?,
            1.0,
        );
        let mut after = refined.element_mol(e).map_err(error)?;
        for l in [&slime, &anode_left, &bath_after] {
            add_into(&mut after, &l.element_mol(e).map_err(error)?, 1.0);
        }
        add_into(
            &mut after,
            &state.starter.element_mol(e).map_err(error)?,
            1.0,
        );
        let (mut gas, mut air_in) = (BTreeMap::new(), BTreeMap::new());
        for el in ["H", "O"] {
            let (b, a) = (
                before.get(el).copied().unwrap_or(0.0),
                after.get(el).copied().unwrap_or(0.0),
            );
            let d = b - a;
            let small = 1e-9 * b.max(a).max(1.0);
            // A loss of H leaves as hydrogen at the cathode; a gain of O comes from the air.
            if d.abs() <= small {
                continue;
            }
            if el == "H" && d > 0.0 {
                gas.insert("H2".to_owned(), d / 2.0);
            } else if el == "O" && d < 0.0 {
                air_in.insert("O".to_owned(), -d);
            } else {
                return Err(error("electrolytic refinery element change"));
            }
        }
        // The bleed keeps the bath's copper where it was.
        let surplus = (bath_after_cu - bath_before_cu).max(0.0);
        let share = core(bleed_fraction_for_copper(&bath_after, surplus))?;
        let (stays, bleed) = core(bleed_bath(&bath_after, share, e))?;
        // The make-up: the warehouse's acid first, the river's water for the rest.
        let target = &state.bath;
        let make = core(make_up_to(&stays, target))?;
        let acid_need_kg = make.sulfuric_acid_mol * core(Sp::SulfuricAcid.kg_per_mol(e))?;
        let acid_plan = self.plan_acid_draw(acid_need_kg, at.road, at.region, pos)?;
        let (mut acid_mol, mut acid_water_mol, mut acid_kg) = (0.0, 0.0, 0.0);
        if acid_plan.h2so4_kg > 0.0 && acid_need_kg > 0.0 {
            let stock = self.take_acid_draw(&acid_plan)?;
            let acid_lot = acid_lot_from_stock(&stock)?;
            self.works_account.inputs.add_lot(&acid_lot)?;
            let mut rest = Vec::new();
            for c in &acid_lot.components {
                match c {
                    Component::Chemical { formula, mol, .. } if formula == "H2SO4" => {
                        acid_mol += *mol;
                    }
                    Component::Chemical { formula, mol, .. } if formula == "H2O" => {
                        acid_water_mol += *mol;
                    }
                    other => rest.push(other.clone()),
                }
            }
            acid_kg = acid_mol * core(Sp::SulfuricAcid.kg_per_mol(e))?;
            self.release_waste(
                works,
                "refinery-acid-impurities",
                Lot::new(&acid_lot.material, &acid_lot.origin, rest),
                day,
            )?;
        }
        // The bath wants the acid's own water, and the river's for the rest.
        let water_kg_per_mol = core(Sp::Water.kg_per_mol(e))?;
        let river_mol = (make.water_mol - acid_water_mol).max(0.0);
        let mut river_kg = 0.0;
        let river_have = self
            .environment
            .water_node_stock(node)
            .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
        let wanted = river_mol * water_kg_per_mol;
        if wanted > 0.0 && wanted + 1.0 <= river_have {
            let liters = wanted.ceil().max(1.0) as u64;
            let parcel = self.environment.extract_water(node, liters)?;
            self.works_account.inputs.add_stock(&parcel)?;
            let used_ug = ((wanted * 1e9).round() as u128).min(parcel.water_mass().0);
            let mut back = parcel;
            let used = Stock::new([(Chemical::new("H2O", Phase::Liquid)?, Micrograms(used_ug))])?;
            super::super::subtract(&mut back, &used)?;
            self.emit_water(works, node, "refinery-water-return", back, day, emissions)?;
            river_kg = used_ug as f64 / 1e9;
        }
        let river_added_mol = river_kg / water_kg_per_mol;
        let made = core(add_to_bath(
            &stays,
            acid_mol,
            acid_water_mol + river_added_mol,
            e,
        ))?;

        // The air the bath and the plates took, and the hydrogen at the cathode.
        self.works_account.inputs.add_elements(&air_in);
        if !gas.is_empty() {
            self.emit_flue(
                works,
                "refinery-cathode-gas",
                kilns::gas_list(&gas)?,
                day,
                emissions,
            )?;
        }
        // The mother liquor goes to the river with the works' other liquor.
        let liquor_kg = lot_kg(&bleed.mother_liquor)?;
        if liquor_kg > 0.0 {
            let liquor_stock = chemical_stock(&bleed.mother_liquor)?;
            self.works_account.emitted.add_stock(&liquor_stock)?;
            self.works_pending.push(PendingRelease {
                works: works.id,
                port: "refinery-mother-liquor".into(),
                position: pos,
                stock: liquor_stock,
            });
        }
        let refined_kg = lot_kg(&refined)?;
        let copper_in_refined = element_kg(&refined, "Cu", e)?;
        let slime_kg = lot_kg(&slime)?;
        let anode_returned_kg = lot_kg(&anode_left)?;
        let (blue_kg, ni_kg) = (lot_kg(&bleed.bluestone)?, lot_kg(&bleed.nickel_vitriol)?);
        self.store_add_at(REFINED_COPPER, refined, Some(pos))?;
        self.store_add_at(ANODE_SLIME, slime, Some(pos))?;
        self.store_add_at(ANODE_COPPER, anode_left, Some(pos))?;
        self.store_add_at(BLUESTONE, bleed.bluestone, Some(pos))?;
        self.store_add_at(NICKEL_VITRIOL, bleed.nickel_vitriol, Some(pos))?;
        works.electrolytic = Some(ElectrolyticState {
            tanks: state.tanks,
            bath: made,
            starter: state.starter,
            buy_blister: state.buy_blister,
        });

        let mut out = WorksRecord::empty(day);
        out.input_kg = anode_kg;
        for (item, kg) in [
            (REFINED_COPPER, refined_kg),
            (ANODE_SLIME, slime_kg),
            (BLUESTONE, blue_kg),
            (NICKEL_VITRIOL, ni_kg),
        ] {
            if kg > 0.0 {
                out.outputs_kg.insert(item.into(), kg);
            }
        }
        out.electrolytic = Some(ElectrolyticRecord {
            tanks: state.tanks,
            hours: run_hours,
            current_a: current,
            voltage_v: voltage_mean,
            kwh,
            power_kw: kw,
            anode_kg,
            anode_returned_kg,
            refined_kg,
            copper_in_refined_kg: copper_in_refined,
            copper_efficiency: report.cathode_copper_efficiency,
            slime_kg,
            bleed_share: share,
            bluestone_kg: blue_kg,
            nickel_vitriol_kg: ni_kg,
            mother_liquor_kg: liquor_kg,
            acid_kg,
            water_kg: river_kg,
            blister_kg,
            blister_silver,
            limit: if run_hours >= 24.0 - 1e-6 {
                None
            } else {
                limit
            },
        });
        Ok(Ok((out, charge_value(freight)?)))
    }
}

fn core_bath() -> &'static str {
    chemifacta_core::electro::copper_refining::species::BATH
}

impl RegionalIndustry {
    /// ELEC3d: the warehouse's anode slime for the merchant: (kg, silver kg, gold kg) held.
    pub fn anode_slime_held(&self) -> Result<(f64, f64, f64)> {
        let Some(lot) = self.works_store.get(ANODE_SLIME) else {
            return Ok((0.0, 0.0, 0.0));
        };
        let e = elements()?;
        Ok((
            lot_kg(lot)?,
            element_kg(lot, "Ag", e)?,
            element_kg(lot, "Au", e)?,
        ))
    }

    /// ELEC3d: `kg` (or all that is held, if less) of the warehouse's anode slime leaves into
    /// `works_account.sold`.
    pub fn take_anode_slime_for_sale(&mut self, kg: f64) -> Result<Lot> {
        let lot = self
            .store_take(ANODE_SLIME, kg)?
            .ok_or_else(|| refusal(WorksRefusal::NoAnodeSlime))?;
        if !self.works_store.contains_key(ANODE_SLIME) {
            self.works_places.remove(ANODE_SLIME);
        }
        self.works_account.sold.add_lot(&lot)?;
        Ok(lot)
    }
}

/// What a day of one tank makes of an anode of a grade, per kg of refined copper (the location
/// comparison's reference day; the same cell and conditions as the works').
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectrolyticReference {
    /// kg of anode copper one tank dissolves in a day at the works' current density.
    pub tank_kg_per_day: f64,
    pub voltage_v: f64,
    /// Direct current, kWh per kg of refined copper.
    pub kwh_per_kg: f64,
    pub anode_kg_per_kg: f64,
    pub slime_kg_per_kg: f64,
    /// Silver and gold that fall to the slime, kg per kg of refined copper.
    pub silver_kg_per_kg: f64,
    pub gold_kg_per_kg: f64,
    /// Mass fractions of copper, silver and gold in the anode of the grade.
    pub anode_copper: f64,
    pub anode_silver: f64,
    pub anode_gold: f64,
}

/// The reference day of one tank on an anode of `grade`.
pub fn electrolytic_reference(
    grade: chemifacta_core::electro::copper_refining::AnodeGradeName,
) -> Result<ElectrolyticReference> {
    let e = elements()?;
    let p = core(refining_params())?;
    let tank_kg = tank_kg_per_day(e)?;
    let anode_kg = tank_kg * 1.05;
    let anode = core(cr_lots::crude_anode(grade, anode_kg, e))?;
    let state = ElectrolyticState::new((tank_kg * 1000.0).round() as u64)?;
    let mut cell = core(RefiningCell::new(
        &anode,
        &state.starter,
        &state.bath,
        p.works.tank_area_m2,
        p.works.gap_m,
        p.works.temperature_k,
        e,
    ))?;
    let current = p.works.current_density_a_per_m2 * p.works.tank_area_m2;
    let report = core(cell.run(current, 86_400.0, p.works.temperature_k, e))?;
    let mut cathode = cell.cathode.clone();
    let starter_cu = core(Inv::from_lot(&state.starter))?.get(Sp::Cu);
    cathode
        .take(Sp::Cu, starter_cu)
        .map_err(|_| error("cathode"))?;
    let refined = cathode.lot(REFINED_MATERIAL, "");
    let slime = cell.slime.lot(SLIME, "");
    let refined_kg = lot_kg(&refined)?;
    let voltage = 0.5 * (report.start_voltage.terminal_v + report.end_voltage.terminal_v);
    let kg = lot_kg(&anode)?;
    Ok(ElectrolyticReference {
        tank_kg_per_day: tank_kg,
        voltage_v: voltage,
        kwh_per_kg: current * voltage * report.run_s / 3600.0 / 1000.0 / refined_kg,
        anode_kg_per_kg: anode_kg / refined_kg,
        slime_kg_per_kg: lot_kg(&slime)? / refined_kg,
        silver_kg_per_kg: element_kg(&slime, "Ag", e)? / refined_kg,
        gold_kg_per_kg: element_kg(&slime, "Au", e)? / refined_kg,
        anode_copper: element_kg(&anode, "Cu", e)? / kg,
        anode_silver: element_kg(&anode, "Ag", e)? / kg,
        anode_gold: element_kg(&anode, "Au", e)? / kg,
    })
}
