//! ACID2d-1 (docs/design/acid2-acids-fertilizer.md Decisions 2-3):
//! Superphosphate works ("過リン酸石灰工場"):
//! - Feeds from `works_store` (`phosphate_rock` / `bone_ash`) at a fixed
//!   pure-H2SO4 formulation per feed stored in `data/economy/works.toml`;
//! - Draws aqueous sulfuric acid (`H2SO4` + `H2O`) solely from the region's own
//!   lead-chamber warehouses (`self.warehouse`) first and inter-region arrivals
//!   (`self.depot["sulfuric_acid"]`) second, stopping with `NoSulfuricAcid` if
//!   unavailable (never buying merchant acid);
//! - Mixes using `chemifacta_core::fertilizer::superphosphate::mix_superphosphate`,
//!   emits off-gas (`CO2`, `HF`, `H2O`) to air, holds curing slurry in `den`
//!   (conserved by `works_audit`), and cures/releases to `works_store["superphosphate"]`
//!   once `curing_days` have elapsed.

use super::*;
use crate::regional::{FactoryProduct, Material};
use chemifacta_core::{
    fertilizer::{
        MATERIAL_SULFURIC_ACID, MATERIAL_WATER, SULFURIC_RECORD, lots,
        params::params as fert_params,
        superphosphate::{cure_superphosphate_with_off_gas, mix_superphosphate},
    },
    metallurgy::lot::{Component, species_molar_mass_formula},
};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuperphosphateSettings {
    pub min_grams_per_day: u64,
    pub max_grams_per_day: u64,
    pub pilot_grams_per_day: u64,
    pub pilot_crew: u64,
    pub ind_crew: u64,
    pub default_curing_days: u64,
    pub min_curing_days: u64,
    pub max_curing_days: u64,
    pub phosphate_rock_h2so4_per_kg: f64,
    pub bone_ash_h2so4_per_kg: f64,
}

impl SuperphosphateSettings {
    pub(super) fn validate(&self) -> Result<()> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        ensure(
            self.min_grams_per_day > 0
                && self.min_grams_per_day <= self.pilot_grams_per_day
                && self.pilot_grams_per_day <= self.max_grams_per_day
                && self.pilot_crew > 0
                && self.pilot_crew <= self.ind_crew
                && self.min_curing_days >= 1
                && self.min_curing_days <= self.default_curing_days
                && self.default_curing_days <= self.max_curing_days
                && self.max_curing_days <= 365
                && pos(self.phosphate_rock_h2so4_per_kg)
                && pos(self.bone_ash_h2so4_per_kg),
            "invalid superphosphate works settings",
        )
    }

    pub fn h2so4_per_kg_feed(&self, feed: crate::FertilizerFeedstock) -> f64 {
        match feed {
            crate::FertilizerFeedstock::PhosphateRock => self.phosphate_rock_h2so4_per_kg,
            crate::FertilizerFeedstock::BoneAsh => self.bone_ash_h2so4_per_kg,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuperphosphateInput {
    pub feed: crate::FertilizerFeedstock,
    pub curing_days: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuperphosphateDenBatch {
    pub mix_day: u64,
    pub ready_day: u64,
    pub feed_kg: f64,
    pub acid_kg: f64,
    pub lot: Lot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuperphosphateState {
    pub feed: crate::FertilizerFeedstock,
    pub curing_days: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub den: Vec<SuperphosphateDenBatch>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuperphosphateRecord {
    pub feed: crate::FertilizerFeedstock,
    pub curing_days: u64,
    pub feed_kg: f64,
    pub acid_kg: f64,
    pub h2so4_kg: f64,
    pub den_kg: f64,
    pub den_batches: u64,
    pub released_kg: f64,
    #[serde(default)]
    pub fluorine_gas_kg: f64,
}

pub(super) fn checked_superphosphate(
    settings: &WorksSettings,
    grams_per_day: u64,
    input: SuperphosphateInput,
) -> Result<SuperphosphateInput> {
    let sp = &settings.superphosphate;
    if grams_per_day < sp.min_grams_per_day || grams_per_day > sp.max_grams_per_day {
        return Err(refusal(WorksRefusal::InvalidRate));
    }
    if input.curing_days < sp.min_curing_days || input.curing_days > sp.max_curing_days {
        return Err(refusal(WorksRefusal::InvalidSuperphosphate));
    }
    Ok(input)
}

pub(super) fn feed_item_key(feed: crate::FertilizerFeedstock) -> &'static str {
    match feed {
        crate::FertilizerFeedstock::PhosphateRock => PHOSPHATE_ROCK,
        crate::FertilizerFeedstock::BoneAsh => BONE_ASH,
    }
}

pub fn feedstock_lot(feed: crate::FertilizerFeedstock, kg: f64) -> Result<Lot> {
    let el = elements()?;
    let b = &fert_params().map_err(error)?.bench;
    match feed {
        crate::FertilizerFeedstock::PhosphateRock => lots::phosphate_rock(
            kg,
            chemifacta_core::fertilizer::lots::PhosphateRockComposition {
                fluorapatite: b.fl_rock_fluorapatite,
                whitlockite: 0.0,
                hydroxyapatite: 0.0,
                calcite: b.fl_rock_calcite,
                quartz: b.fl_rock_quartz,
                hematite: b.fl_rock_hematite,
                alumina: b.fl_rock_alumina,
                water: b.fl_rock_water,
            },
            "port-phosphate-rock",
            el,
        )
        .map_err(error),
        crate::FertilizerFeedstock::BoneAsh => lots::bone_ash(
            kg,
            chemifacta_core::fertilizer::lots::BoneAshComposition {
                whitlockite: b.bone_ash_whitlockite,
                hydroxyapatite: 0.0,
                calcite: b.bone_ash_calcite,
                quartz: b.bone_ash_quartz,
                water: b.bone_ash_water,
            },
            "urban-bone-ash",
            el,
        )
        .map_err(error),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum AcidSource {
    Warehouse(u64),
    Depot,
}

#[derive(Default)]
pub(super) struct AcidDraw {
    pub(super) parts: Vec<(AcidSource, u128, f64)>,
    pub(super) h2so4_kg: f64,
    pub(super) total_kg: f64,
    pub(super) freight: f64,
}

pub(super) fn acid_lot_from_stock(stock: &Stock) -> Result<Lot> {
    let el = elements()?;
    let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
    let h2o = Chemical::new("H2O", Phase::Liquid)?;
    let mut components = Vec::new();
    for (c, m) in stock.entries() {
        let kg = m.0 as f64 / 1e9;
        if kg <= 0.0 {
            continue;
        }
        if *c == h2so4 {
            components.push(Component::Chemical {
                record: SULFURIC_RECORD.into(),
                formula: "H2SO4".into(),
                phase: "l".into(),
                mol: kg / species_molar_mass_formula("H2SO4", el).map_err(error)?,
            });
        } else if *c == h2o {
            components.push(Component::Chemical {
                record: MATERIAL_WATER.into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: kg / species_molar_mass_formula("H2O", el).map_err(error)?,
            });
        } else {
            components.push(Component::Unresolved {
                record: format!("acid:{}", c.formula()),
                mass_kg: kg,
            });
        }
    }
    Ok(Lot::new(MATERIAL_SULFURIC_ACID, "acid", components))
}

impl RegionalIndustry {
    /// Deliver purchased phosphate rock or bone ash to the region's works warehouse.
    pub fn receive_fertilizer_feedstock(
        &mut self,
        feedstock: crate::FertilizerFeedstock,
        micrograms: u128,
        city: Position,
    ) -> Result<()> {
        if micrograms == 0 {
            return Ok(());
        }
        let kg = micrograms as f64 / 1e9;
        let lot = feedstock_lot(feedstock, kg)?;
        self.works_account.inputs.add_lot(&lot)?;
        self.store_add_at(feed_item_key(feedstock), lot, Some(city))
    }

    /// Current cured superphosphate stored in `works_store`, kg.
    pub fn superphosphate_kg(&self) -> Result<f64> {
        self.works_item_kg(SUPERPHOSPHATE)
    }

    /// Reference to the warehouse superphosphate lot, if held (backend inspection/valuation).
    pub fn superphosphate_lot(&self) -> Option<&Lot> {
        self.works_store.get(SUPERPHOSPHATE)
    }

    /// Freight of hauling the warehouse's entire superphosphate stock to the city.
    pub fn superphosphate_sale_freight(&self, region: &Region) -> Result<u64> {
        self.item_sale_freight(region, SUPERPHOSPHATE)
    }

    /// ACID2d-1 「市場で売る」: remove the warehouse's whole superphosphate on sale.
    pub fn take_superphosphate_for_sale(&mut self) -> Result<Lot> {
        self.take_fertilizer_for_sale(SUPERPHOSPHATE)
    }

    /// ACID2d-1: change a superphosphate works' feed or curing days (for new batches
    /// mixed from the next day; existing batches keep their scheduled `ready_day`).
    pub fn set_superphosphate_works(&mut self, id: u64, input: SuperphosphateInput) -> Result<()> {
        let settings = WorksSettings::bundled()?;
        let works = self.works_mut(id)?;
        let grams = works.grams_per_day;
        let input = checked_superphosphate(settings, grams, input)?;
        let state = works
            .superphosphate
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidSuperphosphate))?;
        state.feed = input.feed;
        state.curing_days = input.curing_days;
        Ok(())
    }

    pub(super) fn acid_stocks(&self) -> Result<Vec<(AcidSource, Position, &Stock)>> {
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let mut out = Vec::new();
        for f in self.factories.values() {
            if f.product() == FactoryProduct::SulfuricAcid
                && let Some(stock) = self.warehouse.get(&f.id)
                && stock.entries().get(&h2so4).is_some_and(|m| m.0 > 0)
            {
                out.push((AcidSource::Warehouse(f.id), f.position, stock));
            }
        }
        if let Some(stock) = self.depot.get(Material::SulfuricAcid.cargo())
            && stock.entries().get(&h2so4).is_some_and(|m| m.0 > 0)
        {
            out.push((AcidSource::Depot, self.warehouse_city_position(), stock));
        }
        Ok(out)
    }

    fn warehouse_city_position(&self) -> Position {
        // `warehouse_position` falls back cleanly to factories or (0, 0);
        // `RegionalIndustry::acid_draw` uses `road.city` directly for Depot haul.
        self.factories
            .values()
            .next()
            .map_or(Position { x_m: 0, z_m: 0 }, |f| f.position)
    }

    pub(super) fn plan_acid_draw(
        &self,
        req_h2so4_kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<AcidDraw> {
        self.plan_acid_draw_where(req_h2so4_kg, road, region, to, |_| Ok(true))
    }

    /// `plan_acid_draw` from the stocks `wanted` takes (PET1d: the washes
    /// take only strong acid).
    pub(super) fn plan_acid_draw_where(
        &self,
        req_h2so4_kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
        wanted: impl Fn(&Stock) -> Result<bool>,
    ) -> Result<AcidDraw> {
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let mut ordered = Vec::new();
        for (source, pos, stock) in self.acid_stocks()? {
            if !wanted(stock)? {
                continue;
            }
            let from_node = match source {
                AcidSource::Warehouse(_) => road.at(Some(pos)),
                AcidSource::Depot => road.city,
            };
            if let Some(rate) = road.per_kg(region, from_node, to)? {
                ordered.push((source, rate, stock));
            }
        }
        ordered.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

        let mut remaining_h2so4_ug = (req_h2so4_kg.max(0.0) * 1e9).ceil() as u128;
        let mut draw = AcidDraw {
            parts: Vec::new(),
            h2so4_kg: 0.0,
            total_kg: 0.0,
            freight: 0.0,
        };
        for (source, rate, stock) in ordered {
            if remaining_h2so4_ug == 0 {
                break;
            }
            let total_ug = mass(stock)?;
            let acid_ug = stock.entries().get(&h2so4).map_or(0, |m| m.0);
            if total_ug == 0 || acid_ug == 0 {
                continue;
            }
            let take_ug = if remaining_h2so4_ug >= acid_ug {
                total_ug
            } else {
                let frac = remaining_h2so4_ug as f64 / acid_ug as f64;
                ((total_ug as f64) * frac)
                    .ceil()
                    .clamp(1.0, total_ug as f64) as u128
            };
            let part = super::super::portion(stock, take_ug, total_ug)?;
            let got_h2so4_ug = part.entries().get(&h2so4).map_or(0, |m| m.0);
            remaining_h2so4_ug = remaining_h2so4_ug.saturating_sub(got_h2so4_ug);
            let total_part_kg = mass(&part)? as f64 / 1e9;
            draw.h2so4_kg += got_h2so4_ug as f64 / 1e9;
            draw.total_kg += total_part_kg;
            draw.freight += total_part_kg * rate;
            draw.parts.push((source, take_ug, rate));
        }
        Ok(draw)
    }

    /// What `take_acid_draw` would take, without taking it.
    pub(super) fn dry_acid_draw(&self, draw: &AcidDraw) -> Result<Stock> {
        let mut taken = Stock::default();
        for (source, ug, _) in &draw.parts {
            let stock = match source {
                AcidSource::Warehouse(id) => self.warehouse.get(id),
                AcidSource::Depot => self.depot.get(Material::SulfuricAcid.cargo()),
            }
            .ok_or_else(|| error("sulfuric acid"))?;
            let total = mass(stock)?;
            merge(
                &mut taken,
                &super::super::portion(stock, (*ug).min(total), total)?,
            )?;
        }
        Ok(taken)
    }

    pub(super) fn take_acid_draw(&mut self, draw: &AcidDraw) -> Result<Stock> {
        let mut taken = Stock::default();
        for (source, ug, _) in &draw.parts {
            let stock = match source {
                AcidSource::Warehouse(id) => self.warehouse.get(id),
                AcidSource::Depot => self.depot.get(Material::SulfuricAcid.cargo()),
            }
            .cloned()
            .ok_or_else(|| error("superphosphate sulfuric acid"))?;
            let total = mass(&stock)?;
            let part = super::super::portion(&stock, (*ug).min(total), total)?;
            let mut rest = stock;
            super::super::subtract(&mut rest, &part)?;
            match source {
                AcidSource::Warehouse(id) => {
                    self.warehouse.insert(*id, rest);
                }
                AcidSource::Depot => {
                    if mass(&rest)? == 0 {
                        self.depot.remove(Material::SulfuricAcid.cargo());
                    } else {
                        self.depot
                            .insert(Material::SulfuricAcid.cargo().into(), rest);
                    }
                }
            }
            merge(&mut self.lots_issued, &part)?;
            merge(&mut taken, &part)?;
        }
        Ok(taken)
    }

    /// PET1c (PET1 decision 6: the refiner washes with their own chamber
    /// acid): give out `grams` of the acid in the warehouse of the region's
    /// lead-chamber factory `id` as a lot; it leaves the account as issued.
    pub fn issue_chamber_acid(&mut self, id: u64, grams: u64) -> Result<Lot> {
        ensure(
            self.factories
                .get(&id)
                .is_some_and(|f| f.product() == FactoryProduct::SulfuricAcid),
            "no lead-chamber factory",
        )?;
        let stock = self
            .warehouse
            .get(&id)
            .ok_or_else(|| error("no acid in the warehouse"))?
            .clone();
        let total = mass(&stock)?;
        let take = u128::from(grams) * 1_000_000;
        ensure(
            take > 0 && take <= total,
            "issue exceeds the warehouse acid",
        )?;
        let part = super::super::portion(&stock, take, total)?;
        let mut rest = stock;
        super::super::subtract(&mut rest, &part)?;
        let lot = acid_lot_from_stock(&part)?;
        merge(&mut self.lots_issued, &part)?;
        self.warehouse.insert(id, rest);
        Ok(lot)
    }

    pub(super) fn superphosphate_ready(
        &self,
        settings: &WorksSettings,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .superphosphate
            .as_ref()
            .ok_or_else(|| error("superphosphate works without settings"))?;
        let feed_kg = works.grams_per_day as f64 / 1000.0;
        let held_feed = self.works_item_kg(feed_item_key(state.feed))?;
        if held_feed + 1e-6 < feed_kg {
            return Ok(Err(match state.feed {
                crate::FertilizerFeedstock::PhosphateRock => WorksReason::NoPhosphateRock,
                crate::FertilizerFeedstock::BoneAsh => WorksReason::NoBoneAsh,
            }));
        }
        let req_h2so4_kg = feed_kg * settings.superphosphate.h2so4_per_kg_feed(state.feed);
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let have_h2so4_kg: f64 = self
            .acid_stocks()?
            .into_iter()
            .map(|(_, _, s)| s.entries().get(&h2so4).map_or(0, |m| m.0) as f64 / 1e9)
            .sum::<f64>()
            + self.sludge_acid_h2so4_per_kg()? * self.works_item_kg(SLUDGE_ACID)?;
        if have_h2so4_kg + 1e-6 < req_h2so4_kg {
            return Ok(Err(WorksReason::NoSulfuricAcid));
        }
        Ok(Ok(()))
    }

    /// PET1d: the H2SO4 in a kg of the acid won back from the refineries'
    /// sludge (0 when none is held).
    fn sludge_acid_h2so4_per_kg(&self) -> Result<f64> {
        let Some(lot) = self.works_store.get(SLUDGE_ACID) else {
            return Ok(0.0);
        };
        let m = species_molar_mass_formula("H2SO4", elements()?).map_err(error)?;
        let kg = lot_kg(lot)?;
        let h2so4: f64 = lot
            .components
            .iter()
            .map(|c| match c {
                Component::Chemical { formula, mol, .. } if formula == "H2SO4" => mol * m,
                _ => 0.0,
            })
            .sum();
        Ok(if kg > 0.0 { h2so4 / kg } else { 0.0 })
    }

    pub(super) fn release_superphosphate_den(
        &mut self,
        works: &mut Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<(f64, f64)> {
        let el = elements()?;
        let hf_molar = species_molar_mass_formula("HF", el).map_err(error)?;
        let mut released_kg = 0.0;
        let mut released_hf_kg = 0.0;
        let Some(state) = works.superphosphate.as_mut() else {
            return Ok((0.0, 0.0));
        };
        let mut still_curing = Vec::with_capacity(state.den.len());
        let den = std::mem::take(&mut state.den);
        for batch in den {
            if batch.ready_day <= day {
                let cure_days = (batch.ready_day.saturating_sub(batch.mix_day)).max(1) as f64;
                let (cured, off_gas) =
                    cure_superphosphate_with_off_gas(&batch.lot, cure_days, el).map_err(error)?;
                let product_kg = lot_kg(&cured.product)?;
                released_kg += product_kg;
                released_hf_kg += off_gas.get("HF").copied().unwrap_or(0.0) * hf_molar;
                self.emit_flue(
                    works,
                    "superphosphate-cure-gas",
                    kilns::gas_list(&off_gas)?,
                    day,
                    emissions,
                )?;
                self.store_add_at(SUPERPHOSPHATE, cured.product, Some(works.position))?;
            } else {
                still_curing.push(batch);
            }
        }
        works.superphosphate.as_mut().expect("checked").den = still_curing;
        Ok((released_kg, released_hf_kg))
    }

    pub(super) fn mix_superphosphate_works(
        &mut self,
        settings: &WorksSettings,
        works: &mut Works,
        day: u64,
        released: (f64, f64),
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let (released_kg, released_hf_kg) = released;
        let state = works
            .superphosphate
            .as_ref()
            .ok_or_else(|| error("superphosphate works without settings"))?
            .clone();
        let feed_kg = works.grams_per_day as f64 / 1000.0;
        let key = feed_item_key(state.feed);
        let feed_plan = self.plan_item(at.road, at.region, key, feed_kg, works.position)?;
        if feed_plan.kg + 1e-6 < feed_kg {
            return Ok(Err(match state.feed {
                crate::FertilizerFeedstock::PhosphateRock => WorksReason::NoPhosphateRock,
                crate::FertilizerFeedstock::BoneAsh => WorksReason::NoBoneAsh,
            }));
        }
        let req_h2so4_kg = feed_kg * settings.superphosphate.h2so4_per_kg_feed(state.feed);
        // PET1d: the refineries' won-back acid first, then the others'.
        let per_kg = self.sludge_acid_h2so4_per_kg()?;
        let recovered_plan = if per_kg > 0.0 {
            self.plan_item(
                at.road,
                at.region,
                SLUDGE_ACID,
                req_h2so4_kg / per_kg,
                works.position,
            )?
        } else {
            ItemPlan::default()
        };
        let from_recovered = recovered_plan.kg * per_kg;
        let still_wanted = (req_h2so4_kg - from_recovered).max(0.0);
        let acid_draw = if recovered_plan.kg <= 0.0 || still_wanted > 1e-9 {
            self.plan_acid_draw(still_wanted, at.road, at.region, works.position)?
        } else {
            AcidDraw::default()
        };
        if from_recovered + acid_draw.h2so4_kg + 1e-6 < req_h2so4_kg {
            return Ok(Err(WorksReason::NoSulfuricAcid));
        }
        let freight = charge_value(feed_plan.freight + acid_draw.freight + recovered_plan.freight)?;
        if freight > at.available {
            return Ok(Err(WorksReason::OperatingFunds));
        }

        let feed_lot = self
            .store_take_parts(key, &feed_plan.parts)?
            .ok_or_else(|| error("superphosphate feed missing"))?;
        let acid_stock = self.take_acid_draw(&acid_draw)?;
        let acid_lot = acid_lot_from_stock(&acid_stock)?;
        self.works_account.inputs.add_lot(&acid_lot)?;
        // The won-back acid is already in the works' account.
        let mut recovered_kg = 0.0;
        let mut recovered_h2so4_kg = 0.0;
        let acid_lot = if recovered_plan.kg > 0.0 {
            let lot = self
                .store_take_parts(SLUDGE_ACID, &recovered_plan.parts)?
                .ok_or_else(|| error("superphosphate won-back acid"))?;
            recovered_kg = lot_kg(&lot)?;
            recovered_h2so4_kg = recovered_kg * per_kg;
            if acid_lot.components.is_empty() {
                lot
            } else {
                acid_lot.merged(&lot).map_err(error)?
            }
        } else {
            acid_lot
        };

        let el = elements()?;
        let hf_molar = species_molar_mass_formula("HF", el).map_err(error)?;
        let mixed = mix_superphosphate(&feed_lot, &acid_lot, el).map_err(error)?;
        let mix_hf_kg = mixed.off_gas_mol.get("HF").copied().unwrap_or(0.0) * hf_molar;
        self.emit_flue(
            works,
            "superphosphate-mix-gas",
            kilns::gas_list(&mixed.off_gas_mol)?,
            day,
            emissions,
        )?;
        let sp_state = works
            .superphosphate
            .as_mut()
            .ok_or_else(|| error("superphosphate works without settings"))?;
        sp_state.den.push(SuperphosphateDenBatch {
            mix_day: day,
            ready_day: day + sp_state.curing_days,
            feed_kg,
            acid_kg: acid_draw.total_kg + recovered_kg,
            lot: mixed.product,
        });
        let mut den_kg = 0.0;
        for b in &sp_state.den {
            den_kg += lot_kg(&b.lot)?;
        }
        let den_batches = sp_state.den.len() as u64;

        let mut outputs_kg = BTreeMap::new();
        if released_kg > 0.0 {
            outputs_kg.insert(SUPERPHOSPHATE.into(), released_kg);
        }
        Ok(Ok((
            WorksRecord {
                day,
                input_kg: feed_kg,
                outputs_kg,
                gas_m3: None,
                heating_gas_m3: None,
                coke_scrubber_nh3_kg: None,
                furnace: None,
                kiln: None,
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
                superphosphate: Some(SuperphosphateRecord {
                    feed: sp_state.feed,
                    curing_days: sp_state.curing_days,
                    feed_kg,
                    acid_kg: acid_draw.total_kg + recovered_kg,
                    h2so4_kg: acid_draw.h2so4_kg + recovered_h2so4_kg,
                    den_kg,
                    den_batches,
                    released_kg,
                    fluorine_gas_kg: mix_hf_kg + released_hf_kg,
                }),
                ammonium_sulfate: None,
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
