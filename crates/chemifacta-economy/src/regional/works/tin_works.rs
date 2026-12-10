//! MET5 (docs/process/MET5.md): the tin smelter, the bronze foundry and the tinplate works.
//!
//! **Tin smelter**: each working day it takes the day's lode ore from the warehouse's mine
//! lots, stamps and washes it (the tailings go to land), calcines the concentrate (arsenic
//! trioxide and sulfur dioxide go up the stack), smelts it with the dross kept from the day
//! before in reverberatory furnaces, smelts the rich slag again with scrap iron and lime from
//! the merchants, and liquates and boils the metal (`chemifacta_core::metallurgy::tin`). The
//! tin goes to the warehouse, the dross is kept, the last slag goes to land.
//!
//! **Bronze foundry**: tin and refined copper from the warehouse (copper it lacks from the
//! merchants), melted in crucibles to gunmetal.
//!
//! **Tinplate works**: black plate, sulfuric acid and tallow from the merchants, tin from the
//! warehouse; the spent pickle goes to the river.
//!
//! The coal is the printed practice (the tin furnaces) or a provisional figure, not a heat
//! balance; a day without all of it does not start. [simplification] Dust, tin fume, broken
//! crucibles and the tallow burnt on the pots are not tracked as materials.

use super::*;
use chemifacta_core::metallurgy::tin::{
    self, BronzeSettings, TinAmounts, TinCalcineSettings, TinRefineSettings, TinSmeltSettings,
    TinThermo, TinValues, TinplateSettings,
};
use std::sync::OnceLock;

/// A rest of a warehouse item or of a purchase too small to move, kg.
const TRACE_KG: f64 = 1e-9;

/// data/economy/works.toml `[tin_smelter]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinSmelterSettings {
    /// Share of the ore's cassiterite the stamps and washing keep, and the concentrate's SnO2.
    pub dressing_recovery: f64,
    pub concentrate_sno2: f64,
    pub calcine_k: f64,
    pub air_ratio: f64,
    pub calcine_hold_s: f64,
    pub smelt_k: f64,
    pub smelt_hold_s: f64,
    pub refine_k: f64,
    pub refine_hold_s: f64,
    /// Coal per kg of concentrate: the reducing anthracite and the furnaces' fire.
    pub reducing_coal_kg_per_kg_concentrate: f64,
    pub heating_coal_kg_per_kg_concentrate: f64,
    /// The slag furnace: scrap iron per kg of the first metal, lime and coal per kg of slag.
    pub scrap_iron_kg_per_kg_metal: f64,
    pub lime_kg_per_kg_slag: f64,
    pub slag_coal_kg_per_kg_slag: f64,
    pub scrap_iron_silver_per_kg: f64,
    pub lime_silver_per_kg: f64,
}

/// data/economy/works.toml `[bronze_foundry]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BronzeFoundrySettings {
    /// Tin mass share of the charge.
    pub tin_share: f64,
    pub melt_k: f64,
    pub hold_s: f64,
    pub coal_kg_per_kg_charge: f64,
}

/// data/economy/works.toml `[tinplate]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinplateWorksSettings {
    pub bath_k: f64,
    pub hold_s: f64,
    /// Per kg of black plate.
    pub acid_kg_per_kg_plate: f64,
    pub water_kg_per_kg_plate: f64,
    pub tallow_kg_per_kg_plate: f64,
    pub coal_kg_per_kg_plate: f64,
    pub plate_silver_per_kg: f64,
    pub acid_silver_per_kg: f64,
    pub tallow_silver_per_kg: f64,
}

fn share(x: f64) -> bool {
    x.is_finite() && (0.0..=1.0).contains(&x)
}

fn ratio(x: f64) -> bool {
    x.is_finite() && (0.0..=5.0).contains(&x)
}

fn price(x: f64) -> bool {
    x.is_finite() && (0.0..=1000.0).contains(&x)
}

impl TinSmelterSettings {
    fn calcine(&self) -> TinCalcineSettings {
        TinCalcineSettings {
            furnace_k: self.calcine_k,
            air_ratio: self.air_ratio,
            hold_s: self.calcine_hold_s,
        }
    }

    fn smelt(&self) -> TinSmeltSettings {
        TinSmeltSettings {
            furnace_k: self.smelt_k,
            hold_s: self.smelt_hold_s,
        }
    }

    fn refine(&self) -> TinRefineSettings {
        TinRefineSettings {
            bath_k: self.refine_k,
            hold_s: self.refine_hold_s,
        }
    }

    pub(super) fn validate(&self) -> Result<()> {
        let v = values()?;
        let inside = |k: f64, lo: f64, hi: f64| (lo..=hi).contains(&k);
        if !(share(self.dressing_recovery)
            && share(self.concentrate_sno2)
            && self.concentrate_sno2 > 0.0
            && inside(self.calcine_k, v.calcine.min_k, v.calcine.max_k)
            && inside(self.air_ratio, 0.0, v.calcine.air_ratio_max)
            && inside(self.smelt_k, v.smelt.min_k, v.smelt.max_k)
            && inside(self.refine_k, v.refine.min_k, v.refine.max_k)
            && self.calcine().seconds().is_ok()
            && self.smelt().seconds().is_ok()
            && self.refine().seconds().is_ok()
            && ratio(self.reducing_coal_kg_per_kg_concentrate)
            && self.reducing_coal_kg_per_kg_concentrate > 0.0
            && ratio(self.heating_coal_kg_per_kg_concentrate)
            && ratio(self.scrap_iron_kg_per_kg_metal)
            && ratio(self.lime_kg_per_kg_slag)
            && ratio(self.slag_coal_kg_per_kg_slag)
            && price(self.scrap_iron_silver_per_kg)
            && price(self.lime_silver_per_kg))
        {
            return Err(error("invalid tin smelter settings"));
        }
        Ok(())
    }
}

impl BronzeFoundrySettings {
    fn cast(&self) -> BronzeSettings {
        BronzeSettings {
            melt_k: self.melt_k,
            hold_s: self.hold_s,
        }
    }

    pub(super) fn validate(&self) -> Result<()> {
        let v = values()?;
        if !(self.tin_share > 0.0
            && self.tin_share <= v.bronze.tin_max
            && (v.bronze.min_k..=v.bronze.max_k).contains(&self.melt_k)
            && self.cast().seconds().is_ok()
            && ratio(self.coal_kg_per_kg_charge))
        {
            return Err(error("invalid bronze foundry settings"));
        }
        Ok(())
    }
}

impl TinplateWorksSettings {
    fn dip(&self) -> TinplateSettings {
        TinplateSettings {
            bath_k: self.bath_k,
            hold_s: self.hold_s,
        }
    }

    pub(super) fn validate(&self) -> Result<()> {
        let v = values()?;
        if !((v.tinplate.min_k..=v.tinplate.max_k).contains(&self.bath_k)
            && self.dip().seconds().is_ok()
            && ratio(self.acid_kg_per_kg_plate)
            && self.acid_kg_per_kg_plate > 0.0
            && ratio(self.water_kg_per_kg_plate)
            && ratio(self.tallow_kg_per_kg_plate)
            && ratio(self.coal_kg_per_kg_plate)
            && price(self.plate_silver_per_kg)
            && price(self.acid_silver_per_kg)
            && price(self.tallow_silver_per_kg))
        {
            return Err(error("invalid tinplate works settings"));
        }
        Ok(())
    }
}

/// What a tin smelter made on its last working day (kg).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinSmelterRecord {
    pub ore_kg: f64,
    pub concentrate_kg: f64,
    pub tailings_kg: f64,
    /// Tin in the day's ore and in the dross charged again.
    pub tin_in_kg: f64,
    pub tin_kg: f64,
    pub dross_charged_kg: f64,
    pub dross_kg: f64,
    pub slag_kg: f64,
    pub slag_tin_kg: f64,
    /// Arsenic trioxide fume to the air, and sulfur dioxide.
    pub arsenic_fume_kg: f64,
    pub so2_kg: f64,
    pub co_kg: f64,
    pub reducing_coal_kg: f64,
    pub heating_coal_kg: f64,
    pub scrap_iron_kg: f64,
    pub lime_kg: f64,
    /// The merchants' scrap iron and lime.
    pub merchant_silver: u64,
    pub unmodelled: Vec<String>,
}

/// What a bronze foundry cast on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BronzeFoundryRecord {
    pub tin_kg: f64,
    pub copper_own_kg: f64,
    pub copper_bought_kg: f64,
    pub copper_silver: u64,
    pub bronze_kg: f64,
    pub skimmings_kg: f64,
    pub tin_fraction: f64,
    pub coal_kg: f64,
    pub unmodelled: Vec<String>,
}

/// What a tinplate works made on its last working day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinplateRecord {
    pub plate_kg: f64,
    pub tin_kg: f64,
    pub tinplate_kg: f64,
    pub liquor_kg: f64,
    pub coal_kg: f64,
    /// Black plate, acid and tallow from the merchants.
    pub merchant_silver: u64,
    pub unmodelled: Vec<String>,
}

fn thermo() -> Result<&'static TinThermo> {
    static T: OnceLock<std::result::Result<TinThermo, String>> = OnceLock::new();
    T.get_or_init(|| TinThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn values() -> Result<&'static TinValues> {
    static V: OnceLock<std::result::Result<TinValues, String>> = OnceLock::new();
    V.get_or_init(|| TinValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

fn kg_per_mol(formula: &str) -> Result<f64> {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, elements()?)
        .map_err(error)
}

/// The concentrate and tailings of an ore lot [simplification]: the washing keeps
/// `recovery` of the cassiterite, and the rest of the concentrate (up to its SnO2 share) is
/// the other minerals in the proportion the ore holds them.
fn dress(ore: &Lot, recovery: f64, concentrate_sno2: f64) -> Result<(Lot, Lot)> {
    let e = elements()?;
    let is_tin =
        |c: &Component| matches!(c, Component::Chemical { formula, .. } if formula == "SnO2");
    let part = |c: &Component| -> Result<f64> {
        Lot::new("", "", vec![c.clone()]).mass_kg(e).map_err(error)
    };
    let (mut tin_kg, mut other_kg) = (0.0, 0.0);
    for c in &ore.components {
        if is_tin(c) {
            tin_kg += part(c)?;
        } else {
            other_kg += part(c)?;
        }
    }
    let kept_tin = recovery * tin_kg;
    let kept_other = (kept_tin * (1.0 - concentrate_sno2) / concentrate_sno2).min(other_kg);
    let other_share = if other_kg > 0.0 {
        kept_other / other_kg
    } else {
        0.0
    };
    let mut concentrate = Vec::new();
    let mut tailings = Vec::new();
    for c in &ore.components {
        let f = if is_tin(c) { recovery } else { other_share };
        let whole = Lot::new("", "", vec![c.clone()]);
        if f > 0.0 {
            concentrate.extend(whole.scaled(f).components);
        }
        if f < 1.0 {
            tailings.extend(whole.scaled(1.0 - f).components);
        }
    }
    let lot = |components| {
        let mut l = ore.clone();
        l.components = components;
        l
    };
    Ok((lot(concentrate), lot(tailings)))
}

/// A chemical bought from the merchants.
fn bought(record: &str, formula: &str, phase: &str, kg: f64) -> Result<Component> {
    Ok(Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol: kg / kg_per_mol(formula)?,
    })
}

/// The chemistry of a tin smelter's day, before anything leaves the warehouse.
struct TinRun {
    tailings: Lot,
    concentrate_kg: f64,
    calcined: Option<tin::TinCalcineResult>,
    smelt: tin::TinSmeltResult,
    slag: Option<tin::TinSmeltResult>,
    refine: tin::TinRefineResult,
    scrap_kg: f64,
    lime_kg: f64,
    slag_coal_kg: f64,
}

#[allow(clippy::too_many_arguments)]
fn tin_run(
    ore: &Lot,
    dross: Option<&Lot>,
    fuel: &dyn Fn(f64) -> Result<Lot>,
    merchants: bool,
    s: &TinSmelterSettings,
) -> Result<TinRun> {
    let e = elements()?;
    let (v, t) = (values()?, thermo()?);
    let (concentrate, tailings) = dress(ore, s.dressing_recovery, s.concentrate_sno2)?;
    let concentrate_kg = lot_kg(&concentrate)?;
    let arsenic = TinAmounts::of_lot(&concentrate).map_err(error)?.0.feass > 0.0;
    let calcined = if arsenic {
        Some(tin::calcine(&concentrate, &s.calcine(), v, t, e).map_err(error)?)
    } else {
        None
    };
    let mut charge = match &calcined {
        Some(c) => c.product_lot("tin-smelter"),
        None => concentrate,
    };
    if let Some(d) = dross {
        let mut d = d.clone();
        d.material.clone_from(&charge.material);
        charge = charge.merged(&d).map_err(error)?;
    }
    let reducing = fuel(concentrate_kg * s.reducing_coal_kg_per_kg_concentrate)?;
    let smelt = tin::smelt(&charge, &reducing, &s.smelt(), v, t, e).map_err(error)?;
    let slag_lot = smelt.slag_lot("tin-smelter");
    let slag_kg = lot_kg(&slag_lot)?;
    let (mut scrap_kg, mut lime_kg, mut slag_coal_kg) = (0.0, 0.0, 0.0);
    let slag = if smelt.slag.sno2 > 0.0 {
        if merchants {
            scrap_kg = lot_kg(&smelt.metal_lot("tin-smelter"))? * s.scrap_iron_kg_per_kg_metal;
            lime_kg = slag_kg * s.lime_kg_per_kg_slag;
        }
        slag_coal_kg = slag_kg * s.slag_coal_kg_per_kg_slag;
        let scrap = Lot::new(
            tin::BLACK_PLATE_RECORD,
            "merchant",
            if scrap_kg > 0.0 {
                vec![bought("substance.iron", "Fe", "s", scrap_kg)?]
            } else {
                Vec::new()
            },
        );
        let lime = if lime_kg > 0.0 {
            Some(Lot::new(
                "species.legacy_024",
                "merchant",
                vec![bought("species.legacy_024", "CaO", "s", lime_kg)?],
            ))
        } else {
            None
        };
        Some(
            tin::smelt_slag(
                &slag_lot,
                &scrap,
                lime.as_ref(),
                &fuel(slag_coal_kg)?,
                &s.smelt(),
                v,
                t,
                e,
            )
            .map_err(error)?,
        )
    } else {
        None
    };
    let mut crude = smelt.metal_lot("tin-smelter");
    if let Some(r) = &slag {
        let rough = r.metal_lot("tin-smelter");
        if !rough.components.is_empty() {
            crude = crude.merged(&rough).map_err(error)?;
        }
    }
    let refine = tin::refine(&crude, &s.refine(), v, t, e).map_err(error)?;
    Ok(TinRun {
        tailings,
        concentrate_kg,
        calcined,
        smelt,
        slag,
        refine,
        scrap_kg,
        lime_kg,
        slag_coal_kg,
    })
}

impl RegionalIndustry {
    /// Tin ore and coal in the region (the day can start).
    pub(super) fn tin_smelter_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.furnace_lots(ORE_CASSITERITE).is_empty() {
            return Ok(Err(WorksReason::NoOre));
        }
        if !self.kiln_fuel_held(KilnFuel::Coal)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// One working day of a tin smelter.
    pub(super) fn tin_smelter_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let s = &settings.tin_smelter;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let ore = self.draw(ORE_CASSITERITE, rate_kg, at.road, at.region, works.position)?;
        let Some(ore_preview) = ore.lot.clone() else {
            return Ok(Err(WorksReason::NoOre));
        };
        let held = |lot: &Lot, formula: &str| -> Result<f64> {
            Ok(lot
                .element_mol(e)
                .map_err(error)?
                .get(formula)
                .copied()
                .unwrap_or(0.0))
        };
        if held(&ore_preview, "Sn")? <= 0.0 {
            return Ok(Err(WorksReason::NoOre));
        }
        let (concentrate, _) = dress(&ore_preview, s.dressing_recovery, s.concentrate_sno2)?;
        let concentrate_kg = lot_kg(&concentrate)?;
        let merchant_rate = at.road.per_kg(at.region, at.road.city, works.position)?;
        // The dross kept from the day before goes into the same charge.
        let dross_plan = self.plan_item(
            at.road,
            at.region,
            TIN_DROSS,
            self.works_item_kg(TIN_DROSS)?,
            works.position,
        )?;
        // The fire and the reducing coal first, then what the day's slag asks: drawn once
        // for the most it can be (the slag is at most as heavy as the concentrate and dross).
        let most_slag_kg = concentrate_kg + dross_plan.kg;
        let most_coal_kg = concentrate_kg
            * (s.reducing_coal_kg_per_kg_concentrate + s.heating_coal_kg_per_kg_concentrate)
            + most_slag_kg * s.slag_coal_kg_per_kg_slag;
        let reach = self.fuel_take(
            KilnFuel::Coal,
            most_coal_kg,
            at.road,
            at.region,
            works.position,
        )?;
        let coal_preview = match &reach {
            super::kilns::FuelTake::Lots(d) => d.lot.clone().map(|l| (l, d.kg)),
            _ => None,
        };
        let Some((coal_preview, reach_kg)) = coal_preview else {
            return Ok(Err(WorksReason::NoFuel));
        };
        let per_kg = coal_preview.scaled(1.0 / reach_kg);
        let fuel = |kg: f64| -> Result<Lot> { Ok(per_kg.scaled(kg)) };
        let dross_preview = if dross_plan.kg > 0.0 {
            self.dry_store_take(TIN_DROSS, dross_plan.kg)?
        } else {
            None
        };
        let plan = tin_run(
            &ore_preview,
            dross_preview.as_ref(),
            &fuel,
            merchant_rate.is_some(),
            s,
        )?;
        let reducing_kg = plan.concentrate_kg * s.reducing_coal_kg_per_kg_concentrate;
        let heating_kg = plan.concentrate_kg * s.heating_coal_kg_per_kg_concentrate;
        let coal_kg = reducing_kg + heating_kg + plan.slag_coal_kg;
        if reach_kg < coal_kg * (1.0 - 1e-9) {
            return Ok(Err(WorksReason::NoFuel));
        }
        let coal_draw =
            self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, works.position)?;
        let merchant_silver = charge_value(
            plan.scrap_kg * s.scrap_iron_silver_per_kg + plan.lime_kg * s.lime_silver_per_kg,
        )?;
        let haul = merchant_rate.unwrap_or(0.0) * (plan.scrap_kg + plan.lime_kg);
        let freight =
            charge_value(ore.freight(1.0) + coal_draw.freight() + dross_plan.freight + haul)?;
        if freight.saturating_add(merchant_silver) > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        let ore_taken = self
            .take_draw(&ore, 1.0)?
            .ok_or_else(|| error("tin smelter ore"))?;
        let coal = self
            .take_fuel(&coal_draw)?
            .ok_or_else(|| error("tin smelter coal"))?;
        self.works_account.inputs.add_lot(&ore_taken)?;
        let dross = if dross_plan.kg > 0.0 {
            self.store_take_parts(TIN_DROSS, &dross_plan.parts)?
        } else {
            None
        };
        let coal_taken_kg = lot_kg(&coal)?;
        let coal_per_kg = coal.scaled(1.0 / coal_taken_kg);
        let fuel = |kg: f64| -> Result<Lot> { Ok(coal_per_kg.scaled(kg)) };
        let run = tin_run(
            &ore_taken,
            dross.as_ref(),
            &fuel,
            merchant_rate.is_some(),
            s,
        )?;
        // The coal the two furnaces did not take as reductant burns on the grates.
        let burnt = coal.scaled((coal_taken_kg - reducing_kg - run.slag_coal_kg) / coal_taken_kg);
        if run.scrap_kg + run.lime_kg > 0.0 {
            let mut components = Vec::new();
            if run.scrap_kg > 0.0 {
                components.push(bought("substance.iron", "Fe", "s", run.scrap_kg)?);
            }
            if run.lime_kg > 0.0 {
                components.push(bought("species.legacy_024", "CaO", "s", run.lime_kg)?);
            }
            self.works_account.inputs.add_lot(&Lot::new(
                "species.legacy_024",
                "merchant",
                components,
            ))?;
        }

        // The gas of the furnaces (and the coal's volatile matter) burns in the flue.
        let mut gas = BTreeMap::new();
        for r in [Some(&run.smelt), run.slag.as_ref()].into_iter().flatten() {
            for (el, n) in &r.atmosphere_exchange_mol {
                if *n < 0.0 {
                    *gas.entry(el.clone()).or_insert(0.0) -= n;
                }
            }
        }
        let (flue, burn_air) = combustion(&gas)?;
        self.works_account.inputs.add_elements(&burn_air);
        let mut air_o = run
            .refine
            .atmosphere_exchange_mol
            .get("O")
            .copied()
            .unwrap_or(0.0);
        let (mut so2_mol, mut as2o3_mol) = (0.0, 0.0);
        if let Some(c) = &run.calcined {
            so2_mol = c.so2_out_mol;
            as2o3_mol = c.as2o3_fume_mol;
            // What the solids kept, and what left in the gas and the fume.
            air_o += c.atmosphere_exchange_mol.get("O").copied().unwrap_or(0.0)
                + 2.0 * so2_mol
                + 3.0 * as2o3_mol;
        }
        self.works_account
            .inputs
            .add_elements(&BTreeMap::from([("O".to_owned(), air_o)]));
        if so2_mol > 0.0 {
            self.emit_flue(
                works,
                "tin-smelter-so2",
                kilns::gas_list(&BTreeMap::from([("SO2".to_string(), so2_mol)]))?,
                day,
                emissions,
            )?;
        }
        self.emit_flue(works, "tin-smelter-flue", flue, day, emissions)?;
        self.burn_fuel(works, KilnFuel::Coal, &burnt, day, emissions)?;
        let origin = format!("tin-smelter-{}", works.id);
        let arsenic_fume_kg = as2o3_mol * kg_per_mol("As2O3")?;
        if as2o3_mol > 0.0 {
            let fume = Lot::new(
                "substance.arsenic_trioxide",
                &origin,
                vec![bought(
                    "substance.arsenic_trioxide",
                    "As2O3",
                    "s",
                    arsenic_fume_kg,
                )?],
            );
            self.release_lot(
                works.id,
                "tin-smelter-arsenic-fume",
                ReleaseTo::Air,
                works.position,
                fume,
                day,
            )?;
        }
        let tailings_kg = lot_kg(&run.tailings)?;
        let (slag, slag_tin_mol) = match &run.slag {
            Some(r) => (r.slag_lot(&origin), r.slag.sno2),
            None => (run.smelt.slag_lot(&origin), run.smelt.slag.sno2),
        };
        let slag_kg = lot_kg(&slag)?;
        for (port, lot) in [
            ("tin-smelter-tailings", run.tailings.clone()),
            ("tin-smelter-slag", slag),
        ] {
            if !lot.components.is_empty() {
                self.release_lot(works.id, port, ReleaseTo::Land, works.position, lot, day)?;
            }
        }
        let tin_lot = run.refine.refined_lot(&origin);
        let new_dross = run.refine.dross_lot(&origin);
        let tin_kg = lot_kg(&tin_lot)?;
        let dross_kg = lot_kg(&new_dross)?;
        if tin_kg > 0.0 {
            self.store_add_at(TIN, tin_lot, Some(works.position))?;
        }
        if dross_kg > 0.0 {
            self.store_add_at(TIN_DROSS, new_dross, Some(works.position))?;
        }

        let ore_kg = lot_kg(&ore_taken)?;
        let dross_charged_kg = match &dross {
            Some(l) => lot_kg(l)?,
            None => 0.0,
        };
        let tin_in = held(&ore_taken, "Sn")?
            + match &dross {
                Some(l) => held(l, "Sn")?,
                None => 0.0,
            };
        let co_mol = run.smelt.co_out_mol + run.slag.as_ref().map_or(0.0, |r| r.co_out_mol);
        let mut unmodelled = run.smelt.unmodelled.clone();
        unmodelled.extend(run.refine.unmodelled.clone());
        let mut record = WorksRecord::empty(day);
        record.input_kg = ore_kg;
        if tin_kg > 0.0 {
            record.outputs_kg.insert(TIN.into(), tin_kg);
        }
        record.tin_smelter = Some(TinSmelterRecord {
            ore_kg,
            concentrate_kg: run.concentrate_kg,
            tailings_kg,
            tin_in_kg: tin_in * kg_per_mol("Sn")?,
            tin_kg,
            dross_charged_kg,
            dross_kg,
            slag_kg,
            slag_tin_kg: slag_tin_mol * kg_per_mol("Sn")?,
            arsenic_fume_kg,
            so2_kg: so2_mol * kg_per_mol("SO2")?,
            co_kg: co_mol * kg_per_mol("CO")?,
            reducing_coal_kg: reducing_kg + run.slag_coal_kg,
            heating_coal_kg: heating_kg,
            scrap_iron_kg: run.scrap_kg,
            lime_kg: run.lime_kg,
            merchant_silver,
            unmodelled,
        });
        Ok(Ok((record, freight)))
    }

    /// Tin and coal in the region.
    pub(super) fn bronze_foundry_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        if self.works_item_kg(TIN)? <= 0.0 {
            return Ok(Err(WorksReason::NoTin));
        }
        if !self.kiln_fuel_held(KilnFuel::Coal)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// One working day of a bronze foundry.
    pub(super) fn bronze_foundry_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let s = &settings.bronze_foundry;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        let held_tin = self.works_item_kg(TIN)?;
        let tin_kg = (rate_kg * s.tin_share).min(held_tin);
        if tin_kg <= TRACE_KG {
            return Ok(Err(WorksReason::NoTin));
        }
        let tin_plan = self.plan_item(at.road, at.region, TIN, tin_kg, works.position)?;
        if tin_plan.kg <= TRACE_KG {
            return Ok(Err(WorksReason::NoTin));
        }
        let copper_kg = tin_plan.kg * (1.0 - s.tin_share) / s.tin_share;
        let own = self.plan_item(
            at.road,
            at.region,
            REFINED_COPPER,
            copper_kg,
            works.position,
        )?;
        let short = (copper_kg - own.kg).max(0.0);
        let rate = if short > copper_kg * 1e-9 {
            at.road.per_kg(at.region, at.road.city, works.position)?
        } else {
            None
        };
        if short > copper_kg * 1e-9 && rate.is_none() {
            return Ok(Err(WorksReason::NoReagentRoad));
        }
        let bought_kg = if rate.is_some() { short } else { 0.0 };
        let copper_price = crate::WareSettings::bundled(crate::Ware::RefinedCopper)
            .map_err(error)?
            .reference_price_per_kg;
        let copper_silver = charge_value(bought_kg * copper_price)?;
        let coal_kg = (tin_plan.kg + copper_kg) * s.coal_kg_per_kg_charge;
        let coal_draw =
            self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, works.position)?;
        if let super::kilns::FuelTake::Lots(d) = &coal_draw
            && d.kg < coal_kg * (1.0 - 1e-9)
        {
            return Ok(Err(WorksReason::NoFuel));
        }
        let freight = charge_value(
            tin_plan.freight + own.freight + rate.unwrap_or(0.0) * bought_kg + coal_draw.freight(),
        )?;
        if freight.saturating_add(copper_silver) > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let tin_lot = self
            .store_take_parts(TIN, &tin_plan.parts)?
            .ok_or_else(|| error("bronze foundry tin"))?;
        let mut copper = if own.kg > 0.0 {
            self.store_take_parts(REFINED_COPPER, &own.parts)?
        } else {
            None
        };
        if bought_kg > 0.0 {
            let merchant = Lot::new(
                "substance.copper",
                "merchant",
                vec![bought("substance.copper", "Cu", "s", bought_kg)?],
            );
            self.works_account.inputs.add_lot(&merchant)?;
            copper = Some(match copper {
                Some(mut c) => {
                    c.material.clone_from(&merchant.material);
                    c.merged(&merchant).map_err(error)?
                }
                None => merchant,
            });
        }
        let copper = copper.ok_or_else(|| error("bronze foundry copper"))?;
        let coal = self
            .take_fuel(&coal_draw)?
            .ok_or_else(|| error("bronze foundry coal"))?;
        // What the copper carries beyond the metals the model melts goes into the alloy as it is.
        let (melts, rest): (Vec<_>, Vec<_>) = copper.components.iter().cloned().partition(|c| {
            matches!(c, Component::Chemical { formula, .. }
                if matches!(formula.as_str(), "Cu" | "Ag" | "Fe" | "As" | "Sn"))
        });
        let mut charge = copper.clone();
        charge.components = melts;
        let result =
            tin::bronze(&charge, &tin_lot, &s.cast(), values()?, thermo()?, e).map_err(error)?;
        let origin = format!("bronze-foundry-{}", works.id);
        let mut bronze = result.bronze_lot(&origin);
        bronze.components.extend(rest);
        let skimmings = result.skimmings_lot(&origin);
        self.works_account.inputs.add_elements(&BTreeMap::from([(
            "O".to_owned(),
            result
                .atmosphere_exchange_mol
                .get("O")
                .copied()
                .unwrap_or(0.0),
        )]));
        self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        let bronze_kg = lot_kg(&bronze)?;
        let skimmings_kg = lot_kg(&skimmings)?;
        let tin_taken_kg = lot_kg(&tin_lot)?;
        self.store_add_at(BRONZE, bronze, Some(works.position))?;
        if skimmings_kg > 0.0 {
            // The tin smelter takes the skimmings back.
            self.store_add_at(TIN_DROSS, skimmings, Some(works.position))?;
        }
        let mut record = WorksRecord::empty(day);
        record.input_kg = tin_taken_kg + lot_kg(&copper)?;
        record.outputs_kg.insert(BRONZE.into(), bronze_kg);
        record.bronze_foundry = Some(BronzeFoundryRecord {
            tin_kg: tin_taken_kg,
            copper_own_kg: own.kg,
            copper_bought_kg: bought_kg,
            copper_silver,
            bronze_kg,
            skimmings_kg,
            tin_fraction: result.tin_fraction,
            coal_kg,
            unmodelled: result.unmodelled.clone(),
        });
        Ok(Ok((record, freight)))
    }

    /// Tin and coal in the region.
    pub(super) fn tinplate_works_ready(&self) -> Result<std::result::Result<(), WorksReason>> {
        self.bronze_foundry_ready()
    }

    /// One working day of a tinplate works.
    pub(super) fn tinplate_works_day(
        &mut self,
        settings: &WorksSettings,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let s = &settings.tinplate;
        let v = values()?;
        let rate_kg = works.grams_per_day as f64 / 1000.0;
        // Tin a kg of black plate takes on both faces.
        let tin_per_plate = 2.0 * v.tinplate.plate_m2_per_kg * v.tinplate.tin_kg_per_m2_face;
        let held_tin = self.works_item_kg(TIN)?;
        let want_tin = (rate_kg * tin_per_plate).min(held_tin);
        if want_tin <= TRACE_KG {
            return Ok(Err(WorksReason::NoTin));
        }
        let tin_plan = self.plan_item(at.road, at.region, TIN, want_tin, works.position)?;
        if tin_plan.kg <= TRACE_KG {
            return Ok(Err(WorksReason::NoTin));
        }
        let plate_kg = rate_kg.min(tin_plan.kg / tin_per_plate);
        let Some(city_rate) = at.road.per_kg(at.region, at.road.city, works.position)? else {
            return Ok(Err(WorksReason::NoReagentRoad));
        };
        let acid_kg = plate_kg * s.acid_kg_per_kg_plate;
        let tallow_kg = plate_kg * s.tallow_kg_per_kg_plate;
        let merchant_silver = charge_value(
            plate_kg * s.plate_silver_per_kg
                + acid_kg * s.acid_silver_per_kg
                + tallow_kg * s.tallow_silver_per_kg,
        )?;
        let coal_kg = plate_kg * s.coal_kg_per_kg_plate;
        let coal_draw =
            self.fuel_take(KilnFuel::Coal, coal_kg, at.road, at.region, works.position)?;
        if let super::kilns::FuelTake::Lots(d) = &coal_draw
            && d.kg < coal_kg * (1.0 - 1e-9)
        {
            return Ok(Err(WorksReason::NoFuel));
        }
        let freight = charge_value(
            tin_plan.freight + city_rate * (plate_kg + acid_kg + tallow_kg) + coal_draw.freight(),
        )?;
        if freight.saturating_add(merchant_silver) > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let tin_lot = self
            .store_take_parts(TIN, &tin_plan.parts)?
            .ok_or_else(|| error("tinplate works tin"))?;
        let coal = self
            .take_fuel(&coal_draw)?
            .ok_or_else(|| error("tinplate works coal"))?;
        let plate = Lot::new(
            tin::BLACK_PLATE_RECORD,
            "merchant",
            vec![bought("substance.iron", "Fe", "s", plate_kg)?],
        );
        let pickle = Lot::new(
            "species.legacy_047",
            "merchant",
            vec![
                bought("species.legacy_047", "H2SO4", "l", acid_kg)?,
                bought(
                    "species.legacy_001",
                    "H2O",
                    "l",
                    plate_kg * s.water_kg_per_kg_plate,
                )?,
            ],
        );
        self.works_account.inputs.add_lot(&plate)?;
        self.works_account.inputs.add_lot(&pickle)?;
        let result =
            tin::tinplate(&plate, &pickle, &tin_lot, &s.dip(), v, thermo()?, e).map_err(error)?;
        let origin = format!("tinplate-works-{}", works.id);
        let product = result.tinplate_lot(&origin);
        let liquor = result.liquor_lot(&origin);
        let left = result.pot_lot(&origin);
        self.emit_flue(
            works,
            "tinplate-works-hydrogen",
            kilns::gas_list(&BTreeMap::from([("H2".to_string(), result.h2_out_mol)]))?,
            day,
            emissions,
        )?;
        self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        let liquor_kg = lot_kg(&liquor)?;
        let tinplate_kg = lot_kg(&product)?;
        let used_kg = lot_kg(&tin_lot)? - lot_kg(&left)?;
        self.release_lot(
            works.id,
            "tinplate-works-pickle",
            ReleaseTo::River,
            works.position,
            liquor,
            day,
        )?;
        self.store_add_at(TINPLATE, product, Some(works.position))?;
        if lot_kg(&left)? > 0.0 {
            self.store_add_at(TIN, left, Some(works.position))?;
        }
        let mut record = WorksRecord::empty(day);
        record.input_kg = plate_kg;
        record.outputs_kg.insert(TINPLATE.into(), tinplate_kg);
        record.tinplate = Some(TinplateRecord {
            plate_kg,
            tin_kg: used_kg,
            tinplate_kg,
            liquor_kg,
            coal_kg,
            merchant_silver,
            unmodelled: result.unmodelled.clone(),
        });
        Ok(Ok((record, freight)))
    }
}
