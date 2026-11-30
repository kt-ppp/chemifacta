//! HP1e-2 (docs/design/hp1e-nitric.md "HP1e-2" and the added decisions;
//! docs/process/HP1e-2.md): the nitric acid works (「硝酸工場」), with one of
//! two methods.
//!
//! - 「硝石のレトルト」: the warehouse's soda nitre (bought from the city
//!   merchants by a standing order) with the warehouse's lead chamber acid,
//!   boiled down to 92 % at the works. The retort's furnace and the pans burn
//!   warehouse coal; the nitre cake goes to the warehouse; a share of the
//!   acid is lost on the ground.
//! - 「アンモニアの酸化」: the warehouse's liquid ammonia (the ammonia works
//!   work earlier in the day) and room air over platinum gauze; the gauze
//!   lasts a set number of running days. Its trace of water goes to the air.
//!
//! The chemistry is HP1e's, solved once for each method, tower count and
//! water temperature (`nitric::plant`). Colder water than the cooling water
//! is made by a refrigerating machine on a steam engine (coal). With the
//! soda tower, soda ash from the warehouse takes the tail gas's oxides into
//! the 「亜硝酸と硝酸の塩の液」; a short day passes only part of the gas
//! through it. The tail gas goes to the air, the once-through cooling water
//! back into the river. The day's acid is the most the works' size, the
//! feeds, the fuel, the river and the day's funds allow; a day below the
//! size is the same works at a smaller flow [simplification].

use super::power_house::steam_flue;
use super::superphosphate::{AcidDraw, acid_lot_from_stock};
use super::*;
use chemifacta_core::{
    high_pressure::compression::{Drive, drive_energy},
    metallurgy::lot::Component,
    nitric::{
        self, Mixture, NitricAcidSolution, SodaNitre, SulfuricAcid,
        lots::{self, cake_lot, liquor_lot, nitre_lot, nitric_lot},
        molar_mass_kg,
        plant::{self, NitricMethod, NitricTemplate, PlantConditions},
    },
    power,
};
use chemifacta_environment::Micrograms;
use std::sync::Arc;

/// Specific heat of the cooling water, J/kg/K.
const WATER_J_PER_KG_K: f64 = 4184.0;
/// A short soda day: less than this share of the gas went through the tower.
const SODA_WHOLE: f64 = 1.0 - 1e-6;

/// What the player chooses for a nitric acid works (its size is its rate:
/// the most pure HNO3 it makes a day). The method is fixed once built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitricWorksInput {
    pub method: NitricMethod,
    /// 「吸収の塔の数」
    pub towers: u32,
    /// 「塔の水の温度」, C.
    pub water_c: u32,
    /// 「残りのガスをソーダの塔に通す」
    pub soda_tower: bool,
}
impl NitricWorksInput {
    pub fn conditions(&self) -> PlantConditions {
        PlantConditions {
            method: self.method,
            towers: self.towers,
            water_c: self.water_c,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitricWorksState {
    pub input: NitricWorksInput,
    /// Oxidation: running days left of the gauze (0 for a retort works).
    pub gauze_days_left: u32,
}

/// What kept a running day below the works' size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NitricLimit {
    Nitre,
    SulfuricAcid,
    Ammonia,
    Fuel,
    Water,
    Funds,
}
impl NitricLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Nitre => "nitre",
            Self::SulfuricAcid => "sulfuric_acid",
            Self::Ammonia => "ammonia",
            Self::Fuel => "fuel",
            Self::Water => "water",
            Self::Funds => "funds",
        }
    }
    fn reason(self) -> WorksReason {
        match self {
            Self::Nitre => WorksReason::NoNitre,
            Self::SulfuricAcid => WorksReason::NoSulfuricAcid,
            Self::Ammonia => WorksReason::NoLiquidAmmonia,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::Funds => WorksReason::OperatingFunds,
        }
    }
}

/// A nitric acid works' last running day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitricRecord {
    pub method: NitricMethod,
    /// Pure HNO3 in the product, and the product's mass fraction.
    pub nitric_acid_kg: f64,
    pub mass_fraction: f64,
    pub nitre_kg: f64,
    /// Warehouse sulfuric acid taken (the acid as it is), kg.
    pub sulfuric_acid_kg: f64,
    pub nitre_cake_kg: f64,
    /// Warehouse liquid ammonia taken, kg.
    pub liquid_ammonia_kg: f64,
    /// NO, NO2 and N2O4 to the air, kg.
    pub oxides_vented_kg: f64,
    /// Coal for the retort's furnace, the acid pans and the cold water, kg.
    pub furnace_coal_kg: f64,
    pub concentration_coal_kg: f64,
    pub chiller_coal_kg: f64,
    /// Warehouse soda ash into the soda tower, kg, and its liquor made, kg.
    pub soda_ash_kg: f64,
    pub liquor_kg: f64,
    /// The soda ran short: part of the tail gas went to the air.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub soda_short: bool,
    /// River water drawn, t (the cooling water goes back).
    pub water_t: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<NitricLimit>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitricSettings {
    pub schema_version: u32,
    pub classification: String,
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub default_towers: u32,
    pub default_water_c: u32,
    pub retort_pilot_crew: u64,
    pub retort_industrial_crew: u64,
    pub oxidation_pilot_crew: u64,
    pub oxidation_industrial_crew: u64,
    pub retort_construction_silver_per_t_per_day: u64,
    pub oxidation_construction_silver_per_t_per_day: u64,
    pub gauze_life_days: u32,
    pub gauze_silver_per_t_per_day: u64,
    pub chamber_oxidizer_silver_per_kg_nh3: f64,
    pub max_nitre_order_grams_per_day: u64,
}

impl NitricSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<NitricSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let s: NitricSettings = toml::from_str(include_str!(
                "../../../../../data/economy/nitric-works.toml"
            ))
            .map_err(|e| e.to_string())?;
            s.validate()?;
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }
    fn validate(&self) -> std::result::Result<(), String> {
        let ok = self.schema_version == 1
            && self.classification == "provisional"
            && self.min_grams_per_day > 0
            && self.min_grams_per_day < self.max_grams_per_day
            && self.retort_pilot_crew > 0
            && self.retort_pilot_crew <= self.retort_industrial_crew
            && self.oxidation_pilot_crew > 0
            && self.oxidation_pilot_crew <= self.oxidation_industrial_crew
            && self.retort_construction_silver_per_t_per_day > 0
            && self.oxidation_construction_silver_per_t_per_day > 0
            && self.gauze_life_days > 0
            && self.gauze_silver_per_t_per_day > 0
            && self.chamber_oxidizer_silver_per_kg_nh3.is_finite()
            && self.chamber_oxidizer_silver_per_kg_nh3 >= 0.0
            && self.max_nitre_order_grams_per_day > 0
            && NitricMethod::ALL.iter().all(|m| {
                PlantConditions {
                    method: *m,
                    towers: self.default_towers,
                    water_c: self.default_water_c,
                }
                .check()
                .is_ok()
            });
        if ok {
            Ok(())
        } else {
            Err("invalid nitric acid works settings".into())
        }
    }
    /// The crew of a works of `grams_per_day` with `method`.
    pub fn crew(&self, method: NitricMethod, grams_per_day: u64) -> u64 {
        let (pilot, industrial) = match method {
            NitricMethod::Retort => (self.retort_pilot_crew, self.retort_industrial_crew),
            NitricMethod::Oxidation => (self.oxidation_pilot_crew, self.oxidation_industrial_crew),
        };
        let span = (self.max_grams_per_day - self.min_grams_per_day) as f64;
        let f = (grams_per_day.saturating_sub(self.min_grams_per_day) as f64 / span).min(1.0);
        (pilot as f64 + f * (industrial - pilot) as f64).round() as u64
    }
    fn per_t(rate: u64, grams_per_day: u64) -> Result<u64> {
        let v = u128::from(grams_per_day) * u128::from(rate) / 1_000_000;
        u64::try_from(v).map_err(error)
    }
    /// The plant without its gauze, silver.
    pub fn plant_silver(&self, method: NitricMethod, grams_per_day: u64) -> Result<u64> {
        let rate = match method {
            NitricMethod::Retort => self.retort_construction_silver_per_t_per_day,
            NitricMethod::Oxidation => self.oxidation_construction_silver_per_t_per_day,
        };
        Self::per_t(rate, grams_per_day)
    }
    /// A new gauze of a works of `grams_per_day`, silver (at least 1).
    pub fn gauze_silver(&self, grams_per_day: u64) -> Result<u64> {
        Ok(Self::per_t(self.gauze_silver_per_t_per_day, grams_per_day)?.max(1))
    }
}

/// 「硝石（都市の商人から買う）」: the standing order of soda nitre into the
/// warehouse, at most this much a day, at the city merchants' price of the
/// day it was set [provisional: no supply limit].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitreOrder {
    pub grams_per_day: u64,
    pub silver_per_kg: f64,
}
impl NitreOrder {
    pub(super) fn validate(&self) -> Result<bool> {
        Ok(self.grams_per_day > 0
            && self.grams_per_day <= NitricSettings::bundled()?.max_nitre_order_grams_per_day
            && self.silver_per_kg.is_finite()
            && self.silver_per_kg > 0.0
            && self.silver_per_kg < 1e9)
    }
}

/// The works' size and forms within their ranges.
pub(super) fn checked_nitric(
    grams_per_day: u64,
    input: NitricWorksInput,
) -> Result<NitricWorksInput> {
    let s = NitricSettings::bundled()?;
    if !(s.min_grams_per_day..=s.max_grams_per_day).contains(&grams_per_day) {
        return Err(refusal(WorksRefusal::InvalidNitricRate));
    }
    if input.conditions().check().is_err() {
        return Err(refusal(WorksRefusal::InvalidNitricConditions));
    }
    Ok(input)
}

fn core_elements<T>(r: std::result::Result<T, nitric::NitricError>) -> Result<T> {
    r.map_err(error)
}

fn mass_of(formula: &str) -> Result<f64> {
    core_elements(molar_mass_kg(formula, elements()?))
}

/// A gas mixture (mol) as flue entries (kg).
pub(super) fn mixture_flue(gas: &Mixture) -> Result<Vec<(Chemical, f64)>> {
    gas.iter()
        .filter(|(_, mol)| *mol > 0.0)
        .map(|(s, mol)| {
            Ok((
                Chemical::new(s.formula(), Phase::Gas)?,
                mol * mass_of(s.formula())?,
            ))
        })
        .collect()
}

fn water_stock(kg: f64) -> Result<Stock> {
    let ug = (kg.max(0.0) * 1e9).round() as u128;
    Ok(Stock::new(
        (ug > 0)
            .then(|| -> Result<(Chemical, Micrograms)> {
                Ok((Chemical::new("H2O", Phase::Liquid)?, Micrograms(ug)))
            })
            .transpose()?,
    )?)
}

/// What a day of `product_kg` of HNO3 takes.
struct DayNeeds {
    product_kg: f64,
    nitre: Option<ItemPlan>,
    acid: Option<AcidDraw>,
    ammonia: Option<ItemPlan>,
    furnace_coal_kg: f64,
    concentration_coal_kg: f64,
    chiller_coal_kg: f64,
    boiler_steam_kg: f64,
    soda: Option<(kilns::SodaDraw, f64)>,
    /// Share of the tail gas through the soda tower.
    soda_share: f64,
    /// River water drawn, kg, and of it what goes into the works (the towers,
    /// the soda liquor, the retort's charge and the engine's boiler).
    water_kg: f64,
    kept_water_kg: f64,
    freight: f64,
}

struct Shift<'a> {
    template: &'a NitricTemplate,
    soda_tower: bool,
    position: Position,
    /// HNO3 of a full day at the works' size, kg.
    full_kg: f64,
}

impl RegionalIndustry {
    /// The standing order of soda nitre, if any.
    pub fn nitre_order(&self) -> Option<NitreOrder> {
        self.nitre_order
    }

    /// 「買い付けを設定する」 for the nitre (0 stops it), at the merchants'
    /// price `silver_per_kg` (from the next day).
    pub fn set_nitre_order(&mut self, grams_per_day: u64, silver_per_kg: f64) -> Result<()> {
        if grams_per_day == 0 {
            self.nitre_order = None;
            return Ok(());
        }
        let order = NitreOrder {
            grams_per_day,
            silver_per_kg,
        };
        if !order.validate()? {
            return Err(refusal(WorksRefusal::InvalidNitreOrder));
        }
        self.nitre_order = Some(order);
        Ok(())
    }

    /// The day's nitre: the ordered amount, or what today's silver buys,
    /// delivered to the city warehouse.
    pub(super) fn buy_nitre(
        &mut self,
        funds: &mut u64,
        charges: &mut Vec<(LedgerCategory, u64, String)>,
    ) -> Result<()> {
        let Some(order) = self.nitre_order else {
            return Ok(());
        };
        let cost_of = |grams: u64| charge_value(grams as f64 / 1000.0 * order.silver_per_kg);
        let mut grams = order.grams_per_day;
        if cost_of(grams)? > *funds {
            grams = grams.min((*funds as f64 / order.silver_per_kg * 1000.0).floor() as u64);
            while grams > 0 && cost_of(grams)? > *funds {
                grams = grams.saturating_sub(1000);
            }
        }
        if grams == 0 {
            return Ok(());
        }
        let cost = cost_of(grams)?;
        let lot = bought_nitre(grams as f64 / 1000.0)?;
        self.works_account.inputs.add_lot(&lot)?;
        self.store_add_at(NITRE, lot, None)?;
        *funds -= cost;
        if cost > 0 {
            charges.push((
                LedgerCategory::FuelAndRawMaterial,
                cost,
                crate::saved::material(chemifacta_industry::Material::Nitre).into(),
            ));
        }
        Ok(())
    }

    /// The pure HNO3 of the warehouse's nitric acid, kg.
    pub fn nitric_acid_hno3_kg(&self) -> Result<f64> {
        let Some(lot) = self.works_store().get(NITRIC_ACID) else {
            return Ok(0.0);
        };
        Ok(lots::formula_mol(lot, "HNO3") * mass_of("HNO3")?)
    }

    /// ECON2/HP1e-2: the whole of the warehouse's nitric acid leaves as sold.
    pub fn take_nitric_acid_for_sale(&mut self) -> Result<Lot> {
        self.take_item_for_sale(NITRIC_ACID, WorksRefusal::NoNitricAcid)
    }

    /// Mol of `formula` per kg of a warehouse item.
    fn item_mol_per_kg(&self, item: &str, formula: &str) -> Result<f64> {
        let Some(lot) = self.works_store().get(item) else {
            return Ok(0.0);
        };
        let kg = lot_kg(lot)?;
        Ok(if kg > 0.0 {
            lots::formula_mol(lot, formula) / kg
        } else {
            0.0
        })
    }

    pub(super) fn nitric_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .nitric
            .as_ref()
            .ok_or_else(|| error("nitric works without state"))?;
        let chilled = state.input.water_c
            < (plant::plant_params().map_err(error)?.works.cooling_water_k - 273.15).round() as u32;
        match state.input.method {
            NitricMethod::Oxidation => {
                if state.gauze_days_left == 0 {
                    return Ok(Err(WorksReason::GauzeSpent));
                }
                if self.liquid_ammonia_nh3_kg()? <= 0.0 {
                    return Ok(Err(WorksReason::NoLiquidAmmonia));
                }
            }
            NitricMethod::Retort => {
                if self.item_mol_per_kg(NITRE, "NaNO3")? <= 0.0 {
                    return Ok(Err(WorksReason::NoNitre));
                }
                if self.acid_stocks()?.is_empty() {
                    return Ok(Err(WorksReason::NoSulfuricAcid));
                }
            }
        }
        if (chilled || state.input.method == NitricMethod::Retort)
            && !self.kiln_fuel_held(KilnFuel::Coal)?
        {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// The heat of boiling the drawn acid down to the works' strength.
    fn concentration(&self, acid: &Stock) -> Result<(SulfuricAcid, plant::Concentrated)> {
        let lot = acid_lot_from_stock(acid)?;
        let feed = SulfuricAcid {
            sulfuric_acid: lots::formula_mol(&lot, "H2SO4"),
            water: lots::formula_mol(&lot, "H2O"),
        };
        Ok((feed, plant::concentrate(&feed, elements()?).map_err(error)?))
    }

    /// The draws of a day making `product_kg`, or what falls short.
    fn nitric_day_needs(
        &self,
        shift: &Shift<'_>,
        product_kg: f64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<DayNeeds, NitricLimit>> {
        let t = shift.template;
        let p = plant::plant_params().map_err(error)?;
        let to = shift.position;
        let mut freight = 0.0;
        let mut nitre = None;
        let mut acid = None;
        let mut ammonia = None;
        let mut furnace_heat_j = 0.0;
        let mut concentration_heat_j = 0.0;
        // Water into the works from the river, kg: the towers.
        let mut kept_water_kg = t.tower_water_mol * product_kg * mass_of("H2O")?;
        match t.conditions.method {
            NitricMethod::Retort => {
                let per_kg = self.item_mol_per_kg(NITRE, "NaNO3")?;
                if per_kg <= 0.0 {
                    return Ok(Err(NitricLimit::Nitre));
                }
                let want = t.nitre_mol * product_kg / per_kg;
                let plan = self.plan_item(road, region, NITRE, want, to)?;
                if plan.kg < want * (1.0 - 1e-9) {
                    return Ok(Err(NitricLimit::Nitre));
                }
                freight += plan.freight;
                nitre = Some(plan);
                let h2so4_kg = t.sulfuric_acid_mol * product_kg * mass_of("H2SO4")?;
                let draw = self.plan_acid_draw(h2so4_kg, road, region, to)?;
                if draw.h2so4_kg + 1e-6 < h2so4_kg {
                    return Ok(Err(NitricLimit::SulfuricAcid));
                }
                let (feed, concentrated) = self.concentration(&self.dry_acid_draw(&draw)?)?;
                concentration_heat_j = concentrated.heat_j;
                // Acid stronger than the charge takes river water.
                let charged = t.charged_water_mol * product_kg;
                kept_water_kg += (charged - feed.water).max(0.0) * mass_of("H2O")?;
                freight += draw.freight;
                acid = Some(draw);
                furnace_heat_j = t.pot_heat_j * product_kg;
            }
            NitricMethod::Oxidation => {
                let per_kg = self.item_mol_per_kg(LIQUID_AMMONIA, "NH3")?;
                if per_kg <= 0.0 {
                    return Ok(Err(NitricLimit::Ammonia));
                }
                let want = t.ammonia_mol * product_kg / per_kg;
                let plan = self.plan_item(road, region, LIQUID_AMMONIA, want, to)?;
                if plan.kg < want * (1.0 - 1e-9) {
                    return Ok(Err(NitricLimit::Ammonia));
                }
                freight += plan.freight;
                ammonia = Some(plan);
            }
        }
        // The soda tower takes what the warehouse's soda allows.
        let mut soda = None;
        let mut soda_share = 0.0;
        let mut soda_heat_j = 0.0;
        if shift.soda_tower
            && let Some(stage) = &t.soda
        {
            let consumed = (stage.carbonate_mol - stage.liquor.sodium_carbonate) * product_kg;
            let na2co3 = mass_of("Na2CO3")?;
            let first = self.soda_draw(consumed * na2co3, road, region, to)?;
            if let Some(lot) = &first.lot {
                let purity = lots::formula_mol(lot, "Na2CO3") * na2co3 / first.kg;
                if purity > 0.0 {
                    let draw = self.soda_draw(consumed * na2co3 / purity, road, region, to)?;
                    if let Some(lot) = &draw.lot {
                        let held = lots::formula_mol(lot, "Na2CO3");
                        let share = if held > consumed {
                            consumed / held
                        } else {
                            1.0
                        };
                        soda_share = (held / consumed).min(1.0);
                        freight += draw.freight(share);
                        soda = Some((draw, share));
                    }
                }
            }
            kept_water_kg += stage.water_mol * product_kg * soda_share * mass_of("H2O")?;
            soda_heat_j = stage.heat_j * product_kg * soda_share;
        }
        // The cold water's refrigerating machine, on a steam engine.
        let boiler = &power::settings().map_err(error)?.boiler;
        let chiller_heat_j = t.chiller_heat_j * product_kg;
        let work_j = chiller_heat_j / p.chiller.coefficient_of_performance;
        let boiler_steam_kg = if work_j > 0.0 {
            drive_energy(work_j, Drive::Steam).map_err(error)?.steam_kg
        } else {
            0.0
        };
        let mut coal = [0.0; 3];
        if furnace_heat_j + concentration_heat_j + boiler_steam_kg > 0.0 {
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, to)?
            else {
                return Ok(Err(NitricLimit::Fuel));
            };
            let furnace = p.retort.furnace_efficiency * combustion;
            coal[0] = furnace_heat_j / furnace;
            coal[1] = concentration_heat_j / furnace;
            if boiler_steam_kg > 0.0 {
                coal[2] = Self::steam_fuel_kg(boiler_steam_kg, combustion)?;
            }
            let total: f64 = coal.iter().sum();
            if total > reach + 1e-6 {
                return Ok(Err(NitricLimit::Fuel));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, total, road, region, to)?
                .freight();
        }
        kept_water_kg += boiler_steam_kg;
        // River water: what goes into the works, the boiler's blowdown, and
        // the once-through cooling water (the machine rejects its heat and
        // its work to it).
        let cooling_j = t.cooling_heat_j * product_kg + soda_heat_j + chiller_heat_j + work_j;
        let cooling_kg = cooling_j.max(0.0) / (WATER_J_PER_KG_K * p.works.cooling_water_rise_k);
        let water_kg = kept_water_kg + boiler_steam_kg * boiler.blowdown_share + cooling_kg;
        let river_kg = self
            .environment
            .water_node_stock(node)
            .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
        if water_kg + 1.0 > river_kg {
            return Ok(Err(NitricLimit::Water));
        }
        if charge_value(freight)? > available {
            return Ok(Err(NitricLimit::Funds));
        }
        Ok(Ok(DayNeeds {
            product_kg,
            nitre,
            acid,
            ammonia,
            furnace_coal_kg: coal[0],
            concentration_coal_kg: coal[1],
            chiller_coal_kg: coal[2],
            boiler_steam_kg,
            soda,
            soda_share,
            water_kg,
            kept_water_kg,
            freight,
        }))
    }

    /// The largest day up to the works' size that the draws allow.
    fn nitric_largest_day(
        &self,
        shift: &Shift<'_>,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<(DayNeeds, Option<NitricLimit>), NitricLimit>> {
        let full = shift.full_kg;
        let mut short = match self.nitric_day_needs(shift, full, road, region, node, available)? {
            Ok(needs) => return Ok(Ok((needs, None))),
            Err(short) => short,
        };
        let (mut low, mut high) = (0.0, full);
        let mut best = None;
        for _ in 0..40 {
            let mid = 0.5 * (low + high);
            // A day under a millionth of the size is no day.
            if mid <= 1e-6 * full {
                break;
            }
            match self.nitric_day_needs(shift, mid, road, region, node, available)? {
                Ok(needs) => {
                    low = mid;
                    best = Some(needs);
                }
                Err(s) => {
                    high = mid;
                    short = s;
                }
            }
        }
        Ok(match best {
            Some(needs) => Ok((needs, Some(short))),
            None => Err(short),
        })
    }

    /// One day of a nitric acid works (see the module notes).
    pub(super) fn step_nitric_works(
        &mut self,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let e = elements()?;
        let state = works
            .nitric
            .clone()
            .ok_or_else(|| error("nitric works without state"))?;
        let template: Arc<NitricTemplate> =
            plant::template(state.input.conditions()).map_err(error)?;
        let pos = works.position;
        let node = self.water_node_at_works(pos)?;
        let shift = Shift {
            template: &template,
            soda_tower: state.input.soda_tower,
            position: pos,
            full_kg: works.grams_per_day as f64 / 1000.0,
        };
        let (needs, limit) =
            match self.nitric_largest_day(&shift, at.road, at.region, node, at.available)? {
                Ok(found) => found,
                Err(short) => return Ok(Err(short.reason())),
            };
        let t = &*template;
        let kg = needs.product_kg;

        // River water in.
        let liters = needs.water_kg.ceil().max(1.0) as u64;
        let parcel = self.environment.extract_water(node, liters)?;
        self.works_account.inputs.add_stock(&parcel)?;

        // The cake takes whatever came with the feeds beyond the charge.
        let mut cake = t.cake.scaled(kg);
        let mut cake_extra: Vec<Component> = Vec::new();
        let mut fumes = Mixture::default();
        let mut nitre_kg = 0.0;
        let mut acid_kg = 0.0;
        let mut ammonia_kg = 0.0;
        if let Some(plan) = &needs.nitre {
            let taken = self
                .store_take_parts(NITRE, &plan.parts)?
                .ok_or_else(|| error("nitric works nitre"))?;
            nitre_kg = lot_kg(&taken)?;
            let mut nitrate = 0.0;
            for c in taken.components {
                match c {
                    Component::Chemical { formula, mol, .. } if formula == "NaNO3" => {
                        nitrate += mol
                    }
                    Component::Chemical { formula, mol, .. } if formula == "H2O" => {
                        fumes.water += mol
                    }
                    other => cake_extra.push(other),
                }
            }
            cake.sodium_nitrate = (cake.sodium_nitrate + nitrate - t.nitre_mol * kg).max(0.0);
        }
        if let Some(draw) = &needs.acid {
            let stock = self.take_acid_draw(draw)?;
            let lot = acid_lot_from_stock(&stock)?;
            self.works_account.inputs.add_lot(&lot)?;
            acid_kg = lot_kg(&lot)?;
            let (feed, _) = self.concentration(&stock)?;
            cake.sulfuric_acid =
                (cake.sulfuric_acid + feed.sulfuric_acid - t.sulfuric_acid_mol * kg).max(0.0);
            cake_extra.extend(lot.components.iter().filter(|c| {
                !matches!(c, Component::Chemical { formula, .. } if formula == "H2SO4" || formula == "H2O")
            }).cloned());
            // The water boiled off in the pans (what a stronger acid lacks
            // of the charge's water comes from the river).
            fumes.water += (feed.water - t.charged_water_mol * kg).max(0.0);
        }
        if let Some(plan) = &needs.ammonia {
            let taken = self
                .store_take_parts(LIQUID_AMMONIA, &plan.parts)?
                .ok_or_else(|| error("nitric works ammonia"))?;
            ammonia_kg = lot_kg(&taken)?;
            let nh3 = lots::formula_mol(&taken, "NH3");
            fumes.water += lots::formula_mol(&taken, "H2O");
            fumes.ammonia += (nh3 - t.ammonia_mol * kg).max(0.0);
        }
        if fumes.total() > 0.0 {
            self.emit_flue(works, "feed-vapour", mixture_flue(&fumes)?, day, emissions)?;
        }

        // Fuel and the refrigerating machine's engine.
        let coal_wanted =
            needs.furnace_coal_kg + needs.concentration_coal_kg + needs.chiller_coal_kg;
        let mut coal_share = 1.0;
        if coal_wanted > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, coal_wanted, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("nitric works coal"))?;
            coal_share = lot_kg(&coal)? / coal_wanted;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        if needs.boiler_steam_kg > 0.0 {
            self.emit_flue(
                works,
                "chiller-steam",
                steam_flue(needs.boiler_steam_kg)?,
                day,
                emissions,
            )?;
        }

        // The cooling water and blowdown go back to the river.
        let kept_ug = ((needs.kept_water_kg * 1e9).round() as u128).min(parcel.water_mass().0);
        let mut back = parcel;
        super::super::subtract(&mut back, &water_stock(kept_ug as f64 / 1e9)?)?;
        self.emit_water(works, node, "nitric-water-return", back, day, emissions)?;

        // The air in, and the soda tower.
        let air = t.air.scaled(kg);
        self.works_account
            .inputs
            .add_stock(&super::super::kg_stock(mixture_flue(&air)?)?)?;
        let mut soda_ash_kg = 0.0;
        let mut liquor_kg = 0.0;
        let s = needs.soda_share;
        let mut tail = t.tail.scaled(kg * (1.0 - s));
        if let (Some(stage), Some((draw, share))) = (&t.soda, &needs.soda) {
            let soda = self
                .take_soda(draw, *share)?
                .ok_or_else(|| error("nitric works soda"))?;
            self.works_account.inputs.add_lot(&soda)?;
            soda_ash_kg = lot_kg(&soda)?;
            tail = tail.plus(&stage.gas.scaled(kg * s));
            let mut liquor = stage.liquor.scaled(kg * s);
            // The soda ash's carbonate not used stays in the liquor with the
            // ash's other salts.
            let used = (stage.carbonate_mol - stage.liquor.sodium_carbonate) * kg * s;
            liquor.sodium_carbonate = (lots::formula_mol(&soda, "Na2CO3") - used).max(0.0);
            let mut lot = liquor_lot(&liquor);
            lot.components.extend(soda.components.iter().filter(|c| {
                !matches!(c, Component::Chemical { formula, .. } if formula == "Na2CO3")
            }).cloned());
            liquor_kg = lot_kg(&lot)?;
            self.store_add_at(NITRITE_LIQUOR, lot, Some(pos))?;
        }
        self.emit_flue(works, "tail-gas", mixture_flue(&tail)?, day, emissions)?;

        // The acid, the cake and the leaks.
        let product: NitricAcidSolution = t.product.scaled(kg);
        let acid_lot = nitric_lot(&product);
        let mut outputs_kg = BTreeMap::from([(NITRIC_ACID.to_owned(), lot_kg(&acid_lot)?)]);
        self.store_add_at(NITRIC_ACID, acid_lot, Some(pos))?;
        let spill = t.spill.scaled(kg);
        if spill.total_mol() > 0.0 {
            self.release_lot(
                works.id,
                "acid-leak",
                ReleaseTo::Land,
                pos,
                nitric_lot(&spill),
                day,
            )?;
        }
        let mut cake_kg = 0.0;
        if cake.total_mol() > 0.0 {
            let mut lot = cake_lot(&cake);
            lot.components.extend(cake_extra);
            cake_kg = lot_kg(&lot)?;
            outputs_kg.insert(NITRE_CAKE.to_owned(), cake_kg);
            self.store_add_at(NITRE_CAKE, lot, Some(pos))?;
        }
        if liquor_kg > 0.0 {
            outputs_kg.insert(NITRITE_LIQUOR.to_owned(), liquor_kg);
        }
        if let Some(st) = works.nitric.as_mut()
            && st.input.method == NitricMethod::Oxidation
        {
            st.gauze_days_left = st.gauze_days_left.saturating_sub(1);
        }
        let record = NitricRecord {
            method: state.input.method,
            nitric_acid_kg: product.nitric_acid * mass_of("HNO3")?,
            mass_fraction: product.mass_fraction(e).map_err(error)?,
            nitre_kg,
            sulfuric_acid_kg: acid_kg,
            nitre_cake_kg: cake_kg,
            liquid_ammonia_kg: ammonia_kg,
            oxides_vented_kg: NitricTemplate::oxides_kg(&tail, e).map_err(error)?,
            furnace_coal_kg: needs.furnace_coal_kg * coal_share,
            concentration_coal_kg: needs.concentration_coal_kg * coal_share,
            chiller_coal_kg: needs.chiller_coal_kg * coal_share,
            soda_ash_kg,
            liquor_kg,
            soda_short: state.input.soda_tower && t.soda.is_some() && s < SODA_WHOLE,
            water_t: liters as f64 / 1000.0,
            limit,
        };
        let freight = charge_value(needs.freight)?;
        Ok(Ok((
            WorksRecord {
                input_kg: nitre_kg + acid_kg + ammonia_kg,
                outputs_kg,
                nitric: Some(record),
                ..WorksRecord::empty(day)
            },
            freight,
        )))
    }

    /// 「見積もる」 for a nitric acid works.
    pub fn quote_nitric_works(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        input: NitricWorksInput,
    ) -> Result<WorksQuote> {
        let input = checked_nitric(grams_per_day, input)?;
        self.check_land(position)?;
        let settings = NitricSettings::bundled()?;
        let mut construction = settings.plant_silver(input.method, grams_per_day)?;
        if input.method == NitricMethod::Oxidation {
            construction = construction
                .checked_add(settings.gauze_silver(grams_per_day)?)
                .ok_or_else(|| error("construction overflow"))?;
        }
        let mut quote = self.electric_quote(
            economy,
            WorksKind::NitricWorks,
            position,
            construction,
            settings.crew(input.method, grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.nitric = Some(input);
        Ok(quote)
    }

    /// 「建設する」 for a nitric acid works.
    pub fn build_nitric_works_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        input: NitricWorksInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_nitric_works(economy, position, grams_per_day, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// The towers, their water and the soda tower (from the next day). The
    /// method cannot change.
    pub fn set_nitric_works(&mut self, id: u64, input: NitricWorksInput) -> Result<()> {
        let works = self.works_mut(id)?;
        let grams = works.grams_per_day;
        let state = works
            .nitric
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidNitricConditions))?;
        if state.input.method != input.method {
            return Err(refusal(WorksRefusal::InvalidNitricConditions));
        }
        state.input = checked_nitric(grams, input)?;
        Ok(())
    }

    /// The price of a new gauze for the oxidation works `id`.
    pub fn nitric_gauze_silver(&self, id: u64) -> Result<u64> {
        let works = self
            .works
            .get(&id)
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        if !works
            .nitric
            .as_ref()
            .is_some_and(|s| s.input.method == NitricMethod::Oxidation)
        {
            return Err(refusal(WorksRefusal::InvalidNitricConditions));
        }
        NitricSettings::bundled()?.gauze_silver(works.grams_per_day)
    }

    /// 「網を入れ替える」: refused while the gauze is new. The gauze is
    /// equipment: its platinum is not followed [simplification].
    pub fn replace_nitric_gauze(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let settings = NitricSettings::bundled()?;
        let cost = self.nitric_gauze_silver(id)?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let state = works
            .nitric
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidNitricConditions))?;
        if state.gauze_days_left >= settings.gauze_life_days {
            return Err(refusal(WorksRefusal::GauzeNew));
        }
        state.gauze_days_left = settings.gauze_life_days;
        if works.reason == Some(WorksReason::GauzeSpent) {
            works.reason = None;
        }
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// Whether a works' state holds the invariants (validation).
    pub(super) fn valid_nitric(state: &NitricWorksState) -> Result<bool> {
        let s = NitricSettings::bundled()?;
        Ok(state.input.conditions().check().is_ok()
            && match state.input.method {
                NitricMethod::Retort => state.gauze_days_left == 0,
                NitricMethod::Oxidation => state.gauze_days_left <= s.gauze_life_days,
            })
    }
}

/// The warehouse's soda nitre as the merchants deliver it: pure NaNO3
/// [simplification, as the lead chamber's nitre pot].
fn bought_nitre(kg: f64) -> Result<Lot> {
    Ok(nitre_lot(&SodaNitre {
        sodium_nitrate: kg / mass_of("NaNO3")?,
        ..SodaNitre::default()
    }))
}
