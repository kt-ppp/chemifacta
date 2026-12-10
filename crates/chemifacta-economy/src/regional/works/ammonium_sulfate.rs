//! ACID2d-2 (docs/design/acid2-acids-fertilizer.md Decision 8 & Q&A 3,
//! FERTMKT1a Table 5-B):
//! Ammonium sulfate works ("硫安工場") using the historic Feldmann still +
//! sulfuric acid saturator process:
//! - Feeds coke-oven ammonia liquor from `works_store["ammonia_liquor"]`
//!   (0.1..=50 t/day; crew 2..=6);
//! - Heats feed liquor and strips volatile free NH3 with live steam overhead
//!   (thermal duty calculated from liquid sensible heat + overhead vapor latent
//!   heat / `boiler_efficiency`, burning solid fuel via `burn_fuel`);
//! - If `works_store["quicklime"]` (`CaO`) is available, draws up to 0.5 mol
//!   `CaO` per mol fixed ammonia to liberate fixed `NH4+` into overhead vapor
//!   as well (emitting resulting `Ca^2+ + 2 OH-` + remaining unstripped NH3 +
//!   residual still water into the cell's water node as spent effluent);
//! - Neutralizes overhead `NH3` with own sulfuric acid (`warehouse` first,
//!   inter-region `depot` second, stopping with `NoSulfuricAcid` if absent) and
//!   crystallizes dry `(NH4)2SO4` in the saturator using
//!   `chemifacta_core::fertilizer::ammonium_sulfate::crystallize_ammonium_sulfate`,
//!   keeping saturated `mother_liquor` in the saturator for recycle across days;
//! - Releases dry `(NH4)2SO4` into `works_store["ammonium_sulfate"]` and emits
//!   uncaptured `NH3(g)` + evaporated `H2O(g)` into air.

use super::superphosphate::acid_lot_from_stock;
use super::*;
use chemifacta_core::{
    fertilizer::{
        Amounts, MATERIAL_RETORT_LIQUOR, MATERIAL_WATER, NH3_AQ_RECORD,
        ammonium_sulfate::{
            AmmoniumSulfateSettings, combine_ammonia_feeds, crystallize_ammonium_sulfate,
        },
    },
    kiln::{self, Fuel},
    metallurgy::{
        lot::{Component, species_molar_mass_formula},
        thermo::Species,
    },
};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CokeScrubberSettings {
    pub plant_silver_per_t_per_day: u64,
    pub capture_fraction: f64,
    pub water_per_kg_coal: f64,
}

impl CokeScrubberSettings {
    pub(super) fn validate(&self) -> Result<()> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        ensure(
            self.plant_silver_per_t_per_day > 0
                && self.capture_fraction.is_finite()
                && self.capture_fraction > 0.0
                && self.capture_fraction <= 1.0
                && pos(self.water_per_kg_coal),
            "invalid coke scrubber settings",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HclAbsorberConfig {
    pub tower_m3_per_t_nacl_per_day: f64,
    pub silver_per_m3: u64,
    pub default_water_per_kg_nacl: f64,
    pub max_water_per_kg_nacl: f64,
    pub contact_ntu: f64,
    pub cooling_w_per_k_per_t_nacl_day: f64,
}

impl HclAbsorberConfig {
    pub(super) fn validate(&self) -> Result<()> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        ensure(
            pos(self.tower_m3_per_t_nacl_per_day)
                && self.silver_per_m3 > 0
                && self.default_water_per_kg_nacl.is_finite()
                && self.default_water_per_kg_nacl >= 0.0
                && self.default_water_per_kg_nacl <= self.max_water_per_kg_nacl
                && pos(self.contact_ntu)
                && pos(self.cooling_w_per_k_per_t_nacl_day),
            "invalid hcl absorber settings",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniumSulfateWorksSettings {
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub pilot_grams_per_day: u64,
    pub pilot_crew: u64,
    pub ind_crew: u64,
    pub still_overhead_water_share: f64,
    pub saturator_evaporate_water_share: f64,
    pub saturator_temperature_k: f64,
    pub saturator_contact_ntu: f64,
    pub ambient_k: f64,
    pub boiling_k: f64,
    pub water_cp_j_per_kg_k: f64,
    pub water_latent_j_per_kg: f64,
    pub boiler_efficiency: f64,
}

impl AmmoniumSulfateWorksSettings {
    pub(super) fn validate(&self) -> Result<()> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        ensure(
            self.min_grams_per_day > 0
                && self.min_grams_per_day <= self.pilot_grams_per_day
                && self.pilot_grams_per_day <= self.max_grams_per_day
                && self.pilot_crew > 0
                && self.pilot_crew <= self.ind_crew
                && self.still_overhead_water_share.is_finite()
                && self.still_overhead_water_share > 0.0
                && self.still_overhead_water_share < 0.5
                && self.saturator_evaporate_water_share.is_finite()
                && self.saturator_evaporate_water_share > 0.0
                && self.saturator_evaporate_water_share <= 0.98
                && self.saturator_temperature_k.is_finite()
                && (273.15..=373.15).contains(&self.saturator_temperature_k)
                && pos(self.saturator_contact_ntu)
                && self.ambient_k.is_finite()
                && self.boiling_k.is_finite()
                && self.boiling_k > self.ambient_k
                && pos(self.water_cp_j_per_kg_k)
                && pos(self.water_latent_j_per_kg)
                && self.boiler_efficiency.is_finite()
                && self.boiler_efficiency > 0.0
                && self.boiler_efficiency <= 1.0,
            "invalid ammonium sulfate works settings",
        )
    }

    pub fn still_duty_j_per_kg_liquor(&self) -> f64 {
        self.water_cp_j_per_kg_k * (self.boiling_k - self.ambient_k)
            + self.still_overhead_water_share * self.water_latent_j_per_kg
    }
}

/// HP1d 「原料」：「アンモニア水」「液体アンモニア」.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmmoniaFeed {
    /// Coke-oven ammonia liquor (and the ammonia works' ammonia water).
    #[default]
    Liquor,
    /// The ammonia works' liquid ammonia: no still, no boiler.
    LiquidAmmonia,
}
impl AmmoniaFeed {
    pub const ALL: [Self; 2] = [Self::Liquor, Self::LiquidAmmonia];
    pub fn code(self) -> &'static str {
        match self {
            Self::Liquor => "liquor",
            Self::LiquidAmmonia => "liquid_ammonia",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.code() == code)
    }
    pub fn is_liquor(&self) -> bool {
        *self == Self::Liquor
    }
}

/// The ammonia in a kilogram of the ammonia liquor the works' size and costs
/// are set by (data/fertilizer: 2.5 %).
fn liquor_nh3_share() -> Result<f64> {
    Ok(chemifacta_core::fertilizer::params::params()
        .map_err(error)?
        .bench
        .ammonia_liquor_nh3_fraction)
}

/// HP1d.1: a works' daily amount is read in its feed's own amount, grams of
/// ammonia liquor or grams of liquid ammonia. Its equipment, crew and size
/// limits follow the ammonia it takes: a works on liquid ammonia costs as the
/// one taking the same ammonia in liquor [provisional]. This is that liquor,
/// g a day.
pub fn liquor_equivalent_grams(grams_per_day: u64, feed: AmmoniaFeed) -> Result<u64> {
    Ok(match feed {
        AmmoniaFeed::Liquor => grams_per_day,
        AmmoniaFeed::LiquidAmmonia => (grams_per_day as f64 / liquor_nh3_share()?).round() as u64,
    })
}

/// The size of a works for `liquor_grams` of liquor a day, read in `feed`'s
/// amount (g a day).
pub fn grams_in_feed(liquor_grams: u64, feed: AmmoniaFeed) -> Result<u64> {
    Ok(match feed {
        AmmoniaFeed::Liquor => liquor_grams,
        AmmoniaFeed::LiquidAmmonia => (liquor_grams as f64 * liquor_nh3_share()?).round() as u64,
    })
}

/// A daily amount in feed `from` as the same plant reads it in feed `to`.
fn reread(grams: u64, from: AmmoniaFeed, to: AmmoniaFeed) -> Result<u64> {
    if from == to {
        return Ok(grams);
    }
    grams_in_feed(liquor_equivalent_grams(grams, from)?, to)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniumSulfateInput {
    pub fuel: KilnFuel,
    #[serde(default, skip_serializing_if = "AmmoniaFeed::is_liquor")]
    pub feed: AmmoniaFeed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniumSulfateState {
    pub fuel: KilnFuel,
    #[serde(default, skip_serializing_if = "AmmoniaFeed::is_liquor")]
    pub feed: AmmoniaFeed,
    /// Saturated aqueous mother liquor held in the saturator across days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mother_liquor: Option<Lot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniumSulfateRecord {
    pub fuel: KilnFuel,
    pub liquor_kg: f64,
    pub acid_kg: f64,
    pub h2so4_kg: f64,
    pub fuel_kg: f64,
    pub quicklime_kg: f64,
    pub crystallized_kg: f64,
    pub mother_liquor_kg: f64,
    pub effluent_kg: f64,
    pub volatilized_nh3_kg: f64,
    pub still_heat_gj: f64,
}

pub(super) fn checked_ammonium_sulfate(
    settings: &WorksSettings,
    grams_per_day: u64,
    input: AmmoniumSulfateInput,
) -> Result<AmmoniumSulfateInput> {
    let asw = &settings.ammonium_sulfate;
    let sized = liquor_equivalent_grams(grams_per_day, input.feed)?;
    if sized < asw.min_grams_per_day || sized > asw.max_grams_per_day {
        return Err(refusal(WorksRefusal::InvalidRate));
    }
    Ok(input)
}

fn quicklime_cao_mol(lot: &Lot) -> f64 {
    lot.components
        .iter()
        .map(|c| match c {
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if formula == "CaO" && phase == "s" => *mol,
            Component::Phase {
                species: Species::Lime,
                mol,
            } => *mol,
            _ => 0.0,
        })
        .sum()
}

/// Partition `lime` into reactive `CaO` moles (converted with 1:1 water into
/// aqueous `Ca^2+ + 2 OH-`) and inert solid pieces released to land.
fn partition_quicklime(lime: &Lot) -> Result<(f64, Lot)> {
    let mut cao_mol = 0.0;
    let mut inerts = Vec::new();
    for c in &lime.components {
        match c {
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if formula == "CaO" && phase == "s" => cao_mol += *mol,
            Component::Phase {
                species: Species::Lime,
                mol,
            } => cao_mol += *mol,
            other => inerts.push(other.clone()),
        }
    }
    Ok((
        cao_mol,
        Lot::new("material.still_lime_residue", &lime.origin, inerts),
    ))
}

impl RegionalIndustry {
    /// Moles of volatile (uncombined) free NH3 currently sitting in `works_store["ammonia_liquor"]`.
    pub fn liquor_free_nh3_mol(&self) -> f64 {
        self.liquor_free_nh3_mol
    }

    /// Current dry crystalline ammonium sulfate held in `works_store`, kg.
    pub fn ammonium_sulfate_kg(&self) -> Result<f64> {
        self.works_item_kg(AMMONIUM_SULFATE)
    }

    /// Reference to warehouse ammonium sulfate lot, if held (market valuation).
    pub fn ammonium_sulfate_lot(&self) -> Option<&Lot> {
        self.works_store.get(AMMONIUM_SULFATE)
    }

    /// Reference to any sellable fertilizer lot in `works_store` (`superphosphate`, `ammonium_sulfate` or
    /// `precipitated_phosphate`).
    pub fn fertilizer_lot(&self, item: &str) -> Result<&Lot> {
        let missing = match item {
            SUPERPHOSPHATE => WorksRefusal::NoSuperphosphate,
            AMMONIUM_SULFATE => WorksRefusal::NoAmmoniumSulfate,
            PRECIPITATED_PHOSPHATE => WorksRefusal::NoPrecipitatedPhosphate,
            _ => return Err(error("unsupported fertilizer warehouse item")),
        };
        self.works_store.get(item).ok_or_else(|| refusal(missing))
    }

    /// Freight of hauling the warehouse's whole `item` (`superphosphate` or `ammonium_sulfate`) to city.
    pub fn fertilizer_sale_freight(&self, region: &Region, item: &str) -> Result<u64> {
        self.item_sale_freight(region, item)
    }

    /// Freight of hauling warehouse ammonium sulfate to the city.
    pub fn ammonium_sulfate_sale_freight(&self, region: &Region) -> Result<u64> {
        self.item_sale_freight(region, AMMONIUM_SULFATE)
    }

    /// Remove all `item` (`superphosphate` or `ammonium_sulfate`) from `works_store`
    /// for city market sale (`works_account.sold`).
    pub fn take_fertilizer_for_sale(&mut self, item: &str) -> Result<Lot> {
        let missing = match item {
            SUPERPHOSPHATE => WorksRefusal::NoSuperphosphate,
            AMMONIUM_SULFATE => WorksRefusal::NoAmmoniumSulfate,
            PRECIPITATED_PHOSPHATE => WorksRefusal::NoPrecipitatedPhosphate,
            _ => return Err(error("unsupported fertilizer warehouse item")),
        };
        let lot = self
            .works_store
            .remove(item)
            .ok_or_else(|| refusal(missing))?;
        self.works_places.remove(item);
        self.works_account.sold.add_lot(&lot)?;
        Ok(lot)
    }

    /// Remove warehouse ammonium sulfate on market sale.
    pub fn take_ammonium_sulfate_for_sale(&mut self) -> Result<Lot> {
        self.take_fertilizer_for_sale(AMMONIUM_SULFATE)
    }

    /// Quote building an ammonium sulfate works at `position`.
    pub fn quote_ammonium_sulfate_works(
        &self,
        region: &Region,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        input: AmmoniumSulfateInput,
    ) -> Result<WorksQuote> {
        self.quote_works_inner(
            region,
            economy,
            WorksKind::AmmoniumSulfateWorks,
            position,
            grams_per_day,
            None,
            None,
            None,
            None,
            None,
            Some(input),
        )
    }

    /// Build an ammonium sulfate works (`硫安工場`).
    pub fn build_ammonium_sulfate_works_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        input: AmmoniumSulfateInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote =
            self.quote_ammonium_sulfate_works(region, economy, position, grams_per_day, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// Change an ammonium sulfate works' boiler fuel and feed (applied from
    /// next working day). A new feed keeps the plant: its daily amount (and a
    /// pending one) is read in the new feed's amount.
    pub fn set_ammonium_sulfate_works(
        &mut self,
        id: u64,
        input: AmmoniumSulfateInput,
    ) -> Result<()> {
        let settings = WorksSettings::bundled()?;
        let works = self.works_mut(id)?;
        let from = works
            .ammonium_sulfate
            .as_ref()
            .ok_or_else(|| refusal(WorksRefusal::InvalidAmmoniumSulfate))?
            .feed;
        let grams = reread(works.grams_per_day, from, input.feed)?;
        let input = checked_ammonium_sulfate(settings, grams, input)?;
        let pending = works
            .rate_change
            .map(|c| reread(c.grams_per_day, from, input.feed))
            .transpose()?;
        let state = works
            .ammonium_sulfate
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidAmmoniumSulfate))?;
        state.fuel = input.fuel;
        state.feed = input.feed;
        works.grams_per_day = grams;
        if let (Some(change), Some(grams)) = (works.rate_change.as_mut(), pending) {
            change.grams_per_day = grams;
        }
        Ok(())
    }

    pub(super) fn ammonium_sulfate_ready(
        &self,
        _settings: &WorksSettings,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .ammonium_sulfate
            .as_ref()
            .ok_or_else(|| error("ammonium sulfate works without settings"))?;
        let feed_kg = works.grams_per_day as f64 / 1000.0;
        match state.feed {
            AmmoniaFeed::Liquor => {
                let held_liquor_kg = self.works_item_kg(LIQUOR)?;
                if held_liquor_kg < (0.01 * feed_kg).max(0.001) {
                    return Ok(Err(WorksReason::NoAmmoniaLiquor));
                }
            }
            AmmoniaFeed::LiquidAmmonia => {
                if self.works_item_kg(LIQUID_AMMONIA)? < (0.01 * feed_kg).max(1e-6) {
                    return Ok(Err(WorksReason::NoLiquidAmmonia));
                }
            }
        }
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let has_acid = self
            .acid_stocks()?
            .into_iter()
            .any(|(_, _, s)| s.entries().get(&h2so4).is_some_and(|m| m.0 > 0));
        if !has_acid {
            return Ok(Err(WorksReason::NoSulfuricAcid));
        }
        if state.feed.is_liquor() && !self.kiln_fuel_held(state.fuel)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    pub(super) fn step_ammonium_sulfate_works(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let el = elements()?;
        let cfg = &settings.ammonium_sulfate;
        let state = works
            .ammonium_sulfate
            .as_ref()
            .ok_or_else(|| error("ammonium sulfate works without settings"))?
            .clone();
        if state.feed == AmmoniaFeed::LiquidAmmonia {
            return self.step_ammonium_sulfate_from_liquid(settings, works, day, emissions, at);
        }
        let pos = works.position;
        let feed_kg = works.grams_per_day as f64 / 1000.0;
        let held_liquor_kg = self.works_item_kg(LIQUOR)?;
        if held_liquor_kg < (0.01 * feed_kg).max(0.001) {
            return Ok(Err(WorksReason::NoAmmoniaLiquor));
        }
        let liquor_plan =
            self.plan_item(at.road, at.region, LIQUOR, held_liquor_kg.min(feed_kg), pos)?;
        if liquor_plan.kg <= 0.0 {
            return Ok(Err(WorksReason::NoAmmoniaLiquor));
        }

        let held_liquor = self
            .works_store
            .get(LIQUOR)
            .ok_or_else(|| error("missing ammonia liquor"))?;
        let held_amt = Amounts::of(held_liquor).map_err(error)?;
        let take_ratio = (liquor_plan.kg / held_liquor_kg).clamp(0.0, 1.0);
        let taken_total_nh3 = (held_amt.nh3_aq + held_amt.nh4_plus) * take_ratio;
        let taken_water_mol = held_amt.water * take_ratio;
        let est_free_nh3 = (self.liquor_free_nh3_mol * take_ratio).min(taken_total_nh3);
        let est_fixed_nh3 = (taken_total_nh3 - est_free_nh3).max(0.0);

        let lime_plan = if est_fixed_nh3 > 1e-12
            && let Some(lime_lot) = self.works_store.get(QUICKLIME)
        {
            let lime_kg = lot_kg(lime_lot)?;
            let cao_mol = quicklime_cao_mol(lime_lot);
            if lime_kg > 0.0 && cao_mol > 0.0 {
                let req_lime_kg = (0.5 * est_fixed_nh3 / (cao_mol / lime_kg)).min(lime_kg);
                self.plan_item(at.road, at.region, QUICKLIME, req_lime_kg, pos)?
            } else {
                ItemPlan::default()
            }
        } else {
            ItemPlan::default()
        };
        let planned_lime_cao_mol = if lime_plan.kg > 0.0
            && let Some(lime_lot) = self.works_store.get(QUICKLIME)
        {
            let lime_kg = lot_kg(lime_lot)?;
            if lime_kg > 0.0 {
                quicklime_cao_mol(lime_lot) * (lime_plan.kg / lime_kg)
            } else {
                0.0
            }
        } else {
            0.0
        };
        let planned_liberated_fixed = (2.0 * planned_lime_cao_mol).min(est_fixed_nh3);
        let planned_stripped_nh3 = est_free_nh3 + planned_liberated_fixed;
        if planned_stripped_nh3 <= 1e-12 {
            return Ok(Err(WorksReason::NoQuicklime));
        }

        let overhead_water_mol = taken_water_mol * cfg.still_overhead_water_share;
        let fresh_preview = Lot::new(
            MATERIAL_RETORT_LIQUOR,
            "as-still-preview",
            vec![
                Component::Chemical {
                    record: MATERIAL_WATER.into(),
                    formula: "H2O".into(),
                    phase: "l".into(),
                    mol: overhead_water_mol,
                },
                Component::Chemical {
                    record: NH3_AQ_RECORD.into(),
                    formula: "NH3".into(),
                    phase: "aq".into(),
                    mol: planned_stripped_nh3,
                },
            ],
        );
        let preview_combined = match &state.mother_liquor {
            Some(ml) => combine_ammonia_feeds(&fresh_preview, ml, el).map_err(error)?,
            None => fresh_preview,
        };
        let prev_amt = Amounts::of(&preview_combined).map_err(error)?;
        let net_nh3_for_acid = (prev_amt.nh3_aq - prev_amt.h_plus).max(0.0);
        let h2so4_m = species_molar_mass_formula("H2SO4", el).map_err(error)?;
        let req_h2so4_kg = 0.5 * net_nh3_for_acid * h2so4_m;
        let acid_draw = if req_h2so4_kg > 1e-9 {
            let draw = self.plan_acid_draw(req_h2so4_kg, at.road, at.region, pos)?;
            if draw.h2so4_kg + 1e-6 < req_h2so4_kg {
                return Ok(Err(WorksReason::NoSulfuricAcid));
            }
            draw
        } else {
            superphosphate::AcidDraw::default()
        };

        let Some((fuel_lot, fuel_reach)) = self.fuel_reach(state.fuel, at.road, at.region, pos)?
        else {
            return Ok(Err(WorksReason::NoFuel));
        };
        let fuel_props: Fuel = kiln::fuel(&fuel_lot, el).map_err(error)?;
        let still_duty_j = liquor_plan.kg * cfg.still_duty_j_per_kg_liquor();
        let boiler_fuel_j = still_duty_j / cfg.boiler_efficiency;
        let req_fuel_kg = boiler_fuel_j / fuel_props.combustion_j_per_kg;
        if fuel_reach + 1e-6 < req_fuel_kg {
            return Ok(Err(WorksReason::NoFuel));
        }
        let fuel_plan = self.fuel_take(state.fuel, req_fuel_kg, at.road, at.region, pos)?;

        let freight = charge_value(
            liquor_plan.freight + lime_plan.freight + acid_draw.freight + fuel_plan.freight(),
        )?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        // All preconditions & funds passed — draw feeds and advance saturator.
        let free_nh3_before = self.liquor_free_nh3_mol;
        let liquor_taken = self
            .store_take_parts(LIQUOR, &liquor_plan.parts)?
            .ok_or_else(|| error("ammonia liquor missing"))?;
        let liquor_taken_kg = lot_kg(&liquor_taken)?;
        let actual_ratio = if held_liquor_kg > 0.0 {
            (liquor_taken_kg / held_liquor_kg).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let liq_amt = Amounts::of(&liquor_taken).map_err(error)?;
        let actual_total_nh3 = liq_amt.nh3_aq + liq_amt.nh4_plus;
        let actual_free_nh3 = (free_nh3_before * actual_ratio).min(actual_total_nh3);
        if !self.works_store.contains_key(LIQUOR) {
            self.liquor_free_nh3_mol = 0.0;
        } else {
            self.liquor_free_nh3_mol = (free_nh3_before - actual_free_nh3).max(0.0);
        }
        let actual_fixed_nh3 = (actual_total_nh3 - actual_free_nh3).max(0.0);

        let lime_taken = if !lime_plan.parts.is_empty() {
            self.store_take_parts(QUICKLIME, &lime_plan.parts)?
        } else {
            None
        };
        let (lime_taken_kg, lime_cao_mol, lime_residue) = match &lime_taken {
            Some(lot) => {
                let (cao, res) = partition_quicklime(lot)?;
                (lot_kg(lot)?, cao, Some(res))
            }
            None => (0.0, 0.0, None),
        };
        let liberated_fixed = (2.0 * lime_cao_mol).min(actual_fixed_nh3);
        let stripped_nh3 = actual_free_nh3 + liberated_fixed;
        let remaining_fixed_nh3 = (actual_fixed_nh3 - liberated_fixed).max(0.0);

        let actual_overhead_water = liq_amt.water * cfg.still_overhead_water_share;
        let actual_effluent_water = (liq_amt.water - actual_overhead_water - lime_cao_mol).max(0.0);

        let fresh_feed = Lot::new(
            MATERIAL_RETORT_LIQUOR,
            "as-still-feed",
            vec![
                Component::Chemical {
                    record: MATERIAL_WATER.into(),
                    formula: "H2O".into(),
                    phase: "l".into(),
                    mol: actual_overhead_water,
                },
                Component::Chemical {
                    record: NH3_AQ_RECORD.into(),
                    formula: "NH3".into(),
                    phase: "aq".into(),
                    mol: stripped_nh3,
                },
            ],
        );

        let combined_feed = match &state.mother_liquor {
            Some(ml) => combine_ammonia_feeds(&fresh_feed, ml, el).map_err(error)?,
            None => fresh_feed,
        };

        let acid_stock = self.take_acid_draw(&acid_draw)?;
        let acid_lot = acid_lot_from_stock(&acid_stock)?;
        self.works_account.inputs.add_lot(&acid_lot)?;

        let fuel_taken = self
            .take_fuel(&fuel_plan)?
            .ok_or_else(|| error("ammonium sulfate boiler fuel"))?;
        let fuel_taken_kg = lot_kg(&fuel_taken)?;
        self.burn_fuel(works, state.fuel, &fuel_taken, day, emissions)?;

        // Release still bottom effluent (`川へ出す廃液`) to cell's water node.
        let h2o_m = species_molar_mass_formula("H2O", el).map_err(error)?;
        let nh3_m = species_molar_mass_formula("NH3", el).map_err(error)?;
        let ca_m = species_molar_mass_formula("Ca", el).map_err(error)?;
        let oh_m = species_molar_mass_formula("OH", el).map_err(error)?;
        let mut eff_entries = Vec::new();
        if actual_effluent_water > 0.0 {
            eff_entries.push((
                Chemical::new("H2O", Phase::Liquid)?,
                actual_effluent_water * h2o_m,
            ));
        }
        if remaining_fixed_nh3 > 0.0 {
            eff_entries.push((
                Chemical::new("NH3", Phase::Aqueous)?,
                remaining_fixed_nh3 * nh3_m,
            ));
        }
        if lime_cao_mol > 0.0 {
            eff_entries.push((Chemical::new("Ca^2+", Phase::Aqueous)?, lime_cao_mol * ca_m));
            eff_entries.push((
                Chemical::new("OH-", Phase::Aqueous)?,
                2.0 * lime_cao_mol * oh_m,
            ));
        }
        let eff_stock = kg_stock(eff_entries)?;
        let effluent_kg = mass(&eff_stock)? as f64 / 1e9;
        let water_node = self
            .environment
            .world_grid()
            .and_then(|g| g.water_node_at(pos))
            .or_else(|| self.environment.intakes().first().map(|i| i.water_node))
            .ok_or_else(|| error("ammonium sulfate effluent has no water node"))?;
        self.emit_water(
            works,
            water_node,
            "ammonium-sulfate-effluent",
            eff_stock,
            day,
            emissions,
        )?;

        if let Some(res) = lime_residue
            && !res.components.is_empty()
        {
            self.release_lot(
                works.id,
                "still-lime-residue",
                ReleaseTo::Land,
                pos,
                res,
                day,
            )?;
        }

        // Saturator crystallization (direct crystallization + mother-liquor recycle).
        let (crystallized_kg, mother_liquor_kg, volatilized_nh3_kg) =
            self.saturate(works, cfg, &combined_feed, &acid_lot, day, emissions)?;

        let mut outputs_kg = BTreeMap::new();
        if crystallized_kg > 0.0 {
            outputs_kg.insert(AMMONIUM_SULFATE.into(), crystallized_kg);
        }
        let still_heat_gj = (fuel_taken_kg * fuel_props.combustion_j_per_kg) / 1e9;

        Ok(Ok((
            WorksRecord {
                day,
                input_kg: liquor_taken_kg,
                outputs_kg,
                gas_m3: None,
                heating_gas_m3: None,
                coke_scrubber_nh3_kg: None,
                furnace: None,
                kiln: None,
                superphosphate: None,
                wet_copper: None,
                lead_reverberatory: None,
                zinc_smelter: None,
                tin_smelter: None,
                bronze_foundry: None,
                tinplate: None,
                mercury: None,
                silver_patio: None,
                lead_blast: None,
                copper_smelter: None,
                silver_refinery: None,
                nuc: None,
                ammonium_sulfate: Some(AmmoniumSulfateRecord {
                    fuel: state.fuel,
                    liquor_kg: liquor_taken_kg,
                    acid_kg: acid_draw.total_kg,
                    h2so4_kg: acid_draw.h2so4_kg,
                    fuel_kg: fuel_taken_kg,
                    quicklime_kg: lime_taken_kg,
                    crystallized_kg,
                    mother_liquor_kg,
                    effluent_kg,
                    volatilized_nh3_kg,
                    still_heat_gj,
                }),
                soap: None,
                power: None,
                chlor_alkali: None,
                ammonia: None,
                nitric: None,
                refinery: None,
                shale_retort: None,
                tar_distillery: None,
                alizarin: None,
                rubber: None,
                resin: None,
                ferm: None,
                cellulose: None,
                fire_refinery: None,
                electrolytic: None,
                haul_silver: 0,
                wages_silver: 0,
            },
            freight,
        )))
    }
}

impl RegionalIndustry {
    /// HP1d: a day on liquid ammonia: no still (its water, lime and boiler
    /// fall away), the ammonia boiled off by the neutralization's own heat
    /// [simplification] into the saturator.
    fn step_ammonium_sulfate_from_liquid(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let el = elements()?;
        let cfg = &settings.ammonium_sulfate;
        let state = works
            .ammonium_sulfate
            .clone()
            .ok_or_else(|| error("ammonium sulfate works without settings"))?;
        let pos = works.position;
        let held_kg = self.works_item_kg(LIQUID_AMMONIA)?;
        // The day's liquid ammonia (the warehouse item's own mass).
        let need = works.grams_per_day as f64 / 1000.0;
        if held_kg < (0.01 * need).max(1e-6) {
            return Ok(Err(WorksReason::NoLiquidAmmonia));
        }
        let per_kg = self.liquid_ammonia_nh3_kg()? / held_kg;
        let plan = self.plan_item(at.road, at.region, LIQUID_AMMONIA, need.min(held_kg), pos)?;
        if plan.kg <= 0.0 {
            return Ok(Err(WorksReason::NoLiquidAmmonia));
        }
        let nh3_m = species_molar_mass_formula("NH3", el).map_err(error)?;
        let h2o_m = species_molar_mass_formula("H2O", el).map_err(error)?;
        // The saturator's feed: the lot's ammonia (as the dissolved form the
        // saturator takes) and its water.
        let feed_of = |nh3_mol: f64, water_mol: f64| {
            let mut components = vec![Component::Chemical {
                record: NH3_AQ_RECORD.into(),
                formula: "NH3".into(),
                phase: "aq".into(),
                mol: nh3_mol,
            }];
            if water_mol > 0.0 {
                components.push(Component::Chemical {
                    record: MATERIAL_WATER.into(),
                    formula: "H2O".into(),
                    phase: "l".into(),
                    mol: water_mol,
                });
            }
            Lot::new(MATERIAL_RETORT_LIQUOR, "liquid-ammonia", components)
        };
        let preview = feed_of(plan.kg * per_kg / nh3_m, plan.kg * (1.0 - per_kg) / h2o_m);
        let preview = match &state.mother_liquor {
            Some(ml) => combine_ammonia_feeds(&preview, ml, el).map_err(error)?,
            None => preview,
        };
        let amounts = Amounts::of(&preview).map_err(error)?;
        let net_nh3 = (amounts.nh3_aq - amounts.h_plus).max(0.0);
        let h2so4_m = species_molar_mass_formula("H2SO4", el).map_err(error)?;
        let need_h2so4 = 0.5 * net_nh3 * h2so4_m;
        let acid_draw = if need_h2so4 > 1e-9 {
            let draw = self.plan_acid_draw(need_h2so4, at.road, at.region, pos)?;
            if draw.h2so4_kg + 1e-6 < need_h2so4 {
                return Ok(Err(WorksReason::NoSulfuricAcid));
            }
            draw
        } else {
            superphosphate::AcidDraw::default()
        };
        let freight = charge_value(plan.freight + acid_draw.freight)?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }
        let taken = self
            .store_take_parts(LIQUID_AMMONIA, &plan.parts)?
            .ok_or_else(|| error("liquid ammonia missing"))?;
        let taken_kg = lot_kg(&taken)?;
        let (mut nh3_mol, mut water_mol) = (0.0, 0.0);
        for c in &taken.components {
            if let Component::Chemical { formula, mol, .. } = c {
                match formula.as_str() {
                    "NH3" => nh3_mol += mol,
                    "H2O" => water_mol += mol,
                    _ => return Err(error("unexpected species in liquid ammonia")),
                }
            }
        }
        let fresh = feed_of(nh3_mol, water_mol);
        let combined = match &state.mother_liquor {
            Some(ml) => combine_ammonia_feeds(&fresh, ml, el).map_err(error)?,
            None => fresh,
        };
        let acid_stock = self.take_acid_draw(&acid_draw)?;
        let acid_lot = acid_lot_from_stock(&acid_stock)?;
        self.works_account.inputs.add_lot(&acid_lot)?;
        let (crystallized_kg, mother_liquor_kg, volatilized_nh3_kg) =
            self.saturate(works, cfg, &combined, &acid_lot, day, emissions)?;
        let mut outputs_kg = BTreeMap::new();
        if crystallized_kg > 0.0 {
            outputs_kg.insert(AMMONIUM_SULFATE.into(), crystallized_kg);
        }
        Ok(Ok((
            WorksRecord {
                input_kg: taken_kg,
                outputs_kg,
                ammonium_sulfate: Some(AmmoniumSulfateRecord {
                    fuel: state.fuel,
                    liquor_kg: taken_kg,
                    acid_kg: acid_draw.total_kg,
                    h2so4_kg: acid_draw.h2so4_kg,
                    fuel_kg: 0.0,
                    quicklime_kg: 0.0,
                    crystallized_kg,
                    mother_liquor_kg,
                    effluent_kg: 0.0,
                    volatilized_nh3_kg,
                    still_heat_gj: 0.0,
                }),
                ..WorksRecord::empty(day)
            },
            freight,
        )))
    }

    /// The saturator's crystallization with the mother liquor held over:
    /// the crystals into the warehouse, the off-gas to the air. Returns the
    /// crystals, mother liquor and lost ammonia, kg.
    fn saturate(
        &mut self,
        works: &mut Works,
        cfg: &AmmoniumSulfateWorksSettings,
        feed: &Lot,
        acid: &Lot,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<(f64, f64, f64)> {
        let el = elements()?;
        let pos = works.position;
        let cryst = crystallize_ammonium_sulfate(
            feed,
            acid,
            AmmoniumSulfateSettings {
                evaporate_water_share: cfg.saturator_evaporate_water_share,
                crystallization_temperature_k: cfg.saturator_temperature_k,
                contact_ntu: cfg.saturator_contact_ntu,
            },
            el,
        )
        .map_err(error)?;
        self.emit_flue(
            works,
            "saturator-offgas",
            kilns::gas_list(&cryst.off_gas_mol)?,
            day,
            emissions,
        )?;
        let crystallized_kg = if let Some(crystals) = cryst.crystals {
            let kg = lot_kg(&crystals)?;
            self.store_add_at(AMMONIUM_SULFATE, crystals, Some(pos))?;
            kg
        } else {
            0.0
        };
        let mother_liquor_kg = lot_kg(&cryst.mother_liquor)?;
        let nh3_m = species_molar_mass_formula("NH3", el).map_err(error)?;
        let volatilized = cryst.off_gas_mol.get("NH3").copied().unwrap_or(0.0) * nh3_m;
        works
            .ammonium_sulfate
            .as_mut()
            .ok_or_else(|| error("ammonium sulfate works without settings"))?
            .mother_liquor = Some(cryst.mother_liquor);
        Ok((crystallized_kg, mother_liquor_kg, volatilized))
    }
}
